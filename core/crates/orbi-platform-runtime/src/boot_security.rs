//! Signed kernel manifest verification and two-phase anti-rollback contract.
//!
//! Cryptographic verification and rollback storage are platform adapters. A test
//! verifier is not a production trust root; production must resolve keys from a
//! hardware-rooted trust policy and persist rollback state in protected storage.

use crate::{sha256, RuntimeError, MAX_KERNEL_IMAGE_BYTES};

pub const KERNEL_MANIFEST_VERSION: u16 = 1;
pub const X86_64_ARCHITECTURE: u32 = 0x8664;
pub const KERNEL_MANIFEST_DOMAIN: [u8; 16] = *b"ORBI-KERNEL-V1\0\0";
pub const KERNEL_MANIFEST_MESSAGE_BYTES: usize = 16 + 2 + 4 + 8 + 8 + 8 + 32 + 32;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SignedKernelManifest {
    pub format_version: u16,
    pub architecture: u32,
    pub image_size: u64,
    pub entry_offset: u64,
    pub rollback_index: u64,
    pub key_id: [u8; 32],
    pub image_sha256: [u8; 32],
    pub signature: [u8; 64],
}

/// The adapter must resolve key_id through a trusted keyring and perform a real
/// signature verification over the exact canonical message bytes.
pub trait KernelSignatureVerifier {
    fn verify(
        &self,
        key_id: &[u8; 32],
        message: &[u8],
        signature: &[u8; 64],
    ) -> Result<bool, RuntimeError>;
}

/// Rollback updates are staged before handoff and confirmed only after a healthy
/// boot. A failed boot must leave the previous accepted floor intact.
pub trait KernelRollbackStore {
    fn accepted_floor(&self) -> Result<u64, RuntimeError>;
    fn stage_candidate(&mut self, rollback_index: u64) -> Result<(), RuntimeError>;
    fn confirm_candidate(&mut self, rollback_index: u64) -> Result<(), RuntimeError>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VerifiedKernelManifest {
    image_size: u64,
    entry_offset: u64,
    rollback_index: u64,
    image_sha256: [u8; 32],
}

impl VerifiedKernelManifest {
    pub const fn image_size(&self) -> u64 {
        self.image_size
    }
    pub const fn entry_offset(&self) -> u64 {
        self.entry_offset
    }
    pub const fn rollback_index(&self) -> u64 {
        self.rollback_index
    }
    pub const fn image_sha256(&self) -> [u8; 32] {
        self.image_sha256
    }

