//! Object-capability authority semantics for Orbi.
//!
//! This crate models issuance, attenuation, revocation and budget checks, with
//! an SQLite-backed serialized authority facade. Production deployment must
//! protect the database inside the Trust domain and bind approvals/keys to the
//! platform key store; SQLite durability is not itself tamper resistance.
#![forbid(unsafe_code)]

use orbi_types::DataClass;
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Operation {
    Read,
    Search,
    Write,
    Delete,
    Execute,
    SendExternal,
    Publish,
    Purchase,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ObjectScope {
    Exact {
        object_id: String,
    },
    /// Canonical namespace prefix ending in `/`, e.g. `mail/drafts/`.
    Prefix {
        namespace: String,
    },
}

impl ObjectScope {
    fn validate(&self) -> bool {
        let canonical = |value: &str| {
            !value.trim().is_empty()
                && !value.contains('\0')
                && !value
                    .split('/')
                    .any(|segment| segment.is_empty() || segment == "." || segment == "..")
        };
        match self {
            Self::Exact { object_id } => canonical(object_id),
            Self::Prefix { namespace } => {
                namespace.ends_with('/')
                    && namespace.len() > 1
                    && !namespace.contains("//")
                    && canonical(namespace.trim_end_matches('/'))
            }
        }
    }

    fn contains(&self, object_id: &str) -> bool {
        match self {
            Self::Exact { object_id: allowed } => allowed == object_id,
            Self::Prefix { namespace } => object_id.starts_with(namespace),
        }
    }

    fn is_at_least_as_restrictive_as(&self, parent: &Self) -> bool {
        match (parent, self) {
            (Self::Exact { object_id: p }, Self::Exact { object_id: c }) => p == c,
            (Self::Prefix { namespace: p }, Self::Prefix { namespace: c }) => c.starts_with(p),
            (Self::Prefix { namespace: p }, Self::Exact { object_id: c }) => c.starts_with(p),
            (Self::Exact { .. }, Self::Prefix { .. }) => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResourceBudget {
    pub max_calls: u64,
    pub max_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuthorizationAllowance {
    pub remaining_calls: u64,
    pub remaining_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrantRequest {
    pub owner_id: String,
    pub issuer_id: String,
    pub subject_id: String,
    pub object_type: String,
    pub data_class: DataClass,
    pub object_scope: ObjectScope,
    pub operations: Vec<Operation>,
    pub purpose: String,
    pub audience: String,
    pub not_before_unix: u64,
    pub expires_at_unix: u64,
    pub budget: ResourceBudget,
    /// Reference to a verified user approval or trusted system policy decision.
    pub authorization_reference: String,
}

/// A trusted authority adapter must bind the reference to the exact requested
/// principal, objects, operations, purpose, audience, expiry and budget.
pub trait GrantAuthorizationVerifier {
    fn verify(&self, request: &GrantRequest, now_unix: u64) -> bool;
}

/// Resolves classification from a trusted resource registry or Context Vault.
/// Agent-supplied labels must never be used as the authority source.
pub trait ObjectClassificationResolver {
    fn resolve_data_class(&self, object_type: &str, object_id: &str) -> Option<DataClass>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapabilityGrant {
    grant_id: String,
    owner_id: String,
    issuer_id: String,
    subject_id: String,
    object_type: String,
    data_class: DataClass,
    object_scope: ObjectScope,
    operations: Vec<Operation>,
    purpose: String,
    audience: String,
    not_before_unix: u64,
    expires_at_unix: u64,
    budget: ResourceBudget,
    authorization_reference: String,
    revocation_epoch: u64,
    parent_grant_id: Option<String>,
}

impl CapabilityGrant {
    pub fn grant_id(&self) -> &str {
        &self.grant_id
    }
    pub fn issuer_id(&self) -> &str {
        &self.issuer_id
    }
    pub fn authorization_reference(&self) -> &str {
        &self.authorization_reference
    }
    pub fn owner_id(&self) -> &str {
        &self.owner_id
    }
    pub fn subject_id(&self) -> &str {
        &self.subject_id
    }
    pub fn expires_at_unix(&self) -> u64 {
        self.expires_at_unix
    }
    pub fn parent_grant_id(&self) -> Option<&str> {
        self.parent_grant_id.as_deref()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessRequest<'a> {
    pub grant_id: &'a str,
    pub principal_id: &'a str,
    pub object_type: &'a str,
    pub object_id: &'a str,
    pub operation: Operation,
    pub purpose: &'a str,
    pub audience: &'a str,
    pub now_unix: u64,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Denial {
    UnknownGrant,
    Revoked,
    NotYetValid,
    Expired,
    WrongPrincipal,
    WrongAudience,
    WrongObject,
    UnknownObject,
    DataClassExceeded,
    WrongOperation,
    WrongPurpose,
    BudgetExceeded,
    InvalidLineage,
    AuthorityUnavailable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthorityError {
    InvalidGrant,
    DuplicateOperation,
    UnknownParent,
    ParentNotActive,
    NotAnAttenuation,
    InsufficientUnreservedBudget,
    EntropyUnavailable,
    AuthorizationNotVerified,
    BudgetAccountingFailure,
    RevocationEpochExhausted,
    PersistenceFailure,
    CorruptPersistentState,
    WrongOwner,
}

#[derive(Debug)]
struct GrantRecord {
    grant: CapabilityGrant,
    used_calls: u64,
    used_bytes: u64,
    reserved_child_calls: u64,
    reserved_child_bytes: u64,
    revoked: bool,
}

/// Intended to be owned by one serialised Trust Authority service actor.
/// It is not a concurrent in-process permission oracle.
/// Constraints for a delegated child capability, validated against its parent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChildGrantRequest {
    pub subject_id: String,
    pub audience: String,
    pub data_class: DataClass,
    pub object_scope: ObjectScope,
    pub operations: Vec<Operation>,
    pub not_before_unix: u64,
    pub expires_at_unix: u64,
    pub budget: ResourceBudget,
}

/// Intended to be owned by one serialised Trust Authority service actor.
/// It is not a concurrent in-process permission oracle.
pub struct CapabilityAuthority {
    grants: HashMap<String, GrantRecord>,
    owner_epochs: HashMap<String, u64>,
}

impl Default for CapabilityAuthority {
    fn default() -> Self {
        Self::new()
    }
}

impl CapabilityAuthority {
    pub fn new() -> Self {
        Self {
            grants: HashMap::new(),
            owner_epochs: HashMap::new(),
        }
    }

    pub fn issue_root<V: GrantAuthorizationVerifier>(
        &mut self,
        request: GrantRequest,
        now: u64,
        verifier: &V,
    ) -> Result<CapabilityGrant, AuthorityError> {
        validate_request(&request, now)?;
        if !verifier.verify(&request, now) {
            return Err(AuthorityError::AuthorizationNotVerified);
        }
        let grant_id = self.unique_grant_id()?;
        let epoch = *self.owner_epochs.get(&request.owner_id).unwrap_or(&0);
        let grant = CapabilityGrant {
            grant_id: grant_id.clone(),
            owner_id: request.owner_id,
            issuer_id: request.issuer_id,
            subject_id: request.subject_id,
            object_type: request.object_type,
            data_class: request.data_class,
            object_scope: request.object_scope,
            operations: request.operations,
            purpose: request.purpose,
            audience: request.audience,
            not_before_unix: request.not_before_unix,
            expires_at_unix: request.expires_at_unix,
            budget: request.budget,
            authorization_reference: request.authorization_reference,
            revocation_epoch: epoch,
            parent_grant_id: None,
        };
        self.grants.insert(
            grant_id,
            GrantRecord {
                grant: grant.clone(),
                used_calls: 0,
                used_bytes: 0,
                reserved_child_calls: 0,
                reserved_child_bytes: 0,
                revoked: false,
            },
        );
        Ok(grant)
    }

    /// Creates a child grant whose object scope, operations, lifetime and budget
    /// cannot exceed the parent. The child's budget is reserved from its parent.
    pub fn attenuate(
        &mut self,
        parent_grant_id: &str,
        child: ChildGrantRequest,
        now: u64,
    ) -> Result<CapabilityGrant, AuthorityError> {
        let ChildGrantRequest {
            subject_id: child_subject,
            audience: child_audience,
            data_class: child_data_class,
            object_scope: child_scope,
            operations: child_operations,
            not_before_unix: child_not_before,
            expires_at_unix: child_expires,
            budget: child_budget,
        } = child;
        if child_subject.trim().is_empty()
            || child_audience.trim().is_empty()
            || !child_scope.validate()
            || child_operations.is_empty()
            || child_budget.max_calls == 0
            || child_not_before < now
            || child_expires <= child_not_before
        {
            return Err(AuthorityError::InvalidGrant);
        }
        let child_operations = deduplicate_operations(child_operations)?;
        let parent_snapshot = {
            let parent = self
                .grants
                .get(parent_grant_id)
                .ok_or(AuthorityError::UnknownParent)?;
            let epoch = *self.owner_epochs.get(&parent.grant.owner_id).unwrap_or(&0);
            if !self.lineage_active(parent_grant_id, now) || parent.grant.revocation_epoch != epoch
            {
                return Err(AuthorityError::ParentNotActive);
            }
            parent.grant.clone()
        };
        if !child_scope.is_at_least_as_restrictive_as(&parent_snapshot.object_scope)
            || child_operations
                .iter()
                .any(|op| !parent_snapshot.operations.contains(op))
            || child_not_before < parent_snapshot.not_before_unix
            || child_expires > parent_snapshot.expires_at_unix
            || child_audience != parent_snapshot.audience
            || data_class_rank(child_data_class) > data_class_rank(parent_snapshot.data_class)
        {
            return Err(AuthorityError::NotAnAttenuation);
        }
        let grant_id = self.unique_grant_id()?;
        let parent = self
            .grants
            .get_mut(parent_grant_id)
            .ok_or(AuthorityError::UnknownParent)?;
        let available_calls = parent
            .grant
            .budget
            .max_calls
            .saturating_sub(parent.used_calls)
            .saturating_sub(parent.reserved_child_calls);
        let available_bytes = parent
            .grant
            .budget
            .max_bytes
            .saturating_sub(parent.used_bytes)
            .saturating_sub(parent.reserved_child_bytes);
        if child_budget.max_calls > available_calls || child_budget.max_bytes > available_bytes {
            return Err(AuthorityError::InsufficientUnreservedBudget);
        }

        let child = CapabilityGrant {
            grant_id: grant_id.clone(),
            owner_id: parent_snapshot.owner_id,
            issuer_id: parent_snapshot.subject_id,
            subject_id: child_subject.to_owned(),
            object_type: parent_snapshot.object_type,
            data_class: child_data_class,
            object_scope: child_scope,
            operations: child_operations,
            purpose: parent_snapshot.purpose,
            audience: child_audience.to_owned(),
            not_before_unix: child_not_before,
            expires_at_unix: child_expires,
            budget: child_budget,
            authorization_reference: parent_snapshot.authorization_reference,
            revocation_epoch: parent_snapshot.revocation_epoch,
            parent_grant_id: Some(parent_grant_id.to_owned()),
        };
        parent.reserved_child_calls += child_budget.max_calls;
        parent.reserved_child_bytes += child_budget.max_bytes;
        self.grants.insert(
            grant_id,
            GrantRecord {
                grant: child.clone(),
                used_calls: 0,
                used_bytes: 0,
                reserved_child_calls: 0,
                reserved_child_bytes: 0,
                revoked: false,
            },
        );
        Ok(child)
    }

    pub fn authorize<R: ObjectClassificationResolver>(
        &mut self,
        request: AccessRequest<'_>,
        resolver: &R,
    ) -> Result<(), Denial> {
        self.authorize_with_remaining(request, resolver).map(|_| ())
    }

    pub fn authorize_with_remaining<R: ObjectClassificationResolver>(
        &mut self,
        request: AccessRequest<'_>,
        resolver: &R,
    ) -> Result<AuthorizationAllowance, Denial> {
        let snapshot = self
            .grants
            .get(request.grant_id)
            .ok_or(Denial::UnknownGrant)?
            .grant
            .clone();
        let current_epoch = *self.owner_epochs.get(&snapshot.owner_id).unwrap_or(&0);
        if snapshot.revocation_epoch != current_epoch {
            return Err(Denial::Revoked);
        }
        if !self.lineage_active(request.grant_id, request.now_unix) {
            return Err(Denial::InvalidLineage);
        }
        if request.now_unix < snapshot.not_before_unix {
            return Err(Denial::NotYetValid);
        }
        if request.now_unix >= snapshot.expires_at_unix {
            return Err(Denial::Expired);
        }
        if request.principal_id != snapshot.subject_id {
            return Err(Denial::WrongPrincipal);
        }
        if request.audience != snapshot.audience {
            return Err(Denial::WrongAudience);
        }
        if request.object_type != snapshot.object_type
            || !canonical_object_id(request.object_id)
            || !snapshot.object_scope.contains(request.object_id)
        {
            return Err(Denial::WrongObject);
        }
        let actual_data_class = resolver
            .resolve_data_class(request.object_type, request.object_id)
            .ok_or(Denial::UnknownObject)?;
        if data_class_rank(actual_data_class) > data_class_rank(snapshot.data_class) {
            return Err(Denial::DataClassExceeded);
        }
        if !snapshot.operations.contains(&request.operation) {
            return Err(Denial::WrongOperation);
        }
        if request.purpose != snapshot.purpose {
            return Err(Denial::WrongPurpose);
        }

        let record = self
            .grants
            .get_mut(request.grant_id)
            .ok_or(Denial::UnknownGrant)?;
        let next_calls = record
            .used_calls
            .checked_add(1)
            .ok_or(Denial::BudgetExceeded)?;
        let next_bytes = record
            .used_bytes
            .checked_add(request.bytes)
            .ok_or(Denial::BudgetExceeded)?;
        if next_calls
            > record
                .grant
                .budget
                .max_calls
                .saturating_sub(record.reserved_child_calls)
            || next_bytes
                > record
                    .grant
                    .budget
                    .max_bytes
                    .saturating_sub(record.reserved_child_bytes)
        {
            return Err(Denial::BudgetExceeded);
        }
        record.used_calls = next_calls;
        record.used_bytes = next_bytes;
        Ok(AuthorizationAllowance {
            remaining_calls: record
                .grant
                .budget
                .max_calls
                .saturating_sub(record.reserved_child_calls)
                .saturating_sub(record.used_calls),
            remaining_bytes: record
                .grant
                .budget
                .max_bytes
                .saturating_sub(record.reserved_child_bytes)
                .saturating_sub(record.used_bytes),
        })
    }

    /// Revokes a grant and every descendant. Unused delegated budget is released;
    /// consumed budget is charged to the parent so it cannot be spent twice.
    pub fn revoke_grant(&mut self, grant_id: &str) -> Result<(), AuthorityError> {
        if !self.grants.contains_key(grant_id) {
            return Err(AuthorityError::UnknownParent);
        }
        self.revoke_subtree(grant_id)
    }

    pub fn revoke_grant_for_owner(
        &mut self,
        owner_id: &str,
        grant_id: &str,
    ) -> Result<(), AuthorityError> {
        let record = self
            .grants
            .get(grant_id)
            .ok_or(AuthorityError::UnknownParent)?;
        if record.grant.owner_id != owner_id {
            return Err(AuthorityError::WrongOwner);
        }
        self.revoke_subtree(grant_id)
    }

    /// Marks grants whose validity window has ended as revoked and settles their
    /// budgets. Call this from the serialized Trust Authority maintenance loop.
    pub fn expire_grants(&mut self, now: u64) -> Result<usize, AuthorityError> {
        let expired: Vec<String> = self
            .grants
            .iter()
            .filter(|(_, record)| !record.revoked && now >= record.grant.expires_at_unix)
            .map(|(id, _)| id.clone())
            .collect();
        let before = self.grants.values().filter(|record| record.revoked).count();
        for grant_id in expired {
            self.revoke_subtree(&grant_id)?;
        }
        let after = self.grants.values().filter(|record| record.revoked).count();
        Ok(after.saturating_sub(before))
    }

    fn revoke_subtree(&mut self, grant_id: &str) -> Result<(), AuthorityError> {
        let child_ids: Vec<String> = self
            .grants
            .iter()
            .filter(|(_, record)| record.grant.parent_grant_id.as_deref() == Some(grant_id))
            .map(|(id, _)| id.clone())
            .collect();
        for child_id in child_ids {
            self.revoke_subtree(&child_id)?;
        }

        let (parent_id, budget, consumed_calls, consumed_bytes, already_revoked) = {
            let record = self
                .grants
                .get(grant_id)
                .ok_or(AuthorityError::UnknownParent)?;
            (
                record.grant.parent_grant_id.clone(),
                record.grant.budget,
                record.used_calls,
                record.used_bytes,
                record.revoked,
            )
        };
        if already_revoked {
            return Ok(());
        }

        // Validate all accounting before mutating either side of the parent/child edge.
        let parent_update = if let Some(parent_id) = parent_id.as_deref() {
            let parent = self
                .grants
                .get(parent_id)
                .ok_or(AuthorityError::UnknownParent)?;
            let reserved_calls = parent
                .reserved_child_calls
                .checked_sub(budget.max_calls)
                .ok_or(AuthorityError::BudgetAccountingFailure)?;
            let reserved_bytes = parent
                .reserved_child_bytes
                .checked_sub(budget.max_bytes)
                .ok_or(AuthorityError::BudgetAccountingFailure)?;
            let used_calls = parent
                .used_calls
                .checked_add(consumed_calls)
                .ok_or(AuthorityError::BudgetAccountingFailure)?;
            let used_bytes = parent
                .used_bytes
                .checked_add(consumed_bytes)
                .ok_or(AuthorityError::BudgetAccountingFailure)?;
            if used_calls.saturating_add(reserved_calls) > parent.grant.budget.max_calls
                || used_bytes.saturating_add(reserved_bytes) > parent.grant.budget.max_bytes
            {
                return Err(AuthorityError::BudgetAccountingFailure);
            }
            Some((
                parent_id.to_owned(),
                reserved_calls,
                reserved_bytes,
                used_calls,
                used_bytes,
            ))
        } else {
            None
        };

        if let Some((parent_id, reserved_calls, reserved_bytes, used_calls, used_bytes)) =
            parent_update
        {
            let parent = self
                .grants
                .get_mut(&parent_id)
                .ok_or(AuthorityError::UnknownParent)?;
            parent.reserved_child_calls = reserved_calls;
            parent.reserved_child_bytes = reserved_bytes;
            parent.used_calls = used_calls;
            parent.used_bytes = used_bytes;
        }
        self.grants
            .get_mut(grant_id)
            .ok_or(AuthorityError::UnknownParent)?
            .revoked = true;
        Ok(())
    }

    fn unique_grant_id(&self) -> Result<String, AuthorityError> {
        loop {
            let candidate = random_id()?;
            if !self.grants.contains_key(&candidate) {
                return Ok(candidate);
            }
        }
    }

    /// Revokes every outstanding grant for an owner, including delegated children.
    pub fn revoke_owner(&mut self, owner_id: &str) -> Result<u64, AuthorityError> {
        let current = *self.owner_epochs.get(owner_id).unwrap_or(&0);
        let next = current
            .checked_add(1)
            .ok_or(AuthorityError::RevocationEpochExhausted)?;
        self.owner_epochs.insert(owner_id.to_owned(), next);
        Ok(next)
    }

    fn lineage_active(&self, grant_id: &str, now: u64) -> bool {
        let mut current = Some(grant_id);
        let mut depth = 0_usize;
        while let Some(id) = current {
            depth += 1;
            if depth > 32 {
                return false;
            }
            let Some(record) = self.grants.get(id) else {
                return false;
            };
            if record.revoked || now >= record.grant.expires_at_unix {
                return false;
            }
            current = record.grant.parent_grant_id.as_deref();
        }
        true
    }
}

fn data_class_rank(class: DataClass) -> u8 {
    match class {
        DataClass::Public => 0,
        DataClass::Personal => 1,
        DataClass::Sensitive => 2,
        DataClass::Restricted => 3,
    }
}

fn canonical_object_id(value: &str) -> bool {
    !value.trim().is_empty()
        && !value.contains('\0')
        && !value
            .split('/')
            .any(|segment| segment.is_empty() || segment == "." || segment == "..")
}

fn validate_request(request: &GrantRequest, now: u64) -> Result<(), AuthorityError> {
    if request.owner_id.trim().is_empty()
        || request.issuer_id.trim().is_empty()
        || request.subject_id.trim().is_empty()
        || request.object_type.trim().is_empty()
        || !request.object_scope.validate()
        || request.operations.is_empty()
        || request.purpose.trim().is_empty()
        || request.audience.trim().is_empty()
        || request.authorization_reference.trim().is_empty()
        || request.not_before_unix < now
        || request.expires_at_unix <= request.not_before_unix
        || request.budget.max_calls == 0
    {
        return Err(AuthorityError::InvalidGrant);
    }
    if request
        .operations
        .iter()
        .enumerate()
        .any(|(i, op)| request.operations[..i].contains(op))
    {
        return Err(AuthorityError::DuplicateOperation);
    }
    Ok(())
}

fn deduplicate_operations(operations: Vec<Operation>) -> Result<Vec<Operation>, AuthorityError> {
    for (index, op) in operations.iter().enumerate() {
        if operations[..index].contains(op) {
            return Err(AuthorityError::DuplicateOperation);
        }
    }
    Ok(operations)
}

fn random_id() -> Result<String, AuthorityError> {
    let mut bytes = [0_u8; 16];
    getrandom::getrandom(&mut bytes).map_err(|_| AuthorityError::EntropyUnavailable)?;
    Ok(bytes
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<Vec<_>>()
        .join(""))
}

/// SQLite-backed authority facade. Every mutation is executed under an
/// IMMEDIATE transaction: concurrent broker processes cannot both spend the
/// same remaining budget. The database is an authority ledger, not a cache.
/// Production must place it in the protected Trust domain and protect its
/// integrity with platform storage controls.
pub struct SqliteCapabilityAuthority {
    connection: Connection,
}

impl SqliteCapabilityAuthority {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, AuthorityError> {
        let connection = Connection::open(path).map_err(|_| AuthorityError::PersistenceFailure)?;
        Self::from_connection(connection)
    }

    pub fn in_memory() -> Result<Self, AuthorityError> {
        let connection =
            Connection::open_in_memory().map_err(|_| AuthorityError::PersistenceFailure)?;
        Self::from_connection(connection)
    }

    fn from_connection(connection: Connection) -> Result<Self, AuthorityError> {
        connection
            .pragma_update(None, "foreign_keys", "ON")
            .map_err(|_| AuthorityError::PersistenceFailure)?;
        connection
            .busy_timeout(std::time::Duration::from_secs(5))
            .map_err(|_| AuthorityError::PersistenceFailure)?;
        connection.execute_batch(
            "PRAGMA journal_mode=WAL;
             PRAGMA synchronous=FULL;
             CREATE TABLE IF NOT EXISTS capability_grants (
               grant_id TEXT PRIMARY KEY,
               owner_id TEXT NOT NULL,
               issuer_id TEXT NOT NULL,
               subject_id TEXT NOT NULL,
               object_type TEXT NOT NULL,
               data_class TEXT NOT NULL CHECK(data_class IN ('public','personal','sensitive','restricted')),
               scope_kind TEXT NOT NULL CHECK(scope_kind IN ('exact','prefix')),
               scope_value TEXT NOT NULL,
               operations TEXT NOT NULL,
               purpose TEXT NOT NULL,
               audience TEXT NOT NULL,
               not_before INTEGER NOT NULL CHECK(not_before >= 0),
               expires_at INTEGER NOT NULL CHECK(expires_at > not_before),
               budget_calls INTEGER NOT NULL CHECK(budget_calls >= 0),
               budget_bytes INTEGER NOT NULL CHECK(budget_bytes >= 0),
               authorization_reference TEXT NOT NULL,
               revocation_epoch INTEGER NOT NULL CHECK(revocation_epoch >= 0),
               parent_grant_id TEXT REFERENCES capability_grants(grant_id),
               used_calls INTEGER NOT NULL CHECK(used_calls >= 0),
               used_bytes INTEGER NOT NULL CHECK(used_bytes >= 0),
               reserved_child_calls INTEGER NOT NULL CHECK(reserved_child_calls >= 0),
               reserved_child_bytes INTEGER NOT NULL CHECK(reserved_child_bytes >= 0),
               revoked INTEGER NOT NULL CHECK(revoked IN (0,1))
             );
             CREATE INDEX IF NOT EXISTS idx_capability_owner ON capability_grants(owner_id);
             CREATE INDEX IF NOT EXISTS idx_capability_parent ON capability_grants(parent_grant_id);
             CREATE TABLE IF NOT EXISTS capability_owner_epochs (
               owner_id TEXT PRIMARY KEY,
               epoch INTEGER NOT NULL CHECK(epoch >= 0)
             );"
        ).map_err(|_| AuthorityError::PersistenceFailure)?;
        let schema_version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .map_err(|_| AuthorityError::PersistenceFailure)?;
        if schema_version == 0 {
            connection
                .pragma_update(None, "user_version", 1_i64)
                .map_err(|_| AuthorityError::PersistenceFailure)?;
        } else if schema_version != 1 {
            return Err(AuthorityError::CorruptPersistentState);
        }
        Ok(Self { connection })
    }

    fn transact<T>(
        &mut self,
        operation: impl FnOnce(&mut CapabilityAuthority) -> Result<T, AuthorityError>,
    ) -> Result<T, AuthorityError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| AuthorityError::PersistenceFailure)?;
        let mut authority = load_authority(&transaction)?;
        let result = operation(&mut authority)?;
        persist_authority(&transaction, &authority)?;
        transaction
            .commit()
            .map_err(|_| AuthorityError::PersistenceFailure)?;
        Ok(result)
    }

    pub fn issue_root<V: GrantAuthorizationVerifier>(
        &mut self,
        request: GrantRequest,
        now: u64,
        verifier: &V,
    ) -> Result<CapabilityGrant, AuthorityError> {
        self.transact(|authority| authority.issue_root(request, now, verifier))
    }

    pub fn attenuate(
        &mut self,
        parent_grant_id: &str,
        child: ChildGrantRequest,
        now: u64,
    ) -> Result<CapabilityGrant, AuthorityError> {
        self.transact(|authority| authority.attenuate(parent_grant_id, child, now))
    }

    pub fn authorize<R: ObjectClassificationResolver>(
        &mut self,
        request: AccessRequest<'_>,
        resolver: &R,
    ) -> Result<(), Denial> {
        self.authorize_with_remaining(request, resolver).map(|_| ())
    }

    pub fn authorize_with_remaining<R: ObjectClassificationResolver>(
        &mut self,
        request: AccessRequest<'_>,
        resolver: &R,
    ) -> Result<AuthorizationAllowance, Denial> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| Denial::AuthorityUnavailable)?;
        let mut authority =
            load_authority(&transaction).map_err(|_| Denial::AuthorityUnavailable)?;
        let allowance = authority.authorize_with_remaining(request, resolver)?;
        persist_authority(&transaction, &authority).map_err(|_| Denial::AuthorityUnavailable)?;
        transaction
            .commit()
            .map_err(|_| Denial::AuthorityUnavailable)?;
        Ok(allowance)
    }

    pub fn revoke_grant(&mut self, grant_id: &str) -> Result<(), AuthorityError> {
        self.transact(|authority| authority.revoke_grant(grant_id))
    }

    pub fn revoke_grant_for_owner(
        &mut self,
        owner_id: &str,
        grant_id: &str,
    ) -> Result<(), AuthorityError> {
        self.transact(|authority| authority.revoke_grant_for_owner(owner_id, grant_id))
    }

    pub fn revoke_owner(&mut self, owner_id: &str) -> Result<u64, AuthorityError> {
        self.transact(|authority| authority.revoke_owner(owner_id))
    }

    pub fn expire_grants(&mut self, now: u64) -> Result<usize, AuthorityError> {
        self.transact(|authority| authority.expire_grants(now))
    }

    pub fn grant_is_revoked(&self, grant_id: &str) -> Result<Option<bool>, AuthorityError> {
        self.connection
            .query_row(
                "SELECT (g.revoked != 0 OR g.revocation_epoch != COALESCE(e.epoch,0))
             FROM capability_grants g LEFT JOIN capability_owner_epochs e ON e.owner_id=g.owner_id
             WHERE g.grant_id=?1",
                params![grant_id],
                |row| row.get::<_, bool>(0),
            )
            .optional()
            .map_err(|_| AuthorityError::PersistenceFailure)
    }
}

fn load_authority(connection: &Connection) -> Result<CapabilityAuthority, AuthorityError> {
    let mut authority = CapabilityAuthority::new();
    {
        let mut statement = connection.prepare(
            "SELECT grant_id,owner_id,issuer_id,subject_id,object_type,data_class,scope_kind,scope_value,
             operations,purpose,audience,not_before,expires_at,budget_calls,budget_bytes,
             authorization_reference,revocation_epoch,parent_grant_id,used_calls,used_bytes,
             reserved_child_calls,reserved_child_bytes,revoked FROM capability_grants"
        ).map_err(|_| AuthorityError::PersistenceFailure)?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, String>(7)?,
                    row.get::<_, String>(8)?,
                    row.get::<_, String>(9)?,
                    row.get::<_, String>(10)?,
                    row.get::<_, i64>(11)?,
                    row.get::<_, i64>(12)?,
                    row.get::<_, i64>(13)?,
                    row.get::<_, i64>(14)?,
                    row.get::<_, String>(15)?,
                    row.get::<_, i64>(16)?,
                    row.get::<_, Option<String>>(17)?,
                    row.get::<_, i64>(18)?,
                    row.get::<_, i64>(19)?,
                    row.get::<_, i64>(20)?,
                    row.get::<_, i64>(21)?,
                    row.get::<_, i64>(22)?,
                ))
            })
            .map_err(|_| AuthorityError::PersistenceFailure)?;
        for row in rows {
            let (
                id,
                owner,
                issuer,
                subject,
                object_type,
                class,
                scope_kind,
                scope_value,
                operations,
                purpose,
                audience,
                not_before,
                expires,
                calls,
                bytes,
                auth_ref,
                epoch,
                parent,
                used_calls,
                used_bytes,
                reserved_calls,
                reserved_bytes,
                revoked,
            ) = row.map_err(|_| AuthorityError::CorruptPersistentState)?;
            let data_class = parse_data_class(&class)?;
            let object_scope = match scope_kind.as_str() {
                "exact" => ObjectScope::Exact {
                    object_id: scope_value,
                },
                "prefix" => ObjectScope::Prefix {
                    namespace: scope_value,
                },
                _ => return Err(AuthorityError::CorruptPersistentState),
            };
            if !object_scope.validate() {
                return Err(AuthorityError::CorruptPersistentState);
            }
            let grant = CapabilityGrant {
                grant_id: id.clone(),
                owner_id: owner,
                issuer_id: issuer,
                subject_id: subject,
                object_type,
                data_class,
                object_scope,
                operations: parse_operations(&operations)?,
                purpose,
                audience,
                not_before_unix: from_sql_u64(not_before)?,
                expires_at_unix: from_sql_u64(expires)?,
                budget: ResourceBudget {
                    max_calls: from_sql_u64(calls)?,
                    max_bytes: from_sql_u64(bytes)?,
                },
                authorization_reference: auth_ref,
                revocation_epoch: from_sql_u64(epoch)?,
                parent_grant_id: parent,
            };
            authority.grants.insert(
                id,
                GrantRecord {
                    grant,
                    used_calls: from_sql_u64(used_calls)?,
                    used_bytes: from_sql_u64(used_bytes)?,
                    reserved_child_calls: from_sql_u64(reserved_calls)?,
                    reserved_child_bytes: from_sql_u64(reserved_bytes)?,
                    revoked: revoked == 1,
                },
            );
        }
    }
    {
        let mut statement = connection
            .prepare("SELECT owner_id,epoch FROM capability_owner_epochs")
            .map_err(|_| AuthorityError::PersistenceFailure)?;
        let rows = statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })
            .map_err(|_| AuthorityError::PersistenceFailure)?;
        for row in rows {
            let (owner, epoch) = row.map_err(|_| AuthorityError::CorruptPersistentState)?;
            authority.owner_epochs.insert(owner, from_sql_u64(epoch)?);
        }
    }
    validate_persisted_authority(&authority)?;
    Ok(authority)
}

