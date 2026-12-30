# Kernel manifest v1

**Status:** fixed-size parser, canonical serializer, exact-image SHA-256 verification, development signature verification and production authenticated trust-store resolution are implemented. TPM2 anti-rollback code is integrated behind a disabled-by-default production gate.

The manifest is a fixed 168-byte little-endian record binding architecture, exact kernel image bytes, entry offset, release rollback index and signer identity. It uses a domain-separated 110-byte canonical Ed25519 message. No extensions, padding or trailing bytes are accepted in v1.

| Offset | Bytes | Field |
|---:|---:|---|
| 0 | 8 | Magic `ORBIKMF1` |
| 8 | 2 | Version 1 |
| 10 | 2 | Header size 168 |
| 12 | 4 | Architecture: x86_64 `0x8664` |
| 16 | 8 | Image size |
| 24 | 8 | Entry offset |
| 32 | 8 | Rollback index |
| 40 | 32 | Key ID |
| 72 | 32 | SHA-256 image digest |
| 104 | 64 | Ed25519 signature |

The loader verifies exact file size, validated ELF entry correspondence, recomputed SHA-256 digest and signature. Production resolves the key from `OrbiTrustKeys`, rejects unknown/revoked keys and verifies the signature. The TPM2 path maps the signed rollback index to a per-device monotonic counter target and requires an exact read-back after increment.

The production boot gate remains closed by default. `BOOTX64-TPM-CHECK.EFI` compile-links the qualified path but is not a hardware-qualified production image. See `UEFI_TRUST_STORE_V1.md` and `TPM2_ROLLBACK_COUNTER.md`.

QEMU/OVMF development tests prove valid boot and reject digest/signature tampering before kernel entry. Production negative boot tests for unknown/revoked keys, rollback, malformed manifests and resource exhaustion, plus Secure Boot/TPM hardware qualification, remain mandatory.