    /// Called only after the kernel reports successful health confirmation.
    pub fn confirm_healthy_boot<R: KernelRollbackStore>(
        &self,
        rollback: &mut R,
    ) -> Result<(), RuntimeError> {
        rollback.confirm_candidate(self.rollback_index)
    }
}

/// Serializes all security-relevant manifest fields in a stable, domain-separated
/// format. This exact byte sequence is what the platform signature adapter verifies.
pub fn canonical_kernel_manifest_message(
    manifest: &SignedKernelManifest,
) -> [u8; KERNEL_MANIFEST_MESSAGE_BYTES] {
    let mut message = [0u8; KERNEL_MANIFEST_MESSAGE_BYTES];
    let mut offset = 0;
    message[offset..offset + 16].copy_from_slice(&KERNEL_MANIFEST_DOMAIN);
    offset += 16;
    message[offset..offset + 2].copy_from_slice(&manifest.format_version.to_le_bytes());
    offset += 2;
    message[offset..offset + 4].copy_from_slice(&manifest.architecture.to_le_bytes());
    offset += 4;
    message[offset..offset + 8].copy_from_slice(&manifest.image_size.to_le_bytes());
    offset += 8;
    message[offset..offset + 8].copy_from_slice(&manifest.entry_offset.to_le_bytes());
    offset += 8;
    message[offset..offset + 8].copy_from_slice(&manifest.rollback_index.to_le_bytes());
    offset += 8;
    message[offset..offset + 32].copy_from_slice(&manifest.key_id);
    offset += 32;
    message[offset..offset + 32].copy_from_slice(&manifest.image_sha256);
    message
}

/// Verifies image bounds, digest, signature and rollback floor before staging a
/// candidate. No caller receives a verified token if any gate fails.
pub fn verify_signed_kernel<V: KernelSignatureVerifier, R: KernelRollbackStore>(
    manifest: &SignedKernelManifest,
    image: &[u8],
    verifier: &V,
    rollback: &mut R,
) -> Result<VerifiedKernelManifest, RuntimeError> {
    if manifest.format_version != KERNEL_MANIFEST_VERSION
        || manifest.architecture != X86_64_ARCHITECTURE
        || manifest.image_size == 0
        || manifest.image_size > MAX_KERNEL_IMAGE_BYTES
        || manifest.image_size != image.len() as u64
        || manifest.entry_offset >= manifest.image_size
        || manifest.key_id.iter().all(|byte| *byte == 0)
        || manifest.signature.iter().all(|byte| *byte == 0)
    {
        return Err(RuntimeError::InvalidInput);
    }
    if sha256(image) != manifest.image_sha256 {
        return Err(RuntimeError::IntegrityFailure);
    }
    let floor = rollback.accepted_floor()?;
    if manifest.rollback_index < floor {
        return Err(RuntimeError::IntegrityFailure);
    }
    let message = canonical_kernel_manifest_message(manifest);
    if !verifier.verify(&manifest.key_id, &message, &manifest.signature)? {
        return Err(RuntimeError::IntegrityFailure);
    }
    rollback.stage_candidate(manifest.rollback_index)?;
    Ok(VerifiedKernelManifest {
        image_size: manifest.image_size,
        entry_offset: manifest.entry_offset,
        rollback_index: manifest.rollback_index,
        image_sha256: manifest.image_sha256,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestVerifier;
    impl KernelSignatureVerifier for TestVerifier {
        fn verify(
            &self,
            key_id: &[u8; 32],
            message: &[u8],
            signature: &[u8; 64],
        ) -> Result<bool, RuntimeError> {
            if key_id != &[0x11; 32] {
                return Ok(false);
            }
            let first = sha256(message);
            let mut reversed = [0u8; KERNEL_MANIFEST_MESSAGE_BYTES];
            for (dst, src) in reversed.iter_mut().zip(message.iter().rev()) {
                *dst = *src;
            }
            let second = sha256(&reversed);
            Ok(signature[..32] == first && signature[32..] == second)
        }
    }

    #[derive(Default)]
    struct TestRollback {
        floor: u64,
        staged: Option<u64>,
        confirmed: Option<u64>,
    }
    impl KernelRollbackStore for TestRollback {
        fn accepted_floor(&self) -> Result<u64, RuntimeError> {
            Ok(self.floor)
        }
        fn stage_candidate(&mut self, index: u64) -> Result<(), RuntimeError> {
            if index < self.floor {
                return Err(RuntimeError::IntegrityFailure);
            }
            self.staged = Some(index);
            Ok(())
        }
        fn confirm_candidate(&mut self, index: u64) -> Result<(), RuntimeError> {
            if self.staged != Some(index) {
                return Err(RuntimeError::InvalidTransition);
            }
            self.floor = self.floor.max(index);
            self.confirmed = Some(index);
            self.staged = None;
            Ok(())
        }
    }

    fn signed_manifest(image: &[u8]) -> SignedKernelManifest {
        let mut manifest = SignedKernelManifest {
            format_version: KERNEL_MANIFEST_VERSION,
            architecture: X86_64_ARCHITECTURE,
            image_size: image.len() as u64,
            entry_offset: 16,
            rollback_index: 8,
            key_id: [0x11; 32],
            image_sha256: sha256(image),
            signature: [0; 64],
        };
        let message = canonical_kernel_manifest_message(&manifest);
        manifest.signature[..32].copy_from_slice(&sha256(&message));
        let mut reversed = [0u8; KERNEL_MANIFEST_MESSAGE_BYTES];
        for (dst, src) in reversed.iter_mut().zip(message.iter().rev()) {
            *dst = *src;
        }
        manifest.signature[32..].copy_from_slice(&sha256(&reversed));
        manifest
    }

    #[test]
    fn verifies_signed_kernel_and_stages_rollback_without_confirming_it() {
        let image = [0x42u8; 128];
        let manifest = signed_manifest(&image);
        let mut rollback = TestRollback {
            floor: 7,
            ..TestRollback::default()
        };
        let verified =
            verify_signed_kernel(&manifest, &image, &TestVerifier, &mut rollback).unwrap();
        assert_eq!(verified.image_size(), 128);
        assert_eq!(verified.entry_offset(), 16);
        assert_eq!(verified.rollback_index(), 8);
        assert_eq!(rollback.staged, Some(8));
        assert_eq!(rollback.floor, 7);
        verified.confirm_healthy_boot(&mut rollback).unwrap();
        assert_eq!(rollback.floor, 8);
        assert_eq!(rollback.confirmed, Some(8));
    }

    #[test]
    fn rejects_digest_tampering_before_staging_rollback() {
        let image = [0x42u8; 128];
        let manifest = signed_manifest(&image);
        let mut altered = image;
        altered[0] ^= 1;
        let mut rollback = TestRollback {
            floor: 7,
            ..TestRollback::default()
        };
        assert_eq!(
            verify_signed_kernel(&manifest, &altered, &TestVerifier, &mut rollback),
            Err(RuntimeError::IntegrityFailure)
        );
        assert_eq!(rollback.staged, None);
    }

    #[test]
    fn rejects_invalid_signature_without_staging_rollback() {
        let image = [0x42u8; 128];
        let mut manifest = signed_manifest(&image);
        manifest.signature[0] ^= 1;
        let mut rollback = TestRollback::default();
        assert_eq!(
            verify_signed_kernel(&manifest, &image, &TestVerifier, &mut rollback),
            Err(RuntimeError::IntegrityFailure)
        );
        assert_eq!(rollback.staged, None);
    }

    #[test]
    fn rejects_rollback_and_malformed_manifest_fields() {
        let image = [0x42u8; 128];
        let mut manifest = signed_manifest(&image);
        let mut rollback = TestRollback {
            floor: 9,
            ..TestRollback::default()
        };
        assert_eq!(
            verify_signed_kernel(&manifest, &image, &TestVerifier, &mut rollback),
            Err(RuntimeError::IntegrityFailure)
        );
        manifest.rollback_index = 10;
        manifest.entry_offset = manifest.image_size;
        assert_eq!(
            verify_signed_kernel(&manifest, &image, &TestVerifier, &mut rollback),
            Err(RuntimeError::InvalidInput)
        );
        assert_eq!(rollback.staged, None);
    }

    #[test]
    fn rollback_confirmation_requires_staged_candidate() {
        let mut rollback = TestRollback::default();
        assert_eq!(
            rollback.confirm_candidate(2),
            Err(RuntimeError::InvalidTransition)
        );
    }
}
