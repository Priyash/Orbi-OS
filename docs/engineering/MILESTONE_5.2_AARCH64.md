# Milestone 5.2 — AArch64 primary platform and kernel port

**Status: IN PROGRESS.** AArch64 is the primary product architecture. x86_64
remains a maintained secondary target and development reference. The current
AArch64 kernel artifact is not yet bootable through UEFI or QEMU.

## Implemented foundation

- [x] Versioned 104-byte AArch64 kernel handoff ABI v2 and adversarial host tests.
- [x] Bounded FDT v17 validation and adversarial host tests.
- [x] UEFI memory-map descriptor validation, range ownership checks and tests.
- [x] EL1 vector table with 16 aligned slots and fail-stop exception diagnostics.
- [x] Static little-endian AArch64 ELF64 validation: machine/type, table bounds,
  PT_LOAD ranges, address overflow, segment overlap, executable entry, alignment
  and W^X checks.
- [x] Callback-driven PT_LOAD loading primitive: fixed-address reservation,
  file-byte copy, BSS zeroing and rollback of prior allocations after failure.
- [x] CI confirmation for the ELF validator/loader tests (CI #437 passed).
- [x] ARM64 PE32+ UEFI application build target and Loaded Image/Simple FS kernel-file discovery.
- [x] Correct EFI_FILE_INFO ABI field offsets (including FileSize at byte 8) with compile-time offset assertions; QEMU smoke confirms kernel-file read.
- [x] UEFI-side ELF validation before allocation; executable cache synchronization support is implemented for the gated transfer path.
- [x] Versioned handoff ABI v2 carries the final UEFI memory-map address, byte length, descriptor stride and version.
- [x] Memory-map capture sizes the buffer from firmware-reported requirements with descriptor slack, revalidates ownership after stale-key retries, and avoids intervening allocation on the fast path.
- [x] CI confirmation for handoff ABI v2, bounded map sizing and MMU permission hardening (CI #513 passed).
- [x] CI confirmation of ARM64 PE/COFF machine type and EFI Application subsystem (CI #513 passed).
- [x] First-fit conventional-memory physical page allocator with outward-rounded reservations, alignment constraints, bounded extents, exact allocation tracking and merge-safe free path (AArch64 bootstrap/host-test job passed in CI run #52967545157; the overall workflow later failed in the separate x86_64 host-test stage).
- [x] QEMU `virt` AArch64 UEFI Secure Boot smoke test: test-signed EFI app discovers the FAT boot volume, reads the kernel ELF and validates it; kernel transfer remains disabled (CI #513 passed). The test uses the package's snakeoil key only in the ephemeral CI runner, never as a production trust anchor.

## PSCI groundwork

The AArch64 kernel now has a PSCI client boundary with SMC/HVC native invocation and host-injected calls for deterministic tests. It validates the conduit, reserved MPIDR bits and aligned 48-bit entry address, and preserves PSCI firmware return codes. This is an API and low-level call primitive only: firmware conduit discovery, secondary CPU startup sequencing, per-CPU stack handoff, GICv3 routing and timer initialization remain open.

## Shared manifest groundwork

The v1 manifest format recognizes x86_64 and AArch64 PE machine identifiers and exposes an explicit `parse_arch()` API. The legacy parser remains x86_64-only. AArch64 host tests exercise accepted machine identifiers, cross-architecture mismatch rejection, unsupported-machine rejection and canonical-message architecture binding. `bootaa64.c` now reads the AArch64 manifest and UEFI trust-store variable, enforces Secure Boot/SetupMode/AuditMode and exact variable attributes, checks key-id/revocation policy, binds the manifest image size and entry offset to the validated ELF, checks SHA-256 and verifies the canonical Ed25519 signature with the shared strict verifier. Authentication occurs before any PT_LOAD allocation. The AArch64 UEFI target builds the shared verifier for `aarch64-unknown-uefi`; host tests cover the shared manifest and trust-store parsers. The authenticated path deliberately returns fail-closed after verification: TPM-backed rollback enforcement and the proven MMU/firmware handoff are not yet implemented, and development QEMU boot remains unsigned and non-transfer.

## Remaining implementation

### Architecture-neutral kernel interfaces
- [x] Add a bounded AArch64 4-level, 4KB page-table construction API with MAIR attribute policy, access permissions, W^X enforcement and transactional allocation rollback.
- [x] Add a shared architecture backend ABI v1 for machine identity, memory-region metadata, timer, interrupt, SMP, context-switch and cache-maintenance operations, with strict capability/ops validation and host tests.
- [x] Bind AArch64 page-table physical mappings and table-pool validation to the detected CPU PARange; reject mappings beyond the hardware ceiling and test the final valid page.
- [x] Define stable architecture-neutral interfaces for physical-page allocation, virtual-address reservations, interrupt/timer/SMP operations, atomics, context switching and cache maintenance; common host tests are wired into both platform kernel targets.
- [ ] Separate shared kernel policy from x86_64 and AArch64 machine backends.
- [x] Extend the fixed v1 kernel-manifest wire format with architecture-scoped parsing for x86_64 (0x8664) and AArch64 (0xaa64); preserve the x86_64 compatibility parser and add cross-architecture mismatch/unsupported-machine tests.

### AArch64 UEFI loader and firmware handoff
- [x] Build an AArch64 PE/COFF UEFI application and validate its image format.
- [x] Discover the boot volume and read the kernel ELF through Loaded Image and Simple File System protocols.
- [x] Wire the shared architecture-scoped manifest parser, Secure Boot variable policy, trust-store parser, SHA-256 digest and strict Ed25519 verifier into the AArch64 UEFI loader; bind the signed entry offset to the validated ELF and authenticate before any PT_LOAD allocation. Production transfer remains blocked pending rollback/TPM and MMU handoff gates; no development signing key is accepted by this path.
- [ ] Allocate every PT_LOAD range with exact physical-address semantics and
  release all allocations on any pre-handoff failure.
- [x] Build a versioned handoff containing memory-map address/size/stride/version,
  kernel range/entry, stack and optional DTB references.
- [x] Capture the final UEFI memory map and retry ExitBootServices on stale keys
  without allocations on the normal retry path; resize/re-capture only if firmware reports BUFFER_TOO_SMALL.
- [ ] Prove the AArch64 UEFI translation regime and establish an explicit MMU transition or identity-mapping contract; transfer remains compile-time disabled.
- [ ] Transfer control with the required AArch64 calling convention, EL policy,
  stack alignment and cache/TLB state.

### Kernel runtime and platform bring-up
- [ ] Establish EL1/EL2 entry policy and exception-level validation.
- [x] Implement the host-tested translation-table construction primitive with W^X mappings, user non-global mappings, device execute denial and allocation rollback.
- [x] Define and host-test EL1 MAIR/TCR/SCTLR policy for 4KB granules, lower 48-bit VA and 48-bit PA.
- [x] Add guarded EL1 MMU activation assembly: EL1-only, exact MAIR/TCR policy checks (both translation regions, granules, shareability/cacheability, tagging and hardware-update features), PARange/4KB support checks, IPS-width root validation, exact SCTLR set/clear masks and barrier/TLBI ordering. Cross-assembled with Clang locally; no GitHub Actions run has yet validated this change. Activation remains uncalled.
- [ ] Integrate the conventional-memory allocator with translation-table page allocation using the detected physical-address ceiling, and reserve the kernel, stack, handoff, DTB and memory-map buffer.
- [ ] Prove that the new tables map the executing kernel, active stack, return path and all live handoff data at unchanged virtual addresses; only then call the guarded activation routine, enable MMU and add guard pages/per-CPU stacks.
- [x] Add a host-testable PSCI client for VERSION, CPU_ON 64-bit, SYSTEM_OFF and SYSTEM_RESET, with strict conduit/MPIDR/entry validation and native AArch64 SMC/HVC invocation wrappers.
- [ ] Integrate PSCI conduit discovery and CPU_ON into secondary-core startup, then implement GICv3 discovery/routing and architectural timer initialization.
- [ ] Add SMP, interrupt dispatch, timer tick and exception negative-path tests.
- [x] Boot QEMU `virt` firmware to the AArch64 EFI loader and capture serial evidence; this validates loader discovery and ELF parsing only, not kernel transfer (CI #513 passed).
- [ ] Boot the AArch64 kernel itself under QEMU `virt` with malformed-handoff,
  bad-DTB, invalid-ELF and ExitBootServices-retry cases.
- [ ] Qualify a Raspberry Pi 5B BSP candidate only after firmware, storage, USB,
  network, display/input and recovery tests.
- [ ] Select a production ARM64 reference board only after secure boot, TPM2/TEE,
  rollback, IOMMU/DMA isolation and recoverable firmware are demonstrated.

## Release boundary

The validator and callback-driven loader are reusable primitives. The AArch64 UEFI application now builds as ARM64 PE32+, is launched by QEMU firmware under a CI-only Secure Boot test key, discovers the kernel file and validates its ELF structure. CI #513 passed both the host/platform and trusted-core jobs. The code for PT_LOAD allocation, memory-map ownership checks and handoff exists but is compile-time gated and has not been exercised by the smoke test. The handoff remains disabled until the AArch64 translation regime is proven. This is not proof of a working kernel boot path. Do not claim AArch64 boot support until the PE/COFF
application, signed image path, final memory-map handoff, ExitBootServices
transition, MMU, GICv3, timer, PSCI and QEMU boot tests all pass. Physical
hardware support requires separate board qualification.

The TPM2 protected-authorization work is tracked as a cross-cutting security
gate in `MILESTONE_5.2_TPM_PROTECTED_AUTH.md`; it is not this roadmap milestone
and remains incomplete. Production boot remains disabled until that gate is
independently reviewed and hardware-qualified.
