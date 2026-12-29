//! Opaque platform-key boundary for Orbi Trust and Context services.
//!
//! Private key bytes never cross this interface. A production implementation
//! must bind handles to a hardware-backed keystore / secure element and enforce
//! key usage, user-presence policy, rollback protection and revocation.
#![forbid(unsafe_code)]

pub const MAX_SIGNING_PAYLOAD_BYTES: usize = 2 * 1024 * 1024;
const DOMAIN_PREFIX: &[u8] = b"ORBI-OS-TRUST-V1\0";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyPurpose {
    CapsuleSigning,
    CapabilityApproval,
    DeviceAttestation,
    UpdateManifest,
    ExecutionProfile,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyProtection {
    HardwareBacked,
    SecureEnclave,
    TrustedExecutionEnvironment,
    SoftwareFallback,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyDescriptor {
    pub key_id: String,
    pub purpose: KeyPurpose,
    pub protection: KeyProtection,
    pub created_at_unix: u64,
    pub revoked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpaqueKeyHandle {
    key_id: String,
    purpose: KeyPurpose,
}

impl OpaqueKeyHandle {
    /// Construct an opaque handle inside a platform provider adapter. The
    /// provider must still validate the identifier/purpose against its own
    /// secure key registry on every operation.
    pub fn from_provider(key_id: String, purpose: KeyPurpose) -> Result<Self, KeyStoreError> {
        if !valid_key_id(&key_id) {
            return Err(KeyStoreError::InvalidKeyId);
        }
        Ok(Self { key_id, purpose })
    }

    pub fn key_id(&self) -> &str {
        &self.key_id
    }
    pub fn purpose(&self) -> KeyPurpose {
        self.purpose
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyStoreError {
    InvalidKeyId,
    WrongPurpose,
    KeyNotFound,
    KeyRevoked,
    KeyUnavailable,
    SigningFailure,
    VerificationFailure,
    PayloadTooLarge,
    UnsupportedProtection,
}

pub trait PlatformKeyStore {
    fn create_or_load(
        &mut self,
        descriptor: &KeyDescriptor,
    ) -> Result<OpaqueKeyHandle, KeyStoreError>;
    fn sign(&mut self, handle: &OpaqueKeyHandle, message: &[u8]) -> Result<Vec<u8>, KeyStoreError>;
    fn verify(
        &self,
        handle: &OpaqueKeyHandle,
        message: &[u8],
        signature: &[u8],
    ) -> Result<bool, KeyStoreError>;
    /// Return only the public verification key. Private key material must never
    /// leave the platform keystore. Default denies until the provider supports it.
    fn public_key(&self, _key_id: &str) -> Result<Vec<u8>, KeyStoreError> {
        Err(KeyStoreError::UnsupportedProtection)
    }
    fn describe(&self, key_id: &str) -> Result<KeyDescriptor, KeyStoreError>;
    fn revoke(&mut self, key_id: &str) -> Result<(), KeyStoreError>;
}

/// Adds protocol/domain separation so a signature created for one Orbi
/// subsystem cannot be replayed as authorization in another subsystem.
pub struct DomainSeparatedKeyService<S> {
    store: S,
}

impl<S: PlatformKeyStore> DomainSeparatedKeyService<S> {
    pub fn new(store: S) -> Self {
        Self { store }
    }

    pub fn create_or_load(
        &mut self,
        descriptor: &KeyDescriptor,
    ) -> Result<OpaqueKeyHandle, KeyStoreError> {
        if !valid_key_id(&descriptor.key_id) {
            return Err(KeyStoreError::InvalidKeyId);
        }
        if descriptor.revoked {
            return Err(KeyStoreError::KeyRevoked);
        }
        if descriptor.protection == KeyProtection::SoftwareFallback {
            return Err(KeyStoreError::UnsupportedProtection);
        }
        let handle = self.store.create_or_load(descriptor)?;
        if handle.key_id() != descriptor.key_id || handle.purpose() != descriptor.purpose {
            return Err(KeyStoreError::WrongPurpose);
        }
        let actual = self.store.describe(handle.key_id())?;
        if actual.revoked {
            return Err(KeyStoreError::KeyRevoked);
        }
        if actual.purpose != descriptor.purpose
            || actual.protection != descriptor.protection
            || actual.protection == KeyProtection::SoftwareFallback
        {
            return Err(KeyStoreError::UnsupportedProtection);
        }
        Ok(handle)
    }

    pub fn sign(
        &mut self,
        handle: &OpaqueKeyHandle,
        purpose: KeyPurpose,
        payload: &[u8],
    ) -> Result<Vec<u8>, KeyStoreError> {
        if handle.purpose != purpose {
            return Err(KeyStoreError::WrongPurpose);
        }
        let descriptor = self.store.describe(handle.key_id())?;
        if descriptor.revoked {
            return Err(KeyStoreError::KeyRevoked);
        }
        if descriptor.purpose != purpose {
            return Err(KeyStoreError::WrongPurpose);
        }
        if descriptor.protection == KeyProtection::SoftwareFallback {
            return Err(KeyStoreError::UnsupportedProtection);
        }
        let message = domain_message(purpose, payload)?;
        self.store.sign(handle, &message)
    }

    pub fn verify(
        &self,
        handle: &OpaqueKeyHandle,
        purpose: KeyPurpose,
        payload: &[u8],
        signature: &[u8],
    ) -> Result<bool, KeyStoreError> {
        if handle.purpose != purpose {
            return Err(KeyStoreError::WrongPurpose);
        }
        let descriptor = self.store.describe(handle.key_id())?;
        if descriptor.revoked {
            return Err(KeyStoreError::KeyRevoked);
        }
        if descriptor.purpose != purpose {
            return Err(KeyStoreError::WrongPurpose);
        }
        if descriptor.protection == KeyProtection::SoftwareFallback {
            return Err(KeyStoreError::UnsupportedProtection);
        }
        let message = domain_message(purpose, payload)?;
        self.store.verify(handle, &message, signature)
    }

    pub fn public_key(&self, key_id: &str, purpose: KeyPurpose) -> Result<Vec<u8>, KeyStoreError> {
        if !valid_key_id(key_id) {
            return Err(KeyStoreError::InvalidKeyId);
        }
        let descriptor = self.store.describe(key_id)?;
        if descriptor.revoked {
            return Err(KeyStoreError::KeyRevoked);
        }
        if descriptor.purpose != purpose {
            return Err(KeyStoreError::WrongPurpose);
        }
        if descriptor.protection == KeyProtection::SoftwareFallback {
            return Err(KeyStoreError::UnsupportedProtection);
        }
        self.store.public_key(key_id)
    }

    pub fn revoke(&mut self, key_id: &str) -> Result<(), KeyStoreError> {
        if !valid_key_id(key_id) {
            return Err(KeyStoreError::InvalidKeyId);
        }
        self.store.revoke(key_id)
    }

    pub fn into_inner(self) -> S {
        self.store
    }
}

pub fn domain_message(purpose: KeyPurpose, payload: &[u8]) -> Result<Vec<u8>, KeyStoreError> {
    if payload.len() > MAX_SIGNING_PAYLOAD_BYTES {
        return Err(KeyStoreError::PayloadTooLarge);
    }
    let purpose_tag: &[u8] = match purpose {
        KeyPurpose::CapsuleSigning => b"CAPSULE\0",
        KeyPurpose::CapabilityApproval => b"CAPABILITY-APPROVAL\0",
        KeyPurpose::DeviceAttestation => b"DEVICE-ATTESTATION\0",
        KeyPurpose::UpdateManifest => b"UPDATE-MANIFEST\0",
        KeyPurpose::ExecutionProfile => b"EXECUTION-PROFILE\0",
    };
    let mut message =
        Vec::with_capacity(DOMAIN_PREFIX.len() + purpose_tag.len() + 8 + payload.len());
    message.extend_from_slice(DOMAIN_PREFIX);
    message.extend_from_slice(purpose_tag);
    message.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    message.extend_from_slice(payload);
    Ok(message)
}

fn valid_key_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || "_-.:".contains(ch))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct TestStore {
        keys: HashMap<String, (KeyDescriptor, Vec<u8>)>,
    }
    impl PlatformKeyStore for TestStore {
        fn create_or_load(&mut self, d: &KeyDescriptor) -> Result<OpaqueKeyHandle, KeyStoreError> {
            self.keys
                .entry(d.key_id.clone())
                .or_insert((d.clone(), Vec::new()));
            Ok(OpaqueKeyHandle {
                key_id: d.key_id.clone(),
                purpose: d.purpose,
            })
        }
        fn sign(&mut self, h: &OpaqueKeyHandle, m: &[u8]) -> Result<Vec<u8>, KeyStoreError> {
            let (d, _) = self.keys.get(&h.key_id).ok_or(KeyStoreError::KeyNotFound)?;
            if d.revoked {
                return Err(KeyStoreError::KeyRevoked);
            }
            // Deterministic fake signature for interface tests only.
            Ok(m.iter().rev().copied().collect())
        }
        fn verify(&self, h: &OpaqueKeyHandle, m: &[u8], sig: &[u8]) -> Result<bool, KeyStoreError> {
            Ok(self.sign_for_test(h, m)? == sig)
        }
        fn describe(&self, id: &str) -> Result<KeyDescriptor, KeyStoreError> {
            self.keys
                .get(id)
                .map(|x| x.0.clone())
                .ok_or(KeyStoreError::KeyNotFound)
        }
        fn revoke(&mut self, id: &str) -> Result<(), KeyStoreError> {
            self.keys
                .get_mut(id)
                .ok_or(KeyStoreError::KeyNotFound)?
                .0
                .revoked = true;
            Ok(())
        }
    }
    impl TestStore {
        fn sign_for_test(&self, h: &OpaqueKeyHandle, m: &[u8]) -> Result<Vec<u8>, KeyStoreError> {
            let (d, _) = self.keys.get(&h.key_id).ok_or(KeyStoreError::KeyNotFound)?;
            if d.revoked {
                return Err(KeyStoreError::KeyRevoked);
            }
            Ok(m.iter().rev().copied().collect())
        }
    }

    fn descriptor() -> KeyDescriptor {
        KeyDescriptor {
            key_id: "orbi-capability-root".into(),
            purpose: KeyPurpose::CapabilityApproval,
            protection: KeyProtection::HardwareBacked,
            created_at_unix: 1,
            revoked: false,
        }
    }

    #[test]
    fn signature_is_bound_to_subsystem_purpose() {
        let mut service = DomainSeparatedKeyService::new(TestStore::default());
        let handle = service.create_or_load(&descriptor()).unwrap();
        let signature = service
            .sign(&handle, KeyPurpose::CapabilityApproval, b"approval")
            .unwrap();
        assert!(service
            .verify(
                &handle,
                KeyPurpose::CapabilityApproval,
                b"approval",
                &signature
            )
            .unwrap());
        assert_eq!(
            service.sign(&handle, KeyPurpose::CapsuleSigning, b"approval"),
            Err(KeyStoreError::WrongPurpose)
        );
    }

    #[test]
    fn revoked_key_cannot_verify() {
        let mut service = DomainSeparatedKeyService::new(TestStore::default());
        let handle = service.create_or_load(&descriptor()).unwrap();
        let signature = service
            .sign(&handle, KeyPurpose::CapabilityApproval, b"approval")
            .unwrap();
        service.revoke(handle.key_id()).unwrap();
        assert_eq!(
            service.verify(
                &handle,
                KeyPurpose::CapabilityApproval,
                b"approval",
                &signature
            ),
            Err(KeyStoreError::KeyRevoked)
        );
    }

    #[test]
    fn software_fallback_is_not_accepted_as_a_trust_key() {
        let mut service = DomainSeparatedKeyService::new(TestStore::default());
        let mut d = descriptor();
        d.protection = KeyProtection::SoftwareFallback;
        assert_eq!(
            service.create_or_load(&d),
            Err(KeyStoreError::UnsupportedProtection)
        );
    }

    #[test]
    fn oversized_payload_is_rejected() {
        let mut service = DomainSeparatedKeyService::new(TestStore::default());
        let handle = service.create_or_load(&descriptor()).unwrap();
        assert_eq!(
            service.sign(
                &handle,
                KeyPurpose::CapabilityApproval,
                &vec![0; MAX_SIGNING_PAYLOAD_BYTES + 1]
            ),
            Err(KeyStoreError::PayloadTooLarge)
        );
    }
}
