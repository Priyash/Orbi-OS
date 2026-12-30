# TPM 2.0 NV rollback counter

**Status:** TPM2 command codec, strict public-area/name validation, release policy and gated UEFI TCG2 path are implemented. Host fault-injection tests are extensive. Production boot remains disabled by default pending hardware qualification, provisioning and protected authorization.

## Counter contract

Fixed NV index: `0x0180B100`. The loader accepts only SHA-256 name algorithm, empty authorization policy, 8-byte data, counter NV type, AUTHREAD, AUTHWRITE, NO_DA and WRITTEN attributes. ORDERLY and all unexpected attribute bits are rejected. The complete NV public area is parsed and the SHA-256 NV Name recomputed before read/increment.

The command codec uses `NV_ReadPublic`, `NV_Read` and `NV_Increment`. Command/response lengths, tags, return codes, parameter sizes, session response fields and authorization framing are validated. `TPM_RC_RETRY` is retried at most three times; all other errors fail closed.

## Per-device configuration

`OrbiTpmCounterAuth` is read under the Orbi vendor GUID. Attributes must equal `0x23`: non-volatile, boot-service and time-based authenticated-write, with runtime access absent. Its exact 56-byte payload is:

| Offset | Bytes | Field |
|---:|---:|---|
| 0 | 8 | Magic `ORBITPC1` |
| 8 | 2 | Version 1 |
| 10 | 2 | Header size 24 |
| 12 | 4 | Total size 56 |
| 16 | 8 | Per-device counter baseline |
| 24 | 32 | TPM NV authorization value |

The parser rejects wrong length, magic, version, header size, total size, zero baseline and zero authorization. Provisioning must create the NV index, initialize it once, read its actual value as baseline, then install this authenticated configuration. The baseline is device-specific; it must never be assumed to be zero.

## Release policy

The signed manifest's rollback index is a release epoch. The loader computes `target = baseline + rollback_index` after overflow checking. Current == target is idempotent; current == target - 1 is incremented once and reread; current greater than target is rollback; a jump larger than one is rejected. If power fails after increment but before kernel entry, retrying the same release is safe and idempotent.

## Test coverage

The host test suite exercises:
- Configuration exact-length, null-pointer, all header-byte mutation, zero-baseline, zero-auth and exact attribute-mask checks.
- All required NV attribute bits individually removed and all unexpected bits individually added.
- Malformed public-area lengths, index, name algorithm, policy size, data size, name size, name algorithm and digest.
- Malformed TPM response tags, total lengths, parameter/data lengths, nonce, session attributes, HMAC size and TPM error return codes.
- Callback/transport failure at each command stage, oversized responses, bounded retry-once success and retry exhaustion.
- Wrong authorization, wrong index, zero authorization, nonzero baseline, same-release idempotence, rollback, skipped epoch, UINT64_MAX boundaries and power loss after a successful increment whose response is lost.

## Production limitations

The loader currently uses a TPM password authorization session. TCG2 `SubmitCommand` does not encrypt that command channel. The authorization value is read from a non-runtime authenticated variable, but authenticated-write protects mutation, not confidentiality: other pre-boot applications may still read the variable. A TPM-sealed secret or protected HMAC/policy session and independent security review are required. Provisioning/rotation tooling and real TPM2/`swtpm` integration tests are not yet delivered. `BOOTX64-TPM-CHECK.EFI` only compile-links the gated path; `ORBI_PRODUCTION_BOOT_QUALIFIED` remains zero in the normal production target.