/// Validate persisted authority as untrusted input. A damaged or manually
/// modified database must never restore more authority than was issued.
fn validate_persisted_authority(authority: &CapabilityAuthority) -> Result<(), AuthorityError> {
    for (id, record) in &authority.grants {
        let grant = &record.grant;
        if id != &grant.grant_id
            || !grant.object_scope.validate()
            || grant.not_before_unix >= grant.expires_at_unix
            || grant.budget.max_calls == 0
            || grant.operations.is_empty()
            || grant
                .operations
                .iter()
                .enumerate()
                .any(|(i, op)| grant.operations[..i].contains(op))
            || record
                .used_calls
                .checked_add(record.reserved_child_calls)
                .is_none()
            || record
                .used_bytes
                .checked_add(record.reserved_child_bytes)
                .is_none()
            || record.used_calls + record.reserved_child_calls > grant.budget.max_calls
            || record.used_bytes + record.reserved_child_bytes > grant.budget.max_bytes
        {
            return Err(AuthorityError::CorruptPersistentState);
        }
        let owner_epoch = *authority.owner_epochs.get(&grant.owner_id).unwrap_or(&0);
        if grant.revocation_epoch > owner_epoch {
            return Err(AuthorityError::CorruptPersistentState);
        }
        let mut cursor = Some(id.as_str());
        let mut depth = 0_usize;
        while let Some(current) = cursor {
            depth += 1;
            if depth > 32 {
                return Err(AuthorityError::CorruptPersistentState);
            }
            let current_record = authority
                .grants
                .get(current)
                .ok_or(AuthorityError::CorruptPersistentState)?;
            cursor = current_record.grant.parent_grant_id.as_deref();
        }
        if let Some(parent_id) = grant.parent_grant_id.as_deref() {
            let parent = &authority
                .grants
                .get(parent_id)
                .ok_or(AuthorityError::CorruptPersistentState)?
                .grant;
            if parent.owner_id != grant.owner_id
                || parent.subject_id != grant.issuer_id
                || parent.object_type != grant.object_type
                || parent.audience != grant.audience
                || parent.purpose != grant.purpose
                || parent.authorization_reference != grant.authorization_reference
                || grant.revocation_epoch != parent.revocation_epoch
                || !grant
                    .object_scope
                    .is_at_least_as_restrictive_as(&parent.object_scope)
                || grant
                    .operations
                    .iter()
                    .any(|op| !parent.operations.contains(op))
                || grant.not_before_unix < parent.not_before_unix
                || grant.expires_at_unix > parent.expires_at_unix
                || grant.budget.max_calls > parent.budget.max_calls
                || grant.budget.max_bytes > parent.budget.max_bytes
                || data_class_rank(grant.data_class) > data_class_rank(parent.data_class)
                || (!record.revoked && authority.grants.get(parent_id).is_some_and(|r| r.revoked))
            {
                return Err(AuthorityError::CorruptPersistentState);
            }
        }
        let (reserved_calls, reserved_bytes) = authority
            .grants
            .values()
            .filter(|child| {
                child.grant.parent_grant_id.as_deref() == Some(id.as_str()) && !child.revoked
            })
            .try_fold((0_u64, 0_u64), |(calls, bytes), child| {
                Some((
                    calls.checked_add(child.grant.budget.max_calls)?,
                    bytes.checked_add(child.grant.budget.max_bytes)?,
                ))
            })
            .ok_or(AuthorityError::CorruptPersistentState)?;
        if reserved_calls != record.reserved_child_calls
            || reserved_bytes != record.reserved_child_bytes
        {
            return Err(AuthorityError::CorruptPersistentState);
        }
    }
    Ok(())
}

