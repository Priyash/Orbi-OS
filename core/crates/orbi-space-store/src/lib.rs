//! Durable, owner-scoped Space and immutable artifact metadata.
//!
//! A Space is an outcome/continuity object, not an application session. This
//! crate stores metadata and content-addressed blob references; the actual blob
//! bytes live in a separately sandboxed storage service.
#![forbid(unsafe_code)]

use orbi_types::DataClass;
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::Duration;

const SCHEMA_VERSION: i64 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpaceState {
    Proposed,
    Active,
    AwaitingApproval,
    Paused,
    Completed,
    Failed,
    Cancelled,
    Archived,
}

impl SpaceState {
    fn as_db(self) -> &'static str {
        match self {
            Self::Proposed => "proposed",
            Self::Active => "active",
            Self::AwaitingApproval => "awaiting_approval",
            Self::Paused => "paused",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::Archived => "archived",
        }
    }

    fn from_db(value: &str) -> Option<Self> {
        Some(match value {
            "proposed" => Self::Proposed,
            "active" => Self::Active,
            "awaiting_approval" => Self::AwaitingApproval,
            "paused" => Self::Paused,
            "completed" => Self::Completed,
            "failed" => Self::Failed,
            "cancelled" => Self::Cancelled,
            "archived" => Self::Archived,
            _ => return None,
        })
    }

    fn can_transition_to(self, next: Self) -> bool {
        use SpaceState::*;
        matches!(
            (self, next),
            (Proposed, Active)
                | (Proposed, Cancelled)
                | (Active, AwaitingApproval)
                | (Active, Paused)
                | (Active, Completed)
                | (Active, Failed)
                | (AwaitingApproval, Active)
                | (AwaitingApproval, Paused)
                | (AwaitingApproval, Failed)
                | (AwaitingApproval, Cancelled)
                | (Paused, Active)
                | (Paused, Cancelled)
                | (Paused, Failed)
                | (Completed, Archived)
                | (Failed, Archived)
                | (Cancelled, Archived)
        )
    }
}

