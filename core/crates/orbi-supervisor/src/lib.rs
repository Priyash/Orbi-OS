//! Trusted worker-pool coordinator for Orbi OS milestone 3.9.
//!
//! This crate owns task-to-slot assignment and lifecycle serialization. It is
//! deliberately a control-plane abstraction: a platform adapter must provide
//! process/PD creation, cgroup placement, IPC wiring and hardware-backed epoch
//! generation. The crate does not claim to create an OS security boundary.
#![forbid(unsafe_code)]

use std::fmt;
use std::sync::{Mutex, MutexGuard};

use orbi_worker_lifecycle::{
    LifecycleError, WorkerResetBackend, WorkerSlot, WorkerState,
};

pub const WORKER_SLOT_COUNT: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkerLease {
    pub slot_id: u8,
    pub generation: u64,
    pub task_id: String,
    pub sender_epoch: [u8; 16],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkerSnapshot {
    pub slot_id: u8,
    pub generation: u64,
    pub state: WorkerState,
    pub task_id: Option<String>,
    pub sender_epoch: [u8; 16],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartError {
    Rejected,
    SpawnFailed,
    IdentityUnavailable,
    StateUnknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SupervisorError {
    InvalidTaskId,
    DuplicateTask,
    PoolExhausted,
    LeaseMismatch,
    RegistryUnavailable,
    Lifecycle(LifecycleError),
    StartFailed(StartError),
}

impl fmt::Display for SupervisorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for SupervisorError {}

/// Platform implementation must start the already-assigned worker and bind it
/// to the supplied generation, task and sender epoch. Implementations must not
/// return success until the child is known to be running and fenced to this
/// identity. A production Linux adapter should use clone-into-cgroup (or an
/// equivalent race-free primitive), not spawn-then-move.
pub trait WorkerRuntimeBackend: WorkerResetBackend {
    fn start_worker(
        &mut self,
        slot_id: u8,
        generation: u64,
        task_id: &str,
        sender_epoch: [u8; 16],
    ) -> Result<(), StartError>;
}

/// Four-slot supervisor. A single mutex serializes allocation, startup and
/// reclaim transitions. The backend is called while the registry is locked;
/// implementations must be bounded, must not call back into this supervisor,
/// and must not wait for worker work completion in `start_worker`.
pub struct WorkerSupervisor {
    slots: Mutex<Vec<WorkerSlot>>,
}

impl WorkerSupervisor {
    pub fn new(initial_epochs: [[u8; 16]; WORKER_SLOT_COUNT]) -> Result<Self, SupervisorError> {
        let mut slots = Vec::with_capacity(WORKER_SLOT_COUNT);
        for (slot_id, epoch) in initial_epochs.into_iter().enumerate() {
            let slot = WorkerSlot::new(slot_id as u8, epoch).map_err(SupervisorError::Lifecycle)?;
            slots.push(slot);
        }
        Ok(Self {
            slots: Mutex::new(slots),
        })
    }

    /// Atomically reserve the first available slot and start its worker.
    /// Startup uncertainty quarantines the slot; it is never returned to the
    /// available pool merely because startup reported an error.
    pub fn dispatch<B: WorkerRuntimeBackend>(
        &self,
        task_id: &str,
        backend: &mut B,
    ) -> Result<WorkerLease, SupervisorError> {
        if !valid_task_id(task_id) {
            return Err(SupervisorError::InvalidTaskId);
        }
        let mut slots = self.lock()?;
        if slots.iter().any(|slot| slot.task_id() == Some(task_id)) {
            return Err(SupervisorError::DuplicateTask);
        }
        let slot = slots
            .iter_mut()
            .find(|slot| slot.state() == WorkerState::Available)
            .ok_or(SupervisorError::PoolExhausted)?;
        slot.assign(task_id).map_err(SupervisorError::Lifecycle)?;
        let lease = WorkerLease {
            slot_id: slot.slot_id(),
            generation: slot.generation(),
            task_id: task_id.to_owned(),
            sender_epoch: slot.sender_epoch(),
        };
        if let Err(error) = backend.start_worker(
            lease.slot_id,
            lease.generation,
            &lease.task_id,
            lease.sender_epoch,
        ) {
            slot.quarantine();
            return Err(SupervisorError::StartFailed(error));
        }
        Ok(lease)
    }

    /// Reclaim a worker after completion, cancellation, timeout or crash.
    /// The exact lease must match the current slot identity. Reuse is delegated
    /// to WorkerSlot's full stop/revoke/clear/rebuild/epoch/restart sequence.
    pub fn reclaim<B: WorkerResetBackend>(
        &self,
        lease: &WorkerLease,
        backend: &mut B,
    ) -> Result<(), SupervisorError> {
        let mut slots = self.lock()?;
        let slot = slots
            .get_mut(lease.slot_id as usize)
            .ok_or(SupervisorError::LeaseMismatch)?;
        if slot.slot_id() != lease.slot_id
            || slot.generation() != lease.generation
            || slot.task_id() != Some(lease.task_id.as_str())
            || slot.sender_epoch() != lease.sender_epoch
            || slot.state() != WorkerState::Running
        {
            return Err(SupervisorError::LeaseMismatch);
        }
        slot.reclaim(&lease.task_id, backend)
            .map_err(SupervisorError::Lifecycle)
    }

    /// Return a read-only snapshot. A poisoned registry is unavailable rather
    /// than silently recovered because slot/task ownership would be uncertain.
    pub fn snapshot(&self) -> Result<Vec<WorkerSnapshot>, SupervisorError> {
        let slots = self.lock()?;
        Ok(slots
            .iter()
            .map(|slot| WorkerSnapshot {
                slot_id: slot.slot_id(),
                generation: slot.generation(),
                state: slot.state(),
                task_id: slot.task_id().map(str::to_owned),
                sender_epoch: slot.sender_epoch(),
            })
            .collect())
    }

    fn lock(&self) -> Result<MutexGuard<'_, Vec<WorkerSlot>>, SupervisorError> {
        self.slots
            .lock()
            .map_err(|_| SupervisorError::RegistryUnavailable)
    }
}

fn valid_task_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || "_-.:".contains(ch))
}

