//! Purpose-bound, minimum-context release from trusted source adapters.
//!
//! This crate models Context Vault policy and Ed25519 capsule signing. It is not
//! a device key store: production signing keys must be held by the protected
//! Trust/Context domain (preferably hardware-backed), and source adapters must
//! enforce the owner and field allowlist before returning any bytes.
#![forbid(unsafe_code)]

use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use orbi_types::DataClass;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fmt;
use zeroize::{Zeroize, Zeroizing};

pub const MAX_CAPSULE_BYTES: usize = 1_048_576;
pub const MAX_SOURCES: usize = 16;
pub const MAX_FIELDS: usize = 256;
pub const MAX_SERIALIZED_CAPSULE_BYTES: usize = MAX_CAPSULE_BYTES * 5 + 512 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CapsuleAudienceKind {
    LocalAgent,
    TrustedLocalService,
    EnrolledPeer,
    ApprovedCloud,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceSelection {
    pub source_id: String,
    pub fields: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapsuleRequest {
    pub capsule_id: String,
    /// Exact durable task that this capsule may serve; prevents cross-task replay.
    pub task_id: String,
    pub owner_id: String,
    pub agent_id: String,
    pub purpose: String,
    pub audience: String,
    pub audience_kind: CapsuleAudienceKind,
    pub data_class_ceiling: DataClass,
    pub sources: Vec<SourceSelection>,
    pub expires_at_unix: u64,
    pub retention_deadline_unix: u64,
    pub max_payload_bytes: usize,
    /// Opaque handle to an exact user approval or trusted policy decision.
    pub authorization_reference: String,
}

/// A source adapter may return only the fields explicitly requested. Values
/// are zeroised when the adapter response is dropped.
pub struct RetrievedContextField {
    pub field_name: String,
    pub data_class: DataClass,
    pub content: Zeroizing<Vec<u8>>,
}

impl fmt::Debug for RetrievedContextField {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RetrievedContextField")
            .field("field_name", &self.field_name)
            .field("data_class", &self.data_class)
            .field(
                "content",
                &format_args!("[REDACTED: {} bytes]", self.content.len()),
            )
            .finish()
    }
}

/// Trusted adapters are the only components allowed to read backing personal
/// data sources. They must authenticate owner_id and enforce allowed_fields.
pub trait ContextSourceAdapter {
    fn read_selected_fields(
        &self,
        owner_id: &str,
        source_id: &str,
        allowed_fields: &[String],
    ) -> Result<Vec<RetrievedContextField>, VaultError>;
}

/// Implemented by the protected Trust Authority. It must validate the exact
/// source/field/purpose/audience/class/expiry/budget request—not just a boolean
/// "user consented" flag.
pub trait ContextApprovalVerifier {
    fn verify(&self, request: &CapsuleRequest, now_unix: u64) -> bool;
}

#[derive(Serialize, Deserialize)]
pub struct CapsuleField {
    pub source_id: String,
    pub field_name: String,
    pub data_class: DataClass,
    pub content_sha256: String,
    pub content: Vec<u8>,
}

impl fmt::Debug for CapsuleField {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CapsuleField")
            .field("source_id", &self.source_id)
            .field("field_name", &self.field_name)
            .field("data_class", &self.data_class)
            .field("content_sha256", &self.content_sha256)
            .field(
                "content",
                &format_args!("[REDACTED: {} bytes]", self.content.len()),
            )
            .finish()
    }
}

#[derive(Serialize, Deserialize)]
pub struct CapsuleClaims {
    pub schema_version: u16,
    pub signing_key_id: String,
    pub authorization_reference_sha256: String,
    pub capsule_id: String,
    /// Exact durable task that this capsule may serve; signed into the claims.
    pub task_id: String,
    pub owner_id: String,
    pub agent_id: String,
    pub purpose: String,
    pub audience: String,
    pub audience_kind: CapsuleAudienceKind,
    pub issued_at_unix: u64,
    pub expires_at_unix: u64,
    pub retention_deadline_unix: u64,
    pub data_class: DataClass,
    pub fields: Vec<CapsuleField>,
}