fn parse_optional_state(value: Option<&str>) -> Result<Option<SpaceState>, SpaceStoreError> {
    value
        .map(|state| SpaceState::from_db(state).ok_or(SpaceStoreError::InvalidSpace))
        .transpose()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpaceDefinition {
    pub space_id: String,
    pub owner_id: String,
    pub intent_id: String,
    pub idempotency_key: String,
    pub title: String,
    pub objective: String,
    pub data_class: DataClass,
    pub created_at_unix: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpaceSnapshot {
    pub space_id: String,
    pub owner_id: String,
    pub intent_id: String,
    pub idempotency_key: String,
    pub title: String,
    pub objective: String,
    pub data_class: DataClass,
    pub state: SpaceState,
    pub revision: u64,
    pub created_at_unix: u64,
    pub updated_at_unix: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactDraft {
    pub artifact_id: String,
    pub kind: String,
    pub title: String,
    pub media_type: String,
    pub data_class: DataClass,
    /// Lowercase SHA-256 hex digest of the immutable artifact bytes.
    pub content_sha256: String,
    /// Content-addressed storage reference, e.g. `cas://sha256/<digest>`.
    pub blob_ref: String,
    /// Provenance handle, e.g. `intent:<id>`, `agent:<id>`, or `tool:<id>`.
    pub provenance_ref: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpaceEvent {
    pub event_id: u64,
    pub owner_id: String,
    pub space_id: String,
    pub event_key: String,
    pub event_type: String,
    pub occurred_at_unix: u64,
    pub from_state: Option<SpaceState>,
    pub to_state: Option<SpaceState>,
    pub detail_code: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactRecord {
    pub space_id: String,
    pub owner_id: String,
    pub artifact_id: String,
    pub kind: String,
    pub title: String,
    pub media_type: String,
    pub data_class: DataClass,
    pub content_sha256: String,
    pub blob_ref: String,
    pub provenance_ref: String,
    pub created_at_unix: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpaceStoreError {
    Sql(String),
    AlreadyExists,
    AlreadyApplied,
    NotFound,
    Conflict {
        expected_revision: u64,
        current_revision: u64,
    },
    InvalidSpace,
    InvalidTransition,
    InvalidEventKey,
    InvalidArtifact,
    ArtifactExceedsSpaceClassification,
    NonMonotonicTimestamp,
    UnsupportedSchema(i64),
    TimestampOutOfRange,
}

impl From<rusqlite::Error> for SpaceStoreError {
    fn from(value: rusqlite::Error) -> Self {
        Self::Sql(value.to_string())
    }
}

/// Optimistic state transition and its audit-event metadata.
#[derive(Debug, Clone, Copy)]
pub struct SpaceTransition<'a> {
    pub owner_id: &'a str,
    pub space_id: &'a str,
    pub expected_revision: u64,
    pub next: SpaceState,
    pub event_key: &'a str,
    pub detail_code: &'a str,
    pub now_unix: u64,
}
type SpaceDbRow = (
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    i64,
    i64,
    i64,
);

pub struct SpaceStore {
    connection: Connection,
}

impl SpaceStore {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, SpaceStoreError> {
        Self::initialize(Connection::open(path)?)
    }

    pub fn in_memory() -> Result<Self, SpaceStoreError> {
        Self::initialize(Connection::open_in_memory()?)
    }

    fn initialize(connection: Connection) -> Result<Self, SpaceStoreError> {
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
            None => connection.execute_batch(
                "BEGIN IMMEDIATE;
                 CREATE TABLE spaces (
                     space_id TEXT NOT NULL,
                     owner_id TEXT NOT NULL,
                     intent_id TEXT NOT NULL,
                     idempotency_key TEXT NOT NULL,
                     title TEXT NOT NULL,
                     objective TEXT NOT NULL,
                     data_class TEXT NOT NULL,
                     state TEXT NOT NULL,
                     revision INTEGER NOT NULL,
                     created_at INTEGER NOT NULL,
                     updated_at INTEGER NOT NULL,
                     PRIMARY KEY(owner_id, space_id),
                     UNIQUE(owner_id, idempotency_key)
                 );
                 CREATE INDEX spaces_owner_updated_idx ON spaces(owner_id, updated_at DESC);
                 CREATE TABLE space_events (
                     event_id INTEGER PRIMARY KEY AUTOINCREMENT,
                     owner_id TEXT NOT NULL,
                     space_id TEXT NOT NULL,
                     event_key TEXT NOT NULL,
                     event_type TEXT NOT NULL,
                     occurred_at INTEGER NOT NULL,
                     from_state TEXT,
                     to_state TEXT,
                     detail_code TEXT NOT NULL DEFAULT '',
                     UNIQUE(owner_id, space_id, event_key),
                     FOREIGN KEY(owner_id, space_id) REFERENCES spaces(owner_id, space_id)
                 );
                 CREATE INDEX space_events_timeline_idx ON space_events(owner_id, space_id, event_id);
                 CREATE TABLE artifacts (
                     artifact_id TEXT NOT NULL,
                     owner_id TEXT NOT NULL,
                     space_id TEXT NOT NULL,
                     kind TEXT NOT NULL,
                     title TEXT NOT NULL,
                     media_type TEXT NOT NULL,
                     data_class TEXT NOT NULL,
                     content_sha256 TEXT NOT NULL,
                     blob_ref TEXT NOT NULL,
                     provenance_ref TEXT NOT NULL,
                     created_at INTEGER NOT NULL,
                     PRIMARY KEY(owner_id, space_id, artifact_id),
                     FOREIGN KEY(owner_id, space_id) REFERENCES spaces(owner_id, space_id)
                 );
                 CREATE INDEX artifacts_space_created_idx ON artifacts(owner_id, space_id, created_at);
                 INSERT INTO schema_meta(key,value) VALUES ('schema_version',1);
                 COMMIT;"
            )?,
            Some(SCHEMA_VERSION) => {},
            Some(other) => return Err(SpaceStoreError::UnsupportedSchema(other)),
        }
        Ok(Self { connection })
    }

    pub fn create_space(
        &mut self,
        definition: &SpaceDefinition,
    ) -> Result<SpaceSnapshot, SpaceStoreError> {
        validate_space(definition)?;
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let inserted = tx.execute(
            "INSERT OR IGNORE INTO spaces
             (space_id,owner_id,intent_id,idempotency_key,title,objective,data_class,state,revision,created_at,updated_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,'proposed',0,?8,?8)",
            params![definition.space_id, definition.owner_id, definition.intent_id,
                definition.idempotency_key, definition.title, definition.objective,
                class_to_db(definition.data_class), to_i64(definition.created_at_unix)?],
        )?;
        if inserted != 1 {
            return Err(SpaceStoreError::AlreadyExists);
        }
        tx.execute(
            "INSERT INTO space_events(owner_id,space_id,event_key,event_type,occurred_at,from_state,to_state,detail_code)
             VALUES (?1,?2,?3,'space_created',?4,NULL,'proposed','')",
            params![definition.owner_id, definition.space_id,
                format!("space-created:{}", definition.space_id), to_i64(definition.created_at_unix)?],
        )?;
        tx.commit()?;
        self.get_space(&definition.owner_id, &definition.space_id)?
            .ok_or(SpaceStoreError::NotFound)
    }

    pub fn get_space(
        &self,
        owner_id: &str,
        space_id: &str,
    ) -> Result<Option<SpaceSnapshot>, SpaceStoreError> {
        let row: Option<SpaceDbRow> = self.connection.query_row(
            "SELECT space_id,owner_id,intent_id,idempotency_key,title,objective,data_class,state,revision,created_at,updated_at
             FROM spaces WHERE owner_id=?1 AND space_id=?2",
            params![owner_id, space_id],
            |row| Ok((row.get(0)?,row.get(1)?,row.get(2)?,row.get(3)?,row.get(4)?,row.get(5)?,row.get(6)?,row.get(7)?,row.get(8)?,row.get(9)?,row.get(10)?))
        ).optional()?;
        row.map(
            |(
                space_id,
                owner_id,
                intent_id,
                idempotency_key,
                title,
                objective,
                data_class,
                state,
                revision,
                created_at,
                updated_at,
            )| {
                Ok(SpaceSnapshot {
                    space_id,
                    owner_id,
                    intent_id,
                    idempotency_key,
                    title,
                    objective,
                    data_class: class_from_db(&data_class).ok_or(SpaceStoreError::InvalidSpace)?,
                    state: SpaceState::from_db(&state).ok_or(SpaceStoreError::InvalidSpace)?,
                    revision: from_i64(revision)?,
                    created_at_unix: from_i64(created_at)?,
                    updated_at_unix: from_i64(updated_at)?,
                })
            },
        )
        .transpose()
    }

    /// State transitions use optimistic concurrency and a caller-generated event
    /// key. Replaying the same event key is idempotent, even with an old revision.
    pub fn transition(
        &mut self,
        transition: SpaceTransition<'_>,
    ) -> Result<SpaceSnapshot, SpaceStoreError> {
        let SpaceTransition {
            owner_id,
            space_id,
            expected_revision,
            next,
            event_key,
            detail_code,
            now_unix: now,
        } = transition;
        validate_event_key(event_key)?;
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if event_exists(&tx, owner_id, space_id, event_key)? {
            return Err(SpaceStoreError::AlreadyApplied);
        }
        let current = read_state_revision(&tx, owner_id, space_id)?;
        let (current_state, current_revision, current_updated_at) =
            current.ok_or(SpaceStoreError::NotFound)?;
        if now < current_updated_at {
            return Err(SpaceStoreError::NonMonotonicTimestamp);
        }
        if current_revision != expected_revision {
            return Err(SpaceStoreError::Conflict {
                expected_revision,
                current_revision,
            });
        }
        if !current_state.can_transition_to(next) {
            return Err(SpaceStoreError::InvalidTransition);
        }
        let new_revision = expected_revision
            .checked_add(1)
            .ok_or(SpaceStoreError::TimestampOutOfRange)?;
        let changed = tx.execute(
            "UPDATE spaces SET state=?3,revision=?4,updated_at=?5
             WHERE owner_id=?1 AND space_id=?2 AND revision=?6",
            params![
                owner_id,
                space_id,
                next.as_db(),
                to_i64(new_revision)?,
                to_i64(now)?,
                to_i64(expected_revision)?
            ],
        )?;
        if changed != 1 {
            return Err(SpaceStoreError::Conflict {
                expected_revision,
                current_revision,
            });
        }
        tx.execute(
            "INSERT INTO space_events(owner_id,space_id,event_key,event_type,occurred_at,from_state,to_state,detail_code)
             VALUES (?1,?2,?3,'state_transition',?4,?5,?6,?7)",
            params![owner_id, space_id, event_key, to_i64(now)?, current_state.as_db(), next.as_db(), safe_code(detail_code, 64)],
        )?;
        tx.commit()?;
        self.get_space(owner_id, space_id)?
            .ok_or(SpaceStoreError::NotFound)
    }

    /// Artifacts are append-only metadata over externally stored content-addressed
    /// blobs. No API here mutates an artifact after admission.
    pub fn add_artifact(
        &mut self,
        owner_id: &str,
        space_id: &str,
        expected_revision: u64,
        event_key: &str,
        draft: &ArtifactDraft,
        now: u64,
    ) -> Result<ArtifactRecord, SpaceStoreError> {
        validate_event_key(event_key)?;
        validate_artifact(draft)?;
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if event_exists(&tx, owner_id, space_id, event_key)? {
            return Err(SpaceStoreError::AlreadyApplied);
        }
        let current = read_full_space(&tx, owner_id, space_id)?;
        let snapshot = current.ok_or(SpaceStoreError::NotFound)?;
        if snapshot.revision != expected_revision {
            return Err(SpaceStoreError::Conflict {
                expected_revision,
                current_revision: snapshot.revision,
            });
        }
        if now < snapshot.updated_at_unix {
            return Err(SpaceStoreError::NonMonotonicTimestamp);
        }
        if !matches!(
            snapshot.state,
            SpaceState::Active | SpaceState::AwaitingApproval
        ) {
            return Err(SpaceStoreError::InvalidTransition);
        }
        if class_rank(draft.data_class) > class_rank(snapshot.data_class) {
            return Err(SpaceStoreError::ArtifactExceedsSpaceClassification);
        }
        let record = ArtifactRecord {
            space_id: space_id.to_owned(),
            owner_id: owner_id.to_owned(),
            artifact_id: draft.artifact_id.clone(),
            kind: draft.kind.clone(),
            title: draft.title.clone(),
            media_type: draft.media_type.clone(),
            data_class: draft.data_class,
            content_sha256: draft.content_sha256.clone(),
            blob_ref: draft.blob_ref.clone(),
            provenance_ref: draft.provenance_ref.clone(),
            created_at_unix: now,
        };
        tx.execute(
            "INSERT INTO artifacts(artifact_id,owner_id,space_id,kind,title,media_type,data_class,
             content_sha256,blob_ref,provenance_ref,created_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
            params![
                record.artifact_id,
                record.owner_id,
                record.space_id,
                record.kind,
                record.title,
                record.media_type,
                class_to_db(record.data_class),
                record.content_sha256,
                record.blob_ref,
                record.provenance_ref,
                to_i64(now)?
            ],
        )?;
        let new_revision = expected_revision
            .checked_add(1)
            .ok_or(SpaceStoreError::TimestampOutOfRange)?;
        let changed = tx.execute(
            "UPDATE spaces SET revision=?3,updated_at=?4
             WHERE owner_id=?1 AND space_id=?2 AND revision=?5",
            params![
                owner_id,
                space_id,
                to_i64(new_revision)?,
                to_i64(now)?,
                to_i64(expected_revision)?
            ],
        )?;
        if changed != 1 {
            return Err(SpaceStoreError::Conflict {
                expected_revision,
                current_revision: snapshot.revision,
            });
        }
        tx.execute(
            "INSERT INTO space_events(owner_id,space_id,event_key,event_type,occurred_at,from_state,to_state,detail_code)
             VALUES (?1,?2,?3,'artifact_added',?4,?5,?5,?6)",
            params![owner_id,space_id,event_key,to_i64(now)?,snapshot.state.as_db(),safe_code(&record.kind,64)],
        )?;
        tx.commit()?;
        Ok(record)
    }

    /// Returns metadata-only lifecycle events. Event details are codes, not raw
    /// user content, so the activity surface can explain provenance safely.
    pub fn list_events(
        &self,
        owner_id: &str,
        space_id: &str,
    ) -> Result<Vec<SpaceEvent>, SpaceStoreError> {
        let mut statement = self.connection.prepare(
            "SELECT event_id,event_key,event_type,occurred_at,from_state,to_state,detail_code
             FROM space_events WHERE owner_id=?1 AND space_id=?2 ORDER BY event_id",
        )?;
        let rows = statement.query_map(params![owner_id, space_id], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, i64>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, Option<String>>(5)?,
                row.get::<_, String>(6)?,
            ))
        })?;
        let mut events = Vec::new();
        for row in rows {
            let (event_id, event_key, event_type, occurred_at, from_state, to_state, detail_code) =
                row?;
            events.push(SpaceEvent {
                event_id: from_i64(event_id)?,
                owner_id: owner_id.to_owned(),
                space_id: space_id.to_owned(),
                event_key,
                event_type,
                occurred_at_unix: from_i64(occurred_at)?,
                from_state: parse_optional_state(from_state.as_deref())?,
                to_state: parse_optional_state(to_state.as_deref())?,
                detail_code,
            });
        }
        Ok(events)
    }

    pub fn list_artifacts(
        &self,
        owner_id: &str,
        space_id: &str,
    ) -> Result<Vec<ArtifactRecord>, SpaceStoreError> {
        let mut statement = self.connection.prepare(
            "SELECT artifact_id,kind,title,media_type,data_class,content_sha256,blob_ref,provenance_ref,created_at
             FROM artifacts WHERE owner_id=?1 AND space_id=?2 ORDER BY created_at,artifact_id"
        )?;
        let rows = statement.query_map(params![owner_id, space_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, String>(6)?,
                row.get::<_, String>(7)?,
                row.get::<_, i64>(8)?,
            ))
        })?;
        let mut artifacts = Vec::new();
        for row in rows {
            let (
                artifact_id,
                kind,
                title,
                media_type,
                data_class,
                content_sha256,
                blob_ref,
                provenance_ref,
                created_at,
            ) = row?;
            artifacts.push(ArtifactRecord {
                space_id: space_id.to_owned(),
                owner_id: owner_id.to_owned(),
                artifact_id,
                kind,
                title,
                media_type,
                data_class: class_from_db(&data_class).ok_or(SpaceStoreError::InvalidArtifact)?,
                content_sha256,
                blob_ref,
                provenance_ref,
                created_at_unix: from_i64(created_at)?,
            });
        }
        Ok(artifacts)
    }
}