#[cfg(test)]
mod tests {
    use super::*;
    use orbi_worker_lifecycle::ResetBackendError;
    use orbi_worker_lifecycle::ResetStage;
    use std::sync::Arc;
    use std::thread;

    #[derive(Default)]
    struct FakeBackend {
        epoch: [u8; 16],
        fail_start: bool,
        fail_reset: Option<ResetStage>,
    }

    impl WorkerResetBackend for FakeBackend {
        fn stop_child(&mut self, _: u8, _: u64) -> Result<(), ResetBackendError> {
            Ok(())
        }
        fn revoke_task_authority(&mut self, _: &str) -> Result<(), ResetBackendError> {
            Ok(())
        }
        fn clear_task_mailboxes(&mut self, _: u8, _: &str) -> Result<(), ResetBackendError> {
            Ok(())
        }
        fn rebuild_private_address_space_from_clean_image(
            &mut self,
            _: u8,
            _: u64,
        ) -> Result<(), ResetBackendError> {
            Ok(())
        }
        fn provision_fresh_sender_epoch(
            &mut self,
            _: u8,
            _: u64,
        ) -> Result<[u8; 16], ResetBackendError> {
            if self.fail_reset == Some(ResetStage::ProvisionEpoch) {
                return Err(ResetBackendError::StateUnknown);
            }
            Ok(self.epoch)
        }
        fn restart_child(&mut self, _: u8, _: u64, _: [u8; 16]) -> Result<(), ResetBackendError> {
            Ok(())
        }
    }

    impl WorkerRuntimeBackend for FakeBackend {
        fn start_worker(&mut self, _: u8, _: u64, _: &str, _: [u8; 16]) -> Result<(), StartError> {
            if self.fail_start {
                Err(StartError::SpawnFailed)
            } else {
                Ok(())
            }
        }
    }

    fn supervisor() -> WorkerSupervisor {
        WorkerSupervisor::new([[1; 16], [2; 16], [3; 16], [4; 16]]).unwrap()
    }

    #[test]
    fn dispatch_assigns_distinct_slots_and_binds_identity() {
        let supervisor = supervisor();
        let mut backend = FakeBackend::default();
        let lease = supervisor.dispatch("task-a", &mut backend).unwrap();
        assert_eq!(lease.slot_id, 0);
        assert_eq!(lease.generation, 0);
        assert_eq!(lease.sender_epoch, [1; 16]);
        let snapshot = supervisor.snapshot().unwrap();
        assert_eq!(snapshot[0].state, WorkerState::Running);
        assert_eq!(snapshot[0].task_id.as_deref(), Some("task-a"));
    }