impl fmt::Debug for CapsuleClaims {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CapsuleClaims")
            .field("schema_version", &self.schema_version)
            .field("signing_key_id", &self.signing_key_id)
            .field(
                "authorization_reference_sha256",
                &self.authorization_reference_sha256,
            )
            .field("capsule_id", &self.capsule_id)
            .field("task_id", &self.task_id)
            .field("owner_id", &self.owner_id)
            .field("agent_id", &self.agent_id)
            .field("purpose", &self.purpose)
            .field("audience", &self.audience)
            .field("audience_kind", &self.audience_kind)
            .field("issued_at_unix", &self.issued_at_unix)
            .field("expires_at_unix", &self.expires_at_unix)
            .field("retention_deadline_unix", &self.retention_deadline_unix)
            .field("data_class", &self.data_class)
            .field("field_count", &self.fields.len())
            .field(
                "payload_bytes",
                &self
                    .fields
                    .iter()
                    .map(|field| field.content.len())
                    .sum::<usize>(),
            )
            .finish()
    }
}

impl Drop for CapsuleClaims {
    fn drop(&mut self) {
        for field in &mut self.fields {
            field.content.zeroize();
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct SignedContextCapsule {
    pub claims: CapsuleClaims,
    key_id: String,
    signature: Vec<u8>,
}

impl SignedContextCapsule {
    pub fn key_id(&self) -> &str {
        &self.key_id
    }
    pub fn signature(&self) -> &[u8] {
        &self.signature
    }
}

impl fmt::Debug for SignedContextCapsule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SignedContextCapsule")
            .field("claims", &self.claims)
            .field("key_id", &self.key_id)
            .field("signature", &"[REDACTED]")
            .finish()
    }
}

pub struct CapsuleSigningService {
    key_id: String,
    signing_key: SigningKey,
}

impl CapsuleSigningService {
    /// Constructor for deterministic host tests and trusted-service adapters.
    /// Production must inject a key handle backed by the platform secure key store.
    pub fn from_seed(key_id: String, mut seed: [u8; 32]) -> Result<Self, VaultError> {
        if !valid_identifier(&key_id, 128) {
            seed.zeroize();
            return Err(VaultError::InvalidRequest);
        }
        let signing_key = SigningKey::from_bytes(&seed);
        seed.zeroize();
        Ok(Self {
            key_id,
            signing_key,
        })
    }

    pub fn verifying_key_bytes(&self) -> [u8; 32] {
        self.signing_key.verifying_key().to_bytes()
    }

    fn sign(&self, claims: CapsuleClaims) -> Result<SignedContextCapsule, VaultError> {
        // The claims are a fixed-order struct and all repeated selections are
        // sorted before construction, giving one canonical JSON byte sequence.
        let canonical =
            Zeroizing::new(serde_json::to_vec(&claims).map_err(|_| VaultError::EncodingFailure)?);
        let signature = self
            .signing_key
            .sign(canonical.as_slice())
            .to_bytes()
            .to_vec();
        Ok(SignedContextCapsule {
            claims,
            key_id: self.key_id.clone(),
            signature,
        })
    }
}

pub struct CapsuleVerifier {
    key_id: String,
    verifying_key: VerifyingKey,
}

/// Rechecked at every delivery. A valid signature proves who issued a capsule;
/// it does not prove that the underlying approval is still active.
pub trait CapsuleAuthorizationStatusVerifier {
    fn is_active(
        &self,
        authorization_reference_sha256: &str,
        owner_id: &str,
        task_id: &str,
        audience: &str,
        now_unix: u64,
    ) -> bool;
}

/// Exact audience and task binding expected when a capsule is verified or delivered.
/// Grouping these related values prevents callers from accidentally mixing bindings.
#[derive(Debug, Clone, Copy)]
pub struct CapsuleDeliveryContext<'a> {
    pub task_id: &'a str,
    pub owner_id: &'a str,
    pub agent_id: &'a str,
    pub purpose: &'a str,
    pub audience: &'a str,
    pub audience_kind: CapsuleAudienceKind,
    pub now_unix: u64,
}

