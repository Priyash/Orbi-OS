//! Capability-gated, per-agent execution harness contract.
//!
//! This crate deliberately does not spawn host processes or resolve filesystem
//! paths itself. A target backend must implement the sandbox using the OS'
//! isolation primitives (seL4 protection domains, or an equivalent development
//! sandbox). The broker supplies bounded, validated requests and requires an
//! authorization decision before every operation.
#![forbid(unsafe_code)]

use orbi_capability::{
    AccessRequest, Denial, ObjectClassificationResolver, Operation, SqliteCapabilityAuthority,
};
use orbi_types::DataClass;

pub const MAX_PATH_BYTES: usize = 1024;
pub const MAX_QUERY_BYTES: usize = 4096;
pub const MAX_ARGUMENTS: usize = 128;
pub const MAX_ARGUMENT_BYTES: usize = 16 * 1024;
pub const MAX_STDIN_BYTES: usize = 1024 * 1024;
pub const MAX_OUTPUT_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_SEARCH_RESULTS: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileAccess {
    ReadOnly,
    ReadWrite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkAccess {
    Denied,
    ApprovedEgressOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutableKind {
    Bash,
    PosixSh,
    Python3,
    Rustc,
    Cargo,
    Git,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutableGrant {
    pub kind: ExecutableKind,
    /// Stable image/manifest identifier. It is not a caller-supplied path.
    pub image_id: String,
    pub max_runtime_ms: u64,
    pub max_output_bytes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HarnessProfile {
    pub profile_id: String,
    pub task_id: String,
    pub worker_id: String,
    pub workspace_id: String,
    pub data_class_ceiling: DataClass,
    pub file_access: FileAccess,
    pub network_access: NetworkAccess,
    pub max_read_bytes: u64,
    pub max_write_bytes: u64,
    pub max_total_output_bytes: usize,
    pub max_search_results: usize,
    pub executables: Vec<ExecutableGrant>,
    pub expires_at_unix: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HarnessAction {
    ReadFile {
        relative_path: String,
        max_bytes: usize,
    },
    WriteFile {
        relative_path: String,
        content: Vec<u8>,
        create_only: bool,
    },
    SearchFiles {
        relative_directory: String,
        query: String,
        max_results: usize,
    },
    Execute {
        executable: ExecutableKind,
        args: Vec<String>,
        stdin: Vec<u8>,
        timeout_ms: u64,
        max_output_bytes: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HarnessRequest {
    pub request_id: String,
    pub task_id: String,
    pub worker_id: String,
    pub grant_id: String,
    pub principal_id: String,
    pub audience: String,
    pub purpose: String,
    pub workspace_id: String,
    /// Untrusted legacy timestamp retained for wire compatibility. The harness ignores it.
    pub now_unix: u64,
    pub action: HarnessAction,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HarnessResult {
    Bytes(Vec<u8>),
    SearchResults(Vec<SearchHit>),
    Process(ProcessResult),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    pub relative_path: String,
    pub line_number: u32,
    pub preview: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessResult {
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub truncated: bool,
    pub runtime_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequiredOperation {
    Read,
    Write,
    Search,
    Execute,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthorizationQuery<'a> {
    pub grant_id: &'a str,
    pub principal_id: &'a str,
    pub object_type: &'a str,
    pub object_id: &'a str,
    pub operation: RequiredOperation,
    pub purpose: &'a str,
    pub audience: &'a str,
    pub now_unix: u64,
    pub bytes: u64,
    pub data_class_ceiling: DataClass,
}

/// Verifies a supervisor-signed harness profile. The model/worker must never
/// be allowed to author its own executable allowlist, quotas or workspace scope.
pub trait HarnessProfileVerifier {
    fn verify_profile(&self, profile: &HarnessProfile) -> bool;
}

/// Signature envelope attached by the trusted supervisor when it issues a
/// worker profile. `key_id` is resolved against the platform trust store;
/// it is not itself a trust assertion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedHarnessProfile {
    pub profile: HarnessProfile,
    pub key_id: String,
    pub issued_at_unix: u64,
    pub signature: [u8; 64],
}

/// The resolver must return only currently trusted, non-revoked supervisor
/// public keys. Implementations should source this from the platform keystore
/// / secure boot trust database, never from worker-controlled configuration.
pub trait TrustedProfileKeyResolver {
    fn resolve_profile_key(&self, key_id: &str) -> Option<[u8; 32]>;
}

/// Resolver backed by the platform keystore's public-key API. Revocation,
/// purpose and hardware protection are rechecked for every resolution.
pub struct KeystoreProfileKeyResolver<S> {
    service: orbi_keystore::DomainSeparatedKeyService<S>,
}

/// Supervisor-side signer. The opaque platform key handle never leaves the
/// keystore adapter and private key bytes are not available to the caller.
pub struct KeystoreProfileSigner<S> {
    service: orbi_keystore::DomainSeparatedKeyService<S>,
    handle: orbi_keystore::OpaqueKeyHandle,
}

impl<S: orbi_keystore::PlatformKeyStore> KeystoreProfileSigner<S> {
    pub fn new(
        service: orbi_keystore::DomainSeparatedKeyService<S>,
        handle: orbi_keystore::OpaqueKeyHandle,
    ) -> Result<Self, HarnessError> {
        if handle.purpose() != orbi_keystore::KeyPurpose::ExecutionProfile {
            return Err(HarnessError::ProfileNotVerified);
        }
        Ok(Self { service, handle })
    }

    pub fn sign_profile(
        &mut self,
        profile: HarnessProfile,
        key_id: &str,
        issued_at_unix: u64,
    ) -> Result<SignedHarnessProfile, HarnessError> {
        validate_profile(&profile)?;
        if self.handle.key_id() != key_id {
            return Err(HarnessError::ProfileNotVerified);
        }
        let payload = canonical_profile_message(&profile, key_id, issued_at_unix)?;
        let signature = self
            .service
            .sign(
                &self.handle,
                orbi_keystore::KeyPurpose::ExecutionProfile,
                &payload,
            )
            .map_err(|_| HarnessError::ProfileNotVerified)?;
        let signature: [u8; 64] = signature
            .try_into()
            .map_err(|_| HarnessError::ProfileNotVerified)?;
        Ok(SignedHarnessProfile {
            profile,
            key_id: key_id.to_owned(),
            issued_at_unix,
            signature,
        })
    }

    pub fn into_inner(
        self,
    ) -> (
        orbi_keystore::DomainSeparatedKeyService<S>,
        orbi_keystore::OpaqueKeyHandle,
    ) {
        (self.service, self.handle)
    }
}

impl<S: orbi_keystore::PlatformKeyStore> KeystoreProfileKeyResolver<S> {
    pub fn new(service: orbi_keystore::DomainSeparatedKeyService<S>) -> Self {
        Self { service }
    }
    pub fn into_inner(self) -> orbi_keystore::DomainSeparatedKeyService<S> {
        self.service
    }
}

impl<S: orbi_keystore::PlatformKeyStore> TrustedProfileKeyResolver
    for KeystoreProfileKeyResolver<S>
{
    fn resolve_profile_key(&self, key_id: &str) -> Option<[u8; 32]> {
        let bytes = self
            .service
            .public_key(key_id, orbi_keystore::KeyPurpose::ExecutionProfile)
            .ok()?;
        bytes.as_slice().try_into().ok()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrustedClockError {
    Unavailable,
}

/// Time source owned by the trusted supervisor/platform. Worker-supplied
/// timestamps are never accepted for expiry or capability authorization.
pub trait TrustedClock {
    fn now_unix(&self) -> Result<u64, TrustedClockError>;
}

pub struct Ed25519HarnessProfileVerifier<R> {
    keys: R,
    max_profile_lifetime_seconds: u64,
}

impl<R: TrustedProfileKeyResolver> Ed25519HarnessProfileVerifier<R> {
    pub fn new(keys: R, max_profile_lifetime_seconds: u64) -> Self {
        Self {
            keys,
            max_profile_lifetime_seconds,
        }
    }

    pub fn verify_signed(&self, signed: &SignedHarnessProfile, now_unix: u64) -> bool {
        use ed25519_dalek::{Signature, Verifier, VerifyingKey};
        if !valid_identifier(&signed.key_id)
            || signed.issued_at_unix == 0
            || signed.issued_at_unix > now_unix
            || signed.profile.expires_at_unix <= now_unix
            || signed
                .profile
                .expires_at_unix
                .saturating_sub(signed.issued_at_unix)
                > self.max_profile_lifetime_seconds
        {
            return false;
        }
        let Some(key_bytes) = self.keys.resolve_profile_key(&signed.key_id) else {
            return false;
        };
        let Ok(key) = VerifyingKey::from_bytes(&key_bytes) else {
            return false;
        };
        let signature = Signature::from_bytes(&signed.signature);
        let Ok(payload) =
            canonical_profile_message(&signed.profile, &signed.key_id, signed.issued_at_unix)
        else {
            return false;
        };
        let Ok(message) =
            orbi_keystore::domain_message(orbi_keystore::KeyPurpose::ExecutionProfile, &payload)
        else {
            return false;
        };
        key.verify(&message, &signature).is_ok()
    }
}

impl<R: TrustedProfileKeyResolver> HarnessProfileVerifier for Ed25519HarnessProfileVerifier<R> {
    fn verify_profile(&self, profile: &HarnessProfile) -> bool {
        // Unsigned profiles are never accepted. Callers must use verify_signed
        // and construct the harness only after signature validation.
        let _ = profile;
        false
    }
}

fn canonical_profile_message(
    profile: &HarnessProfile,
    key_id: &str,
    issued_at_unix: u64,
) -> Result<Vec<u8>, HarnessError> {
    validate_profile(profile)?;
    if !valid_identifier(key_id) || issued_at_unix == 0 {
        return Err(HarnessError::InvalidProfile);
    }
    let mut out = Vec::with_capacity(1024);
    out.extend_from_slice(b"ORBI-EXECUTION-PROFILE-V1\0");
    put_string(&mut out, key_id)?;
    out.extend_from_slice(&issued_at_unix.to_le_bytes());
    put_string(&mut out, &profile.profile_id)?;
    put_string(&mut out, &profile.task_id)?;
    put_string(&mut out, &profile.worker_id)?;
    put_string(&mut out, &profile.workspace_id)?;
    out.push(data_class_rank(profile.data_class_ceiling));
    out.push(match profile.file_access {
        FileAccess::ReadOnly => 0,
        FileAccess::ReadWrite => 1,
    });
    out.push(match profile.network_access {
        NetworkAccess::Denied => 0,
        NetworkAccess::ApprovedEgressOnly => 1,
    });
    out.extend_from_slice(&profile.max_read_bytes.to_le_bytes());
    out.extend_from_slice(&profile.max_write_bytes.to_le_bytes());
    out.extend_from_slice(&(profile.max_total_output_bytes as u64).to_le_bytes());
    out.extend_from_slice(&(profile.max_search_results as u64).to_le_bytes());
    out.extend_from_slice(&profile.expires_at_unix.to_le_bytes());
    let mut executables = profile.executables.clone();
    executables.sort_by_key(|grant| (executable_code(grant.kind), grant.image_id.clone()));
    out.extend_from_slice(&(executables.len() as u32).to_le_bytes());
    for grant in executables {
        out.push(executable_code(grant.kind));
        put_string(&mut out, &grant.image_id)?;
        out.extend_from_slice(&grant.max_runtime_ms.to_le_bytes());
        out.extend_from_slice(&(grant.max_output_bytes as u64).to_le_bytes());
    }
    Ok(out)
}

fn put_string(out: &mut Vec<u8>, value: &str) -> Result<(), HarnessError> {
    if value.len() > u16::MAX as usize {
        return Err(HarnessError::InvalidProfile);
    }
    out.extend_from_slice(&(value.len() as u16).to_le_bytes());
    out.extend_from_slice(value.as_bytes());
    Ok(())
}

fn executable_code(kind: ExecutableKind) -> u8 {
    match kind {
        ExecutableKind::Bash => 1,
        ExecutableKind::PosixSh => 2,
        ExecutableKind::Python3 => 3,
        ExecutableKind::Rustc => 4,
        ExecutableKind::Cargo => 5,
        ExecutableKind::Git => 6,
    }
}

pub trait ExecutionAuthorizer {
    /// Implementations must check live grant state and atomically consume budget.
    fn authorize(&mut self, query: AuthorizationQuery<'_>) -> Result<(), AuthorizationFailure>;
}

/// Worker-side authorizer that crosses the Trust Authority IPC boundary.
/// The worker receives only this client, never the SQLite database or key handles.
pub struct IpcExecutionAuthorizer<T> {
    client: orbi_trust_client::TrustAuthorityClient<T>,
}

impl<T: orbi_trust_client::TrustTransport> IpcExecutionAuthorizer<T> {
    pub fn new(client: orbi_trust_client::TrustAuthorityClient<T>) -> Self {
        Self { client }
    }
    pub fn into_inner(self) -> orbi_trust_client::TrustAuthorityClient<T> {
        self.client
    }
}

impl<T: orbi_trust_client::TrustTransport> ExecutionAuthorizer for IpcExecutionAuthorizer<T> {
    fn authorize(&mut self, query: AuthorizationQuery<'_>) -> Result<(), AuthorizationFailure> {
        use orbi_trust_client::{AuthorizationRpc, Decision, OperationCode};
        let operation = match query.operation {
            RequiredOperation::Read => OperationCode::Read,
            RequiredOperation::Search => OperationCode::Search,
            RequiredOperation::Write => OperationCode::Write,
            RequiredOperation::Execute => OperationCode::Execute,
        };
        let request = AuthorizationRpc {
            grant_id: query.grant_id.to_owned(),
            principal_id: query.principal_id.to_owned(),
            object_type: query.object_type.to_owned(),
            object_id: query.object_id.to_owned(),
            operation,
            purpose: query.purpose.to_owned(),
            audience: query.audience.to_owned(),
            now_unix: query.now_unix,
            bytes: query.bytes,
            data_class_ceiling: query.data_class_ceiling,
        };
        match self.client.authorize(&request) {
            Ok(Decision::Allow { .. }) => Ok(()),
            Ok(Decision::Deny { .. }) => Err(AuthorizationFailure::Denied),
            Ok(Decision::Unavailable) | Err(_) => Err(AuthorizationFailure::Unavailable),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthorizationFailure {
    Denied,
    Unavailable,
}

/// Production-facing adapter from the execution harness to the durable
/// capability authority. It re-resolves resource classification on every
/// operation and consumes the grant budget inside the authority transaction.
pub struct CapabilityBroker<R> {
    authority: SqliteCapabilityAuthority,
    resolver: R,
}

impl<R: ObjectClassificationResolver> CapabilityBroker<R> {
    pub fn new(authority: SqliteCapabilityAuthority, resolver: R) -> Self {
        Self {
            authority,
            resolver,
        }
    }

    pub fn into_parts(self) -> (SqliteCapabilityAuthority, R) {
        (self.authority, self.resolver)
    }
}

impl<R: ObjectClassificationResolver> ExecutionAuthorizer for CapabilityBroker<R> {
    fn authorize(&mut self, query: AuthorizationQuery<'_>) -> Result<(), AuthorizationFailure> {
        let operation = match query.operation {
            RequiredOperation::Read => Operation::Read,
            RequiredOperation::Search => Operation::Search,
            RequiredOperation::Write => Operation::Write,
            RequiredOperation::Execute => Operation::Execute,
        };
        let actual_class = self
            .resolver
            .resolve_data_class(query.object_type, query.object_id)
            .ok_or(AuthorizationFailure::Denied)?;
        if data_class_rank(actual_class) > data_class_rank(query.data_class_ceiling) {
            return Err(AuthorizationFailure::Denied);
        }
        self.authority
            .authorize(
                AccessRequest {
                    grant_id: query.grant_id,
                    principal_id: query.principal_id,
                    object_type: query.object_type,
                    object_id: query.object_id,
                    operation,
                    purpose: query.purpose,
                    audience: query.audience,
                    now_unix: query.now_unix,
                    bytes: query.bytes,
                },
                &self.resolver,
            )
            .map_err(|denial| match denial {
                Denial::AuthorityUnavailable => AuthorizationFailure::Unavailable,
                _ => AuthorizationFailure::Denied,
            })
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackendError {
    Unavailable,
    SandboxViolation,
    ResourceLimit,
    IoFailure,
    ProcessFailure,
}

pub trait SandboxBackend {
    /// `workspace_id` resolves to an already-open, broker-owned workspace handle.
    /// The backend must never concatenate relative_path onto an untrusted root.
    fn read_file(
        &mut self,
        workspace_id: &str,
        relative_path: &str,
        max_bytes: usize,
    ) -> Result<Vec<u8>, BackendError>;
    fn write_file(
        &mut self,
        workspace_id: &str,
        relative_path: &str,
        content: &[u8],
        create_only: bool,
    ) -> Result<(), BackendError>;
    fn search_files(
        &mut self,
        workspace_id: &str,
        relative_directory: &str,
        query: &str,
        max_results: usize,
    ) -> Result<Vec<SearchHit>, BackendError>;
    /// The backend resolves `ExecutableKind` through a signed image manifest,
    /// launches without a host shell, and applies OS-level CPU/memory/PID/FS/network
    /// limits. Arguments remain argv elements; they are never concatenated.
    fn execute(
        &mut self,
        workspace_id: &str,
        image_id: &str,
        args: &[String],
        stdin: &[u8],
        timeout_ms: u64,
        max_output_bytes: usize,
    ) -> Result<ProcessResult, BackendError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HarnessError {
    InvalidProfile,
    ProfileNotVerified,
    InvalidRequest,
    ExpiredProfile,
    TaskMismatch,
    WorkerMismatch,
    WorkspaceMismatch,
    DataClassExceeded,
    FileAccessDenied,
    NetworkDenied,
    ExecutableNotAllowed,
    ResourceLimit,
    AuthorizationDenied,
    AuthorizationUnavailable,
    ClockUnavailable,
    Backend(BackendError),
}

pub struct ExecutionHarness<A, B, C> {
    profile: HarnessProfile,
    authorizer: A,
    backend: B,
    clock: C,
}

impl<A: ExecutionAuthorizer, B: SandboxBackend, C: TrustedClock> ExecutionHarness<A, B, C> {
    #[cfg(test)]
    fn new<V: HarnessProfileVerifier>(
        profile: HarnessProfile,
        verifier: &V,
        authorizer: A,
        backend: B,
        clock: C,
    ) -> Result<Self, HarnessError> {
        validate_profile(&profile)?;
        if !verifier.verify_profile(&profile) {
            return Err(HarnessError::ProfileNotVerified);
        }
        Ok(Self {
            profile,
            authorizer,
            backend,
            clock,
        })
    }

    /// Construct from a supervisor-signed profile. The signature binds every
    /// executable, quota, identity, data-class and workspace field.
    pub fn new_signed<R: TrustedProfileKeyResolver>(
        signed: SignedHarnessProfile,
        verifier: &Ed25519HarnessProfileVerifier<R>,
        authorizer: A,
        backend: B,
        clock: C,
    ) -> Result<Self, HarnessError> {
        validate_profile(&signed.profile)?;
        let verification_now = clock
            .now_unix()
            .map_err(|_| HarnessError::ClockUnavailable)?;
        if !verifier.verify_signed(&signed, verification_now) {
            return Err(HarnessError::ProfileNotVerified);
        }
        Ok(Self {
            profile: signed.profile,
            authorizer,
            backend,
            clock,
        })
    }

    pub fn execute(&mut self, request: HarnessRequest) -> Result<HarnessResult, HarnessError> {
        let trusted_now = self
            .clock
            .now_unix()
            .map_err(|_| HarnessError::ClockUnavailable)?;
        self.validate_request(&request, trusted_now)?;
        match &request.action {
            HarnessAction::ReadFile {
                relative_path,
                max_bytes,
            } => {
                validate_relative_path(relative_path)?;
                if *max_bytes == 0 || *max_bytes as u64 > self.profile.max_read_bytes {
                    return Err(HarnessError::ResourceLimit);
                }
                self.authorize(
                    &request,
                    trusted_now,
                    RequiredOperation::Read,
                    &workspace_object(&request.workspace_id, relative_path),
                    *max_bytes as u64,
                )?;
                let bytes = self
                    .backend
                    .read_file(&request.workspace_id, relative_path, *max_bytes)
                    .map_err(HarnessError::Backend)?;
                if bytes.len() > *max_bytes {
                    return Err(HarnessError::Backend(BackendError::ResourceLimit));
                }
                Ok(HarnessResult::Bytes(bytes))
            }
            HarnessAction::WriteFile {
                relative_path,
                content,
                create_only,
            } => {
                validate_relative_path(relative_path)?;
                if self.profile.file_access != FileAccess::ReadWrite {
                    return Err(HarnessError::FileAccessDenied);
                }
                if content.is_empty() || content.len() as u64 > self.profile.max_write_bytes {
                    return Err(HarnessError::ResourceLimit);
                }
                self.authorize(
                    &request,
                    trusted_now,
                    RequiredOperation::Write,
                    &workspace_object(&request.workspace_id, relative_path),
                    content.len() as u64,
                )?;
                self.backend
                    .write_file(&request.workspace_id, relative_path, content, *create_only)
                    .map_err(HarnessError::Backend)?;
                Ok(HarnessResult::Bytes(Vec::new()))
            }
            HarnessAction::SearchFiles {
                relative_directory,
                query,
                max_results,
            } => {
                validate_relative_path(relative_directory)?;
                if query.trim().is_empty()
                    || query.len() > MAX_QUERY_BYTES
                    || *max_results == 0
                    || *max_results > self.profile.max_search_results
                    || *max_results > MAX_SEARCH_RESULTS
                {
                    return Err(HarnessError::ResourceLimit);
                }
                self.authorize(
                    &request,
                    trusted_now,
                    RequiredOperation::Search,
                    &workspace_object(&request.workspace_id, relative_directory),
                    query.len() as u64,
                )?;
                let hits = self
                    .backend
                    .search_files(
                        &request.workspace_id,
                        relative_directory,
                        query,
                        *max_results,
                    )
                    .map_err(HarnessError::Backend)?;
                if hits.len() > *max_results {
                    return Err(HarnessError::Backend(BackendError::ResourceLimit));
                }
                for hit in &hits {
                    validate_relative_path(&hit.relative_path)?;
                }
                Ok(HarnessResult::SearchResults(hits))
            }
            HarnessAction::Execute {
                executable,
                args,
                stdin,
                timeout_ms,
                max_output_bytes,
            } => {
                let executable_grant = self
                    .profile
                    .executables
                    .iter()
                    .find(|grant| grant.kind == *executable)
                    .ok_or(HarnessError::ExecutableNotAllowed)?;
                if args.len() > MAX_ARGUMENTS
                    || args
                        .iter()
                        .any(|arg| arg.len() > MAX_ARGUMENT_BYTES || arg.contains('\0'))
                    || stdin.len() > MAX_STDIN_BYTES
                    || *timeout_ms == 0
                    || *timeout_ms > executable_grant.max_runtime_ms
                    || *max_output_bytes == 0
                    || *max_output_bytes > executable_grant.max_output_bytes
                    || *max_output_bytes > self.profile.max_total_output_bytes
                {
                    return Err(HarnessError::ResourceLimit);
                }
                let accounted_bytes = stdin
                    .len()
                    .checked_add(*max_output_bytes)
                    .ok_or(HarnessError::ResourceLimit)?;
                // Copy the immutable grant data before authorization mutably borrows self.
                // This also keeps the authorized image identity stable through execution.
                let image_id = executable_grant.image_id.clone();
                self.authorize(
                    &request,
                    trusted_now,
                    RequiredOperation::Execute,
                    &workspace_object(&request.workspace_id, "@process"),
                    accounted_bytes as u64,
                )?;
                let result = self
                    .backend
                    .execute(
                        &request.workspace_id,
                        &image_id,
                        args,
                        stdin,
                        *timeout_ms,
                        *max_output_bytes,
                    )
                    .map_err(HarnessError::Backend)?;
                if result.stdout.len().saturating_add(result.stderr.len()) > *max_output_bytes {
                    return Err(HarnessError::Backend(BackendError::ResourceLimit));
                }
                Ok(HarnessResult::Process(result))
            }
        }
    }

    fn validate_request(
        &self,
        request: &HarnessRequest,
        trusted_now: u64,
    ) -> Result<(), HarnessError> {
        if !valid_identifier(&request.request_id)
            || !valid_identifier(&request.task_id)
            || !valid_identifier(&request.worker_id)
            || !valid_identifier(&request.grant_id)
            || !valid_identifier(&request.principal_id)
            || !valid_identifier(&request.audience)
            || !valid_identifier(&request.workspace_id)
            || request.purpose.trim().is_empty()
            || request.purpose.len() > 256
            || request.purpose.chars().any(char::is_control)
        {
            return Err(HarnessError::InvalidRequest);
        }
        if request.task_id != self.profile.task_id {
            return Err(HarnessError::TaskMismatch);
        }
        if request.worker_id != self.profile.worker_id {
            return Err(HarnessError::WorkerMismatch);
        }
        if request.workspace_id != self.profile.workspace_id {
            return Err(HarnessError::WorkspaceMismatch);
        }
        if trusted_now >= self.profile.expires_at_unix {
            return Err(HarnessError::ExpiredProfile);
        }
        Ok(())
    }

    fn authorize(
        &mut self,
        request: &HarnessRequest,
        trusted_now: u64,
        operation: RequiredOperation,
        object_id: &str,
        bytes: u64,
    ) -> Result<(), HarnessError> {
        let query = AuthorizationQuery {
            grant_id: &request.grant_id,
            principal_id: &request.principal_id,
            object_type: "workspace",
            object_id,
            operation,
            purpose: &request.purpose,
            audience: &request.audience,
            now_unix: trusted_now,
            bytes,
            data_class_ceiling: self.profile.data_class_ceiling,
        };
        self.authorizer
            .authorize(query)
            .map_err(|failure| match failure {
                AuthorizationFailure::Denied => HarnessError::AuthorizationDenied,
                AuthorizationFailure::Unavailable => HarnessError::AuthorizationUnavailable,
            })
    }

    pub fn into_parts(self) -> (A, B) {
        (self.authorizer, self.backend)
    }
}

fn validate_profile(profile: &HarnessProfile) -> Result<(), HarnessError> {
    if !valid_identifier(&profile.profile_id)
        || !valid_identifier(&profile.task_id)
        || !valid_identifier(&profile.worker_id)
        || !valid_identifier(&profile.workspace_id)
        || profile.expires_at_unix == 0
        || profile.max_read_bytes == 0
        || profile.max_write_bytes == 0
        || profile.max_total_output_bytes == 0
        || profile.max_total_output_bytes > MAX_OUTPUT_BYTES
        || profile.max_search_results == 0
        || profile.max_search_results > MAX_SEARCH_RESULTS
        || profile.executables.len() > 16
        || profile.data_class_ceiling == DataClass::Restricted
        || profile.network_access != NetworkAccess::Denied
    {
        return Err(HarnessError::InvalidProfile);
    }
    let mut ids = Vec::new();
    for executable in &profile.executables {
        if !valid_identifier(&executable.image_id)
            || executable.max_runtime_ms == 0
            || executable.max_output_bytes == 0
            || executable.max_output_bytes > profile.max_total_output_bytes
            || ids.contains(&executable.kind)
        {
            return Err(HarnessError::InvalidProfile);
        }
        ids.push(executable.kind);
    }
    Ok(())
}

fn validate_relative_path(path: &str) -> Result<(), HarnessError> {
    if path.is_empty()
        || path.len() > MAX_PATH_BYTES
        || path.starts_with('/')
        || path.starts_with('\\')
        || path.contains('\\')
        || path.contains('\0')
        || path
            .split('/')
            .any(|segment| segment.is_empty() || segment == "." || segment == "..")
    {
        return Err(HarnessError::InvalidRequest);
    }
    Ok(())
}

fn workspace_object(workspace_id: &str, relative_path: &str) -> String {
    format!("{workspace_id}/{relative_path}")
}

fn valid_identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || "_-.:".contains(ch))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone)]
    struct TestClock(std::sync::Arc<std::sync::atomic::AtomicU64>);
    impl TestClock {
        fn at(now: u64) -> Self {
            Self(std::sync::Arc::new(std::sync::atomic::AtomicU64::new(now)))
        }
        fn set(&self, now: u64) {
            self.0.store(now, std::sync::atomic::Ordering::SeqCst);
        }
    }
    impl TrustedClock for TestClock {
        fn now_unix(&self) -> Result<u64, TrustedClockError> {
            Ok(self.0.load(std::sync::atomic::Ordering::SeqCst))
        }
    }

    struct AllowProfile;
    impl HarnessProfileVerifier for AllowProfile {
        fn verify_profile(&self, _profile: &HarnessProfile) -> bool {
            true
        }
    }

    #[derive(Default)]
    struct AllowAll {
        calls: Vec<(RequiredOperation, String, u64, u64)>,
    }
    impl ExecutionAuthorizer for AllowAll {
        fn authorize(&mut self, query: AuthorizationQuery<'_>) -> Result<(), AuthorizationFailure> {
            self.calls.push((
                query.operation,
                query.object_id.to_owned(),
                query.bytes,
                query.now_unix,
            ));
            Ok(())
        }
    }

    #[derive(Default)]
    struct FakeSandbox {
        writes: Vec<String>,
        executions: Vec<String>,
    }
    impl SandboxBackend for FakeSandbox {
        fn read_file(&mut self, _: &str, _: &str, _: usize) -> Result<Vec<u8>, BackendError> {
            Ok(b"read".to_vec())
        }
        fn write_file(
            &mut self,
            _: &str,
            path: &str,
            _: &[u8],
            _: bool,
        ) -> Result<(), BackendError> {
            self.writes.push(path.to_owned());
            Ok(())
        }
        fn search_files(
            &mut self,
            _: &str,
            _: &str,
            _: &str,
            _: usize,
        ) -> Result<Vec<SearchHit>, BackendError> {
            Ok(vec![SearchHit {
                relative_path: "src/main.rs".into(),
                line_number: 1,
                preview: "fn main".into(),
            }])
        }
        fn execute(
            &mut self,
            _: &str,
            image: &str,
            args: &[String],
            _: &[u8],
            _: u64,
            _: usize,
        ) -> Result<ProcessResult, BackendError> {
            self.executions.push(image.to_owned());
            Ok(ProcessResult {
                exit_code: Some(0),
                timed_out: false,
                stdout: args.join(" ").into_bytes(),
                stderr: vec![],
                truncated: false,
                runtime_ms: 1,
            })
        }
    }

    fn profile() -> HarnessProfile {
        HarnessProfile {
            profile_id: "profile-1".into(),
            task_id: "task-1".into(),
            worker_id: "worker-1".into(),
            workspace_id: "space-1".into(),
            data_class_ceiling: DataClass::Personal,
            file_access: FileAccess::ReadWrite,
            network_access: NetworkAccess::Denied,
            max_read_bytes: 64_000,
            max_write_bytes: 64_000,
            max_total_output_bytes: 16_000,
            max_search_results: 32,
            executables: vec![ExecutableGrant {
                kind: ExecutableKind::Bash,
                image_id: "orbi-bash-v1".into(),
                max_runtime_ms: 5_000,
                max_output_bytes: 8_000,
            }],
            expires_at_unix: 10_000,
        }
    }

    fn request(action: HarnessAction) -> HarnessRequest {
        HarnessRequest {
            request_id: "req-1".into(),
            task_id: "task-1".into(),
            worker_id: "worker-1".into(),
            grant_id: "grant-1".into(),
            principal_id: "agent-main".into(),
            audience: "worker-1".into(),
            purpose: "complete-user-task".into(),
            workspace_id: "space-1".into(),
            now_unix: 100,
            action,
        }
    }

    #[derive(Clone)]
    struct TestPlatformStore {
        descriptor: orbi_keystore::KeyDescriptor,
        signing: ed25519_dalek::SigningKey,
    }

    impl orbi_keystore::PlatformKeyStore for TestPlatformStore {
        fn create_or_load(
            &mut self,
            descriptor: &orbi_keystore::KeyDescriptor,
        ) -> Result<orbi_keystore::OpaqueKeyHandle, orbi_keystore::KeyStoreError> {
            if descriptor.key_id != self.descriptor.key_id
                || descriptor.purpose != self.descriptor.purpose
                || descriptor.protection != self.descriptor.protection
                || self.descriptor.revoked
            {
                return Err(orbi_keystore::KeyStoreError::WrongPurpose);
            }
            orbi_keystore::OpaqueKeyHandle::from_provider(
                descriptor.key_id.clone(),
                descriptor.purpose,
            )
        }

        fn sign(
            &mut self,
            handle: &orbi_keystore::OpaqueKeyHandle,
            message: &[u8],
        ) -> Result<Vec<u8>, orbi_keystore::KeyStoreError> {
            if handle.key_id() != self.descriptor.key_id || self.descriptor.revoked {
                return Err(orbi_keystore::KeyStoreError::KeyRevoked);
            }
            use ed25519_dalek::Signer;
            Ok(self.signing.sign(message).to_bytes().to_vec())
        }

        fn verify(
            &self,
            _handle: &orbi_keystore::OpaqueKeyHandle,
            message: &[u8],
            signature: &[u8],
        ) -> Result<bool, orbi_keystore::KeyStoreError> {
            use ed25519_dalek::Verifier;
            let sig: [u8; 64] = signature
                .try_into()
                .map_err(|_| orbi_keystore::KeyStoreError::VerificationFailure)?;
            Ok(self
                .signing
                .verifying_key()
                .verify(message, &ed25519_dalek::Signature::from_bytes(&sig))
                .is_ok())
        }

        fn public_key(&self, key_id: &str) -> Result<Vec<u8>, orbi_keystore::KeyStoreError> {
            if key_id != self.descriptor.key_id || self.descriptor.revoked {
                return Err(orbi_keystore::KeyStoreError::KeyNotFound);
            }
            Ok(self.signing.verifying_key().to_bytes().to_vec())
        }

        fn describe(
            &self,
            key_id: &str,
        ) -> Result<orbi_keystore::KeyDescriptor, orbi_keystore::KeyStoreError> {
            if key_id != self.descriptor.key_id {
                return Err(orbi_keystore::KeyStoreError::KeyNotFound);
            }
            Ok(self.descriptor.clone())
        }

        fn revoke(&mut self, key_id: &str) -> Result<(), orbi_keystore::KeyStoreError> {
            if key_id != self.descriptor.key_id {
                return Err(orbi_keystore::KeyStoreError::KeyNotFound);
            }
            self.descriptor.revoked = true;
            Ok(())
        }
    }

    struct TestProfileKeys([u8; 32]);
    impl TrustedProfileKeyResolver for TestProfileKeys {
        fn resolve_profile_key(&self, key_id: &str) -> Option<[u8; 32]> {
            if key_id == "supervisor-key-1" {
                Some(self.0)
            } else {
                None
            }
        }
    }

    #[test]
    fn signed_profile_verifies_and_any_policy_mutation_breaks_signature() {
        use ed25519_dalek::{Signer, SigningKey};
        let signing = SigningKey::from_bytes(&[7u8; 32]);
        let verifier = Ed25519HarnessProfileVerifier::new(
            TestProfileKeys(signing.verifying_key().to_bytes()),
            3600,
        );
        let mut p = profile();
        p.expires_at_unix = 2000;
        let key_id = "supervisor-key-1";
        let issued = 100;
        let payload = canonical_profile_message(&p, key_id, issued).unwrap();
        let message =
            orbi_keystore::domain_message(orbi_keystore::KeyPurpose::ExecutionProfile, &payload)
                .unwrap();
        let signature = signing.sign(&message).to_bytes();
        let signed = SignedHarnessProfile {
            profile: p.clone(),
            key_id: key_id.into(),
            issued_at_unix: issued,
            signature,
        };
        assert!(verifier.verify_signed(&signed, 200));
        let _harness = ExecutionHarness::new_signed(
            signed.clone(),
            &verifier,
            AllowAll::default(),
            FakeSandbox::default(),
            TestClock::at(200),
        )
        .expect("signed profile constructs harness");
        let mut tampered = signed.clone();
        tampered.profile.max_read_bytes += 1;
        assert!(!verifier.verify_signed(&tampered, 200));
        assert!(!verifier.verify_signed(&signed, 2001));
    }

    #[test]
    fn authorizer_receives_trusted_time_not_worker_timestamp() {
        let mut harness = ExecutionHarness::new(
            profile(),
            &AllowProfile,
            AllowAll::default(),
            FakeSandbox::default(),
            TestClock::at(100),
        )
        .unwrap();
        let mut req = request(HarnessAction::ReadFile {
            relative_path: "src/main.rs".into(),
            max_bytes: 100,
        });
        req.now_unix = 1;
        harness.execute(req).unwrap();
        let (auth, _) = harness.into_parts();
        assert_eq!(auth.calls[0].3, 100);
    }

    #[test]
    fn worker_timestamp_cannot_extend_expired_profile() {
        use ed25519_dalek::{Signer, SigningKey};
        let signing = SigningKey::from_bytes(&[8u8; 32]);
        let verifier = Ed25519HarnessProfileVerifier::new(
            TestProfileKeys(signing.verifying_key().to_bytes()),
            3600,
        );
        let mut p = profile();
        p.expires_at_unix = 200;
        let issued = 100;
        let key_id = "supervisor-key-1";
        let payload = canonical_profile_message(&p, key_id, issued).unwrap();
        let message =
            orbi_keystore::domain_message(orbi_keystore::KeyPurpose::ExecutionProfile, &payload)
                .unwrap();
        let signature = signing.sign(&message).to_bytes();
        let signed = SignedHarnessProfile {
            profile: p,
            key_id: key_id.into(),
            issued_at_unix: issued,
            signature,
        };
        let clock = TestClock::at(150);
        let mut harness = ExecutionHarness::new_signed(
            signed,
            &verifier,
            AllowAll::default(),
            FakeSandbox::default(),
            clock.clone(),
        )
        .unwrap();
        clock.set(201);
        let mut req = request(HarnessAction::ReadFile {
            relative_path: "src/main.rs".into(),
            max_bytes: 100,
        });
        req.now_unix = 1; // Worker attempts to roll back time.
        assert_eq!(harness.execute(req), Err(HarnessError::ExpiredProfile));
    }

    #[test]
    fn supervisor_profile_signing_uses_platform_keystore_and_revocable_public_key() {
        let signing = ed25519_dalek::SigningKey::from_bytes(&[11u8; 32]);
        let descriptor = orbi_keystore::KeyDescriptor {
            key_id: "orbi-supervisor-profile".into(),
            purpose: orbi_keystore::KeyPurpose::ExecutionProfile,
            protection: orbi_keystore::KeyProtection::HardwareBacked,
            created_at_unix: 1,
            revoked: false,
        };
        let provider = TestPlatformStore {
            descriptor: descriptor.clone(),
            signing: signing.clone(),
        };
        let mut signing_service = orbi_keystore::DomainSeparatedKeyService::new(provider.clone());
        let handle = signing_service.create_or_load(&descriptor).unwrap();
        let mut signer = KeystoreProfileSigner::new(signing_service, handle).unwrap();
        let mut p = profile();
        p.expires_at_unix = 2000;
        let signed = signer.sign_profile(p, &descriptor.key_id, 100).unwrap();

        let resolver_service = orbi_keystore::DomainSeparatedKeyService::new(provider.clone());
        let resolver = KeystoreProfileKeyResolver::new(resolver_service);
        let verifier = Ed25519HarnessProfileVerifier::new(resolver, 3600);
        assert!(verifier.verify_signed(&signed, 200));

        let mut revoked_provider = provider;
        use orbi_keystore::PlatformKeyStore;
        revoked_provider.revoke(&descriptor.key_id).unwrap();
        let revoked_resolver = KeystoreProfileKeyResolver::new(
            orbi_keystore::DomainSeparatedKeyService::new(revoked_provider),
        );
        let revoked_verifier = Ed25519HarnessProfileVerifier::new(revoked_resolver, 3600);
        assert!(!revoked_verifier.verify_signed(&signed, 200));
    }

    #[test]
    fn unsigned_profile_verifier_is_fail_closed() {
        let verifier = Ed25519HarnessProfileVerifier::new(TestProfileKeys([0u8; 32]), 3600);
        assert!(!verifier.verify_profile(&profile()));
    }

    #[test]
    fn read_write_search_and_shell_are_authorized_before_backend_use() {
        let mut harness = ExecutionHarness::new(
            profile(),
            &AllowProfile,
            AllowAll::default(),
            FakeSandbox::default(),
            TestClock::at(100),
        )
        .unwrap();
        assert_eq!(
            harness
                .execute(request(HarnessAction::ReadFile {
                    relative_path: "src/main.rs".into(),
                    max_bytes: 1024
                }))
                .unwrap(),
            HarnessResult::Bytes(b"read".to_vec())
        );
        harness
            .execute(request(HarnessAction::WriteFile {
                relative_path: "notes/out.txt".into(),
                content: b"ok".to_vec(),
                create_only: true,
            }))
            .unwrap();
        harness
            .execute(request(HarnessAction::SearchFiles {
                relative_directory: "src".into(),
                query: "main".into(),
                max_results: 4,
            }))
            .unwrap();
        harness
            .execute(request(HarnessAction::Execute {
                executable: ExecutableKind::Bash,
                args: vec!["-s".into()],
                stdin: b"echo safe".to_vec(),
                timeout_ms: 1000,
                max_output_bytes: 1000,
            }))
            .unwrap();
        let (auth, backend) = harness.into_parts();
        assert_eq!(auth.calls.len(), 4);
        assert_eq!(backend.writes, vec!["notes/out.txt"]);
        assert_eq!(backend.executions, vec!["orbi-bash-v1"]);
    }

    #[test]
    fn traversal_and_absolute_paths_are_rejected_before_authorization() {
        for path in [
            "../secret",
            "/etc/passwd",
            "src/../../secret",
            "src//main.rs",
            "src/./main.rs",
        ] {
            let mut harness = ExecutionHarness::new(
                profile(),
                &AllowProfile,
                AllowAll::default(),
                FakeSandbox::default(),
                TestClock::at(100),
            )
            .unwrap();
            assert_eq!(
                harness.execute(request(HarnessAction::ReadFile {
                    relative_path: path.into(),
                    max_bytes: 100
                })),
                Err(HarnessError::InvalidRequest)
            );
            let (auth, _) = harness.into_parts();
            assert!(auth.calls.is_empty());
        }
    }

    #[test]
    fn shell_not_in_profile_is_denied() {
        let mut p = profile();
        p.executables.clear();
        let mut harness = ExecutionHarness::new(
            p,
            &AllowProfile,
            AllowAll::default(),
            FakeSandbox::default(),
            TestClock::at(100),
        )
        .unwrap();
        assert_eq!(
            harness.execute(request(HarnessAction::Execute {
                executable: ExecutableKind::Bash,
                args: vec![],
                stdin: vec![],
                timeout_ms: 100,
                max_output_bytes: 100
            })),
            Err(HarnessError::ExecutableNotAllowed)
        );
    }

    #[test]
    fn profile_and_request_are_bound_to_exact_task_worker_and_space() {
        let mut harness = ExecutionHarness::new(
            profile(),
            &AllowProfile,
            AllowAll::default(),
            FakeSandbox::default(),
            TestClock::at(100),
        )
        .unwrap();
        let mut req = request(HarnessAction::ReadFile {
            relative_path: "src/main.rs".into(),
            max_bytes: 100,
        });
        req.task_id = "task-other".into();
        assert_eq!(harness.execute(req), Err(HarnessError::TaskMismatch));
    }

    struct Approval;
    impl orbi_capability::GrantAuthorizationVerifier for Approval {
        fn verify(&self, request: &orbi_capability::GrantRequest, _now: u64) -> bool {
            request.authorization_reference == "approval-harness"
        }
    }

    struct WorkspaceClassification;
    impl ObjectClassificationResolver for WorkspaceClassification {
        fn resolve_data_class(&self, object_type: &str, object_id: &str) -> Option<DataClass> {
            if object_type == "workspace" && object_id.starts_with("space-1/") {
                Some(DataClass::Personal)
            } else {
                None
            }
        }
    }

    #[test]
    fn durable_capability_broker_denies_revoked_grant_before_sandbox_dispatch() {
        use orbi_capability::{GrantRequest, ObjectScope, Operation, ResourceBudget};
        let mut authority = SqliteCapabilityAuthority::in_memory().unwrap();
        let grant = authority
            .issue_root(
                GrantRequest {
                    owner_id: "owner-1".into(),
                    issuer_id: "trust".into(),
                    subject_id: "agent-main".into(),
                    object_type: "workspace".into(),
                    data_class: DataClass::Personal,
                    object_scope: ObjectScope::Prefix {
                        namespace: "space-1/".into(),
                    },
                    operations: vec![
                        Operation::Read,
                        Operation::Search,
                        Operation::Write,
                        Operation::Execute,
                    ],
                    purpose: "complete-user-task".into(),
                    audience: "worker-1".into(),
                    not_before_unix: 1,
                    expires_at_unix: 9000,
                    budget: ResourceBudget {
                        max_calls: 10,
                        max_bytes: 100_000,
                    },
                    authorization_reference: "approval-harness".into(),
                },
                1,
                &Approval,
            )
            .unwrap();
        let broker = CapabilityBroker::new(authority, WorkspaceClassification);
        let backend = FakeSandbox::default();
        let mut harness = ExecutionHarness::new(
            profile(),
            &AllowProfile,
            broker,
            backend,
            TestClock::at(100),
        )
        .unwrap();
        let mut read_request = request(HarnessAction::ReadFile {
            relative_path: "src/main.rs".into(),
            max_bytes: 100,
        });
        read_request.grant_id = grant.grant_id().to_owned();
        harness.execute(read_request).unwrap();

        let mut search_request = request(HarnessAction::SearchFiles {
            relative_directory: "src".into(),
            query: "main".into(),
            max_results: 2,
        });
        search_request.grant_id = grant.grant_id().to_owned();
        harness.execute(search_request).unwrap();
        let (broker, backend) = harness.into_parts();
        let (mut authority, resolver) = broker.into_parts();
        authority.revoke_grant(grant.grant_id()).unwrap();
        let broker = CapabilityBroker::new(authority, resolver);
        let mut harness = ExecutionHarness::new(
            profile(),
            &AllowProfile,
            broker,
            backend,
            TestClock::at(100),
        )
        .unwrap();
        let mut revoked_request = request(HarnessAction::ReadFile {
            relative_path: "src/main.rs".into(),
            max_bytes: 100,
        });
        revoked_request.grant_id = grant.grant_id().to_owned();
        assert_eq!(
            harness.execute(revoked_request),
            Err(HarnessError::AuthorizationDenied)
        );
        let (_, backend) = harness.into_parts();
        assert!(backend.writes.is_empty());
    }

    #[test]
    fn restricted_data_and_network_enabled_profiles_are_rejected() {
        let mut restricted = profile();
        restricted.data_class_ceiling = DataClass::Restricted;
        assert!(matches!(
            ExecutionHarness::new(
                restricted,
                &AllowProfile,
                AllowAll::default(),
                FakeSandbox::default(),
                TestClock::at(100)
            ),
            Err(HarnessError::InvalidProfile)
        ));
        let mut network = profile();
        network.network_access = NetworkAccess::ApprovedEgressOnly;
        assert!(matches!(
            ExecutionHarness::new(
                network,
                &AllowProfile,
                AllowAll::default(),
                FakeSandbox::default(),
                TestClock::at(100)
            ),
            Err(HarnessError::InvalidProfile)
        ));
    }

    #[test]
    fn unsigned_or_untrusted_profile_is_rejected() {
        struct RejectProfile;
        impl HarnessProfileVerifier for RejectProfile {
            fn verify_profile(&self, _profile: &HarnessProfile) -> bool {
                false
            }
        }
        assert!(matches!(
            ExecutionHarness::new(
                profile(),
                &RejectProfile,
                AllowAll::default(),
                FakeSandbox::default(),
                TestClock::at(100)
            ),
            Err(HarnessError::ProfileNotVerified)
        ));
    }

    #[test]
    fn network_is_denied_by_default_in_profile_contract() {
        assert_eq!(profile().network_access, NetworkAccess::Denied);
    }
}