    #[test]
    fn duplicate_task_is_rejected_without_second_start() {
        let supervisor = supervisor();
        let mut backend = FakeBackend::default();
        supervisor.dispatch("task-a", &mut backend).unwrap();
        assert_eq!(
            supervisor.dispatch("task-a", &mut backend),
            Err(SupervisorError::DuplicateTask)
        );
    }

    #[test]
    fn pool_exhaustion_is_explicit() {
        let supervisor = supervisor();
        let mut backend = FakeBackend::default();
        for i in 0..WORKER_SLOT_COUNT {
            supervisor
                .dispatch(&format!("task-{i}"), &mut backend)
                .unwrap();
        }
        assert_eq!(
            supervisor.dispatch("task-overflow", &mut backend),
            Err(SupervisorError::PoolExhausted)
        );
    }

    #[test]
    fn startup_failure_quarantines_slot() {
        let supervisor = supervisor();
        let mut backend = FakeBackend {
            fail_start: true,
            ..FakeBackend::default()
        };
        assert_eq!(
            supervisor.dispatch("task-a", &mut backend),
            Err(SupervisorError::StartFailed(StartError::SpawnFailed))
        );
        assert_eq!(
            supervisor.snapshot().unwrap()[0].state,
            WorkerState::Quarantined
        );
    }

    #[test]
    fn stale_or_forged_lease_cannot_reclaim_worker() {
        let supervisor = supervisor();
        let mut backend = FakeBackend::default();
        let mut lease = supervisor.dispatch("task-a", &mut backend).unwrap();
        lease.sender_epoch = [9; 16];
        assert_eq!(
            supervisor.reclaim(&lease, &mut backend),
            Err(SupervisorError::LeaseMismatch)
        );
        assert_eq!(
            supervisor.snapshot().unwrap()[0].state,
            WorkerState::Running
        );
    }

    #[test]
    fn successful_reclaim_increments_generation_and_changes_epoch() {
        let supervisor = supervisor();
        let mut backend = FakeBackend {
            epoch: [8; 16],
            ..FakeBackend::default()
        };
        let lease = supervisor.dispatch("task-a", &mut backend).unwrap();
        supervisor.reclaim(&lease, &mut backend).unwrap();
        let snapshot = supervisor.snapshot().unwrap();
        assert_eq!(snapshot[0].state, WorkerState::Available);
        assert_eq!(snapshot[0].generation, 1);
        assert_eq!(snapshot[0].sender_epoch, [8; 16]);
        assert_eq!(snapshot[0].task_id, None);
    }

    #[test]
    fn reset_failure_quarantines_worker_and_blocks_reuse() {
        let supervisor = supervisor();
        let mut backend = FakeBackend {
            epoch: [8; 16],
            fail_reset: Some(ResetStage::ProvisionEpoch),
            ..FakeBackend::default()
        };
        let lease = supervisor.dispatch("task-a", &mut backend).unwrap();
        assert!(supervisor.reclaim(&lease, &mut backend).is_err());
        assert_eq!(
            supervisor.snapshot().unwrap()[0].state,
            WorkerState::Quarantined
        );
    }

    #[test]
    fn concurrent_dispatch_never_assigns_one_slot_twice() {
        let supervisor = Arc::new(supervisor());
        let mut joins = Vec::new();
        for i in 0..8 {
            let supervisor = Arc::clone(&supervisor);
            joins.push(thread::spawn(move || {
                let mut backend = FakeBackend::default();
                supervisor.dispatch(&format!("task-{i}"), &mut backend)
            }));
        }
        let results: Vec<_> = joins.into_iter().map(|join| join.join().unwrap()).collect();
        assert_eq!(
            results.iter().filter(|result| result.is_ok()).count(),
            WORKER_SLOT_COUNT
        );
        let mut ids: Vec<_> = results
            .into_iter()
            .filter_map(Result::ok)
            .map(|lease| lease.slot_id)
            .collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), WORKER_SLOT_COUNT);
    }

    #[test]
    fn invalid_task_identifier_is_rejected() {
        let supervisor = supervisor();
        let mut backend = FakeBackend::default();
        assert_eq!(
            supervisor.dispatch("../escape", &mut backend),
            Err(SupervisorError::InvalidTaskId)
        );
    }
}
