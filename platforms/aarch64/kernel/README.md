# Orbi AArch64 kernel bootstrap foundation

This directory contains a freestanding AArch64 ELF artifact and host-tested boot contracts. It is not yet a bootable OS: the AArch64 UEFI application is smoke-tested under QEMU, but firmware-to-kernel transfer, page-table activation, GICv3, timer, PSCI and QEMU kernel boot proof remain outstanding.

## Build and test

- \`make clean all\` cross-compiles the kernel using Clang/LLD.
- \`make host-test\` runs adversarial handoff, FDT and UEFI memory-map tests.

## Handoff ABI v1

Entry contract: x0 points to the 80-byte \`ORBIAR64\` handoff, x1 is its exact length, and SP is 16-byte aligned within the supplied stack range. The record contains the AArch64 machine ID, kernel range and entry, stack range, and an optional DTB range. All ranges must fit below the current 48-bit physical address ceiling and must not overlap.

## FDT and memory-map validation

The bounded FDT v17 validator checks header and block bounds, reservation-map termination, balanced structure tokens, property payload bounds and string references. The UEFI memory-map validator checks descriptor version/stride, physical range overflow, descriptor overlap, and LoaderCode/LoaderData ownership for kernel segments and the stack. A shared capacity helper bounds the map buffer to 4096 descriptors and checks arithmetic overflow. These components are host-tested. The UEFI transfer path invokes the ownership checks, but that path remains compile-time disabled and has not yet been exercised by the QEMU smoke test.

## AArch64 ELF64 image validation

A bounded host/target validator now checks little-endian ELF64 identity,
AArch64 machine type, static executable layout, program/section table bounds,
PT_LOAD ranges, file-versus-memory sizes, physical-address limits, segment
overlap, executable entry containment, alignment and W^X policy. Dynamic,
interpreter and relocation-bearing images are rejected. Validation is separate from authentication. A callback-driven PT_LOAD loader now
reserves each segment at its linked physical address, copies file bytes, clears
the BSS tail and rolls back earlier reservations if a later allocation fails.
The UEFI source contains the PT_LOAD allocation and final memory-map ownership path, then carries map metadata in handoff ABI v2. That transfer path remains compile-time disabled; the current QEMU test exercises file discovery and ELF validation only. Signature verification, a proven MMU transition, and production platform integration remain open.

## AArch64 UEFI loader status

The separate `platforms/aarch64/uefi` target builds an ARM64 PE32+ UEFI
application. Its development-only path discovers the boot volume through
Loaded Image and Simple File System protocols, reads
`\\EFI\\ORBI\\KERNEL.ELF`, and applies the strict AArch64 ELF validator.
The image format is checked in CI for PE32+, ARM64 machine type and EFI
Application subsystem. The development loader sizes the final memory-map buffer
from the firmware-reported requirement, reserves descriptor slack, and carries
the final map metadata in handoff ABI v2 across ExitBootServices retries.

**This is not yet a bootable or production loader.** Unsigned development mode
is explicitly compiled only for this validation target. Kernel transfer is
compile-time disabled until the AArch64 UEFI MMU/identity-mapping handoff is
specified and tested. Signed manifest/trust-store verification, release
rollback enforcement, final memory-map ownership checks and QEMU AArch64
runtime memory-map/ExitBootServices handoff evidence and kernel transfer under QEMU remain mandatory before enabling transfer.

## Shared architecture backend ABI

`platforms/common/kernel/arch.h` defines a versioned architecture-neutral backend contract for machine identity, memory-region metadata, timer deadlines/counters, interrupt-controller operations, CPU bring-up, context switching and cache maintenance. Capability and callback tables are validated before a backend can be accepted. The AArch64 host-test target compiles and runs the ABI contract tests. Physical/virtual memory allocation and atomic primitives remain separate common-kernel interfaces and are not claimed complete by this header.

## AArch64 translation-table builder

The kernel now includes a bounded 4-level, 4KB-granule translation-table
builder for the lower 48-bit virtual-address region, with a physical-address
ceiling selected from the CPU's PARange (capped at 48 bits). It supports normal
write-back and Device-nGnRnE MAIR indices, EL1/EL0 access permissions,
read-only mappings, execute-never policy, inner-shareable normal memory,
outer-shareable device memory, non-global user mappings and W^X rejection.
Executable device mappings and user device mappings are rejected. Intermediate table allocation is transactional: if a table
pool is exhausted or a mapping conflicts, newly created parent links are
rolled back. Host tests cover translations, offsets, permission bits, duplicate
maps, invalid addresses and allocation exhaustion.

The register-policy helper now produces and host-tests MAIR_EL1, TCR_EL1 and
SCTLR_EL1 masks for 4KB granules, a lower 48-bit VA space and 48-bit physical
addresses and explicit little-endian EL0/EL1 state. This is a policy description only: it does not write MAIR_EL1,
TCR_EL1, TTBR0_EL1 or SCTLR_EL1, invalidate TLBs, or switch the live firmware
address space. The builder is not yet used by the UEFI handoff path. A guarded EL1 activation routine is linked: it checks CurrentEL, root alignment and 48-bit range, rejects overlapping SCTLR masks, programs MAIR/TCR/TTBR0, performs the required barriers and TLBI, then updates SCTLR. It checks CurrentEL, 4KB-granule support, TCR VA/IPS policy, CPU PARange, root alignment/range and disjoint SCTLR masks. It is deliberately not called until the new mappings are proven to cover the executing code, stack, return path and handoff data at unchanged virtual addresses. The page-table pool has a PARange-aware initializer so every table page fits the selected IPS width. The context retains the detected physical ceiling; leaf mappings and translated leaf descriptors are rejected when they exceed it, and tests cover both the final valid 32-bit-PA page and the first invalid address.

## Physical page allocator

A bounded first-fit allocator now derives free extents only from UEFI
EfiConventionalMemory descriptors. It rounds reserved ranges outward to page
boundaries, rejects overlapping reservations, honors power-of-two page
alignment and an exclusive physical ceiling, tracks exact outstanding
allocations, rejects partial/double frees and coalesces adjacent freed extents.
Loader, runtime, MMIO, unaccepted and unusable memory are never returned.
Integration with the page-table builder and handoff reservations remains open.

## Exception vectors

The kernel now links a 2 KiB-aligned EL1 vector table with sixteen 128-byte slots. Entry installs VBAR_EL1 after validating the handoff. All synchronous, IRQ, FIQ and SError slots currently route to a fail-stop handler that records ESR_EL1, ELR_EL1, FAR_EL1 and SPSR_EL1 before waiting. This is diagnostic containment only; it does not provide interrupt dispatch, context switching or recovery. The loader must guarantee entry at EL1 with a valid stack before this code is used.

## Remaining boot work

Do not treat the artifact as bootable on QEMU or physical hardware. Remaining work includes the AArch64 UEFI loader, ELF PT_LOAD allocation and transfer, GetMemoryMap/ExitBootServices retry, MMU/page-table setup, GICv3, generic timer and PSCI integration, followed by QEMU \`virt\` boot and negative-path proof.