impl CapsuleVerifier {
    pub fn new(key_id: String, key_bytes: [u8; 32]) -> Result<Self, VaultError> {
        if !valid_identifier(&key_id, 128) {
            return Err(VaultError::InvalidRequest);
        }
        let verifying_key =
            VerifyingKey::from_bytes(&key_bytes).map_err(|_| VaultError::InvalidSigningKey)?;
        Ok(Self {
            key_id,
            verifying_key,
        })
    }

    /// Verifies cryptographic integrity and all audience/task bindings. This
    /// method alone is not sufficient for delivery; use
    /// `verify_for_delivery` to recheck live approval/revocation state.
    pub fn verify_for(
        &self,
        capsule: &SignedContextCapsule,
        context: CapsuleDeliveryContext<'_>,
    ) -> Result<(), VaultError> {
        let claims = &capsule.claims;
        if capsule.key_id != self.key_id || claims.signing_key_id != self.key_id {
            return Err(VaultError::UntrustedSigningKey);
        }
        if !is_sha256_hex(&claims.authorization_reference_sha256) {
            return Err(VaultError::InvalidCapsule);
        }
        if !valid_identifier(&claims.capsule_id, 128)
            || !valid_identifier(&claims.task_id, 128)
            || claims.task_id != context.task_id
            || claims.owner_id != context.owner_id
            || claims.agent_id != context.agent_id
            || claims.purpose != context.purpose
            || claims.audience != context.audience
            || claims.audience_kind != context.audience_kind
        {
            return Err(VaultError::BindingMismatch);
        }
        if claims.issued_at_unix > context.now_unix
            || context.now_unix >= claims.expires_at_unix
            || context.now_unix >= claims.retention_deadline_unix
            || claims.retention_deadline_unix < claims.expires_at_unix
        {
            return Err(VaultError::Expired);
        }
        if claims.schema_version != 2
            || claims.fields.is_empty()
            || claims.fields.len() > MAX_FIELDS
        {
            return Err(VaultError::InvalidCapsule);
        }
        let mut aggregate_class = DataClass::Public;
        let mut previous: Option<(&str, &str)> = None;
        let mut unique_sources = BTreeSet::new();
        let mut total_bytes = 0_usize;
        for field in &claims.fields {
            if !valid_identifier(&field.source_id, 128)
                || !valid_field_name(&field.field_name)
                || !is_sha256_hex(&field.content_sha256)
                || field.content_sha256 != sha256_hex(&field.content)
            {
                return Err(VaultError::InvalidCapsule);
            }
            let current = (field.source_id.as_str(), field.field_name.as_str());
            if previous.is_some_and(|prior| prior >= current) {
                return Err(VaultError::InvalidCapsule);
            }
            previous = Some(current);
            unique_sources.insert(field.source_id.as_str());
            if unique_sources.len() > MAX_SOURCES {
                return Err(VaultError::InvalidCapsule);
            }
            if class_rank(field.data_class) > class_rank(aggregate_class) {
                aggregate_class = field.data_class;
            }
            total_bytes = total_bytes
                .checked_add(field.content.len())
                .ok_or(VaultError::PayloadTooLarge)?;
            if total_bytes > MAX_CAPSULE_BYTES {
                return Err(VaultError::PayloadTooLarge);
            }
        }
        if aggregate_class != claims.data_class {
            return Err(VaultError::InvalidCapsule);
        }
        let canonical =
            Zeroizing::new(serde_json::to_vec(claims).map_err(|_| VaultError::EncodingFailure)?);
        let signature =
            Signature::from_slice(&capsule.signature).map_err(|_| VaultError::InvalidSignature)?;
        if claims.data_class == DataClass::Restricted
            && context.audience_kind != CapsuleAudienceKind::TrustedLocalService
        {
            return Err(VaultError::DataClassExceeded);
        }
        self.verifying_key
            .verify_strict(canonical.as_slice(), &signature)
            .map_err(|_| VaultError::InvalidSignature)
    }

