# Validation report — Milestones 4.7 and 4.8

Date: 2026-12-29

## Branch and revision

- Branch: `milestone/4.7-5.0-native-os`
- Validated commit: `b7ef917298a92ecf31c0f52dbf5f1565c37578b4`
- GitHub Actions: [run #52531596601](https://github.com/Priyash/Orbi-OS/actions/runs/52531596601)
- Result: both required jobs passed.

## Milestone 4.7 — OS capability and privacy foundation

- Device-profile-aware service discovery and headless/constrained degradation.
- Sensitive services require the declared secure-storage capability; service authorization rejects services unavailable on the device.
- Profile feature strings cannot override the explicit secure-storage and background-execution capability flags.
- Permission grants are purpose-bound, time-bounded, one-shot-capable and revocable.
- A bounded hash-chained host-reference privacy audit records grants, allowed/denied access, expiry and revocation. Purpose text is represented by a digest in the audit record.
- Notification quiet mode is owner-scoped, bounded and preserves critical notification eligibility.
- Regression coverage includes malformed profiles, unavailable service authorization, capability spoofing, permission expiry/revocation and audit-chain tampering/retention.

## Milestone 4.8 — x86_64 UEFI bootstrap

- PE32+ x86_64 UEFI application and FAT12 removable-media image build.
- Bounded UEFI memory-map capture retains the firmware map key and descriptor metadata.
- Bounded `ExitBootServices` retry refreshes the map only after a stale-key response.
- C/Rust handoff layout and native C validation cover image bounds, x86_64 architecture, usable RAM containment, framebuffer reservation, map ordering, physical-address limits and descriptor metadata.
- Host tests exercise memory-map capture, allocation failure, stale-key retry and malformed handoff cases.
- The entry point remains fail-closed and does not call `ExitBootServices` until a verified kernel image and complete handoff are integrated.

## CI evidence

Run #52531596601 passed:
- Rust formatting check.
- Locked Rust workspace tests.
- Clippy with warnings denied.
- Consolidated Python host-platform, Fabric, service and UEFI regression validation.
- Native Linux supervisor helper build.
- UEFI PE32+ and FAT12 image build/inspection.
- Executable host-C UEFI handoff harness.
- Intent Horizon source and manifest validation.

## Security and release boundary

The privacy audit and OS service catalog are host-reference implementations, not yet a persistent encrypted permission daemon or hardware sensor mediation layer. Secure-storage flags are platform capability declarations and are not themselves proof of a hardware root of trust.

The UEFI work is a bootstrap and tested handoff contract, not a bootable general-purpose OS. QEMU/OVMF and physical hardware boot, signed kernel manifest verification against hardware-rooted keys, native kernel image loading, page tables, W^X mappings, interrupt/timer initialization, scheduler, VFS, compositor, driver integration and security assurance review remain open gates for the next milestone batch.

No pull request was opened and no merge was performed.
