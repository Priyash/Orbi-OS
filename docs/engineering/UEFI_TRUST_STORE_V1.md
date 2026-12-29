# UEFI authenticated trust store v1

**Status:** bounded parser, key-ID validation, revocation lookup and production loader integration are implemented. Secure Boot firmware qualification, provisioning tooling and TPM anti-rollback remain open.

## Variable contract

The production loader reads the variable named `OrbiTrustKeys` under vendor GUID:

`4F524249-4B59-5354-9AC1-2E3D4F524249`

It requires all of the following firmware state:

- Global `SecureBoot` equals 1.
- Global `SetupMode` equals 0.
- Global `AuditMode` equals 0.
- The trust variable is non-volatile, boot-service accessible, runtime accessible and has `EFI_VARIABLE_TIME_BASED_AUTHENTICATED_WRITE_ACCESS` set.
- The returned attribute mask must be exactly `0x27`. Legacy authenticated-write, enhanced-authenticated-access and unknown attribute combinations are rejected.

The loader relies on firmware's authenticated-variable implementation to validate writes. It does not parse or independently validate the variable's authentication descriptor. The variable is read with UEFI Runtime Services `GetVariable`; the loader checks the returned attributes and validates the payload format.

## Binary format

The record is little-endian and has an exact 32-byte header:

| Offset | Bytes | Field | Requirement |
|---:|---:|---|---|
| 0 | 8 | Magic | `ORBITKS1` |
| 8 | 2 | Version | 1 |
| 10 | 2 | Header size | 32 |
| 12 | 4 | Total size | Exact variable payload length |
| 16 | 8 | Generation | Nonzero; informational until backed by monotonic storage |
| 24 | 2 | Active key count | 1–16 |
| 26 | 2 | Revoked key count | 0–32 |
| 28 | 4 | Reserved | Must be zero |

The header is followed by active key records (64 bytes each), then revoked key IDs (32 bytes each).

Each active key record contains:

- Key ID: SHA-256 of the exact 32-byte Ed25519 public key.
- Public key: 32-byte Ed25519 verification key.

The parser rejects invalid lengths, unknown versions, nonzero reserved fields, zero generation, out-of-range counts, zero keys, key-ID/hash mismatches, duplicate active IDs, duplicate revoked IDs, and any key present in both active and revoked sets. Lookup rejects unknown or revoked IDs.

## Loader behavior and limits

The production loader resolves the manifest key ID from this store and verifies the canonical manifest signature using the pinned no_std Ed25519 verifier. It then deliberately returns `EFI_SECURITY_VIOLATION` before allocating kernel segments or transferring control: persistent TPM-backed anti-rollback is not yet integrated.

The `generation` field is not itself an anti-rollback mechanism. Authenticated variable writes protect the variable update path according to firmware policy, but a separate hardware-backed monotonic counter is still required to prevent restoring an older authenticated keyset or kernel release.

The development QEMU path uses a separate fixed test key and does not exercise the production Secure Boot variable path. A production positive boot test requires Secure Boot firmware with an enrolled authenticated trust variable; that hardware/firmware qualification remains pending.

## Regression coverage

- Host tests cover parser bounds, SHA-256 key-ID derivation, malformed fields, key lookup, revoked-key rejection and Secure Boot / Setup Mode / Audit Mode / variable-attribute policy.
- Production EFI cross-compiles and links the resolver.
- QEMU development tests cover valid signed boot and digest/signature tamper rejection; they do not prove Secure Boot firmware behavior or TPM anti-rollback.
