//! Serialized Trust Authority revocation coordinator.
//!
//! The coordinator journals intent before changing authority, revokes the
//! kernel capability derivation tree first, then fences every registered
//! worker that may already hold task data in memory. A worker that cannot
//! confirm stop is quarantined. This host crate defines the service contract;
//! the seL4 backend must map `revoke_kernel_capability_tree` to the appropriate
//! CNode revoke operation and the worker fence to supervisor-controlled stop.
#![forbid(unsafe_code)]

use orbi_capability::{AuthorityError, SqliteCapabilityAuthority};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use std::path::Path;

const MAX_WORKERS_PER_REVOCATION: usize = 64;
const MAX_TEXT: usize = 128;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkerTarget {
    pub worker_id: String,
    pub generation: u64,
    pub task_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RevocationIntent {
    pub revocation_id: String,
    pub owner_id: String,
    pub grant_id: String,
    pub reason: String,
    pub created_at_unix: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RevocationOutcome {
    Complete {
        kernel_epoch: u64,
        workers_fenced: usize,
    },
    Incomplete {
        stage: RevocationStage,
        worker_id: Option<String>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RevocationStage {
    JournalIntent,
    ApplicationGrantRevoke,
    KernelCapabilityRevoke,
    WorkerFence,
    JournalCompletion,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrustRuntimeError {
    InvalidInput,
    ApplicationGrantRevokeFailure,
    EntropyUnavailable,
    JournalFailure,
    KernelRevokeFailure,
    WorkerFenceFailure(String),
    TooManyWorkers,
    DuplicateWorker,
    InvalidWorkerInventory,
    InvalidKernelEpoch,
    CapabilityLedgerFailure,
    GrantOwnerMismatch,
}

pub trait RevocationJournal {
    fn begin(&mut self, intent: &RevocationIntent) -> Result<(), TrustRuntimeError>;
    fn pending(&mut self) -> Result<Vec<RevocationIntent>, TrustRuntimeError>;
    fn finish(
        &mut self,
        revocation_id: &str,
        outcome: &RevocationOutcome,
    ) -> Result<(), TrustRuntimeError>;
}

/// Implemented by the trusted platform adapter. `revoke_kernel_capability_tree`
/// must remove every capability derived from the root grant before returning.
/// Worker fencing then handles data already copied into worker memory.
pub trait RevocationBackend {
    /// Deny the grant in the serialized application-level authority ledger so
    /// no new broker decision can race with the kernel capability revoke.
    /// This operation must be idempotent because pending intents replay on boot.
    fn revoke_application_grant(
        &mut self,
        owner_id: &str,
        grant_id: &str,
    ) -> Result<(), TrustRuntimeError>;
    /// Idempotently revoke the derivation tree rooted at this grant and return
    /// the monotonic authority epoch observed after revocation.
    fn revoke_kernel_capability_tree(&mut self, grant_id: &str) -> Result<u64, TrustRuntimeError>;
    fn workers_holding_grant(
        &mut self,
        grant_id: &str,
    ) -> Result<Vec<WorkerTarget>, TrustRuntimeError>;
    /// Must stop scheduling/execution and return only after the supervisor has
    /// observed the worker stopped for this exact generation and task.
    fn fence_and_confirm_stopped(
        &mut self,
        target: &WorkerTarget,
        revocation_id: &str,
    ) -> Result<(), TrustRuntimeError>;
    fn quarantine(&mut self, target: &WorkerTarget, reason: &str);
    /// Emergency fail-closed path when the affected-worker registry itself is
    /// unavailable. Must disable admission and execution for every worker slot.
    fn quarantine_all_workers(&mut self, reason: &str);
}

/// Platform-specific kernel/supervisor operations. Application-level grant
/// denial is intentionally not implemented here; it is provided by the
/// durable capability ledger wrapper below.
pub trait KernelWorkerBackend {
    fn revoke_kernel_capability_tree(&mut self, grant_id: &str) -> Result<u64, TrustRuntimeError>;
    fn workers_holding_grant(
        &mut self,
        grant_id: &str,
    ) -> Result<Vec<WorkerTarget>, TrustRuntimeError>;
    fn fence_and_confirm_stopped(
        &mut self,
        target: &WorkerTarget,
        revocation_id: &str,
    ) -> Result<(), TrustRuntimeError>;
    fn quarantine(&mut self, target: &WorkerTarget, reason: &str);
    fn quarantine_all_workers(&mut self, reason: &str);
}

/// Concrete composition that wires the durable capability authority into the
/// revocation coordinator while delegating kernel/supervisor work to the
/// selected platform adapter. This prevents a backend from accidentally
/// treating application-ledger revocation as a no-op.
pub struct DurableTrustBackend<P> {
    capability_ledger: SqliteCapabilityAuthority,
    platform: P,
}

impl<P> DurableTrustBackend<P> {
    pub fn open(ledger_path: impl AsRef<Path>, platform: P) -> Result<Self, TrustRuntimeError> {
        let capability_ledger =
            SqliteCapabilityAuthority::open(ledger_path).map_err(map_capability_error)?;
        Ok(Self {
            capability_ledger,
            platform,
        })
    }

    pub fn in_memory(platform: P) -> Result<Self, TrustRuntimeError> {
        let capability_ledger =
            SqliteCapabilityAuthority::in_memory().map_err(map_capability_error)?;
        Ok(Self {
            capability_ledger,
            platform,
        })
    }

    pub fn application_grant_is_revoked(
        &self,
        grant_id: &str,
    ) -> Result<Option<bool>, TrustRuntimeError> {
        self.capability_ledger
            .grant_is_revoked(grant_id)
            .map_err(map_capability_error)
    }

    pub fn into_platform(self) -> P {
        self.platform
    }
}

impl<P: KernelWorkerBackend> RevocationBackend for DurableTrustBackend<P> {
    fn revoke_application_grant(
        &mut self,
        owner_id: &str,
        grant_id: &str,
    ) -> Result<(), TrustRuntimeError> {
        self.capability_ledger
            .revoke_grant_for_owner(owner_id, grant_id)
            .map_err(map_capability_error)
    }
    fn revoke_kernel_capability_tree(&mut self, grant_id: &str) -> Result<u64, TrustRuntimeError> {
        self.platform.revoke_kernel_capability_tree(grant_id)
    }
    fn workers_holding_grant(
        &mut self,
        grant_id: &str,
    ) -> Result<Vec<WorkerTarget>, TrustRuntimeError> {
        self.platform.workers_holding_grant(grant_id)
    }
    fn fence_and_confirm_stopped(
        &mut self,
        target: &WorkerTarget,
        revocation_id: &str,
    ) -> Result<(), TrustRuntimeError> {
        self.platform
            .fence_and_confirm_stopped(target, revocation_id)
    }
    fn quarantine(&mut self, target: &WorkerTarget, reason: &str) {
        self.platform.quarantine(target, reason)
    }
    fn quarantine_all_workers(&mut self, reason: &str) {
        self.platform.quarantine_all_workers(reason)
    }
}

fn map_capability_error(error: AuthorityError) -> TrustRuntimeError {
    match error {
        AuthorityError::PersistenceFailure | AuthorityError::CorruptPersistentState => {
            TrustRuntimeError::CapabilityLedgerFailure
        }
        AuthorityError::WrongOwner => TrustRuntimeError::GrantOwnerMismatch,
        _ => TrustRuntimeError::ApplicationGrantRevokeFailure,
    }
}

pub struct RevocationCoordinator<J, B> {
    journal: J,
    backend: B,
}

impl<J: RevocationJournal, B: RevocationBackend> RevocationCoordinator<J, B> {
    pub fn new(journal: J, backend: B) -> Self {
        Self { journal, backend }
    }

    /// Serialized, fail-closed revocation. Journal intent is durable before
    /// side effects. Kernel rights are revoked before workers are asked to stop.
    pub fn revoke_grant(
        &mut self,
        owner_id: &str,
        grant_id: &str,
        reason: &str,
        now_unix: u64,
    ) -> Result<RevocationOutcome, TrustRuntimeError> {
        if !valid_id(owner_id) || !valid_id(grant_id) || !valid_reason(reason) {
            return Err(TrustRuntimeError::InvalidInput);
        }
        let intent = RevocationIntent {
            revocation_id: random_id()?,
            owner_id: owner_id.to_owned(),
            grant_id: grant_id.to_owned(),
            reason: reason.to_owned(),
            created_at_unix: now_unix,
        };
        self.journal.begin(&intent)?;

        self.process_intent(&intent)
    }

    /// Replays pending intents after restart. The whole worker pool is first
    /// quarantined; revocation operations are idempotent and the original
    /// journal record is finalized only after the worker fence is confirmed.
    pub fn recover_pending(&mut self) -> Result<usize, TrustRuntimeError> {
        let pending = self.journal.pending()?;
        if !pending.is_empty() {
            self.backend
                .quarantine_all_workers("recovering pending trust revocation journal");
        }
        let mut completed = 0_usize;
        for intent in pending {
            if !valid_id(&intent.revocation_id)
                || !valid_id(&intent.owner_id)
                || !valid_id(&intent.grant_id)
                || !valid_reason(&intent.reason)
            {
                self.backend
                    .quarantine_all_workers("invalid pending revocation record");
                return Err(TrustRuntimeError::InvalidInput);
            }
            self.process_intent(&intent)?;
            completed += 1;
        }
        Ok(completed)
    }

    fn process_intent(
        &mut self,
        intent: &RevocationIntent,
    ) -> Result<RevocationOutcome, TrustRuntimeError> {
        // First close the application-level decision point. Storage/integrity
        // failure triggers kernel revocation and pool quarantine; owner mismatch
        // is rejected without touching another owner's kernel capability tree.
        if let Err(error) = self
            .backend
            .revoke_application_grant(&intent.owner_id, &intent.grant_id)
        {
            let outcome = RevocationOutcome::Incomplete {
                stage: RevocationStage::ApplicationGrantRevoke,
                worker_id: None,
            };
            // A mismatched owner is an authorization failure, not a storage
            // outage: never let it trigger revocation of another owner's CNode.
            if error == TrustRuntimeError::GrantOwnerMismatch {
                self.journal.finish(&intent.revocation_id, &outcome)?;
                return Err(error);
            }
            // If the ledger is unavailable/corrupt, attempt kernel revocation
            // and quarantine all workers before trying to finalize the journal.
            let _ = self.backend.revoke_kernel_capability_tree(&intent.grant_id);
            self.backend
                .quarantine_all_workers("application grant ledger revoke failed");
            self.journal.finish(&intent.revocation_id, &outcome)?;
            return Err(error);
        }

        // Snapshot affected workers before kernel revocation so a failed revoke
        // can still force every potentially affected worker into quarantine.
        let mut workers = match self.backend.workers_holding_grant(&intent.grant_id) {
            Ok(workers) => workers,
            Err(error) => {
                let _ = self.backend.revoke_kernel_capability_tree(&intent.grant_id);
                self.backend
                    .quarantine_all_workers("worker registry unavailable during revocation");
                let outcome = RevocationOutcome::Incomplete {
                    stage: RevocationStage::WorkerFence,
                    worker_id: None,
                };
                self.journal.finish(&intent.revocation_id, &outcome)?;
                return Err(error);
            }
        };
        workers.sort_by(|a, b| a.worker_id.cmp(&b.worker_id));

        let kernel_epoch = match self.backend.revoke_kernel_capability_tree(&intent.grant_id) {
            Ok(epoch) if epoch > 0 => epoch,
            Ok(_) => {
                for worker in &workers {
                    self.backend.quarantine(
                        worker,
                        "kernel capability revocation did not return a valid epoch",
                    );
                }
                let outcome = RevocationOutcome::Incomplete {
                    stage: RevocationStage::KernelCapabilityRevoke,
                    worker_id: None,
                };
                self.journal.finish(&intent.revocation_id, &outcome)?;
                return Err(TrustRuntimeError::InvalidKernelEpoch);
            }
            Err(error) => {
                for worker in &workers {
                    self.backend
                        .quarantine(worker, "kernel capability revocation failed");
                }
                let outcome = RevocationOutcome::Incomplete {
                    stage: RevocationStage::KernelCapabilityRevoke,
                    worker_id: None,
                };
                self.journal.finish(&intent.revocation_id, &outcome)?;
                return Err(error);
            }
        };

        if workers.iter().any(|worker| {
            !valid_id(&worker.worker_id) || !valid_id(&worker.task_id) || worker.generation == 0
        }) {
            self.backend
                .quarantine_all_workers("invalid worker identity in revocation registry");
            let outcome = RevocationOutcome::Incomplete {
                stage: RevocationStage::WorkerFence,
                worker_id: None,
            };
            self.journal.finish(&intent.revocation_id, &outcome)?;
            return Err(TrustRuntimeError::InvalidWorkerInventory);
        }
        if workers.len() > MAX_WORKERS_PER_REVOCATION {
            for worker in &workers {
                self.backend.quarantine(
                    worker,
                    "revocation worker fan-out exceeded configured bound",
                );
            }
            let outcome = RevocationOutcome::Incomplete {
                stage: RevocationStage::WorkerFence,
                worker_id: None,
            };
            self.journal.finish(&intent.revocation_id, &outcome)?;
            return Err(TrustRuntimeError::TooManyWorkers);
        }
        for pair in workers.windows(2) {
            if pair[0].worker_id == pair[1].worker_id {
                for worker in &workers {
                    self.backend
                        .quarantine(worker, "duplicate worker identity in revocation registry");
                }
                let outcome = RevocationOutcome::Incomplete {
                    stage: RevocationStage::WorkerFence,
                    worker_id: Some(pair[0].worker_id.clone()),
                };
                self.journal.finish(&intent.revocation_id, &outcome)?;
                return Err(TrustRuntimeError::DuplicateWorker);
            }
        }

        for target in &workers {
            if let Err(error) = self
                .backend
                .fence_and_confirm_stopped(target, &intent.revocation_id)
            {
                self.backend
                    .quarantine(target, "grant revoked but worker stop was not confirmed");
                let outcome = RevocationOutcome::Incomplete {
                    stage: RevocationStage::WorkerFence,
                    worker_id: Some(target.worker_id.clone()),
                };
                self.journal.finish(&intent.revocation_id, &outcome)?;
                return Err(match error {
                    TrustRuntimeError::WorkerFenceFailure(_) => error,
                    _ => TrustRuntimeError::WorkerFenceFailure(target.worker_id.clone()),
                });
            }
        }

        let outcome = RevocationOutcome::Complete {
            kernel_epoch,
            workers_fenced: workers.len(),
        };
        self.journal.finish(&intent.revocation_id, &outcome)?;
        Ok(outcome)
    }

    pub fn into_parts(self) -> (J, B) {
        (self.journal, self.backend)
    }
}

/// SQLite journal used by host tests and the eventual protected Trust service.
/// Production deployment must place this database in the Trust domain's
/// protected storage and enable the platform's durability guarantees.
pub struct SqliteRevocationJournal {
    connection: Connection,
}

impl SqliteRevocationJournal {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, TrustRuntimeError> {
        let connection = Connection::open(path).map_err(|_| TrustRuntimeError::JournalFailure)?;
        Self::from_connection(connection)
    }

    pub fn in_memory() -> Result<Self, TrustRuntimeError> {
        let connection =
            Connection::open_in_memory().map_err(|_| TrustRuntimeError::JournalFailure)?;
        Self::from_connection(connection)
    }

    fn from_connection(connection: Connection) -> Result<Self, TrustRuntimeError> {
        connection
            .pragma_update(None, "foreign_keys", "ON")
            .map_err(|_| TrustRuntimeError::JournalFailure)?;
        connection.execute_batch(
            "PRAGMA journal_mode=WAL;
             PRAGMA synchronous=FULL;
             CREATE TABLE IF NOT EXISTS revocation_journal (
               revocation_id TEXT PRIMARY KEY,
               owner_id TEXT NOT NULL,
               grant_id TEXT NOT NULL,
               reason TEXT NOT NULL,
               created_at_unix INTEGER NOT NULL CHECK(created_at_unix >= 0),
               state TEXT NOT NULL CHECK(state IN ('pending','complete','incomplete')),
               outcome_detail TEXT
             );
             CREATE INDEX IF NOT EXISTS idx_revocation_grant ON revocation_journal(grant_id, created_at_unix);"
        ).map_err(|_| TrustRuntimeError::JournalFailure)?;
        Ok(Self { connection })
    }

    pub fn state(&self, revocation_id: &str) -> Result<Option<String>, TrustRuntimeError> {
        self.connection
            .query_row(
                "SELECT state FROM revocation_journal WHERE revocation_id=?1",
                params![revocation_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|_| TrustRuntimeError::JournalFailure)
    }
}

impl RevocationJournal for SqliteRevocationJournal {
    fn begin(&mut self, intent: &RevocationIntent) -> Result<(), TrustRuntimeError> {
        let created_at =
            i64::try_from(intent.created_at_unix).map_err(|_| TrustRuntimeError::InvalidInput)?;
        self.connection.execute(
            "INSERT INTO revocation_journal(revocation_id,owner_id,grant_id,reason,created_at_unix,state) VALUES(?1,?2,?3,?4,?5,'pending')",
            params![intent.revocation_id, intent.owner_id, intent.grant_id, intent.reason, created_at],
        ).map_err(|_| TrustRuntimeError::JournalFailure)?;
        Ok(())
    }

    fn pending(&mut self) -> Result<Vec<RevocationIntent>, TrustRuntimeError> {
        let mut statement = self.connection.prepare(
            "SELECT revocation_id,owner_id,grant_id,reason,created_at_unix FROM revocation_journal WHERE state IN ('pending','incomplete') ORDER BY created_at_unix,revocation_id"
        ).map_err(|_| TrustRuntimeError::JournalFailure)?;
        let rows = statement
            .query_map([], |row| {
                Ok(RevocationIntent {
                    revocation_id: row.get(0)?,
                    owner_id: row.get(1)?,
                    grant_id: row.get(2)?,
                    reason: row.get(3)?,
                    created_at_unix: u64::try_from(row.get::<_, i64>(4)?)
                        .map_err(|_| rusqlite::Error::IntegralValueOutOfRange(4, -1))?,
                })
            })
            .map_err(|_| TrustRuntimeError::JournalFailure)?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|_| TrustRuntimeError::JournalFailure)
    }

    fn finish(
        &mut self,
        revocation_id: &str,
        outcome: &RevocationOutcome,
    ) -> Result<(), TrustRuntimeError> {
        let (state, encoded) = match outcome {
            RevocationOutcome::Complete {
                kernel_epoch,
                workers_fenced,
            } => (
                "complete",
                format!("complete:{kernel_epoch}:{workers_fenced}"),
            ),
            RevocationOutcome::Incomplete { stage, worker_id } => (
                "incomplete",
                format!(
                    "incomplete:{stage:?}:{}",
                    worker_id.as_deref().unwrap_or("")
                ),
            ),
        };
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| TrustRuntimeError::JournalFailure)?;
        let changed = transaction.execute(
            "UPDATE revocation_journal SET state=?2,outcome_detail=?3 WHERE revocation_id=?1 AND state IN ('pending','incomplete')",
            params![revocation_id, state, encoded],
        ).map_err(|_| TrustRuntimeError::JournalFailure)?;
        if changed != 1 {
            return Err(TrustRuntimeError::JournalFailure);
        }
        transaction
            .commit()
            .map_err(|_| TrustRuntimeError::JournalFailure)
    }
}

fn valid_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_TEXT
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_-.:".contains(c))
}
fn valid_reason(value: &str) -> bool {
    !value.trim().is_empty() && value.len() <= 256 && !value.chars().any(char::is_control)
}
fn random_id() -> Result<String, TrustRuntimeError> {
    let mut bytes = [0_u8; 16];
    getrandom::getrandom(&mut bytes).map_err(|_| TrustRuntimeError::EntropyUnavailable)?;
    Ok(bytes
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<Vec<_>>()
        .join(""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct FakeBackend {
        calls: Vec<String>,
        workers: Vec<WorkerTarget>,
        fail_worker: Option<String>,
        epoch: u64,
        quarantined: Vec<String>,
    }
    impl RevocationBackend for FakeBackend {
        fn revoke_application_grant(
            &mut self,
            owner: &str,
            grant: &str,
        ) -> Result<(), TrustRuntimeError> {
            self.calls.push(format!("application:{owner}:{grant}"));
            Ok(())
        }
        fn revoke_kernel_capability_tree(&mut self, grant: &str) -> Result<u64, TrustRuntimeError> {
            self.calls.push(format!("kernel:{grant}"));
            Ok(self.epoch)
        }
        fn workers_holding_grant(
            &mut self,
            _: &str,
        ) -> Result<Vec<WorkerTarget>, TrustRuntimeError> {
            self.calls.push("enumerate".into());
            Ok(self.workers.clone())
        }
        fn fence_and_confirm_stopped(
            &mut self,
            target: &WorkerTarget,
            _: &str,
        ) -> Result<(), TrustRuntimeError> {
            self.calls
                .push(format!("fence:{}:{}", target.worker_id, target.generation));
            if self.fail_worker.as_deref() == Some(target.worker_id.as_str()) {
                Err(TrustRuntimeError::WorkerFenceFailure(
                    target.worker_id.clone(),
                ))
            } else {
                Ok(())
            }
        }
        fn quarantine(&mut self, target: &WorkerTarget, _: &str) {
            self.quarantined.push(target.worker_id.clone());
        }
        fn quarantine_all_workers(&mut self, _: &str) {
            self.quarantined.push("*".into());
        }
    }

    fn target(id: &str) -> WorkerTarget {
        WorkerTarget {
            worker_id: id.into(),
            generation: 3,
            task_id: "task-1".into(),
        }
    }

    #[test]
    fn revocation_removes_kernel_authority_before_fencing_workers_and_journals_completion() {
        let journal = SqliteRevocationJournal::in_memory().unwrap();
        let backend = FakeBackend {
            workers: vec![target("worker-a"), target("worker-b")],
            epoch: 7,
            ..FakeBackend::default()
        };
        let mut coordinator = RevocationCoordinator::new(journal, backend);
        let outcome = coordinator
            .revoke_grant("owner-1", "grant-1", "user revoked access", 100)
            .unwrap();
        assert_eq!(
            outcome,
            RevocationOutcome::Complete {
                kernel_epoch: 7,
                workers_fenced: 2
            }
        );
        let (journal, backend) = coordinator.into_parts();
        assert_eq!(backend.calls[0], "application:owner-1:grant-1");
        assert_eq!(backend.calls[1], "enumerate");
        assert_eq!(backend.calls[2], "kernel:grant-1");
        assert_eq!(backend.calls[3], "fence:worker-a:3");
        assert_eq!(backend.calls[4], "fence:worker-b:3");
        assert!(
            journal
                .connection
                .query_row::<String, _, _>(
                    "SELECT state FROM revocation_journal LIMIT 1",
                    [],
                    |r| r.get(0)
                )
                .unwrap()
                == "complete"
        );
    }

    #[test]
    fn worker_without_stop_ack_is_quarantined_and_revocation_is_incomplete() {
        let journal = SqliteRevocationJournal::in_memory().unwrap();
        let backend = FakeBackend {
            workers: vec![target("worker-a")],
            fail_worker: Some("worker-a".into()),
            epoch: 2,
            ..FakeBackend::default()
        };
        let mut coordinator = RevocationCoordinator::new(journal, backend);
        assert!(matches!(
            coordinator.revoke_grant("owner-1", "grant-1", "user revoked access", 100),
            Err(TrustRuntimeError::WorkerFenceFailure(_))
        ));
        let (journal, backend) = coordinator.into_parts();
        assert_eq!(backend.quarantined, vec!["worker-a"]);
        assert_eq!(
            journal
                .connection
                .query_row::<String, _, _>(
                    "SELECT state FROM revocation_journal LIMIT 1",
                    [],
                    |r| r.get(0)
                )
                .unwrap(),
            "incomplete"
        );
    }

    #[test]
    fn restart_recovery_replays_pending_intent_before_workers_are_admitted() {
        let mut journal = SqliteRevocationJournal::in_memory().unwrap();
        let intent = RevocationIntent {
            revocation_id: "revocation-1".into(),
            owner_id: "owner-1".into(),
            grant_id: "grant-1".into(),
            reason: "crash recovery".into(),
            created_at_unix: 50,
        };
        journal.begin(&intent).unwrap();
        let backend = FakeBackend {
            workers: vec![target("worker-a")],
            epoch: 9,
            ..FakeBackend::default()
        };
        let mut coordinator = RevocationCoordinator::new(journal, backend);
        assert_eq!(coordinator.recover_pending().unwrap(), 1);
        let (journal, backend) = coordinator.into_parts();
        assert_eq!(
            journal.state("revocation-1").unwrap().as_deref(),
            Some("complete")
        );
        assert_eq!(backend.quarantined, vec!["*"]);
        assert_eq!(backend.calls[0], "application:owner-1:grant-1");
        assert_eq!(backend.calls[1], "enumerate");
        assert_eq!(backend.calls[2], "kernel:grant-1");
        assert_eq!(backend.calls[3], "fence:worker-a:3");
    }

    #[test]
    fn invalid_kernel_epoch_does_not_claim_success() {
        let journal = SqliteRevocationJournal::in_memory().unwrap();
        let backend = FakeBackend {
            epoch: 0,
            ..FakeBackend::default()
        };
        let mut coordinator = RevocationCoordinator::new(journal, backend);
        assert_eq!(
            coordinator.revoke_grant("owner-1", "grant-1", "reason", 1),
            Err(TrustRuntimeError::InvalidKernelEpoch)
        );
    }

    struct TestGrantVerifier;
    impl orbi_capability::GrantAuthorizationVerifier for TestGrantVerifier {
        fn verify(&self, request: &orbi_capability::GrantRequest, _now: u64) -> bool {
            request.authorization_reference == "approval-test"
        }
    }

    impl KernelWorkerBackend for FakeBackend {
        fn revoke_kernel_capability_tree(&mut self, grant: &str) -> Result<u64, TrustRuntimeError> {
            RevocationBackend::revoke_kernel_capability_tree(self, grant)
        }
        fn workers_holding_grant(
            &mut self,
            grant: &str,
        ) -> Result<Vec<WorkerTarget>, TrustRuntimeError> {
            RevocationBackend::workers_holding_grant(self, grant)
        }
        fn fence_and_confirm_stopped(
            &mut self,
            target: &WorkerTarget,
            revocation_id: &str,
        ) -> Result<(), TrustRuntimeError> {
            RevocationBackend::fence_and_confirm_stopped(self, target, revocation_id)
        }
        fn quarantine(&mut self, target: &WorkerTarget, reason: &str) {
            RevocationBackend::quarantine(self, target, reason)
        }
        fn quarantine_all_workers(&mut self, reason: &str) {
            RevocationBackend::quarantine_all_workers(self, reason)
        }
    }

    #[test]
    fn durable_backend_revokes_persisted_application_grant_before_platform_fencing() {
        use orbi_capability::{GrantRequest, ObjectScope, Operation, ResourceBudget};
        use orbi_types::DataClass;
        let mut random = [0_u8; 8];
        getrandom::getrandom(&mut random).unwrap();
        let suffix = random
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        let path = std::env::temp_dir().join(format!("orbi-trust-ledger-{suffix}.sqlite"));
        let grant_id;
        {
            let mut persistent = SqliteCapabilityAuthority::open(&path).unwrap();
            let grant = persistent
                .issue_root(
                    GrantRequest {
                        owner_id: "owner-1".into(),
                        issuer_id: "trust".into(),
                        subject_id: "agent-1".into(),
                        object_type: "file".into(),
                        data_class: DataClass::Personal,
                        object_scope: ObjectScope::Exact {
                            object_id: "space/doc-1".into(),
                        },
                        operations: vec![Operation::Read],
                        purpose: "summarize".into(),
                        audience: "device-1".into(),
                        not_before_unix: 1,
                        expires_at_unix: 100,
                        budget: ResourceBudget {
                            max_calls: 2,
                            max_bytes: 2048,
                        },
                        authorization_reference: "approval-test".into(),
                    },
                    0,
                    &TestGrantVerifier,
                )
                .unwrap();
            grant_id = grant.grant_id().to_owned();
        }
        let backend = DurableTrustBackend::open(
            &path,
            FakeBackend {
                epoch: 9,
                ..FakeBackend::default()
            },
        )
        .unwrap();
        let mut coordinator =
            RevocationCoordinator::new(SqliteRevocationJournal::in_memory().unwrap(), backend);
        let outcome = coordinator
            .revoke_grant("owner-1", &grant_id, "user revoked", 10)
            .unwrap();
        assert_eq!(
            outcome,
            RevocationOutcome::Complete {
                kernel_epoch: 9,
                workers_fenced: 0
            }
        );
        let (_, backend) = coordinator.into_parts();
        assert_eq!(
            backend.application_grant_is_revoked(&grant_id).unwrap(),
            Some(true)
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn owner_mismatch_never_reaches_kernel_revocation() {
        use orbi_capability::{GrantRequest, ObjectScope, Operation, ResourceBudget};
        use orbi_types::DataClass;
        let mut random = [0_u8; 8];
        getrandom::getrandom(&mut random).unwrap();
        let suffix = random
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        let path = std::env::temp_dir().join(format!("orbi-owner-mismatch-{suffix}.sqlite"));
        let grant_id;
        {
            let mut ledger = SqliteCapabilityAuthority::open(&path).unwrap();
            let grant = ledger
                .issue_root(
                    GrantRequest {
                        owner_id: "owner-1".into(),
                        issuer_id: "trust".into(),
                        subject_id: "agent-1".into(),
                        object_type: "file".into(),
                        data_class: DataClass::Personal,
                        object_scope: ObjectScope::Exact {
                            object_id: "space/doc-1".into(),
                        },
                        operations: vec![Operation::Read],
                        purpose: "summarize".into(),
                        audience: "device-1".into(),
                        not_before_unix: 1,
                        expires_at_unix: 100,
                        budget: ResourceBudget {
                            max_calls: 2,
                            max_bytes: 2048,
                        },
                        authorization_reference: "approval-test".into(),
                    },
                    0,
                    &TestGrantVerifier,
                )
                .unwrap();
            grant_id = grant.grant_id().to_owned();
        }
        let backend = DurableTrustBackend::open(
            &path,
            FakeBackend {
                epoch: 9,
                ..FakeBackend::default()
            },
        )
        .unwrap();
        let mut coordinator =
            RevocationCoordinator::new(SqliteRevocationJournal::in_memory().unwrap(), backend);
        assert_eq!(
            coordinator.revoke_grant("owner-2", &grant_id, "forged owner", 10),
            Err(TrustRuntimeError::GrantOwnerMismatch)
        );
        let (_, backend) = coordinator.into_parts();
        assert!(backend.platform.calls.is_empty());
        assert_eq!(
            backend.application_grant_is_revoked(&grant_id).unwrap(),
            Some(false)
        );
        drop(backend);
        let _ = std::fs::remove_file(path);
    }
}
