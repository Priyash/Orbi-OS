# TPM 2.0 NV rollback counter

**Status:** TPM2 NV command codec, bounded retry handling, strict public-area/name validation, release-epoch policy and the gated UEFI TCG2 call path are implemented. Production boot remains disabled by default. Real TPM/firmware qualification, provisioning tooling and a protected authorization session remain open.

## Counter index contract

The Orbi counter uses NV index `0x0180B100`. The loader accepts only an index with:

- Name algorithm SHA-256 and an empty authorization policy.
- Data size exactly 8 bytes.
- NV type `TPMA_NV_COUNTER`.
- `TPMA_NV_AUTHREAD`, `TPMA_NV_AUTHWRITE`, `TPMA_NV_NO_DA` and `TPMA_NV_WRITTEN`.
- `TPMA_NV_ORDERLY` clear. The loader rejects an orderly index because a deferred write is not an acceptable rollback high-water mark.
- No unexpected attribute bits.

The loader validates the complete `TPMS_NV_PUBLIC` area and recomputes the SHA-256 NV Name before using the index. It uses `NV_ReadPublic`, `NV_Read` and `NV_Increment`; TPM responses and authorization areas are length-checked. `TPM_RC_RETRY` is retried at most three times. Other TPM errors fail closed.

## Per-device baseline and authenticated configuration

A TPM NV counter does not have a portable zero starting value. Provisioning must define the counter index, perform an initial increment so the index is written/readable, and read the resulting initial value as the device baseline.

The baseline and 32-byte index authorization value are stored in the UEFI variable `OrbiTpmCounterAuth` under vendor GUID `4F524249-4B59-5354-9AC1-2E3D4F524249`. Its attributes must be exactly `0x23`: non-volatile, boot-service accessible and time-based authenticated-write; runtime access must be absent. This prevents the running OS from retrieving the index authorization value through UEFI Runtime Services.

The variable payload is exactly 56 bytes, little-endian:

| Offset | Bytes | Field |
|---:|---:|---|
| 0 | 8 | Magic `ORBITPC1` |
| 8 | 2 | Version 1 |
| 10 | 2 | Header size 24 |
| 12 | 4 | Total size 56 |
| 16 | 8 | TPM counter baseline |
| 24 | 32 | NV index authorization value |

The parser rejects wrong lengths, magic/version/header/total fields, a zero baseline and a zero authorization value.

## Release policy

The manifest `rollback_index` is a release epoch starting at zero and must increase by exactly one for each release. The loader computes:

`target = device_baseline + manifest.rollback_index`

After checking for integer overflow, the loader reads the TPM counter:

- If current equals target, the image is already admitted and can boot again.
- If current equals target minus one, the loader increments once, rereads and requires the result to equal target.
- If current is greater than target, the image is a rollback and is rejected.
- If target skips more than one value ahead, the image is rejected.

If power is lost after the increment but before kernel entry, retrying the same release is idempotent; the previous release remains blocked. Recovery media must therefore carry the current release epoch or a later one.

## Security boundary and qualification

The TPM command path uses a TPM password authorization session. The 32-byte index authorization value is sent in the TPM command authorization area; TCG2 SubmitCommand does not provide command-channel encryption. The value is held in a non-runtime authenticated variable and command/config buffers are explicitly cleared, but physical TPM-bus confidentiality is a residual risk. A protected HMAC/policy session and independent security review are required before production qualification.

`ORBI_PRODUCTION_BOOT_QUALIFIED` defaults to `0`. The normal production EFI image therefore remains fail-closed after manifest verification. `BOOTX64-TPM-CHECK.EFI` compiles and links the qualified code path for CI, but is not packaged as the boot image and has not been hardware-boot qualified. There is not yet a real TPM/swtpm positive boot test or a production provisioning utility.

## Regression coverage

Host tests cover configuration parsing and attributes, counter command framing, NV public-area and Name validation, TPM retry handling, authentication rejection, malformed responses, nonzero baselines, idempotent same-release boots, rollback rejection and skipped-release rejection.