fn persist_authority(
    transaction: &Transaction<'_>,
    authority: &CapabilityAuthority,
) -> Result<(), AuthorityError> {
    transaction
        .execute_batch("PRAGMA defer_foreign_keys=ON;")
        .map_err(|_| AuthorityError::PersistenceFailure)?;
    transaction
        .execute("DELETE FROM capability_grants", [])
        .map_err(|_| AuthorityError::PersistenceFailure)?;
    transaction
        .execute("DELETE FROM capability_owner_epochs", [])
        .map_err(|_| AuthorityError::PersistenceFailure)?;
    {
        let mut statement = transaction.prepare(
            "INSERT INTO capability_grants(grant_id,owner_id,issuer_id,subject_id,object_type,data_class,
             scope_kind,scope_value,operations,purpose,audience,not_before,expires_at,budget_calls,budget_bytes,
             authorization_reference,revocation_epoch,parent_grant_id,used_calls,used_bytes,
             reserved_child_calls,reserved_child_bytes,revoked)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?23)"
        ).map_err(|_| AuthorityError::PersistenceFailure)?;
        let mut ordered_records: Vec<&GrantRecord> = authority.grants.values().collect();
        ordered_records.sort_by_key(|record| grant_depth(authority, record));
        for record in ordered_records {
            let grant = &record.grant;
            let (scope_kind, scope_value) = match &grant.object_scope {
                ObjectScope::Exact { object_id } => ("exact", object_id.as_str()),
                ObjectScope::Prefix { namespace } => ("prefix", namespace.as_str()),
            };
            statement
                .execute(params![
                    grant.grant_id,
                    grant.owner_id,
                    grant.issuer_id,
                    grant.subject_id,
                    grant.object_type,
                    data_class_name(grant.data_class),
                    scope_kind,
                    scope_value,
                    operations_name(&grant.operations),
                    grant.purpose,
                    grant.audience,
                    to_sql_u64(grant.not_before_unix)?,
                    to_sql_u64(grant.expires_at_unix)?,
                    to_sql_u64(grant.budget.max_calls)?,
                    to_sql_u64(grant.budget.max_bytes)?,
                    grant.authorization_reference,
                    to_sql_u64(grant.revocation_epoch)?,
                    grant.parent_grant_id,
                    to_sql_u64(record.used_calls)?,
                    to_sql_u64(record.used_bytes)?,
                    to_sql_u64(record.reserved_child_calls)?,
                    to_sql_u64(record.reserved_child_bytes)?,
                    if record.revoked { 1_i64 } else { 0_i64 },
                ])
                .map_err(|_| AuthorityError::PersistenceFailure)?;
        }
    }
    {
        let mut statement = transaction
            .prepare("INSERT INTO capability_owner_epochs(owner_id,epoch) VALUES(?1,?2)")
            .map_err(|_| AuthorityError::PersistenceFailure)?;
        for (owner, epoch) in &authority.owner_epochs {
            statement
                .execute(params![owner, to_sql_u64(*epoch)?])
                .map_err(|_| AuthorityError::PersistenceFailure)?;
        }
    }
    Ok(())
}

