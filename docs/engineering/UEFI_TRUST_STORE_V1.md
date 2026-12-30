# UEFI authenticated trust store v1

**Status:** bounded parser, key-ID validation, revocation lookup and production loader integration are implemented and CI-tested. TPM2 rollback code is integrated behind a production compile gate. Firmware qualification and provisioning remain open.

## Variable contract

The production loader reads `OrbiTrustKeys` under vendor GUID `4F524249-4B59-5354-9AC1-2E3D4F524249`. It requires `SecureBoot=1`, `SetupMode=0`, `AuditMode=0`, and exact variable attributes `0x27` (non-volatile, boot-service, runtime and time-based authenticated-write). Legacy authenticated-write, enhanced-authenticated-access and unknown combinations are rejected.

The loader delegates authenticated writes to firmware. It does not parse the variable's authentication descriptor. Firmware enforcement must be verified on the selected platform.

## Binary format

The record is little-endian with an exact 32-byte header:

| Offset | Bytes | Field | Requirement |
|---:|---:|---|---|
| 0 | 8 | Magic | `ORBITKS1` |
| 8 | 2 | Version | 1 |
| 10 | 2 | Header size | 32 |
| 12 | 4 | Total size | Exact payload length |
| 16 | 8 | Generation | Nonzero |
| 24 | 2 | Active key count | 1–16 |
| 26 | 2 | Revoked key count | 0–32 |
| 28 | 4 | Reserved | Zero |

Each active key record is 64 bytes: SHA-256 key ID followed by the 32-byte Ed25519 public key. Revoked IDs follow the active records. Parser rejects malformed lengths, fields, counts, zero values, key-ID/hash mismatch, duplicates and active/revoked collisions.

## Loader and anti-rollback behavior

The production loader resolves the manifest key ID, rejects unknown/revoked keys and verifies the canonical manifest signature using the pinned no_std Ed25519 verifier. It then obtains the TPM counter configuration and calls the TCG2 TPM2 NV adapter when `ORBI_PRODUCTION_BOOT_QUALIFIED=1`. The normal production build keeps that macro at zero and returns `EFI_SECURITY_VIOLATION` before allocating kernel segments.

The trust-store generation is not itself a rollback mechanism. The TPM2 release counter is documented in `TPM2_ROLLBACK_COUNTER.md`. Authenticated-variable provisioning/rotation, actual firmware tests, protected TPM sessions and independent cryptographic review remain open.

## Regression coverage

Host tests exercise all variable-policy bits, header-byte mutation, truncated/oversized input, declared-size mismatch, zero generation, count limits, reserved fields, key-ID hash mismatch, zero keys, duplicate active IDs, revoked IDs, active/revoked collisions, lookup of unknown/revoked keys and invalid lookup arguments. CI also compiles and links the production resolver.
