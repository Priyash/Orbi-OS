# Kernel manifest v1

**Status: parser, canonical serializer, development-loader digest/entry verification, strict Ed25519 verification with a test key, and digest/signature tamper boot rejection are implemented. Production trust and rollback protection remain unimplemented.**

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

The parser and serializer do **not** authenticate anything by themselves. The active development UEFI loader reads the fixed-size manifest, checks exact image size and ELF entry offset, recomputes SHA-256 over the exact kernel file, and verifies the canonical signature with a pinned `ed25519-dalek` 2.2.0 no_std verifier before allocating/loading any PT_LOAD segment. The development image is signed by a separate tool using a fixed public test-vector seed; the loader accepts only its corresponding development key ID and public key. This is a test trust policy, not a release trust anchor. Production configuration still deliberately returns `EFI_SECURITY_VIOLATION` before opening or loading a kernel.

Before enabling production loading, integrate a reviewed/audited cryptographic implementation and hardware-rooted trusted key resolver, key rotation/revocation, and persistent hardware-backed anti-rollback. QEMU negative boots corrupt both the digest and signature and prove that the native-kernel marker is absent. Production unknown/bad-key, revoked-key and rollback cases remain mandatory.
