//! Durable task persistence for Orbi's intent/agent runtime.
//!
//! A worker lease is a temporary claim, not proof that an external side effect
//! did or did not happen. Expired leases are quarantined until reconciled.
#![forbid(unsafe_code)]

use orbi_clock::{BootEpochId, CalendarInstant, ClockError, MonotonicInstant};
use orbi_scheduler::{TaskSpec, TaskState};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use sha2::{Digest, Sha256};
use std::{fmt, path::Path, time::Duration};
use zeroize::{Zeroize, Zeroizing};

const SCHEMA_VERSION: i64 = 3;
const LEASE_TOKEN_BYTES: usize = 32;

#[derive(Debug)]
pub enum StoreError {
    Sql(rusqlite::Error),
    Serialization(serde_json::Error),
    AlreadyExists,
    NotFound,
    LeaseMismatch,
    InvalidLease,
    InvalidTaskSpec,
    InvalidReconciliation,
    EvidenceNotVerified,
    NotQuarantined,
    EntropyUnavailable,
    UnsupportedSchema(i64),
    TimestampOutOfRange,
    Clock(ClockError),
}

impl From<ClockError> for StoreError {
    fn from(value: ClockError) -> Self {
        Self::Clock(value)
    }
}

impl From<rusqlite::Error> for StoreError {
    fn from(value: rusqlite::Error) -> Self {
        Self::Sql(value)
    }
}
impl From<serde_json::Error> for StoreError {
    fn from(value: serde_json::Error) -> Self {
        Self::Serialization(value)
    }
}

/// Returned only to the worker that successfully acquired the lease.
/// The token is intentionally never serialized or printed in Debug output.
pub struct LeasedTask {
    pub spec: TaskSpec,
    pub worker_id: String,
    pub lease_token: String,
    pub lease_expires_monotonic_ns: u64,
    pub lease_boot_epoch: BootEpochId,
}

impl Drop for LeasedTask {
    fn drop(&mut self) {
        self.lease_token.zeroize();
    }
}

impl fmt::Debug for LeasedTask {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LeasedTask")
            .field("spec", &self.spec)
            .field("worker_id", &self.worker_id)
            .field("lease_token", &"[REDACTED]")
            .field(
                "lease_expires_monotonic_ns",
                &self.lease_expires_monotonic_ns,
            )
            .field("lease_boot_epoch", &"[REDACTED]")
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskSnapshot {
    pub spec: TaskSpec,
    pub state: TaskState,
    pub due_at: u64,
    pub attempt: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReconciliationDisposition {
    /// Downstream evidence proves replay is safe (normally via a downstream
    /// idempotency key or a definitive "not applied" result).
    Requeue,
    /// Downstream evidence proves the intended side effect already succeeded.
    MarkCompleted,
    /// Downstream evidence proves the side effect did not succeed and should
    /// not be retried (or policy now forbids it).
    MarkFailed,
}

/// Implemented only by a trusted broker that can query the downstream system
/// and bind its result to this task's idempotency key and intended operation.
/// A worker-provided string is not evidence by itself.
pub trait ReconciliationEvidenceVerifier {
    fn verify(
        &self,
        task: &TaskSnapshot,
        disposition: ReconciliationDisposition,
        evidence_ref: &str,
    ) -> Result<bool, StoreError>;
}

struct TaskFinishState<'a> {
    state: &'a str,
    event: &'a str,
    detail: &'a str,
}

pub struct TaskStore {
    connection: Connection,
}

impl TaskStore {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StoreError> {
        let connection = Connection::open(path)?;
        Self::initialize(connection)
    }

    pub fn in_memory() -> Result<Self, StoreError> {
        Self::initialize(Connection::open_in_memory()?)
    }

    fn initialize(connection: Connection) -> Result<Self, StoreError> {
        connection.busy_timeout(Duration::from_secs(5))?;
        connection.pragma_update(None, "foreign_keys", "ON")?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "synchronous", "FULL")?;
        connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_meta (
                 key TEXT PRIMARY KEY NOT NULL,
                 value INTEGER NOT NULL
             );",
        )?;

        let version: Option<i64> = connection
            .query_row(
                "SELECT value FROM schema_meta WHERE key='schema_version'",
                [],
                |row| row.get(0),
            )
            .optional()?;

