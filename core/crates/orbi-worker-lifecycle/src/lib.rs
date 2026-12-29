//! Fail-closed lifecycle for statically provisioned seL4 worker slots.
//!
//! A Microkit child restart is not treated as memory sanitization. A slot is
//! reusable only after the trusted platform adapter has stopped the child,
//! revoked task authority, cleared all task mailboxes, rebuilt/sanitized the
//! child's private execution state, provisioned a fresh sender epoch and
//! restarted the child. Any uncertain step quarantines the slot.
#![forbid(unsafe_code)]

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkerState {
    Available,
    Running,
    Reclaiming,
    Quarantined,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LifecycleError {
    InvalidSlotId,
    InvalidTaskId,
    InvalidInitialEpoch,
    NotAvailable,
    NotRunning,
    TaskMismatch,
    BackendFailure(ResetStage),
    ZeroEpoch,
    EpochReused,
    GenerationExhausted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResetBackendError {
    OperationDenied,
    StateUnknown,
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResetStage {
    StopChild,
    RevokeAuthority,
    ClearMailboxes,
    RebuildPrivateAddressSpace,
    ProvisionEpoch,
    RestartChild,
}

impl fmt::Display for LifecycleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for LifecycleError {}

/// Implemented only by the trusted supervisor/platform adapter.
///
/// In the seL4 implementation this adapter owns the generated Microkit child
/// handle, Trust Authority revocation channel, Context Vault clear channel and
/// the lower-level memory-rebuild mechanism. It must not equate
/// `microkit_pd_restart` with sanitization: the private address space, stack,
/// heap, saved register state and any writable task buffers must be cleared or
/// reconstructed before this method returns success.
pub trait WorkerResetBackend {
    fn stop_child(&mut self, slot_id: u8, generation: u64) -> Result<(), ResetBackendError>;
    fn revoke_task_authority(&mut self, task_id: &str) -> Result<(), ResetBackendError>;
    fn clear_task_mailboxes(&mut self, slot_id: u8, task_id: &str) -> Result<(), ResetBackendError>;
    /// Destroy the prior private address-space backing and construct a fresh
    /// address space from an immutable, verified worker image. The platform
    /// adapter must revoke old frame capabilities, unmap old writable pages,
    /// discard prior stack/heap/register state, and verify the new mappings.
    /// A Microkit PD restart alone is explicitly insufficient.
    fn rebuild_private_address_space_from_clean_image(
        &mut self,
        slot_id: u8,
        generation: u64,
    ) -> Result<(), ResetBackendError>;
    fn provision_fresh_sender_epoch(
        &mut self,
        slot_id: u8,
        next_generation: u64,
    ) -> Result<[u8; 16], ResetBackendError>;
    fn restart_child(
        &mut self,
        slot_id: u8,
        next_generation: u64,
        fresh_epoch: [u8; 16],
    ) -> Result<(), ResetBackendError>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkerSlot {
    slot_id: u8,
    generation: u64,
    state: WorkerState,
    task_id: Option<String>,
    sender_epoch: [u8; 16],
}

impl WorkerSlot {
    pub fn new(slot_id: u8, initial_epoch: [u8; 16]) -> Result<Self, LifecycleError> {
        if slot_id >= 4 {
            return Err(LifecycleError::InvalidSlotId);
        }
        if initial_epoch.iter().all(|byte| *byte == 0) {
            return Err(LifecycleError::InvalidInitialEpoch);
        }
        Ok(Self {
            slot_id,
            generation: 0,
            state: WorkerState::Available,
            task_id: None,
            sender_epoch: initial_epoch,
        })
    }

    pub fn slot_id(&self) -> u8 {
        self.slot_id
    }
    pub fn generation(&self) -> u64 {
        self.generation
    }
    pub fn state(&self) -> WorkerState {
        self.state
    }
    pub fn task_id(&self) -> Option<&str> {
        self.task_id.as_deref()
    }
    pub fn sender_epoch(&self) -> [u8; 16] {
        self.sender_epoch
    }

    /// Permanently remove this slot from service after an uncertain startup or
    /// supervisor-side failure. Quarantined slots cannot be assigned or reclaimed.
    pub fn quarantine(&mut self) {
        self.state = WorkerState::Quarantined;
    }

    pub fn assign(&mut self, task_id: &str) -> Result<(), LifecycleError> {
        if self.state != WorkerState::Available {
            return Err(LifecycleError::NotAvailable);
        }
        if !valid_task_id(task_id) {
            return Err(LifecycleError::InvalidTaskId);
        }
        self.task_id = Some(task_id.to_owned());
        self.state = WorkerState::Running;
        Ok(())
    }

    /// Reclaim a worker after success, failure, cancellation or timeout.
    /// No slot is returned to Available unless every trusted reset stage passes.
    pub fn reclaim<B: WorkerResetBackend>(
        &mut self,
        task_id: &str,
        backend: &mut B,
    ) -> Result<(), LifecycleError> {
        if self.state != WorkerState::Running {
            return Err(LifecycleError::NotRunning);
        }
        if self.task_id.as_deref() != Some(task_id) {
            return Err(LifecycleError::TaskMismatch);
        }
        self.state = WorkerState::Reclaiming;

        self.run_stage(
            ResetStage::StopChild,
            backend.stop_child(self.slot_id, self.generation),
        )?;
        self.run_stage(
            ResetStage::RevokeAuthority,
            backend.revoke_task_authority(task_id),
        )?;
        self.run_stage(
            ResetStage::ClearMailboxes,
            backend.clear_task_mailboxes(self.slot_id, task_id),
        )?;
        self.run_stage(
            ResetStage::RebuildPrivateAddressSpace,
            backend.rebuild_private_address_space_from_clean_image(self.slot_id, self.generation),
        )?;

        let next_generation = match self.generation.checked_add(1) {
            Some(value) => value,
            None => {
                self.state = WorkerState::Quarantined;
                return Err(LifecycleError::GenerationExhausted);
            }
        };
        let fresh_epoch = match backend.provision_fresh_sender_epoch(self.slot_id, next_generation)
        {
            Ok(epoch) if epoch.iter().all(|byte| *byte == 0) => {
                self.state = WorkerState::Quarantined;
                return Err(LifecycleError::ZeroEpoch);
            }
            Ok(epoch) if epoch == self.sender_epoch => {
                self.state = WorkerState::Quarantined;
                return Err(LifecycleError::EpochReused);
            }
            Ok(epoch) => epoch,
            Err(_) => {
                self.state = WorkerState::Quarantined;
                return Err(LifecycleError::BackendFailure(ResetStage::ProvisionEpoch));
            }
        };
        self.run_stage(
            ResetStage::RestartChild,
            backend.restart_child(self.slot_id, next_generation, fresh_epoch),
        )?;

        self.generation = next_generation;
        self.sender_epoch = fresh_epoch;
        self.task_id = None;
        self.state = WorkerState::Available;
        Ok(())
    }

    fn run_stage(
        &mut self,
        stage: ResetStage,
        result: Result<(), ResetBackendError>,
    ) -> Result<(), LifecycleError> {
        if result.is_err() {
            self.state = WorkerState::Quarantined;
            return Err(LifecycleError::BackendFailure(stage));
        }
        Ok(())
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

    #[derive(Default)]
    struct FakeBackend {
        calls: Vec<ResetStage>,
        fail_at: Option<ResetStage>,
        epoch: [u8; 16],
    }

    impl FakeBackend {
        fn stage(&mut self, stage: ResetStage) -> Result<(), ResetBackendError> {
            self.calls.push(stage);
            if self.fail_at == Some(stage) {
                Err(ResetBackendError::StateUnknown)
            } else {
                Ok(())
            }
        }
    }

    impl WorkerResetBackend for FakeBackend {
        fn stop_child(&mut self, _: u8, _: u64) -> Result<(), ResetBackendError> {
            self.stage(ResetStage::StopChild)
        }
        fn revoke_task_authority(&mut self, _: &str) -> Result<(), ResetBackendError> {
            self.stage(ResetStage::RevokeAuthority)
        }
        fn clear_task_mailboxes(&mut self, _: u8, _: &str) -> Result<(), ResetBackendError> {
            self.stage(ResetStage::ClearMailboxes)
        }
        fn rebuild_private_address_space_from_clean_image(
            &mut self,
            _: u8,
            _: u64,
        ) -> Result<(), ResetBackendError> {
            self.stage(ResetStage::RebuildPrivateAddressSpace)
        }
        fn provision_fresh_sender_epoch(
            &mut self,
            _: u8,
            _: u64,
        ) -> Result<[u8; 16], ResetBackendError> {
            self.stage(ResetStage::ProvisionEpoch)?;
            Ok(self.epoch)
        }
        fn restart_child(
            &mut self,
            _: u8,
            _: u64,
            _: [u8; 16],
        ) -> Result<(), ResetBackendError> {
            self.stage(ResetStage::RestartChild)
        }
    }

    fn slot() -> WorkerSlot {
        WorkerSlot::new(0, [1; 16]).unwrap()
    }

    #[test]
    fn slot_returns_to_available_only_after_full_reset_sequence() {
        let mut slot = slot();
        slot.assign("task-1").unwrap();
        let mut backend = FakeBackend {
            epoch: [2; 16],
            ..FakeBackend::default()
        };
        slot.reclaim("task-1", &mut backend).unwrap();
        assert_eq!(slot.state(), WorkerState::Available);
        assert_eq!(slot.generation(), 1);
        assert_eq!(slot.sender_epoch(), [2; 16]);
        assert_eq!(
            backend.calls,
            vec![
                ResetStage::StopChild,
                ResetStage::RevokeAuthority,
                ResetStage::ClearMailboxes,
                ResetStage::RebuildPrivateAddressSpace,
                ResetStage::ProvisionEpoch,
                ResetStage::RestartChild,
            ]
        );
    }

    #[test]
    fn failed_private_address_space_rebuild_quarantines_slot_and_never_restarts_it() {
        let mut slot = slot();
        slot.assign("task-1").unwrap();
        let mut backend = FakeBackend {
            fail_at: Some(ResetStage::RebuildPrivateAddressSpace),
            epoch: [2; 16],
            ..FakeBackend::default()
        };
        assert_eq!(
            slot.reclaim("task-1", &mut backend),
            Err(LifecycleError::BackendFailure(
                ResetStage::RebuildPrivateAddressSpace
            ))
        );
        assert_eq!(slot.state(), WorkerState::Quarantined);
        assert!(!backend.calls.contains(&ResetStage::ProvisionEpoch));
        assert!(!backend.calls.contains(&ResetStage::RestartChild));
        assert_eq!(slot.assign("task-2"), Err(LifecycleError::NotAvailable));
    }

    #[test]
    fn wrong_task_cannot_reclaim_a_running_slot() {
        let mut slot = slot();
        slot.assign("task-1").unwrap();
        let mut backend = FakeBackend {
            epoch: [2; 16],
            ..FakeBackend::default()
        };
        assert_eq!(
            slot.reclaim("task-2", &mut backend),
            Err(LifecycleError::TaskMismatch)
        );
        assert_eq!(slot.state(), WorkerState::Running);
        assert!(backend.calls.is_empty());
    }

    #[test]
    fn zero_epoch_quarantines_slot() {
        let mut slot = slot();
        slot.assign("task-1").unwrap();
        let mut backend = FakeBackend {
            epoch: [0; 16],
            ..FakeBackend::default()
        };
        assert_eq!(
            slot.reclaim("task-1", &mut backend),
            Err(LifecycleError::ZeroEpoch)
        );
        assert_eq!(slot.state(), WorkerState::Quarantined);
    }

    #[test]
    fn reused_sender_epoch_quarantines_slot_before_restart() {
        let mut slot = slot();
        slot.assign("task-1").unwrap();
        let mut backend = FakeBackend {
            epoch: [1; 16],
            ..FakeBackend::default()
        };
        assert_eq!(
            slot.reclaim("task-1", &mut backend),
            Err(LifecycleError::EpochReused)
        );
        assert_eq!(slot.state(), WorkerState::Quarantined);
        assert!(!backend.calls.contains(&ResetStage::RestartChild));
    }

    #[test]
    fn generation_exhaustion_quarantines_after_memory_rebuild() {
        let mut slot = slot();
        slot.generation = u64::MAX;
        slot.assign("task-1").unwrap();
        let mut backend = FakeBackend {
            epoch: [2; 16],
            ..FakeBackend::default()
        };
        assert_eq!(
            slot.reclaim("task-1", &mut backend),
            Err(LifecycleError::GenerationExhausted)
        );
        assert_eq!(slot.state(), WorkerState::Quarantined);
        assert!(!backend.calls.contains(&ResetStage::ProvisionEpoch));
        assert!(!backend.calls.contains(&ResetStage::RestartChild));
    }

    #[test]
    fn zero_initial_epoch_is_rejected() {
        assert_eq!(
            WorkerSlot::new(0, [0; 16]),
            Err(LifecycleError::InvalidInitialEpoch)
        );
    }

    #[test]
    fn slot_id_outside_static_pool_is_rejected() {
        assert_eq!(
            WorkerSlot::new(4, [1; 16]),
            Err(LifecycleError::InvalidSlotId)
        );
    }

    #[test]
    fn every_failed_reset_stage_quarantines_and_stops_the_sequence() {
        let stages = [
            ResetStage::StopChild,
            ResetStage::RevokeAuthority,
            ResetStage::ClearMailboxes,
            ResetStage::RebuildPrivateAddressSpace,
            ResetStage::ProvisionEpoch,
            ResetStage::RestartChild,
        ];
        for failed_stage in stages {
            let mut slot = slot();
            slot.assign("task-1").unwrap();
            let mut backend = FakeBackend {
                fail_at: Some(failed_stage),
                epoch: [2; 16],
                ..FakeBackend::default()
            };
            assert!(slot.reclaim("task-1", &mut backend).is_err());
            assert_eq!(slot.state(), WorkerState::Quarantined);
            assert_eq!(backend.calls.last(), Some(&failed_stage));
            assert!(slot.assign("task-2").is_err());
        }
    }
}