fn validate_space(definition: &SpaceDefinition) -> Result<(), SpaceStoreError> {
    if definition.space_id.trim().is_empty()
        || definition.owner_id.trim().is_empty()
        || definition.intent_id.trim().is_empty()
        || definition.idempotency_key.trim().is_empty()
        || definition.title.trim().is_empty()
        || definition.objective.trim().is_empty()
        || definition.created_at_unix == 0
        || definition.space_id.len() > 128
        || definition.owner_id.len() > 128
        || definition.intent_id.len() > 128
        || definition.idempotency_key.len() > 256
        || definition.title.len() > 256
        || definition.objective.len() > 4096
        || has_control_chars(&definition.space_id)
        || has_control_chars(&definition.owner_id)
        || has_control_chars(&definition.intent_id)
        || has_control_chars(&definition.idempotency_key)
        || has_control_chars(&definition.title)
        || has_control_chars(&definition.objective)
    {
        return Err(SpaceStoreError::InvalidSpace);
    }
    Ok(())
}

fn validate_artifact(draft: &ArtifactDraft) -> Result<(), SpaceStoreError> {
    if draft.artifact_id.trim().is_empty()
        || draft.kind.trim().is_empty()
        || draft.title.trim().is_empty()
        || draft.media_type.trim().is_empty()
        || draft.artifact_id.len() > 128
        || draft.kind.len() > 64
        || draft.title.len() > 256
        || draft.media_type.len() > 128
        || has_control_chars(&draft.artifact_id)
        || has_control_chars(&draft.kind)
        || has_control_chars(&draft.title)
        || has_control_chars(&draft.media_type)
        || !is_sha256_hex(&draft.content_sha256)
        || draft.blob_ref != format!("cas://sha256/{}", draft.content_sha256)
        || !(draft.provenance_ref.starts_with("intent:")
            || draft.provenance_ref.starts_with("agent:")
            || draft.provenance_ref.starts_with("tool:")
            || draft.provenance_ref.starts_with("user:"))
        || draft.provenance_ref.len() > 512
        || has_control_chars(&draft.provenance_ref)
    {
        return Err(SpaceStoreError::InvalidArtifact);
    }
    Ok(())
}