fn grant_depth(authority: &CapabilityAuthority, record: &GrantRecord) -> usize {
    let mut depth = 0_usize;
    let mut parent = record.grant.parent_grant_id.as_deref();
    while let Some(parent_id) = parent {
        depth = depth.saturating_add(1);
        parent = authority
            .grants
            .get(parent_id)
            .and_then(|item| item.grant.parent_grant_id.as_deref());
        if depth > 32 {
            break;
        }
    }
    depth
}

fn to_sql_u64(value: u64) -> Result<i64, AuthorityError> {
    i64::try_from(value).map_err(|_| AuthorityError::CorruptPersistentState)
}
fn from_sql_u64(value: i64) -> Result<u64, AuthorityError> {
    u64::try_from(value).map_err(|_| AuthorityError::CorruptPersistentState)
}
fn data_class_name(value: DataClass) -> &'static str {
    match value {
        DataClass::Public => "public",
        DataClass::Personal => "personal",
        DataClass::Sensitive => "sensitive",
        DataClass::Restricted => "restricted",
    }
}
fn parse_data_class(value: &str) -> Result<DataClass, AuthorityError> {
    match value {
        "public" => Ok(DataClass::Public),
        "personal" => Ok(DataClass::Personal),
        "sensitive" => Ok(DataClass::Sensitive),
        "restricted" => Ok(DataClass::Restricted),
        _ => Err(AuthorityError::CorruptPersistentState),
    }
}
fn operation_name(value: Operation) -> &'static str {
    match value {
        Operation::Read => "read",
        Operation::Search => "search",
        Operation::Write => "write",
        Operation::Delete => "delete",
        Operation::Execute => "execute",
        Operation::SendExternal => "send_external",
        Operation::Publish => "publish",
        Operation::Purchase => "purchase",
    }
}
fn parse_operation(value: &str) -> Result<Operation, AuthorityError> {
    match value {
        "read" => Ok(Operation::Read),
        "search" => Ok(Operation::Search),
        "write" => Ok(Operation::Write),
        "delete" => Ok(Operation::Delete),
        "execute" => Ok(Operation::Execute),
        "send_external" => Ok(Operation::SendExternal),
        "publish" => Ok(Operation::Publish),
        "purchase" => Ok(Operation::Purchase),
        _ => Err(AuthorityError::CorruptPersistentState),
    }
}
fn operations_name(values: &[Operation]) -> String {
    values
        .iter()
        .map(|value| operation_name(*value))
        .collect::<Vec<_>>()
        .join(",")
}
fn parse_operations(value: &str) -> Result<Vec<Operation>, AuthorityError> {
    if value.is_empty() {
        return Err(AuthorityError::CorruptPersistentState);
    }
    let operations = value
        .split(',')
        .map(parse_operation)
        .collect::<Result<Vec<_>, _>>()?;
    if operations.is_empty()
        || operations
            .iter()
            .enumerate()
            .any(|(i, op)| operations[..i].contains(op))
    {
        return Err(AuthorityError::CorruptPersistentState);
    }
    Ok(operations)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestApprovalVerifier {
        accepts: bool,
    }
    impl GrantAuthorizationVerifier for TestApprovalVerifier {
        fn verify(&self, request: &GrantRequest, _now_unix: u64) -> bool {
            self.accepts && request.authorization_reference.starts_with("approval-")
        }
    }

    fn approve() -> TestApprovalVerifier {
        TestApprovalVerifier { accepts: true }
    }

    struct TestClassificationResolver {
        class: Option<DataClass>,
    }
    impl ObjectClassificationResolver for TestClassificationResolver {
        fn resolve_data_class(&self, _object_type: &str, _object_id: &str) -> Option<DataClass> {
            self.class
        }
    }

    fn verify_access(
        authority: &mut CapabilityAuthority,
        request: AccessRequest<'_>,
    ) -> Result<(), Denial> {
        authority.authorize(
            request,
            &TestClassificationResolver {
                class: Some(DataClass::Personal),
            },
        )
    }

    fn root_request() -> GrantRequest {
        GrantRequest {
            owner_id: "owner-a".into(),
            issuer_id: "trust-authority".into(),
            subject_id: "agent-parent".into(),
            object_type: "mail_draft".into(),
            data_class: DataClass::Personal,
            object_scope: ObjectScope::Prefix {
                namespace: "drafts/".into(),
            },
            operations: vec![Operation::Read, Operation::Write],
            purpose: "prepare-user-approved-draft".into(),
            audience: "device-a".into(),
            not_before_unix: 10,
            expires_at_unix: 100,
            budget: ResourceBudget {
                max_calls: 10,
                max_bytes: 10_000,
            },
            authorization_reference: "approval-42".into(),
        }
    }

    fn request<'a>(grant: &'a CapabilityGrant) -> AccessRequest<'a> {
        AccessRequest {
            grant_id: grant.grant_id(),
            principal_id: "agent-parent",
            object_type: "mail_draft",
            object_id: "drafts/123",
            operation: Operation::Read,
            purpose: "prepare-user-approved-draft",
            audience: "device-a",
            now_unix: 20,
            bytes: 100,
        }
    }

    #[test]
    fn exact_principal_audience_purpose_object_and_operation_are_required() {
        let mut authority = CapabilityAuthority::new();
        let grant = authority.issue_root(root_request(), 1, &approve()).unwrap();
        assert_eq!(verify_access(&mut authority, request(&grant)), Ok(()));
        let mut bad = request(&grant);
        bad.principal_id = "other-agent";
        assert_eq!(
            verify_access(&mut authority, bad),
            Err(Denial::WrongPrincipal)
        );
        let mut bad = request(&grant);
        bad.audience = "other-device";
        assert_eq!(
            verify_access(&mut authority, bad),
            Err(Denial::WrongAudience)
        );
        let mut bad = request(&grant);
        bad.object_id = "contacts/123";
        assert_eq!(verify_access(&mut authority, bad), Err(Denial::WrongObject));
        let mut bad = request(&grant);
        bad.operation = Operation::Delete;
        assert_eq!(
            verify_access(&mut authority, bad),
            Err(Denial::WrongOperation)
        );
    }

    #[test]
    fn child_grant_can_only_attenuate_scope_operations_and_budget() {
        let mut authority = CapabilityAuthority::new();
        let parent = authority.issue_root(root_request(), 1, &approve()).unwrap();
        let child = authority
            .attenuate(
                parent.grant_id(),
                ChildGrantRequest {
                    subject_id: "agent-child".to_owned(),
                    audience: "device-a".to_owned(),
                    data_class: DataClass::Personal,
                    object_scope: ObjectScope::Exact {
                        object_id: "drafts/123".into(),
                    },
                    operations: vec![Operation::Read],
                    not_before_unix: 20,
                    expires_at_unix: 80,
                    budget: ResourceBudget {
                        max_calls: 3,
                        max_bytes: 500,
                    },
                },
                20,
            )
            .unwrap();
        let mut child_req = request(&child);
        child_req.principal_id = "agent-child";
        child_req.object_id = "drafts/123";
        child_req.now_unix = 30;
        assert_eq!(verify_access(&mut authority, child_req), Ok(()));
        assert_eq!(
            authority.attenuate(
                parent.grant_id(),
                ChildGrantRequest {
                    subject_id: "agent-evil".to_owned(),
                    audience: "device-a".to_owned(),
                    data_class: DataClass::Personal,
                    object_scope: ObjectScope::Prefix {
                        namespace: "drafts/".into()
                    },
                    operations: vec![Operation::Delete],
                    not_before_unix: 20,
                    expires_at_unix: 80,
                    budget: ResourceBudget {
                        max_calls: 1,
                        max_bytes: 100
                    }
                },
                20
            ),
            Err(AuthorityError::NotAnAttenuation)
        );
    }

    #[test]
    fn parent_revocation_cascades_to_child_and_owner_epoch_revokes_all() {
        let mut authority = CapabilityAuthority::new();
        let parent = authority.issue_root(root_request(), 1, &approve()).unwrap();
        let child = authority
            .attenuate(
                parent.grant_id(),
                ChildGrantRequest {
                    subject_id: "agent-child".to_owned(),
                    audience: "device-a".to_owned(),
                    data_class: DataClass::Personal,
                    object_scope: ObjectScope::Exact {
                        object_id: "drafts/123".into(),
                    },
                    operations: vec![Operation::Read],
                    not_before_unix: 20,
                    expires_at_unix: 80,
                    budget: ResourceBudget {
                        max_calls: 2,
                        max_bytes: 200,
                    },
                },
                20,
            )
            .unwrap();
        authority.revoke_grant(parent.grant_id()).unwrap();
        let mut child_req = request(&child);
        child_req.principal_id = "agent-child";
        assert_eq!(
            verify_access(&mut authority, child_req),
            Err(Denial::InvalidLineage)
        );
        authority.revoke_owner("owner-a").unwrap();
        assert_eq!(
            verify_access(&mut authority, request(&parent)),
            Err(Denial::Revoked)
        );
    }

    #[test]
    fn parent_budget_is_reserved_for_delegated_work() {
        let mut authority = CapabilityAuthority::new();
        let parent = authority.issue_root(root_request(), 1, &approve()).unwrap();
        authority
            .attenuate(
                parent.grant_id(),
                ChildGrantRequest {
                    subject_id: "agent-child".to_owned(),
                    audience: "device-a".to_owned(),
                    data_class: DataClass::Personal,
                    object_scope: ObjectScope::Exact {
                        object_id: "drafts/123".into(),
                    },
                    operations: vec![Operation::Read],
                    not_before_unix: 20,
                    expires_at_unix: 80,
                    budget: ResourceBudget {
                        max_calls: 8,
                        max_bytes: 8_000,
                    },
                },
                20,
            )
            .unwrap();
        let mut parent_req = request(&parent);
        assert_eq!(verify_access(&mut authority, parent_req.clone()), Ok(()));
        parent_req.bytes = 3_000;
        assert_eq!(
            verify_access(&mut authority, parent_req),
            Err(Denial::BudgetExceeded)
        );
    }
    #[test]
    fn child_spend_is_charged_to_parent_when_child_is_revoked() {
        let mut authority = CapabilityAuthority::new();
        let parent = authority.issue_root(root_request(), 1, &approve()).unwrap();
        let child = authority
            .attenuate(
                parent.grant_id(),
                ChildGrantRequest {
                    subject_id: "agent-child".to_owned(),
                    audience: "device-a".to_owned(),
                    data_class: DataClass::Personal,
                    object_scope: ObjectScope::Exact {
                        object_id: "drafts/123".into(),
                    },
                    operations: vec![Operation::Read],
                    not_before_unix: 20,
                    expires_at_unix: 80,
                    budget: ResourceBudget {
                        max_calls: 8,
                        max_bytes: 8_000,
                    },
                },
                20,
            )
            .unwrap();
        let mut child_req = request(&child);
        child_req.principal_id = "agent-child";
        for _ in 0..3 {
            verify_access(&mut authority, child_req.clone()).unwrap();
        }
        authority.revoke_grant(child.grant_id()).unwrap();

        let parent_req = request(&parent);
        for _ in 0..7 {
            verify_access(&mut authority, parent_req.clone()).unwrap();
        }
        assert_eq!(
            verify_access(&mut authority, parent_req),
            Err(Denial::BudgetExceeded)
        );
    }

    #[test]
    fn revoking_parent_recursively_settles_nested_child_usage() {
        let mut authority = CapabilityAuthority::new();
        let root = authority.issue_root(root_request(), 1, &approve()).unwrap();
        let child = authority
            .attenuate(
                root.grant_id(),
                ChildGrantRequest {
                    subject_id: "agent-child".to_owned(),
                    audience: "device-a".to_owned(),
                    data_class: DataClass::Personal,
                    object_scope: ObjectScope::Prefix {
                        namespace: "drafts/".into(),
                    },
                    operations: vec![Operation::Read],
                    not_before_unix: 20,
                    expires_at_unix: 80,
                    budget: ResourceBudget {
                        max_calls: 8,
                        max_bytes: 8_000,
                    },
                },
                20,
            )
            .unwrap();
        let grandchild = authority
            .attenuate(
                child.grant_id(),
                ChildGrantRequest {
                    subject_id: "agent-grandchild".to_owned(),
                    audience: "device-a".to_owned(),
                    data_class: DataClass::Personal,
                    object_scope: ObjectScope::Exact {
                        object_id: "drafts/123".into(),
                    },
                    operations: vec![Operation::Read],
                    not_before_unix: 30,
                    expires_at_unix: 70,
                    budget: ResourceBudget {
                        max_calls: 4,
                        max_bytes: 4_000,
                    },
                },
                30,
            )
            .unwrap();
        let mut grandchild_req = request(&grandchild);
        grandchild_req.principal_id = "agent-grandchild";
        grandchild_req.now_unix = 30;
        for _ in 0..2 {
            verify_access(&mut authority, grandchild_req.clone()).unwrap();
        }
        authority.revoke_grant(root.grant_id()).unwrap();
        let root_req = request(&root);
        // Revoked roots cannot use any remaining budget.
        assert_eq!(
            verify_access(&mut authority, root_req.clone()),
            Err(Denial::InvalidLineage)
        );
        assert_eq!(
            verify_access(&mut authority, request(&child)),
            Err(Denial::InvalidLineage)
        );
    }

    #[test]
    fn expired_child_releases_only_unused_budget() {
        let mut authority = CapabilityAuthority::new();
        let parent = authority.issue_root(root_request(), 1, &approve()).unwrap();
        let child = authority
            .attenuate(
                parent.grant_id(),
                ChildGrantRequest {
                    subject_id: "agent-child".to_owned(),
                    audience: "device-a".to_owned(),
                    data_class: DataClass::Personal,
                    object_scope: ObjectScope::Exact {
                        object_id: "drafts/123".into(),
                    },
                    operations: vec![Operation::Read],
                    not_before_unix: 20,
                    expires_at_unix: 30,
                    budget: ResourceBudget {
                        max_calls: 4,
                        max_bytes: 4_000,
                    },
                },
                20,
            )
            .unwrap();
        let mut child_req = request(&child);
        child_req.principal_id = "agent-child";
        verify_access(&mut authority, child_req).unwrap();
        assert_eq!(authority.expire_grants(30).unwrap(), 1);
        let parent_req = request(&parent);
        for _ in 0..9 {
            verify_access(&mut authority, parent_req.clone()).unwrap();
        }
        assert_eq!(
            verify_access(&mut authority, parent_req),
            Err(Denial::BudgetExceeded)
        );
    }

    #[test]
    fn root_grant_requires_a_verified_authorization_record() {
        let mut authority = CapabilityAuthority::new();
        assert_eq!(
            authority.issue_root(root_request(), 1, &TestApprovalVerifier { accepts: false }),
            Err(AuthorityError::AuthorizationNotVerified),
        );
    }

    #[test]
    fn revocation_epoch_overflow_fails_closed() {
        let mut authority = CapabilityAuthority::new();
        authority.owner_epochs.insert("owner-a".into(), u64::MAX);
        assert_eq!(
            authority.revoke_owner("owner-a"),
            Err(AuthorityError::RevocationEpochExhausted)
        );
    }

    #[test]
    fn child_byte_spend_is_charged_to_parent_when_reservation_is_released() {
        let mut authority = CapabilityAuthority::new();
        let parent = authority.issue_root(root_request(), 1, &approve()).unwrap();
        let child = authority
            .attenuate(
                parent.grant_id(),
                ChildGrantRequest {
                    subject_id: "agent-child".to_owned(),
                    audience: "device-a".to_owned(),
                    data_class: DataClass::Personal,
                    object_scope: ObjectScope::Exact {
                        object_id: "drafts/123".into(),
                    },
                    operations: vec![Operation::Read],
                    not_before_unix: 20,
                    expires_at_unix: 80,
                    budget: ResourceBudget {
                        max_calls: 8,
                        max_bytes: 8_000,
                    },
                },
                20,
            )
            .unwrap();
        let mut child_req = request(&child);
        child_req.principal_id = "agent-child";
        child_req.bytes = 3_000;
        verify_access(&mut authority, child_req).unwrap();
        authority.revoke_grant(child.grant_id()).unwrap();

        let mut parent_req = request(&parent);
        parent_req.bytes = 1_000;
        for _ in 0..7 {
            verify_access(&mut authority, parent_req.clone()).unwrap();
        }
        assert_eq!(
            verify_access(&mut authority, parent_req),
            Err(Denial::BudgetExceeded)
        );
    }

    #[test]
    fn child_cannot_raise_data_class_and_access_uses_trusted_classification() {
        let mut authority = CapabilityAuthority::new();
        let parent = authority.issue_root(root_request(), 1, &approve()).unwrap();
        assert_eq!(
            authority.attenuate(
                parent.grant_id(),
                ChildGrantRequest {
                    subject_id: "agent-child".to_owned(),
                    audience: "device-a".to_owned(),
                    data_class: DataClass::Sensitive,
                    object_scope: ObjectScope::Exact {
                        object_id: "drafts/123".into()
                    },
                    operations: vec![Operation::Read],
                    not_before_unix: 20,
                    expires_at_unix: 80,
                    budget: ResourceBudget {
                        max_calls: 2,
                        max_bytes: 200
                    }
                },
                20
            ),
            Err(AuthorityError::NotAnAttenuation)
        );

        let request = request(&parent);
        assert_eq!(
            authority.authorize(
                request.clone(),
                &TestClassificationResolver {
                    class: Some(DataClass::Sensitive)
                }
            ),
            Err(Denial::DataClassExceeded)
        );
        assert_eq!(
            authority.authorize(request, &TestClassificationResolver { class: None }),
            Err(Denial::UnknownObject)
        );
    }

    #[test]
    fn sqlite_authority_persists_grants_spend_and_revocation_across_reopen() {
        let mut random = [0_u8; 8];
        getrandom::getrandom(&mut random).unwrap();
        let suffix = random
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        let path = std::env::temp_dir().join(format!("orbi-authority-{suffix}.sqlite"));
        let parent_id;
        let child_id;
        {
            let mut store = SqliteCapabilityAuthority::open(&path).unwrap();
            let parent = store.issue_root(root_request(), 1, &approve()).unwrap();
            parent_id = parent.grant_id().to_owned();
            let child = store
                .attenuate(
                    parent.grant_id(),
                    ChildGrantRequest {
                        subject_id: "agent-child".to_owned(),
                        audience: "device-a".to_owned(),
                        data_class: DataClass::Personal,
                        object_scope: ObjectScope::Exact {
                            object_id: "drafts/123".into(),
                        },
                        operations: vec![Operation::Read],
                        not_before_unix: 20,
                        expires_at_unix: 80,
                        budget: ResourceBudget {
                            max_calls: 3,
                            max_bytes: 300,
                        },
                    },
                    20,
                )
                .unwrap();
            child_id = child.grant_id().to_owned();
            let mut child_request = request(&child);
            child_request.principal_id = "agent-child";
            store
                .authorize(
                    child_request,
                    &TestClassificationResolver {
                        class: Some(DataClass::Personal),
                    },
                )
                .unwrap();
            assert_eq!(store.grant_is_revoked(&child_id).unwrap(), Some(false));
        }
        {
            let mut store = SqliteCapabilityAuthority::open(&path).unwrap();
            assert_eq!(store.grant_is_revoked(&child_id).unwrap(), Some(false));
            store.revoke_grant(&child_id).unwrap();
            assert_eq!(store.grant_is_revoked(&child_id).unwrap(), Some(true));
            let parent_used = store
                .connection
                .query_row(
                    "SELECT used_calls FROM capability_grants WHERE grant_id=?1",
                    params![parent_id],
                    |row| row.get::<_, i64>(0),
                )
                .unwrap();
            assert_eq!(parent_used, 1);
        }
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn sqlite_owner_epoch_revocation_survives_restart() {
        let mut random = [0_u8; 8];
        getrandom::getrandom(&mut random).unwrap();
        let suffix = random
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        let path = std::env::temp_dir().join(format!("orbi-owner-epoch-{suffix}.sqlite"));
        let grant_id;
        {
            let mut store = SqliteCapabilityAuthority::open(&path).unwrap();
            let grant = store.issue_root(root_request(), 1, &approve()).unwrap();
            grant_id = grant.grant_id().to_owned();
            store.revoke_owner("owner-a").unwrap();
            assert_eq!(store.grant_is_revoked(&grant_id).unwrap(), Some(true));
        }
        {
            let store = SqliteCapabilityAuthority::open(&path).unwrap();
            assert_eq!(store.grant_is_revoked(&grant_id).unwrap(), Some(true));
        }
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn owner_scoped_revocation_rejects_mismatched_owner() {
        let mut authority = CapabilityAuthority::new();
        let grant = authority.issue_root(root_request(), 1, &approve()).unwrap();
        assert_eq!(
            authority.revoke_grant_for_owner("other-owner", grant.grant_id()),
            Err(AuthorityError::WrongOwner)
        );
        assert_eq!(verify_access(&mut authority, request(&grant)), Ok(()));
    }

    #[test]
    fn separate_sqlite_connections_cannot_double_spend_call_budget() {
        let mut random = [0_u8; 8];
        getrandom::getrandom(&mut random).unwrap();
        let suffix = random
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        let path = std::env::temp_dir().join(format!("orbi-budget-race-{suffix}.sqlite"));
        let mut first = SqliteCapabilityAuthority::open(&path).unwrap();
        let grant = first
            .issue_root(
                GrantRequest {
                    budget: ResourceBudget {
                        max_calls: 1,
                        max_bytes: 1000,
                    },
                    ..root_request()
                },
                1,
                &approve(),
            )
            .unwrap();
        let mut second = SqliteCapabilityAuthority::open(&path).unwrap();
        let access = request(&grant);
        let resolver = TestClassificationResolver {
            class: Some(DataClass::Personal),
        };
        assert_eq!(first.authorize(access.clone(), &resolver), Ok(()));
        assert_eq!(
            second.authorize(access, &resolver),
            Err(Denial::BudgetExceeded)
        );
        drop(second);
        drop(first);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn search_operation_round_trips_through_persistent_encoding() {
        assert_eq!(operation_name(Operation::Search), "search");
        assert_eq!(parse_operation("search"), Ok(Operation::Search));
        assert_eq!(
            parse_operations("read,search,write").unwrap(),
            vec![Operation::Read, Operation::Search, Operation::Write]
        );
    }
}
