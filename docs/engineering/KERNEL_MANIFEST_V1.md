# Kernel manifest v1

**Status: parser, canonical serializer, development Ed25519 verification, Secure Boot authenticated-variable key resolution, revoked-key lookup and tamper-rejection tests are implemented. TPM-backed rollback and production hardware qualification remain open.**

The manifest is a fixed-length, little-endian record. Its purpose is to bind an x86_64 kernel image's exact bytes, entry offset, signing-key identity and rollback index to a signature. The v1 signature field is reserved for Ed25519 (64 bytes). A parsed manifest is untrusted input until a production verifier has validated the signature against a trusted, non-revoked key and the image digest has been recomputed.

## Binary layout

Total record size: **168 bytes**. No trailing data, extensions, padding or alternate header sizes are accepted in v1.

| Offset | Bytes | Field | Validation |
|---:|---:|---|---|
| 0 | 8 | Magic `ORBIKMF1` | Exact match |
| 8 | 2 | Format version | Little-endian, exactly 1 |
| 10 | 2 | Header size | Little-endian, exactly 168 |
| 12 | 4 | Architecture | Little-endian x86_64 value `0x8664` |
| 16 | 8 | Image size | 1 byte through 512 MiB; must equal file size |
| 24 | 8 | Entry offset | Less than image size; must match validated ELF entry relative to load base |
| 32 | 8 | Rollback index | Monotonic version supplied by signed release metadata |
| 40 | 32 | Key ID | Nonzero identifier resolved by trusted key policy |
| 72 | 32 | SHA-256 image digest | Nonzero; verifier must recompute over exact image bytes |
| 104 | 64 | Ed25519 signature | Nonzero; verified over canonical message below |

## Canonical signed message

The signature input is exactly **110 bytes**:

1. 16-byte domain separator: `ORBI-KERNEL-V1\0\0`
2. Format version (2-byte little-endian)
3. Architecture (4-byte little-endian)
4. Image size (8-byte little-endian)
5. Entry offset (8-byte little-endian)
6. Rollback index (8-byte little-endian)
7. Key ID (32 bytes)
8. SHA-256 image digest (32 bytes)

The signature field itself is excluded from the signed message. The domain separator prevents cross-protocol signature reuse. All fields are serialized explicitly; native C/Rust struct layout is never signed.

## Implemented checks

- Exact 168-byte length, magic, version and header-size validation.
- x86_64 architecture restriction.
- Bounded nonzero image size and in-range entry offset.
- Nonzero key ID, image digest and signature fields.
- Deterministic 110-byte canonical message serializer.
- C host tests for malformed length, magic, version, architecture, image bounds, entry bounds and zero security fields.
- Parser is compiled into both production and development EFI application images and its host tests run in CI.

## Security boundary and remaining integration

The parser and serializer do **not** authenticate anything by themselves. The development UEFI loader checks image size, ELF entry correspondence, exact-file SHA-256 and a strict Ed25519 signature against a fixed test key before loading segments. The production loader instead requires `SecureBoot=1`, `SetupMode=0`, `AuditMode=0`, and a non-volatile `OrbiTrustKeys` UEFI variable with the time-based authenticated-write attribute. It resolves the manifest key ID against the variable's active key records, rejects revoked/unknown keys, and verifies the signature with the pinned `ed25519-dalek` 2.2.0 no_std verifier. The production path still returns `EFI_SECURITY_VIOLATION` after manifest verification and before PT_LOAD allocation because TPM-backed anti-rollback is not integrated. The development test key is not a release trust anchor.

Before enabling production loading, qualify the authenticated-variable path on Secure Boot firmware, provide keyset provisioning/rotation tooling, complete cryptographic review, and integrate a persistent TPM-backed rollback counter. QEMU development negative boots corrupt both digest and signature and prove that the native-kernel marker is absent. Production unknown/bad-key, revoked-key and rollback cases remain mandatory.