fn is_sha256_hex(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn has_control_chars(value: &str) -> bool {
    value.chars().any(char::is_control)
}

fn validate_event_key(value: &str) -> Result<(), SpaceStoreError> {
    if value.trim().is_empty() || value.len() > 128 || has_control_chars(value) {
        return Err(SpaceStoreError::InvalidEventKey);
    }
    Ok(())
}

fn class_to_db(value: DataClass) -> &'static str {
    match value {
        DataClass::Public => "public",
        DataClass::Personal => "personal",
        DataClass::Sensitive => "sensitive",
        DataClass::Restricted => "restricted",
    }
}

fn class_from_db(value: &str) -> Option<DataClass> {
    Some(match value {
        "public" => DataClass::Public,
        "personal" => DataClass::Personal,
        "sensitive" => DataClass::Sensitive,
        "restricted" => DataClass::Restricted,
        _ => return None,
    })
}

fn class_rank(value: DataClass) -> u8 {
    match value {
        DataClass::Public => 0,
        DataClass::Personal => 1,
        DataClass::Sensitive => 2,
        DataClass::Restricted => 3,
    }
}

fn to_i64(value: u64) -> Result<i64, SpaceStoreError> {
    i64::try_from(value).map_err(|_| SpaceStoreError::TimestampOutOfRange)
}