        match version {
            None => {
                connection.execute_batch(
                    "BEGIN IMMEDIATE;
                     CREATE TABLE tasks (
                         task_id TEXT PRIMARY KEY NOT NULL,
                         owner_id TEXT NOT NULL,
                         idempotency_key TEXT NOT NULL,
                         spec_json TEXT NOT NULL,
                         state TEXT NOT NULL,
                         due_at INTEGER NOT NULL,
                         attempt INTEGER NOT NULL DEFAULT 0,
                         lease_worker TEXT,
                         lease_token_hash TEXT,
                         lease_expires_monotonic_ns INTEGER,
                         lease_boot_id TEXT,
                         created_at INTEGER NOT NULL,
                         updated_at INTEGER NOT NULL,
                         UNIQUE(owner_id, idempotency_key)
                     );
                     CREATE INDEX tasks_due_idx ON tasks(state, due_at);
                     CREATE INDEX tasks_lease_idx ON tasks(state, lease_boot_id, lease_expires_monotonic_ns);
                     CREATE TRIGGER tasks_running_requires_lease_insert
                     BEFORE INSERT ON tasks WHEN NEW.state='running' AND
                       (NEW.lease_worker IS NULL OR NEW.lease_token_hash IS NULL OR
                        NEW.lease_expires_monotonic_ns IS NULL OR NEW.lease_boot_id IS NULL)
                     BEGIN SELECT RAISE(ABORT,'running task requires a boot-scoped lease'); END;
                     CREATE TRIGGER tasks_running_requires_lease_update
                     BEFORE UPDATE OF state,lease_worker,lease_token_hash,lease_expires_monotonic_ns,lease_boot_id
                     ON tasks WHEN NEW.state='running' AND
                       (NEW.lease_worker IS NULL OR NEW.lease_token_hash IS NULL OR
                        NEW.lease_expires_monotonic_ns IS NULL OR NEW.lease_boot_id IS NULL)
                     BEGIN SELECT RAISE(ABORT,'running task requires a boot-scoped lease'); END;
                     CREATE TABLE task_events (
                         event_id INTEGER PRIMARY KEY AUTOINCREMENT,
                         task_id TEXT NOT NULL REFERENCES tasks(task_id),
                         event_type TEXT NOT NULL,
                         occurred_at INTEGER NOT NULL,
                         actor TEXT NOT NULL,
                         detail TEXT NOT NULL DEFAULT ''
                     );
                     INSERT INTO schema_meta(key,value) VALUES ('schema_version',3);
                     COMMIT;"
                )?;
            }
            Some(1) => {
                Self::migrate_v1_to_v2(&connection)?;
                Self::migrate_v2_to_v3(&connection)?;
            }
            Some(2) => Self::migrate_v2_to_v3(&connection)?,
            Some(SCHEMA_VERSION) => {}
            Some(other) => return Err(StoreError::UnsupportedSchema(other)),
        }