    /// Parse an untrusted wire capsule with a hard byte ceiling before any
    /// structured allocation, then apply the full live delivery gate.
    pub fn decode_and_verify_for_delivery<V: CapsuleAuthorizationStatusVerifier>(
        &self,
        encoded: &[u8],
        context: CapsuleDeliveryContext<'_>,
        status: &V,
    ) -> Result<SignedContextCapsule, VaultError> {
        if encoded.len() > MAX_SERIALIZED_CAPSULE_BYTES {
            return Err(VaultError::PayloadTooLarge);
        }
        let capsule: SignedContextCapsule =
            serde_json::from_slice(encoded).map_err(|_| VaultError::InvalidCapsule)?;
        self.verify_for_delivery(&capsule, context, status)?;
        Ok(capsule)
    }

    /// The only supported delivery gate: signature + exact task/agent/audience
    /// binding + expiry/retention + current approval status. Revocation is
    /// checked on every delivery, not merely when the capsule is issued.
    pub fn verify_for_delivery<V: CapsuleAuthorizationStatusVerifier>(
        &self,
        capsule: &SignedContextCapsule,
        context: CapsuleDeliveryContext<'_>,
        status: &V,
    ) -> Result<(), VaultError> {
        self.verify_for(capsule, context)?;
        if !status.is_active(
            &capsule.claims.authorization_reference_sha256,
            context.owner_id,
            context.task_id,
            context.audience,
            context.now_unix,
        ) {
            return Err(VaultError::ApprovalDenied);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VaultError {
    InvalidRequest,
    ApprovalDenied,
    SourceFailure(String),
    MissingField,
    UnrequestedField,
    DuplicateField,
    DataClassExceeded,
    PayloadTooLarge,
    InvalidCapsule,
    InvalidSignature,
    InvalidSigningKey,
    UntrustedSigningKey,
    BindingMismatch,
    Expired,
    EncodingFailure,
}

pub fn issue_capsule<S: ContextSourceAdapter, A: ContextApprovalVerifier>(
    mut request: CapsuleRequest,
    now_unix: u64,
    source_adapter: &S,
    approval_verifier: &A,
    signer: &CapsuleSigningService,
) -> Result<SignedContextCapsule, VaultError> {
    validate_request(&request, now_unix)?;

    // Canonical order makes approval verification and signed serialization use
    // the same exact source/field representation.
    request
        .sources
        .sort_by(|a, b| a.source_id.cmp(&b.source_id));
    for selection in &mut request.sources {
        selection.fields.sort();
    }
    if !approval_verifier.verify(&request, now_unix) {
        return Err(VaultError::ApprovalDenied);
    }

    let mut capsule_fields = Vec::new();
    let mut total_bytes = 0_usize;
    let mut aggregate_class = DataClass::Public;
    for selection in &request.sources {
        let mut selected = source_adapter
            .read_selected_fields(&request.owner_id, &selection.source_id, &selection.fields)
            .map_err(|_| VaultError::SourceFailure("source adapter failed".into()))?;
        selected.sort_by(|a, b| a.field_name.cmp(&b.field_name));
        let requested: BTreeSet<&str> = selection.fields.iter().map(String::as_str).collect();
        let mut returned = BTreeSet::new();
        for field in selected {
            if !requested.contains(field.field_name.as_str()) {
                return Err(VaultError::UnrequestedField);
            }
            if !returned.insert(field.field_name.clone()) {
                return Err(VaultError::DuplicateField);
            }
            if class_rank(field.data_class) > class_rank(request.data_class_ceiling) {
                return Err(VaultError::DataClassExceeded);
            }
            total_bytes = total_bytes
                .checked_add(field.content.len())
                .ok_or(VaultError::PayloadTooLarge)?;
            if total_bytes > request.max_payload_bytes || total_bytes > MAX_CAPSULE_BYTES {
                return Err(VaultError::PayloadTooLarge);
            }
            if class_rank(field.data_class) > class_rank(aggregate_class) {
                aggregate_class = field.data_class;
            }
            let content = field.content.to_vec();
            capsule_fields.push(CapsuleField {
                source_id: selection.source_id.clone(),
                field_name: field.field_name,
                data_class: field.data_class,
                content_sha256: sha256_hex(&content),
                content,
            });
            // field.content is a Zeroizing<Vec<u8>> and is wiped when the
            // adapter result is dropped at the end of this iteration.
        }
        if returned.len() != requested.len() {
            return Err(VaultError::MissingField);
        }
    }
    capsule_fields
        .sort_by(|a, b| (&a.source_id, &a.field_name).cmp(&(&b.source_id, &b.field_name)));
    if capsule_fields.is_empty() {
        return Err(VaultError::InvalidRequest);
    }

    let authorization_reference_sha256 = sha256_hex(request.authorization_reference.as_bytes());
    let claims = CapsuleClaims {
        schema_version: 2,
        signing_key_id: signer.key_id.clone(),
        authorization_reference_sha256,
        capsule_id: request.capsule_id,
        task_id: request.task_id,
        owner_id: request.owner_id,
        agent_id: request.agent_id,
        purpose: request.purpose,
        audience: request.audience,
        audience_kind: request.audience_kind,
        issued_at_unix: now_unix,
        expires_at_unix: request.expires_at_unix,
        retention_deadline_unix: request.retention_deadline_unix,
        data_class: aggregate_class,
        fields: capsule_fields,
    };
    signer.sign(claims)
}

fn validate_request(request: &CapsuleRequest, now_unix: u64) -> Result<(), VaultError> {
    if !valid_identifier(&request.capsule_id, 128)
        || !valid_identifier(&request.task_id, 128)
        || !valid_identifier(&request.owner_id, 128)
        || !valid_identifier(&request.agent_id, 128)
        || !valid_text(&request.purpose, 256)
        || !valid_identifier(&request.audience, 128)
        || !valid_text(&request.authorization_reference, 256)
        || request.sources.is_empty()
        || request.sources.len() > MAX_SOURCES
        || (request.data_class_ceiling == DataClass::Restricted
            && request.audience_kind != CapsuleAudienceKind::TrustedLocalService)
        || request.expires_at_unix <= now_unix
        || request.retention_deadline_unix < request.expires_at_unix
        || request.max_payload_bytes == 0
        || request.max_payload_bytes > MAX_CAPSULE_BYTES
    {
        return Err(VaultError::InvalidRequest);
    }
    let mut source_ids = BTreeSet::new();
    let mut field_count = 0_usize;
    for selection in &request.sources {
        if !valid_identifier(&selection.source_id, 128)
            || selection.fields.is_empty()
            || !source_ids.insert(selection.source_id.as_str())
        {
            return Err(VaultError::InvalidRequest);
        }
        field_count = field_count
            .checked_add(selection.fields.len())
            .ok_or(VaultError::InvalidRequest)?;
        if field_count > MAX_FIELDS {
            return Err(VaultError::InvalidRequest);
        }
        let mut fields = BTreeSet::new();
        if selection
            .fields
            .iter()
            .any(|name| !valid_field_name(name) || !fields.insert(name.as_str()))
        {
            return Err(VaultError::InvalidRequest);
        }
    }
    Ok(())
}

fn valid_text(value: &str, max_len: usize) -> bool {
    !value.trim().is_empty() && value.len() <= max_len && !value.chars().any(char::is_control)
}

fn valid_identifier(value: &str, max_len: usize) -> bool {
    valid_text(value, max_len)
        && value
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || "_-.:".contains(ch))
}

fn valid_field_name(value: &str) -> bool {
    valid_text(value, 128)
        && value
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || "_.-".contains(ch))
}

fn class_rank(class: DataClass) -> u8 {
    match class {
        DataClass::Public => 0,
        DataClass::Personal => 1,
        DataClass::Sensitive => 2,
        DataClass::Restricted => 3,
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<Vec<_>>()
        .join("")
}

fn is_sha256_hex(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    struct TestStatus {
        active: bool,
    }
    impl CapsuleAuthorizationStatusVerifier for TestStatus {
        fn is_active(
            &self,
            reference: &str,
            owner: &str,
            task: &str,
            audience: &str,
            _now: u64,
        ) -> bool {
            self.active
                && is_sha256_hex(reference)
                && owner == "owner-1"
                && task == "task-42"
                && audience == "device-local-agent-1"
        }
    }

    struct TestApproval {
        accept: bool,
    }
    impl ContextApprovalVerifier for TestApproval {
        fn verify(&self, request: &CapsuleRequest, _now_unix: u64) -> bool {
            self.accept && request.authorization_reference.starts_with("approval:")
        }
    }

    struct TestSource {
        extra: bool,
        calls: Cell<u32>,
    }
    impl ContextSourceAdapter for TestSource {
        fn read_selected_fields(
            &self,
            _owner_id: &str,
            source_id: &str,
            allowed_fields: &[String],
        ) -> Result<Vec<RetrievedContextField>, VaultError> {
            self.calls.set(self.calls.get() + 1);
            let mut result = Vec::new();
            for field in allowed_fields {
                let (class, value) = match field.as_str() {
                    "display_name" => (DataClass::Personal, b"Ada".to_vec()),
                    "email" => (DataClass::Sensitive, b"ada@example.test".to_vec()),
                    _ => continue,
                };
                result.push(RetrievedContextField {
                    field_name: field.clone(),
                    data_class: class,
                    content: Zeroizing::new(value),
                });
            }
            if self.extra {
                result.push(RetrievedContextField {
                    field_name: "private_notes".into(),
                    data_class: DataClass::Sensitive,
                    content: Zeroizing::new(b"should not escape".to_vec()),
                });
            }
            let _ = source_id;
            Ok(result)
        }
    }

    fn request() -> CapsuleRequest {
        CapsuleRequest {
            capsule_id: "capsule-1".into(),
            task_id: "task-42".into(),
            owner_id: "owner-1".into(),
            agent_id: "agent-1".into(),
            purpose: "prepare-approved-summary".into(),
            audience: "device-local-agent-1".into(),
            audience_kind: CapsuleAudienceKind::LocalAgent,
            data_class_ceiling: DataClass::Sensitive,
            sources: vec![SourceSelection {
                source_id: "contacts".into(),
                fields: vec!["email".into(), "display_name".into()],
            }],
            expires_at_unix: 200,
            retention_deadline_unix: 300,
            max_payload_bytes: 1024,
            authorization_reference: "approval:42".into(),
        }
    }

    fn signer() -> CapsuleSigningService {
        CapsuleSigningService::from_seed("context-key-1".into(), [7_u8; 32]).unwrap()
    }

    #[test]
    fn capsule_contains_only_requested_fields_and_is_bound_and_signed() {
        let source = TestSource {
            extra: false,
            calls: Cell::new(0),
        };
        let signing = signer();
        let capsule = issue_capsule(
            request(),
            100,
            &source,
            &TestApproval { accept: true },
            &signing,
        )
        .unwrap();
        assert_eq!(capsule.claims.fields.len(), 2);
        assert_eq!(capsule.claims.fields[0].field_name, "display_name");
        let verifier =
            CapsuleVerifier::new("context-key-1".into(), signing.verifying_key_bytes()).unwrap();
        assert_eq!(
            verifier.verify_for(
                &capsule,
                CapsuleDeliveryContext {
                    task_id: "task-42",
                    owner_id: "owner-1",
                    agent_id: "agent-1",
                    purpose: "prepare-approved-summary",
                    audience: "device-local-agent-1",
                    audience_kind: CapsuleAudienceKind::LocalAgent,
                    now_unix: 150
                }
            ),
            Ok(())
        );
        assert_eq!(
            verifier.verify_for(
                &capsule,
                CapsuleDeliveryContext {
                    task_id: "task-42",
                    owner_id: "owner-1",
                    agent_id: "agent-1",
                    purpose: "prepare-approved-summary",
                    audience: "other-device",
                    audience_kind: CapsuleAudienceKind::LocalAgent,
                    now_unix: 150
                }
            ),
            Err(VaultError::BindingMismatch)
        );
        assert_eq!(
            verifier.verify_for(
                &capsule,
                CapsuleDeliveryContext {
                    task_id: "task-43",
                    owner_id: "owner-1",
                    agent_id: "agent-1",
                    purpose: "prepare-approved-summary",
                    audience: "device-local-agent-1",
                    audience_kind: CapsuleAudienceKind::LocalAgent,
                    now_unix: 150
                }
            ),
            Err(VaultError::BindingMismatch)
        );
    }

    #[test]
    fn delivery_rechecks_live_approval_and_rejects_revoked_capsules() {
        let source = TestSource {
            extra: false,
            calls: Cell::new(0),
        };
        let signing = signer();
        let capsule = issue_capsule(
            request(),
            100,
            &source,
            &TestApproval { accept: true },
            &signing,
        )
        .unwrap();
        let verifier =
            CapsuleVerifier::new("context-key-1".into(), signing.verifying_key_bytes()).unwrap();
        let binding = (
            "task-42",
            "owner-1",
            "agent-1",
            "prepare-approved-summary",
            "device-local-agent-1",
            CapsuleAudienceKind::LocalAgent,
            150,
        );
        assert_eq!(
            verifier.verify_for_delivery(
                &capsule,
                CapsuleDeliveryContext {
                    task_id: binding.0,
                    owner_id: binding.1,
                    agent_id: binding.2,
                    purpose: binding.3,
                    audience: binding.4,
                    audience_kind: binding.5,
                    now_unix: binding.6
                },
                &TestStatus { active: true }
            ),
            Ok(())
        );
        assert_eq!(
            verifier.verify_for_delivery(
                &capsule,
                CapsuleDeliveryContext {
                    task_id: binding.0,
                    owner_id: binding.1,
                    agent_id: binding.2,
                    purpose: binding.3,
                    audience: binding.4,
                    audience_kind: binding.5,
                    now_unix: binding.6
                },
                &TestStatus { active: false }
            ),
            Err(VaultError::ApprovalDenied)
        );
    }

    #[test]
    fn serialized_capsule_is_size_bounded_before_decode() {
        let verifier =
            CapsuleVerifier::new("context-key-1".into(), signer().verifying_key_bytes()).unwrap();
        let oversized = vec![0_u8; MAX_SERIALIZED_CAPSULE_BYTES + 1];
        assert!(matches!(
            verifier.decode_and_verify_for_delivery(
                &oversized,
                CapsuleDeliveryContext {
                    task_id: "task-42",
                    owner_id: "owner-1",
                    agent_id: "agent-1",
                    purpose: "p",
                    audience: "device-local-agent-1",
                    audience_kind: CapsuleAudienceKind::LocalAgent,
                    now_unix: 150
                },
                &TestStatus { active: true }
            ),
            Err(VaultError::PayloadTooLarge)
        ));
    }

    #[test]
    fn denied_approval_prevents_any_source_read() {
        let source = TestSource {
            extra: false,
            calls: Cell::new(0),
        };
        let result = issue_capsule(
            request(),
            100,
            &source,
            &TestApproval { accept: false },
            &signer(),
        );
        assert_eq!(result.err(), Some(VaultError::ApprovalDenied));
        assert_eq!(source.calls.get(), 0);
    }

    #[test]
    fn adapter_cannot_return_unrequested_fields() {
        let source = TestSource {
            extra: true,
            calls: Cell::new(0),
        };
        let result = issue_capsule(
            request(),
            100,
            &source,
            &TestApproval { accept: true },
            &signer(),
        );
        assert_eq!(result.err(), Some(VaultError::UnrequestedField));
    }

    #[test]
    fn sensitive_field_cannot_exceed_approved_class_ceiling() {
        let mut req = request();
        req.data_class_ceiling = DataClass::Personal;
        let source = TestSource {
            extra: false,
            calls: Cell::new(0),
        };
        let result = issue_capsule(req, 100, &source, &TestApproval { accept: true }, &signer());
        assert_eq!(result.err(), Some(VaultError::DataClassExceeded));
    }

    #[test]
    fn capsule_content_tampering_fails_signature_validation() {
        let source = TestSource {
            extra: false,
            calls: Cell::new(0),
        };
        let signing = signer();
        let mut capsule = issue_capsule(
            request(),
            100,
            &source,
            &TestApproval { accept: true },
            &signing,
        )
        .unwrap();
        capsule.claims.fields[0].content[0] ^= 1;
        capsule.claims.fields[0].content_sha256 = sha256_hex(&capsule.claims.fields[0].content);
        let verifier =
            CapsuleVerifier::new("context-key-1".into(), signing.verifying_key_bytes()).unwrap();
        assert_eq!(
            verifier.verify_for(
                &capsule,
                CapsuleDeliveryContext {
                    task_id: "task-42",
                    owner_id: "owner-1",
                    agent_id: "agent-1",
                    purpose: "prepare-approved-summary",
                    audience: "device-local-agent-1",
                    audience_kind: CapsuleAudienceKind::LocalAgent,
                    now_unix: 150
                }
            ),
            Err(VaultError::InvalidSignature)
        );
    }

    #[test]
    fn capsule_expiry_and_retention_window_are_enforced() {
        let source = TestSource {
            extra: false,
            calls: Cell::new(0),
        };
        let signing = signer();
        let capsule = issue_capsule(
            request(),
            100,
            &source,
            &TestApproval { accept: true },
            &signing,
        )
        .unwrap();
        let verifier =
            CapsuleVerifier::new("context-key-1".into(), signing.verifying_key_bytes()).unwrap();
        assert_eq!(
            verifier.verify_for(
                &capsule,
                CapsuleDeliveryContext {
                    task_id: "task-42",
                    owner_id: "owner-1",
                    agent_id: "agent-1",
                    purpose: "prepare-approved-summary",
                    audience: "device-local-agent-1",
                    audience_kind: CapsuleAudienceKind::LocalAgent,
                    now_unix: 200
                }
            ),
            Err(VaultError::Expired)
        );
        assert_eq!(
            verifier.verify_for(
                &capsule,
                CapsuleDeliveryContext {
                    task_id: "task-42",
                    owner_id: "owner-1",
                    agent_id: "agent-1",
                    purpose: "prepare-approved-summary",
                    audience: "device-local-agent-1",
                    audience_kind: CapsuleAudienceKind::LocalAgent,
                    now_unix: 300
                }
            ),
            Err(VaultError::Expired)
        );
    }

    #[test]
    fn restricted_context_is_released_only_to_a_trusted_local_service() {
        for audience_kind in [
            CapsuleAudienceKind::LocalAgent,
            CapsuleAudienceKind::EnrolledPeer,
            CapsuleAudienceKind::ApprovedCloud,
        ] {
            let mut denied = request();
            denied.data_class_ceiling = DataClass::Restricted;
            denied.audience_kind = audience_kind;
            assert_eq!(
                validate_request(&denied, 100),
                Err(VaultError::InvalidRequest)
            );
        }
        let mut trusted_local = request();
        trusted_local.data_class_ceiling = DataClass::Restricted;
        trusted_local.audience_kind = CapsuleAudienceKind::TrustedLocalService;
        assert_eq!(validate_request(&trusted_local, 100), Ok(()));
    }

    #[test]
    fn payload_budget_is_enforced_before_signing() {
        let mut req = request();
        req.max_payload_bytes = 4;
        let source = TestSource {
            extra: false,
            calls: Cell::new(0),
        };
        let result = issue_capsule(req, 100, &source, &TestApproval { accept: true }, &signer());
        assert_eq!(result.err(), Some(VaultError::PayloadTooLarge));
    }
}
