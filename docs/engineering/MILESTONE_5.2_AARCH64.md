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
- [x] UEFI-side ELF validation before allocation; executable cache synchronization support is implemented for the gated transfer path.
- [x] Versioned handoff ABI v2 carries the final UEFI memory-map address, byte length, descriptor stride and version.
- [x] Memory-map capture sizes the buffer from firmware-reported requirements with descriptor slack, revalidates ownership after stale-key retries, and avoids intervening allocation on the fast path.
- [ ] CI confirmation for handoff ABI v2, bounded map sizing and MMU permission hardening.
- [x] CI confirmation of ARM64 PE/COFF machine type and EFI Application subsystem (CI #437 passed).

## Remaining implementation

### Architecture-neutral kernel interfaces
- [x] Add a bounded AArch64 4-level, 4KB page-table construction API with MAIR attribute policy, access permissions, W^X enforcement and transactional allocation rollback.
- [ ] Define stable interfaces for physical/virtual memory, interrupt controllers, timers, SMP, atomics, context switching and cache maintenance.
- [ ] Separate shared kernel policy from x86_64 and AArch64 machine backends.
- [ ] Define cross-architecture ABI and manifest tests, including rejection of
  architecture-mismatched images.

### AArch64 UEFI loader and firmware handoff
- [x] Build an AArch64 PE/COFF UEFI application and validate its image format.
- [x] Discover the boot volume and read the kernel ELF through Loaded Image and Simple File System protocols.
- [ ] Add signed manifest/trust-store parsing and authenticate the kernel before reserving or executing image segments; do not use the development signer in a production path.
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
- [ ] Integrate physical page allocation, program MAIR_EL1/TCR_EL1/TTBR0_EL1/SCTLR_EL1, enable MMU, add guard pages, TLB maintenance and per-CPU stacks.
- [ ] Implement PSCI CPU bring-up, GICv3 discovery/routing and architectural
  timer initialization.
- [ ] Add SMP, interrupt dispatch, timer tick and exception negative-path tests.
- [ ] Boot QEMU `virt` in CI with serial evidence and malformed-handoff,
  bad-DTB, invalid-ELF and ExitBootServices-retry cases.
- [ ] Qualify a Raspberry Pi 5B BSP candidate only after firmware, storage, USB,
  network, display/input and recovery tests.
- [ ] Select a production ARM64 reference board only after secure boot, TPM2/TEE,
  rollback, IOMMU/DMA isolation and recoverable firmware are demonstrated.

## Release boundary

The validator and callback-driven loader are reusable primitives, and the UEFI loader now has a development-only file-discovery, ELF-validation, allocation and memory-map handoff path. The handoff is still gated from transfer until the AArch64 translation regime is proven. This is not proof of a working boot path. Do not claim AArch64 boot support until the PE/COFF
application, signed image path, final memory-map handoff, ExitBootServices
transition, MMU, GICv3, timer, PSCI and QEMU boot tests all pass. Physical
hardware support requires separate board qualification.

The TPM2 protected-authorization work is tracked as a cross-cutting security
gate in `MILESTONE_5.2_TPM_PROTECTED_AUTH.md`; it is not this roadmap milestone
and remains incomplete. Production boot remains disabled until that gate is
independently reviewed and hardware-qualified.