        Ok(Self { connection })
    }

    /// The v1 schema stored bearer lease tokens in plaintext and automatically
    /// requeued timed-out work. Clear every old token and quarantine in-flight
    /// tasks: we cannot infer whether an external side effect already happened.
    fn migrate_v1_to_v2(connection: &Connection) -> Result<(), StoreError> {
        connection.execute_batch(
            "BEGIN IMMEDIATE;
             ALTER TABLE tasks ADD COLUMN lease_token_hash TEXT;
             INSERT INTO task_events(task_id,event_type,occurred_at,actor,detail)
             SELECT task_id,'legacy_running_task_quarantined',CAST(strftime('%s','now') AS INTEGER),
                    'schema_migration','legacy running task requires side-effect reconciliation'
             FROM tasks WHERE state='running';
             UPDATE tasks SET state='quarantined', lease_worker=NULL,
                    lease_token=NULL, lease_token_hash=NULL, lease_expires_at=NULL,
                    updated_at=CAST(strftime('%s','now') AS INTEGER)
             WHERE state='running';
             UPDATE tasks SET lease_token=NULL, lease_token_hash=NULL;
             UPDATE schema_meta SET value=2 WHERE key='schema_version';
             COMMIT;",
        )?;
        Ok(())
    }

    /// Replace wall-clock lease expiry with a boot-scoped monotonic deadline.
    /// Every previously-running v2 task is quarantined because its expiry value
    /// was not bound to a boot epoch and cannot be interpreted safely.
    fn migrate_v2_to_v3(connection: &Connection) -> Result<(), StoreError> {
        connection.execute_batch(
            "BEGIN IMMEDIATE;
             ALTER TABLE tasks ADD COLUMN lease_expires_monotonic_ns INTEGER;
             ALTER TABLE tasks ADD COLUMN lease_boot_id TEXT;
             INSERT INTO task_events(task_id,event_type,occurred_at,actor,detail)
             SELECT task_id,'legacy_running_task_quarantined_v3',
                    CAST(strftime('%s','now') AS INTEGER),'schema_migration',
                    'legacy wall-clock lease cannot be validated against current boot epoch'
             FROM tasks WHERE state='running';
             UPDATE tasks SET state='quarantined',lease_worker=NULL,
                    lease_token_hash=NULL,lease_expires_at=NULL,
                    lease_expires_monotonic_ns=NULL,lease_boot_id=NULL,
                    updated_at=CAST(strftime('%s','now') AS INTEGER)
             WHERE state='running';
             UPDATE tasks SET lease_token_hash=NULL,lease_expires_monotonic_ns=NULL,lease_boot_id=NULL;
             CREATE INDEX tasks_lease_v3_idx ON tasks(state,lease_boot_id,lease_expires_monotonic_ns);
             CREATE TRIGGER tasks_running_requires_lease_insert
             BEFORE INSERT ON tasks WHEN NEW.state='running' AND
               (NEW.lease_worker IS NULL OR NEW.lease_token_hash IS NULL OR
                NEW.lease_expires_monotonic_ns IS NULL OR NEW.lease_boot_id IS NULL)
             BEGIN SELECT RAISE(ABORT,'running task requires a boot-scoped lease'); END;
             CREATE TRIGGER tasks_running_requires_lease_update
             BEFORE UPDATE OF state,lease_worker,lease_token_hash,lease_expires_monotonic_ns,lease_boot_id
             ON tasks WHEN NEW.state='running' AND
               (NEW.lease_worker IS NULL OR NEW.lease_token_hash IS NULL OR
                NEW.lease_expires_monotonic_ns IS NULL OR NEW.lease_boot_id IS NULL)
             BEGIN SELECT RAISE(ABORT,'running task requires a boot-scoped lease'); END;
             UPDATE schema_meta SET value=3 WHERE key='schema_version';
             COMMIT;"
        )?;
        Ok(())
    }

    /// Insert a scheduled task. A unique owner/idempotency key prevents duplicates.
    pub fn insert_scheduled(
        &mut self,
        spec: &TaskSpec,
        due_at_unix_seconds: u64,
        calendar_now: CalendarInstant,
    ) -> Result<(), StoreError> {
        validate_task_spec(spec)?;
        let now = calendar_now.unix_seconds();
        let _ = calendar_now.is_due(0)?;
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let encoded = serde_json::to_string(spec)?;
        let inserted = tx.execute(
            "INSERT OR IGNORE INTO tasks
             (task_id,owner_id,idempotency_key,spec_json,state,due_at,created_at,updated_at)
             VALUES (?1,?2,?3,?4,'scheduled',?5,?6,?6)",
            params![
                spec.task_id,
                spec.owner_id,
                spec.idempotency_key,
                encoded,
                to_i64(due_at_unix_seconds)?,
                to_i64(now)?
            ],
        )?;
        if inserted == 0 {
            return Err(StoreError::AlreadyExists);
        }
        tx.execute(
            "INSERT INTO task_events(task_id,event_type,occurred_at,actor,detail)
             VALUES (?1,'task_scheduled',?2,?3,'')",
            params![spec.task_id, to_i64(now)?, spec.owner_id],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Atomically claim the earliest task whose calendar trigger is due.
    /// Calendar time selects work; boot-bound monotonic time controls its lease.
    pub fn claim_due(
        &mut self,
        worker_id: &str,
        calendar_now: CalendarInstant,
        monotonic_now: MonotonicInstant,
        lease_duration_ns: u64,
    ) -> Result<Option<LeasedTask>, StoreError> {
        if worker_id.trim().is_empty()
            || worker_id.len() > 128
            || worker_id.chars().any(char::is_control)
            || lease_duration_ns == 0
        {
            return Err(StoreError::InvalidLease);
        }
        // Reject an untrusted RTC/time-sync result before it can schedule work.
        let calendar_seconds = calendar_now.unix_seconds();
        let _ = calendar_now.is_due(0)?;
        let lease_deadline = monotonic_now.deadline_after(lease_duration_ns)?;
        let lease_boot_id = monotonic_now.boot_epoch().to_hex();
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;

        // Claiming is also a recovery boundary: stale leases from another boot
        // or expired leases in this boot are quarantined before any new work is
        // admitted. The old execution is never replayed automatically.
        let current_ticks = to_i64(monotonic_now.ticks_ns())?;
        let stale_ids = {
            let mut stale = tx.prepare(
                "SELECT task_id FROM tasks WHERE state='running' AND
                 (lease_boot_id IS NULL OR lease_boot_id != ?1 OR
                  lease_expires_monotonic_ns IS NULL OR lease_expires_monotonic_ns <= ?2)",
            )?;
            let rows = stale.query_map(params![lease_boot_id, current_ticks], |row| {
                row.get::<_, String>(0)
            })?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        for stale_id in stale_ids {
            tx.execute(
                "UPDATE tasks SET state='quarantined',lease_worker=NULL,lease_token_hash=NULL,
                 lease_expires_monotonic_ns=NULL,lease_boot_id=NULL,updated_at=?2
                 WHERE task_id=?1 AND state='running'",
                params![stale_id, to_i64(calendar_seconds)?],
            )?;
            tx.execute(
                "INSERT INTO task_events(task_id,event_type,occurred_at,actor,detail)
                 VALUES (?1,'lease_quarantined',?2,'recovery',
                         'claim-time recovery found expired or previous-boot lease; reconciliation required')",
                params![stale_id, to_i64(calendar_seconds)?],
            )?;
        }

        let mut due_statement =
            tx.prepare("SELECT task_id FROM tasks WHERE state='scheduled' AND due_at <= ?1")?;
        let due_ids = due_statement
            .query_map(params![to_i64(calendar_seconds)?], |row| {
                row.get::<_, String>(0)
            })?
            .collect::<Result<Vec<_>, _>>()?;
        drop(due_statement);
        tx.execute(
            "UPDATE tasks SET state='ready',updated_at=?1 WHERE state='scheduled' AND due_at <= ?1",
            params![to_i64(calendar_seconds)?],
        )?;
        for due_id in due_ids {
            tx.execute(
                "INSERT INTO task_events(task_id,event_type,occurred_at,actor,detail)
                 VALUES (?1,'task_ready',?2,'scheduler','calendar trigger became due')",
                params![due_id, to_i64(calendar_seconds)?],
            )?;
        }

        let candidate: Option<(String, String)> = tx
            .query_row(
                "SELECT task_id,spec_json FROM tasks
             WHERE state='ready' AND due_at <= ?1
             ORDER BY due_at ASC,created_at ASC LIMIT 1",
                params![to_i64(calendar_seconds)?],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let Some((task_id, spec_json)) = candidate else {
            tx.commit()?;
            return Ok(None);
        };
        let token = Zeroizing::new(generate_lease_token()?);
        let token_hash = hash_lease_token(token.as_str());
        let changed = tx.execute(
            "UPDATE tasks SET state='running',attempt=attempt+1,lease_worker=?2,
             lease_token_hash=?3,lease_expires_monotonic_ns=?4,lease_boot_id=?5,updated_at=?6
             WHERE task_id=?1 AND state='ready'",
            params![
                task_id,
                worker_id,
                token_hash,
                to_i64(lease_deadline.deadline_ns())?,
                lease_boot_id,
                to_i64(calendar_seconds)?
            ],
        )?;
        if changed != 1 {
            return Err(StoreError::Sql(rusqlite::Error::QueryReturnedNoRows));
        }
        tx.execute(
            "INSERT INTO task_events(task_id,event_type,occurred_at,actor,detail)
             VALUES (?1,'task_claimed',?2,?3,'boot-scoped monotonic lease acquired')",
            params![task_id, to_i64(calendar_seconds)?, worker_id],
        )?;
        tx.commit()?;
        Ok(Some(LeasedTask {
            spec: serde_json::from_str(&spec_json)?,
            worker_id: worker_id.to_owned(),
            lease_token: token.to_string(),
            lease_expires_monotonic_ns: lease_deadline.deadline_ns(),
            lease_boot_epoch: monotonic_now.boot_epoch(),
        }))
    }

    pub fn complete(
        &mut self,
        task_id: &str,
        lease_token: &str,
        monotonic_now: MonotonicInstant,
        calendar_now: CalendarInstant,
    ) -> Result<(), StoreError> {
        self.finish_with_state(
            task_id,
            lease_token,
            monotonic_now,
            calendar_now,
            TaskFinishState {
                state: "completed",
                event: "task_completed",
                detail: "",
            },
        )
    }

    pub fn fail(
        &mut self,
        task_id: &str,
        lease_token: &str,
        monotonic_now: MonotonicInstant,
        calendar_now: CalendarInstant,
        reason_code: &str,
    ) -> Result<(), StoreError> {
        self.finish_with_state(
            task_id,
            lease_token,
            monotonic_now,
            calendar_now,
            TaskFinishState {
                state: "failed",
                event: "task_failed",
                detail: &safe_code(reason_code, 64),
            },
        )
    }

    fn finish_with_state(
        &mut self,
        task_id: &str,
        lease_token: &str,
        monotonic_now: MonotonicInstant,
        calendar_now: CalendarInstant,
        finish: TaskFinishState<'_>,
    ) -> Result<(), StoreError> {
        let TaskFinishState {
            state,
            event,
            detail,
        } = finish;
        let calendar_seconds = calendar_now.unix_seconds();
        let _ = calendar_now.is_due(0)?;
        let token_hash = hash_lease_token(lease_token);
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let changed = tx.execute(
            "UPDATE tasks SET state=?3,lease_worker=NULL,lease_token_hash=NULL,
             lease_expires_monotonic_ns=NULL,lease_boot_id=NULL,updated_at=?4
             WHERE task_id=?1 AND lease_token_hash=?2 AND state='running'
             AND lease_boot_id=?5 AND lease_expires_monotonic_ns > ?6",
            params![
                task_id,
                token_hash,
                state,
                to_i64(calendar_seconds)?,
                monotonic_now.boot_epoch().to_hex(),
                to_i64(monotonic_now.ticks_ns())?
            ],
        )?;
        if changed != 1 {
            return Err(StoreError::LeaseMismatch);
        }
        tx.execute(
            "INSERT INTO task_events(task_id,event_type,occurred_at,actor,detail)
             VALUES (?1,?2,?3,'scheduler',?4)",
            params![task_id, event, to_i64(calendar_seconds)?, detail],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Quarantine expired leases and every lease from a previous boot epoch.
    /// A rebooted lease is never compared with the new boot's monotonic counter.
    pub fn quarantine_expired_leases(
        &mut self,
        monotonic_now: MonotonicInstant,
        calendar_now: CalendarInstant,
    ) -> Result<usize, StoreError> {
        let calendar_seconds = calendar_now.unix_seconds();
        let _ = calendar_now.is_due(0)?;
        let current_boot = monotonic_now.boot_epoch().to_hex();
        let monotonic_ticks = to_i64(monotonic_now.ticks_ns())?;
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut statement = tx.prepare(
            "SELECT task_id FROM tasks WHERE state='running' AND
             (lease_boot_id IS NULL OR lease_boot_id != ?1 OR lease_expires_monotonic_ns IS NULL
              OR lease_expires_monotonic_ns <= ?2)",
        )?;
        let ids = statement
            .query_map(params![current_boot, monotonic_ticks], |row| {
                row.get::<_, String>(0)
            })?
            .collect::<Result<Vec<_>, _>>()?;
        drop(statement);
        for id in &ids {
            tx.execute(
                "UPDATE tasks SET state='quarantined',lease_worker=NULL,lease_token_hash=NULL,
                 lease_expires_monotonic_ns=NULL,lease_boot_id=NULL,updated_at=?2
                 WHERE task_id=?1 AND state='running'",
                params![id, to_i64(calendar_seconds)?],
            )?;
            tx.execute(
                "INSERT INTO task_events(task_id,event_type,occurred_at,actor,detail)
                 VALUES (?1,'lease_quarantined',?2,'recovery',
                         'lease expired or belongs to a different boot epoch; reconciliation required')",
                params![id, to_i64(calendar_seconds)?],
            )?;
        }
        tx.commit()?;
        Ok(ids.len())
    }

    /// Resolve an ambiguous execution only after a trusted downstream adapter
    /// verifies the evidence against the original task. The evidence reference
    /// itself is hashed before it enters the audit log.
    pub fn reconcile_expired_lease<V: ReconciliationEvidenceVerifier>(
        &mut self,
        task_id: &str,
        disposition: ReconciliationDisposition,
        evidence_ref: &str,
        calendar_now: CalendarInstant,
        verifier: &V,
    ) -> Result<(), StoreError> {
        if evidence_ref.trim().is_empty() || evidence_ref.len() > 512 || evidence_ref.contains('\0')
        {
            return Err(StoreError::InvalidReconciliation);
        }
        let calendar_seconds = calendar_now.unix_seconds();
        let _ = calendar_now.is_due(0)?;
        let snapshot = self.get(task_id)?.ok_or(StoreError::NotFound)?;
        if snapshot.state != TaskState::Quarantined {
            return Err(StoreError::NotQuarantined);
        }
        if !verifier.verify(&snapshot, disposition, evidence_ref)? {
            return Err(StoreError::EvidenceNotVerified);
        }
        let (state, event) = match disposition {
            ReconciliationDisposition::Requeue => ("ready", "lease_reconciled_requeued"),
            ReconciliationDisposition::MarkCompleted => ("completed", "lease_reconciled_completed"),
            ReconciliationDisposition::MarkFailed => ("failed", "lease_reconciled_failed"),
        };
        let evidence_hash = hash_evidence_ref(evidence_ref);
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let changed = tx.execute(
            "UPDATE tasks SET state=?2,due_at=CASE WHEN ?2='ready' THEN ?3 ELSE due_at END,
             lease_worker=NULL,lease_token_hash=NULL,lease_expires_monotonic_ns=NULL,lease_boot_id=NULL,
             updated_at=?3 WHERE task_id=?1 AND state='quarantined'",
            params![task_id, state, to_i64(calendar_seconds)?],
        )?;
        if changed != 1 {
            return Err(StoreError::InvalidReconciliation);
        }
        tx.execute(
            "INSERT INTO task_events(task_id,event_type,occurred_at,actor,detail)
             VALUES (?1,?2,?3,'reconciliation',?4)",
            params![
                task_id,
                event,
                to_i64(calendar_seconds)?,
                format!("evidence_sha256:{evidence_hash}")
            ],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn get(&self, task_id: &str) -> Result<Option<TaskSnapshot>, StoreError> {
        let row: Option<(String, String, i64, i64)> = self
            .connection
            .query_row(
                "SELECT spec_json,state,due_at,attempt FROM tasks WHERE task_id=?1",
                params![task_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()?;
        row.map(|(spec, state, due_at, attempt)| {
            let state =
                parse_state(&state).ok_or(StoreError::Sql(rusqlite::Error::InvalidQuery))?;
            Ok(TaskSnapshot {
                spec: serde_json::from_str(&spec)?,
                state,
                due_at: u64::try_from(due_at).map_err(|_| StoreError::TimestampOutOfRange)?,
                attempt: u32::try_from(attempt).map_err(|_| StoreError::TimestampOutOfRange)?,
            })
        })
        .transpose()
    }

    pub fn event_count(&self, task_id: &str) -> Result<u64, StoreError> {
        let count: i64 = self.connection.query_row(
            "SELECT COUNT(*) FROM task_events WHERE task_id=?1",
            params![task_id],
            |row| row.get(0),
        )?;
        u64::try_from(count).map_err(|_| StoreError::TimestampOutOfRange)
    }

    #[cfg(test)]
    fn stored_lease_hash(&self, task_id: &str) -> Result<Option<String>, StoreError> {
        Ok(self
            .connection
            .query_row(
                "SELECT lease_token_hash FROM tasks WHERE task_id=?1",
                params![task_id],
                |row| row.get(0),
            )
            .optional()?
            .flatten())
    }
}

fn validate_task_spec(spec: &TaskSpec) -> Result<(), StoreError> {
    let valid_text = |value: &str, max_len: usize| {
        !value.trim().is_empty() && value.len() <= max_len && !value.chars().any(char::is_control)
    };
    let valid_trigger = match spec.trigger {
        orbi_scheduler::Trigger::Once { at_unix } => at_unix > 0,
        orbi_scheduler::Trigger::Recurring { interval_seconds } => interval_seconds > 0,
        orbi_scheduler::Trigger::Event { subscription_id } => subscription_id > 0,
    };
    if !valid_text(&spec.task_id, 128)
        || !valid_text(&spec.owner_id, 128)
        || !valid_text(&spec.idempotency_key, 256)
        || !valid_text(&spec.purpose, 512)
        || spec.max_runtime_seconds == 0
        || spec.max_child_agents > 16
        || !valid_trigger
    {
        return Err(StoreError::InvalidTaskSpec);
    }
    Ok(())
}

fn to_i64(value: u64) -> Result<i64, StoreError> {
    i64::try_from(value).map_err(|_| StoreError::TimestampOutOfRange)
}

fn generate_lease_token() -> Result<String, StoreError> {
    let mut bytes = [0_u8; LEASE_TOKEN_BYTES];
    getrandom::getrandom(&mut bytes).map_err(|_| StoreError::EntropyUnavailable)?;
    let token = bytes
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    bytes.zeroize();
    Ok(token)
}

fn hash_lease_token(token: &str) -> String {
    let digest = Sha256::digest(token.as_bytes());
    digest
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>()
}

fn hash_evidence_ref(evidence_ref: &str) -> String {
    let digest = Sha256::digest(evidence_ref.as_bytes());
    digest
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>()
}

fn parse_state(value: &str) -> Option<TaskState> {
    use TaskState::*;
    match value {
        "draft" => Some(Draft),
        "authorized" => Some(Authorized),
        "scheduled" => Some(Scheduled),
        "ready" => Some(Ready),
        "running" => Some(Running),
        "waiting_for_approval" => Some(WaitingForApproval),
        "completed" => Some(Completed),
        "paused" => Some(Paused),
        "cancel_requested" => Some(CancelRequested),
        "cancelled" => Some(Cancelled),
        "failed" => Some(Failed),
        "expired" => Some(Expired),
        "revoked" => Some(Revoked),
        "quarantined" => Some(Quarantined),
        _ => None,
    }
}

fn safe_code(value: &str, max_len: usize) -> String {
    value
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .take(max_len)
        .collect::<String>()
}

#[cfg(test)]
mod tests {
    use super::*;
    use orbi_scheduler::Trigger;

    struct TestVerifier {
        accepts: bool,
    }
    impl ReconciliationEvidenceVerifier for TestVerifier {
        fn verify(
            &self,
            task: &TaskSnapshot,
            _disposition: ReconciliationDisposition,
            evidence_ref: &str,
        ) -> Result<bool, StoreError> {
            Ok(self.accepts
                && !task.spec.idempotency_key.is_empty()
                && evidence_ref.starts_with("provider_"))
        }
    }

    fn calendar(seconds: u64) -> CalendarInstant {
        CalendarInstant::from_clock_service(seconds, orbi_clock::CalendarTrust::Verified)
    }

    fn mono(boot: u8, ticks_ns: u64) -> MonotonicInstant {
        let epoch = BootEpochId::from_bytes([boot; 16]).unwrap();
        MonotonicInstant::from_clock_service(epoch, ticks_ns)
    }

    const LEASE_NS: u64 = 30_000_000_000;

    fn spec(id: &str, key: &str) -> TaskSpec {
        TaskSpec {
            task_id: id.into(),
            owner_id: "owner-1".into(),
            purpose: "daily summary".into(),
            trigger: Trigger::Once { at_unix: 10 },
            max_runtime_seconds: 60,
            max_child_agents: 0,
            idempotency_key: key.into(),
        }
    }

    #[test]
    fn inserts_and_claims_due_task_once() {
        let mut store = TaskStore::in_memory().unwrap();
        store
            .insert_scheduled(&spec("t1", "k1"), 10, calendar(1))
            .unwrap();
        let claimed = store
            .claim_due("worker-a", calendar(10), mono(1, 1_000), LEASE_NS)
            .unwrap()
            .unwrap();
        assert_eq!(claimed.spec.task_id, "t1");
        assert_eq!(claimed.lease_token.len(), 64);
        assert!(store
            .claim_due("worker-b", calendar(10), mono(1, 1_100), LEASE_NS)
            .unwrap()
            .is_none());
    }

    #[test]
    fn only_token_digest_is_persisted_and_debug_redacts_token() {
        let mut store = TaskStore::in_memory().unwrap();
        store
            .insert_scheduled(&spec("t1", "k1"), 10, calendar(1))
            .unwrap();
        let claimed = store
            .claim_due("worker-a", calendar(10), mono(1, 1_000), LEASE_NS)
            .unwrap()
            .unwrap();
        let hash = store.stored_lease_hash("t1").unwrap().unwrap();
        assert_ne!(hash, claimed.lease_token);
        assert_eq!(hash, hash_lease_token(&claimed.lease_token));
        assert!(!format!("{claimed:?}").contains(&claimed.lease_token));
    }

    #[test]
    fn invalid_task_specs_and_worker_identifiers_fail_closed() {
        let mut store = TaskStore::in_memory().unwrap();
        let mut invalid = spec("t1", "k1");
        invalid.max_runtime_seconds = 0;
        assert!(matches!(
            store.insert_scheduled(&invalid, 10, calendar(1)),
            Err(StoreError::InvalidTaskSpec)
        ));
        assert!(matches!(
            store.claim_due("bad\nworker", calendar(10), mono(1, 1_000), LEASE_NS),
            Err(StoreError::InvalidLease)
        ));
        assert_eq!(store.event_count("t1").unwrap(), 0);
    }

    #[test]
    fn idempotency_prevents_duplicate_creation() {
        let mut store = TaskStore::in_memory().unwrap();
        store
            .insert_scheduled(&spec("t1", "same"), 10, calendar(1))
            .unwrap();
        assert!(matches!(
            store.insert_scheduled(&spec("t2", "same"), 10, calendar(1)),
            Err(StoreError::AlreadyExists)
        ));
    }

    #[test]
    fn expired_lease_is_quarantined_until_explicit_reconciliation() {
        let mut store = TaskStore::in_memory().unwrap();
        store
            .insert_scheduled(&spec("t1", "k1"), 10, calendar(1))
            .unwrap();
        let claimed = store
            .claim_due("worker-a", calendar(10), mono(1, 1_000), 5_000_000_000)
            .unwrap()
            .unwrap();
        assert_eq!(
            store
                .quarantine_expired_leases(mono(1, 5_000_001_000), calendar(16))
                .unwrap(),
            1
        );
        assert_eq!(
            store.get("t1").unwrap().unwrap().state,
            TaskState::Quarantined
        );
        assert!(store
            .claim_due("worker-b", calendar(16), mono(1, 5_000_002_000), LEASE_NS)
            .unwrap()
            .is_none());
        assert!(matches!(
            store.complete(
                "t1",
                &claimed.lease_token,
                mono(1, 5_000_001_001),
                calendar(17)
            ),
            Err(StoreError::LeaseMismatch)
        ));
        assert!(matches!(
            store.reconcile_expired_lease(
                "t1",
                ReconciliationDisposition::Requeue,
                "",
                calendar(18),
                &TestVerifier { accepts: true }
            ),
            Err(StoreError::InvalidReconciliation)
        ));
        store
            .reconcile_expired_lease(
                "t1",
                ReconciliationDisposition::Requeue,
                "provider_lookup_123",
                calendar(18),
                &TestVerifier { accepts: true },
            )
            .unwrap();
        let retry = store
            .claim_due("worker-b", calendar(18), mono(1, 5_000_003_000), LEASE_NS)
            .unwrap()
            .unwrap();
        assert_eq!(retry.spec.task_id, "t1");
    }

    #[test]
    fn rebooted_worker_lease_is_quarantined_even_when_new_monotonic_clock_is_small() {
        let mut store = TaskStore::in_memory().unwrap();
        store
            .insert_scheduled(&spec("t-reboot", "k-reboot"), 10, calendar(1))
            .unwrap();
        let claimed = store
            .claim_due("worker-a", calendar(10), mono(1, 9_000_000), 60_000_000_000)
            .unwrap()
            .unwrap();
        assert_eq!(claimed.lease_boot_epoch, mono(1, 9_000_000).boot_epoch());

        // New boot epoch with a very small monotonic counter: never treat the
        // old deadline as active or merely compare it to the new counter.
        assert_eq!(
            store
                .quarantine_expired_leases(mono(2, 1), calendar(11))
                .unwrap(),
            1
        );
        assert_eq!(
            store.get("t-reboot").unwrap().unwrap().state,
            TaskState::Quarantined
        );
        assert!(matches!(
            store.complete("t-reboot", &claimed.lease_token, mono(2, 2), calendar(11)),
            Err(StoreError::LeaseMismatch)
        ));
    }

    #[test]
    fn untrusted_calendar_time_cannot_claim_or_complete_work() {
        let mut store = TaskStore::in_memory().unwrap();
        store
            .insert_scheduled(&spec("t-clock", "k-clock"), 10, calendar(1))
            .unwrap();
        let untrusted =
            CalendarInstant::from_clock_service(10, orbi_clock::CalendarTrust::Unverified);
        assert!(matches!(
            store.claim_due("worker-a", untrusted, mono(1, 100), LEASE_NS),
            Err(StoreError::Clock(ClockError::UntrustedCalendarTime))
        ));
        assert_eq!(
            store.get("t-clock").unwrap().unwrap().state,
            TaskState::Scheduled
        );
    }

    #[test]
    fn reconciliation_can_confirm_side_effect_completed() {
        let mut store = TaskStore::in_memory().unwrap();
        store
            .insert_scheduled(&spec("t1", "k1"), 10, calendar(1))
            .unwrap();
        store
            .claim_due("worker-a", calendar(10), mono(1, 1_000), 5_000_000_000)
            .unwrap();
        store
            .quarantine_expired_leases(mono(1, 5_000_001_000), calendar(16))
            .unwrap();
        store
            .reconcile_expired_lease(
                "t1",
                ReconciliationDisposition::MarkCompleted,
                "provider_payment_status_9",
                calendar(17),
                &TestVerifier { accepts: true },
            )
            .unwrap();
        assert_eq!(
            store.get("t1").unwrap().unwrap().state,
            TaskState::Completed
        );
    }

    #[test]
    fn unverified_evidence_cannot_release_quarantined_task() {
        let mut store = TaskStore::in_memory().unwrap();
        store
            .insert_scheduled(&spec("t1", "k1"), 10, calendar(1))
            .unwrap();
        store
            .claim_due("worker-a", calendar(10), mono(1, 1_000), 5_000_000_000)
            .unwrap();
        store
            .quarantine_expired_leases(mono(1, 5_000_001_000), calendar(16))
            .unwrap();
        assert!(matches!(
            store.reconcile_expired_lease(
                "t1",
                ReconciliationDisposition::Requeue,
                "provider_lookup_123",
                calendar(18),
                &TestVerifier { accepts: false },
            ),
            Err(StoreError::EvidenceNotVerified)
        ));
        assert_eq!(
            store.get("t1").unwrap().unwrap().state,
            TaskState::Quarantined
        );
    }

    #[test]
    fn v2_migration_quarantines_running_tasks_without_trusting_wall_clock_lease() {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch(
                "CREATE TABLE schema_meta(key TEXT PRIMARY KEY NOT NULL,value INTEGER NOT NULL);
             INSERT INTO schema_meta(key,value) VALUES ('schema_version',2);
             CREATE TABLE tasks (
                 task_id TEXT PRIMARY KEY NOT NULL, owner_id TEXT NOT NULL,
                 idempotency_key TEXT NOT NULL, spec_json TEXT NOT NULL, state TEXT NOT NULL,
                 due_at INTEGER NOT NULL, attempt INTEGER NOT NULL DEFAULT 0, lease_worker TEXT,
                 lease_token_hash TEXT, lease_expires_at INTEGER, created_at INTEGER NOT NULL,
                 updated_at INTEGER NOT NULL, UNIQUE(owner_id,idempotency_key)
             );
             CREATE INDEX tasks_due_idx ON tasks(state,due_at);
             CREATE INDEX tasks_lease_idx ON tasks(state,lease_expires_at);
             CREATE TABLE task_events (
                 event_id INTEGER PRIMARY KEY AUTOINCREMENT,
                 task_id TEXT NOT NULL REFERENCES tasks(task_id), event_type TEXT NOT NULL,
                 occurred_at INTEGER NOT NULL, actor TEXT NOT NULL, detail TEXT NOT NULL DEFAULT ''
             );",
            )
            .unwrap();
        let task = spec("legacy-v2-running", "legacy-v2-key");
        connection
            .execute(
                "INSERT INTO tasks(task_id,owner_id,idempotency_key,spec_json,state,due_at,attempt,
             lease_worker,lease_token_hash,lease_expires_at,created_at,updated_at)
             VALUES (?1,?2,?3,?4,'running',10,1,'old-worker','old-hash',999,1,1)",
                params![
                    task.task_id,
                    task.owner_id,
                    task.idempotency_key,
                    serde_json::to_string(&task).unwrap()
                ],
            )
            .unwrap();
        let store = TaskStore::initialize(connection).unwrap();
        assert_eq!(
            store.get("legacy-v2-running").unwrap().unwrap().state,
            TaskState::Quarantined
        );
        let (boot_id, expiry): (Option<String>, Option<i64>) = store.connection.query_row(
            "SELECT lease_boot_id,lease_expires_monotonic_ns FROM tasks WHERE task_id='legacy-v2-running'",
            [], |row| Ok((row.get(0)?,row.get(1)?)),
        ).unwrap();
        assert_eq!(boot_id, None);
        assert_eq!(expiry, None);
        assert_eq!(store.event_count("legacy-v2-running").unwrap(), 1);
    }

    #[test]
    fn v1_migration_quarantines_running_tasks_and_clears_plaintext_tokens() {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch(
                "CREATE TABLE schema_meta(key TEXT PRIMARY KEY NOT NULL,value INTEGER NOT NULL);
             INSERT INTO schema_meta(key,value) VALUES ('schema_version',1);
             CREATE TABLE tasks (
                 task_id TEXT PRIMARY KEY NOT NULL, owner_id TEXT NOT NULL,
                 idempotency_key TEXT NOT NULL, spec_json TEXT NOT NULL, state TEXT NOT NULL,
                 due_at INTEGER NOT NULL, attempt INTEGER NOT NULL DEFAULT 0, lease_worker TEXT,
                 lease_token TEXT, lease_expires_at INTEGER, created_at INTEGER NOT NULL,
                 updated_at INTEGER NOT NULL, UNIQUE(owner_id,idempotency_key)
             );
             CREATE TABLE task_events (
                 event_id INTEGER PRIMARY KEY AUTOINCREMENT,
                 task_id TEXT NOT NULL REFERENCES tasks(task_id), event_type TEXT NOT NULL,
                 occurred_at INTEGER NOT NULL, actor TEXT NOT NULL, detail TEXT NOT NULL DEFAULT ''
             );",
            )
            .unwrap();
        let task = spec("legacy-running", "legacy-key");
        connection
            .execute(
                "INSERT INTO tasks(task_id,owner_id,idempotency_key,spec_json,state,due_at,attempt,
             lease_worker,lease_token,lease_expires_at,created_at,updated_at)
             VALUES (?1,?2,?3,?4,'running',10,1,'old-worker','plaintext-secret',999,1,1)",
                params![
                    task.task_id,
                    task.owner_id,
                    task.idempotency_key,
                    serde_json::to_string(&task).unwrap()
                ],
            )
            .unwrap();
        let store = TaskStore::initialize(connection).unwrap();
        assert_eq!(
            store.get("legacy-running").unwrap().unwrap().state,
            TaskState::Quarantined
        );
        let legacy_token: Option<String> = store
            .connection
            .query_row(
                "SELECT lease_token FROM tasks WHERE task_id='legacy-running'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(legacy_token, None);
        assert_eq!(store.event_count("legacy-running").unwrap(), 1);
    }

    #[test]
    fn completion_and_audit_event_are_committed_together() {
        let mut store = TaskStore::in_memory().unwrap();
        store
            .insert_scheduled(&spec("t1", "k1"), 10, calendar(1))
            .unwrap();
        let claimed = store
            .claim_due("worker-a", calendar(10), mono(1, 1_000), LEASE_NS)
            .unwrap()
            .unwrap();
        store
            .complete("t1", &claimed.lease_token, mono(1, 2_000), calendar(11))
            .unwrap();
        assert_eq!(store.event_count("t1").unwrap(), 4);
    }
}
