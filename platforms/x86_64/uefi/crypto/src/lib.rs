#![no_std]
#![forbid(unsafe_code)]

//! Small no_std Ed25519 verification boundary for the x86_64 UEFI loader.
//! Public-key selection and trust policy are deliberately outside this crate.

#[cfg(not(test))]
use core::panic::PanicInfo;
use ed25519_dalek::{Signature, VerifyingKey};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct OrbiEd25519PublicKey {
    pub bytes: [u8; 32],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct OrbiEd25519Message {
    pub bytes: [u8; 110],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct OrbiEd25519Signature {
    pub bytes: [u8; 64],
}

pub fn verify_ed25519(public_key: &[u8; 32], message: &[u8], signature: &[u8; 64]) -> bool {
    let Ok(key) = VerifyingKey::from_bytes(public_key) else {
        return false;
    };
    let signature = Signature::from_bytes(signature);
    key.verify_strict(message, &signature).is_ok()
}

/// C ABI uses fixed-size repr(C) values, avoiding raw pointers and unsafe slice
/// construction at the Rust boundary. The message is the canonical 110-byte
/// kernel-manifest v1 signature input.
#[no_mangle]
pub extern "C" fn orbi_ed25519_verify(
    public_key: OrbiEd25519PublicKey,
    message: OrbiEd25519Message,
    signature: OrbiEd25519Signature,
) -> u32 {
    if verify_ed25519(&public_key.bytes, &message.bytes, &signature.bytes) {
        1
    } else {
        0
    }
}

#[cfg(not(test))]
#[panic_handler]
fn panic(_info: &PanicInfo<'_>) -> ! {
    loop {
        core::hint::spin_loop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn decode<const N: usize>(hex: &str) -> [u8; N] {
        assert_eq!(hex.len(), N * 2);
        let mut out = [0u8; N];
        for (i, byte) in out.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap();
        }
        out
    }

    #[test]
    fn rfc8032_empty_message_vector_verifies_strictly() {
        let public_key = decode::<32>(
            "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a",
        );
        let signature = decode::<64>(
            "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e06522490155             5fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b"
                .replace(' ', "")
                .as_str(),
        );
        assert!(verify_ed25519(&public_key, b"", &signature));
        let mut invalid = signature;
        invalid[0] ^= 1;
        assert!(!verify_ed25519(&public_key, b"", &invalid));
        assert!(!verify_ed25519(&public_key, b"changed", &signature));
    }

    #[test]
    fn c_abi_accepts_only_the_exact_canonical_message_signature() {
        let seed = decode::<32>(
            "9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60",
        );
        let signing_key = SigningKey::from_bytes(&seed);
        let mut message = [0u8; 110];
        message[..16].copy_from_slice(b"ORBI-KERNEL-V1\0\0");
        message[16] = 1;
        let signature = signing_key.sign(&message).to_bytes();
        let result = orbi_ed25519_verify(
            OrbiEd25519PublicKey {
                bytes: signing_key.verifying_key().to_bytes(),
            },
            OrbiEd25519Message { bytes: message },
            OrbiEd25519Signature { bytes: signature },
        );
        assert_eq!(result, 1);
        let mut corrupted = signature;
        corrupted[63] ^= 0x80;
        assert_eq!(
            orbi_ed25519_verify(
                OrbiEd25519PublicKey {
                    bytes: signing_key.verifying_key().to_bytes(),
                },
                OrbiEd25519Message { bytes: message },
                OrbiEd25519Signature { bytes: corrupted },
            ),
            0
        );
    }
}