fn from_i64(value: i64) -> Result<u64, SpaceStoreError> {
    u64::try_from(value).map_err(|_| SpaceStoreError::TimestampOutOfRange)
}

fn safe_code(value: &str, max_len: usize) -> String {
    value
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '_' || *ch == '-')
        .take(max_len)
        .collect()
}

fn event_exists(
    tx: &rusqlite::Transaction<'_>,
    owner_id: &str,
    space_id: &str,
    event_key: &str,
) -> Result<bool, SpaceStoreError> {
    Ok(tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM space_events WHERE owner_id=?1 AND space_id=?2 AND event_key=?3)",
        params![owner_id,space_id,event_key], |row| row.get(0)
    )?)
}

fn read_state_revision(
    tx: &rusqlite::Transaction<'_>,
    owner_id: &str,
    space_id: &str,
) -> Result<Option<(SpaceState, u64, u64)>, SpaceStoreError> {
    let row: Option<(String, i64, i64)> = tx
        .query_row(
            "SELECT state,revision,updated_at FROM spaces WHERE owner_id=?1 AND space_id=?2",
            params![owner_id, space_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    row.map(|(state, revision, updated_at)| {
        Ok((
            SpaceState::from_db(&state).ok_or(SpaceStoreError::InvalidSpace)?,
            from_i64(revision)?,
            from_i64(updated_at)?,
        ))
    })
    .transpose()
}

fn read_full_space(
    tx: &rusqlite::Transaction<'_>,
    owner_id: &str,
    space_id: &str,
) -> Result<Option<SpaceSnapshot>, SpaceStoreError> {
    let row: Option<SpaceDbRow> = tx.query_row(
        "SELECT space_id,owner_id,intent_id,idempotency_key,title,objective,data_class,state,revision,created_at,updated_at
         FROM spaces WHERE owner_id=?1 AND space_id=?2",
        params![owner_id,space_id],
        |row| Ok((row.get(0)?,row.get(1)?,row.get(2)?,row.get(3)?,row.get(4)?,row.get(5)?,row.get(6)?,row.get(7)?,row.get(8)?,row.get(9)?,row.get(10)?))
    ).optional()?;
    row.map(
        |(
            space_id,
            owner_id,
            intent_id,
            idempotency_key,
            title,
            objective,
            data_class,
            state,
            revision,
            created_at,
            updated_at,
        )| {
            Ok(SpaceSnapshot {
                space_id,
                owner_id,
                intent_id,
                idempotency_key,
                title,
                objective,
                data_class: class_from_db(&data_class).ok_or(SpaceStoreError::InvalidSpace)?,
                state: SpaceState::from_db(&state).ok_or(SpaceStoreError::InvalidSpace)?,
                revision: from_i64(revision)?,
                created_at_unix: from_i64(created_at)?,
                updated_at_unix: from_i64(updated_at)?,
            })
        },
    )
    .transpose()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn space() -> SpaceDefinition {
        SpaceDefinition {
            space_id: "space-launch".into(),
            owner_id: "owner-a".into(),
            intent_id: "intent-launch".into(),
            idempotency_key: "launch-2026".into(),
            title: "Prepare the launch".into(),
            objective: "Prepare and review the launch plan".into(),
            data_class: DataClass::Personal,
            created_at_unix: 100,
        }
    }

    fn artifact(class: DataClass) -> ArtifactDraft {
        let digest = "a".repeat(64);
        ArtifactDraft {
            artifact_id: "artifact-1".into(),
            kind: "document".into(),
            title: "Launch brief".into(),
            media_type: "text/markdown".into(),
            data_class: class,
            content_sha256: digest.clone(),
            blob_ref: format!("cas://sha256/{digest}"),
            provenance_ref: "agent:planner-1".into(),
        }
    }

    fn activate(store: &mut SpaceStore) -> SpaceSnapshot {
        store.create_space(&space()).unwrap();
        store
            .transition(SpaceTransition {
                owner_id: "owner-a",
                space_id: "space-launch",
                expected_revision: 0,
                next: SpaceState::Active,
                event_key: "activate-1",
                detail_code: "user_started",
                now_unix: 101,
            })
            .unwrap()
    }

    #[test]
    fn space_is_a_durable_revisioned_outcome_container() {
        let mut store = SpaceStore::in_memory().unwrap();
        let created = store.create_space(&space()).unwrap();
        assert_eq!(created.state, SpaceState::Proposed);
        assert_eq!(created.revision, 0);
        let active = store
            .transition(SpaceTransition {
                owner_id: "owner-a",
                space_id: "space-launch",
                expected_revision: 0,
                next: SpaceState::Active,
                event_key: "activate-1",
                detail_code: "user_started",
                now_unix: 101,
            })
            .unwrap();
        assert_eq!(active.revision, 1);
        assert_eq!(active.state, SpaceState::Active);
    }

    #[test]
    fn owner_scope_prevents_cross_owner_space_reads() {
        let mut store = SpaceStore::in_memory().unwrap();
        store.create_space(&space()).unwrap();
        assert!(store
            .get_space("owner-b", "space-launch")
            .unwrap()
            .is_none());
    }

    #[test]
    fn optimistic_revision_prevents_lost_updates_and_event_key_is_idempotent() {
        let mut store = SpaceStore::in_memory().unwrap();
        activate(&mut store);
        let updated = store
            .transition(SpaceTransition {
                owner_id: "owner-a",
                space_id: "space-launch",
                expected_revision: 1,
                next: SpaceState::Paused,
                event_key: "pause-1",
                detail_code: "user_paused",
                now_unix: 102,
            })
            .unwrap();
        assert_eq!(updated.revision, 2);
        assert_eq!(
            store.transition(SpaceTransition {
                owner_id: "owner-a",
                space_id: "space-launch",
                expected_revision: 1,
                next: SpaceState::Paused,
                event_key: "pause-1",
                detail_code: "user_paused",
                now_unix: 103
            }),
            Err(SpaceStoreError::AlreadyApplied)
        );
        assert!(matches!(
            store.transition(SpaceTransition {
                owner_id: "owner-a",
                space_id: "space-launch",
                expected_revision: 1,
                next: SpaceState::Active,
                event_key: "resume-1",
                detail_code: "user_resumed",
                now_unix: 104
            }),
            Err(SpaceStoreError::Conflict { .. })
        ));
    }

    #[test]
    fn completed_spaces_cannot_be_resumed() {
        let mut store = SpaceStore::in_memory().unwrap();
        activate(&mut store);
        store
            .transition(SpaceTransition {
                owner_id: "owner-a",
                space_id: "space-launch",
                expected_revision: 1,
                next: SpaceState::Completed,
                event_key: "complete-1",
                detail_code: "outcome_verified",
                now_unix: 102,
            })
            .unwrap();
        assert_eq!(
            store.transition(SpaceTransition {
                owner_id: "owner-a",
                space_id: "space-launch",
                expected_revision: 2,
                next: SpaceState::Active,
                event_key: "resume-1",
                detail_code: "bad_transition",
                now_unix: 103
            }),
            Err(SpaceStoreError::InvalidTransition)
        );
    }

    #[test]
    fn artifact_must_respect_space_data_class_and_content_address() {
        let mut store = SpaceStore::in_memory().unwrap();
        activate(&mut store);
        assert_eq!(
            store.add_artifact(
                "owner-a",
                "space-launch",
                1,
                "artifact-event-1",
                &artifact(DataClass::Sensitive),
                102
            ),
            Err(SpaceStoreError::ArtifactExceedsSpaceClassification)
        );
        let mut invalid = artifact(DataClass::Personal);
        invalid.blob_ref = "cas://sha256/not-the-digest".into();
        assert_eq!(
            store.add_artifact(
                "owner-a",
                "space-launch",
                1,
                "artifact-event-2",
                &invalid,
                102
            ),
            Err(SpaceStoreError::InvalidArtifact)
        );
    }

    #[test]
    fn artifact_append_updates_space_revision_and_is_owner_scoped() {
        let mut store = SpaceStore::in_memory().unwrap();
        activate(&mut store);
        let record = store
            .add_artifact(
                "owner-a",
                "space-launch",
                1,
                "artifact-event-1",
                &artifact(DataClass::Personal),
                102,
            )
            .unwrap();
        assert_eq!(record.provenance_ref, "agent:planner-1");
        assert_eq!(
            store
                .get_space("owner-a", "space-launch")
                .unwrap()
                .unwrap()
                .revision,
            2
        );
        assert_eq!(
            store
                .list_artifacts("owner-b", "space-launch")
                .unwrap()
                .len(),
            0
        );
        assert_eq!(
            store.list_artifacts("owner-a", "space-launch").unwrap(),
            vec![record]
        );
    }

    #[test]
    fn duplicate_artifact_event_key_is_not_applied_twice() {
        let mut store = SpaceStore::in_memory().unwrap();
        activate(&mut store);
        store
            .add_artifact(
                "owner-a",
                "space-launch",
                1,
                "artifact-event-1",
                &artifact(DataClass::Personal),
                102,
            )
            .unwrap();
        assert_eq!(
            store.add_artifact(
                "owner-a",
                "space-launch",
                2,
                "artifact-event-1",
                &artifact(DataClass::Personal),
                103
            ),
            Err(SpaceStoreError::AlreadyApplied)
        );
        assert_eq!(
            store
                .list_artifacts("owner-a", "space-launch")
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn space_timeline_is_owner_scoped_and_contains_no_raw_content() {
        let mut store = SpaceStore::in_memory().unwrap();
        activate(&mut store);
        store
            .transition(SpaceTransition {
                owner_id: "owner-a",
                space_id: "space-launch",
                expected_revision: 1,
                next: SpaceState::AwaitingApproval,
                event_key: "approval-1",
                detail_code: "external_send_pending",
                now_unix: 102,
            })
            .unwrap();
        let events = store.list_events("owner-a", "space-launch").unwrap();
        assert_eq!(events.len(), 3);
        assert_eq!(events[2].from_state, Some(SpaceState::Active));
        assert_eq!(events[2].to_state, Some(SpaceState::AwaitingApproval));
        assert_eq!(events[2].detail_code, "external_send_pending");
        assert!(store
            .list_events("owner-b", "space-launch")
            .unwrap()
            .is_empty());
    }

    #[test]
    fn duplicate_owner_idempotency_key_is_rejected() {
        let mut store = SpaceStore::in_memory().unwrap();
        store.create_space(&space()).unwrap();
        let mut duplicate = space();
        duplicate.space_id = "space-launch-2".into();
        assert_eq!(
            store.create_space(&duplicate),
            Err(SpaceStoreError::AlreadyExists)
        );
    }
}
