# Milestone 5.1 — Native UEFI kernel loader and first kernel entry

**Development boot: CI-verified. TPM2 rollback path: implemented and host-tested. Production trusted boot: still gated on hardware qualification and provisioning.**

The x86_64 UEFI development path boots the native kernel under QEMU/OVMF. Baseline CI [run #351](https://github.com/Priyash/Orbi-OS/actions/runs/52596220656) passed both jobs on the initial TPM integration commit; the expanded fault-injection and architecture-specification changes in the current revision require their own full CI validation. The production loader verifies the signed manifest against the authenticated trust store and contains a compile-gated TPM2 NV rollback path. The normal production image remains fail-closed because no real Secure Boot + TPM platform has yet been provisioned and qualified.

## Delivered

- Versioned x86_64 static ELF64 kernel image contract with explicit no-relocation policy.
- Python and freestanding C ELF validators reject malformed headers/tables, out-of-bounds ranges, overlaps, dynamic/interpreter images, invalid entry provenance, and W+X segments.
- UEFI Loaded Image and Simple File System integration to open bounded root-volume `KERNEL.ELF` and fixed-size `KERNEL.MAN` FAT 8.3 manifest.
- PT_LOAD allocation into `EfiLoaderCode`, bounded image reads, BSS zero-fill, and a dedicated 16-page `EfiLoaderData` kernel stack.
- Bounded memory-map capture and four-attempt stale-key `ExitBootServices` retry. Only `EFI_INVALID_PARAMETER` triggers a map refresh; after successful exit, the loader makes no further boot-service calls.
- Handoff ABI v2 (152 bytes) carries the map key, descriptor metadata, kernel range/entry, memory-map physical address and byte length, plus stack base and size.
- Loader and kernel validate memory ownership, descriptor stride/count/size, physical bounds, sorted non-overlapping descriptors, stack/map/handoff ownership and executable entry provenance.
- Freestanding SHA-256 with known-answer tests and pinned `ed25519-dalek` 2.2.0 no_std verifier. The development loader verifies exact image digest and test-key signature. The production path reads the authenticated `OrbiTrustKeys` variable, resolves SHA-256-derived key IDs, rejects revoked/unknown keys and verifies the manifest signature.
- QEMU/OVMF positive development boot requires both loader and kernel markers. Digest and Ed25519 signature tamper boots must never reach the native-kernel marker.
- TPM2 NV counter codec for `NV_ReadPublic`, `NV_Read` and `NV_Increment`; exact counter index, attributes, public-area layout and SHA-256 NV Name validation; bounded `TPM_RC_RETRY` handling; strict TPM response/auth-area validation.
- Per-device TPM baseline/config parser and gated UEFI TCG2 `SubmitCommand` adapter. The loader computes baseline + signed manifest rollback index, permits an idempotent same-release boot, advances exactly one counter value, rereads the counter and rejects rollback/skipped releases.
- Dedicated `BOOTX64-TPM-CHECK.EFI` compile/link target exercises the production-qualified TPM loader code path in CI without enabling it in the packaged production boot image.
- Host TPM regression tests cover config-field mutation, exact variable attributes, every required/unexpected NV attribute bit, malformed public area and NV Name, response framing, auth areas, TPM errors, retry exhaustion, nonzero baselines, idempotence, rollback, skipped epochs, counter overflow and an increment whose response is lost.
- Trust-store tests cover exact firmware variable policy, length bounds, header mutation, key ID derivation, duplicate active IDs, revoked IDs, key/revocation collisions and lookup failure cases.

## Security boundary — do not weaken

- Production EFI defaults to `ORBI_DEV_UNSIGNED_BOOT=0`. It requires `SecureBoot=1`, `SetupMode=0`, `AuditMode=0`, an authenticated trust-store variable and a valid signed kernel manifest.
- `ORBI_PRODUCTION_BOOT_QUALIFIED` defaults to `0`. With that default, production loading returns `EFI_SECURITY_VIOLATION` before kernel segment allocation. The TPM-check EFI image only compile-links the gated path; it is not the production boot artifact.
- The TPM index authorization value is currently carried in a TPM password session. TCG2 `SubmitCommand` does not encrypt the command channel. A protected HMAC/policy session, independent security review and platform-specific TPM transport analysis remain required.
- The authenticated variable's time-based write protection is delegated to firmware. Provisioning and rotation tooling, recovery policy, and qualification of actual firmware enforcement remain open.
- The development test key is not a production trust anchor. ELF structural validation, a valid digest, and QEMU boot success do not establish production trust.

## Remaining production P0 gates

1. Provision and qualify `OrbiTrustKeys` and `OrbiTpmCounterAuth` on a named Secure Boot + TPM2 platform; test firmware authenticated-variable enforcement.
2. Replace the password authorization session with a reviewed protected HMAC/policy-session design where supported; assess TPM transport confidentiality and bus threat model.
3. Add real TPM2 or `swtpm` integration tests, including power interruption around `NV_Increment`, TPM reset, unavailable TPM, malformed transport responses and recovery media.
4. Add production negative boot tests for unknown/bad key, revoked key, digest mismatch, rollback, malformed manifest and resource exhaustion; prove no native-kernel marker is reached.
5. Complete independent cryptographic review of the pinned Ed25519 integration, reproducible production signing, provenance and SBOM verification.
6. Qualify the loader on named physical x86_64 UEFI and AArch64 UEFI reference hardware. The current native loader is x86_64; AArch64 is a separate port milestone.

## Continuation status\n\nMilestones 5.2 and 5.3 have been started on the same branch. The 5.2 security design intentionally leaves the production gate closed; 5.3 adds a cross-compiled AArch64 kernel/ABI foundation only. Neither milestone is complete until its remaining implementation and hardware/QEMU gates are satisfied.\n\n## Scope controls

A passing QEMU/OVMF run proves the x86_64 development UEFI-to-kernel entry path. It does not prove production Secure Boot, real TPM persistence, hardware-backed key provisioning, physical-device compatibility, page-table activation, interrupt/timer bring-up, scheduler readiness or production OS readiness.

## Continuation rules

Continue all milestone work on the existing `milestone/5.1-native-uefi-kernel-loader` branch until the user explicitly authorizes a branch change. Do not open or merge a pull request without explicit authorization. Batch related changes into a single coherent commit and allow the full CI workflow to finish before the next commit.
