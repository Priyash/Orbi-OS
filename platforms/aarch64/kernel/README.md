# Orbi AArch64 kernel bootstrap foundation

This directory contains the first freestanding AArch64 kernel artifact and
host-tested boot contracts. The current work validates the versioned handoff,
the UEFI memory-map descriptor array and the flattened device-tree structure.
It is still a compile/ABI foundation: there is no AArch64 UEFI application,
firmware-to-kernel transfer, page-table activation, exception-vector
installation, GIC, timer, PSCI or QEMU boot proof.

## Build and test

- `make clean all` cross-compiles a freestanding AArch64 ELF using Clang/LLD.
- `make host-test` runs adversarial handoff, FDT and memory-map tests.

## Handoff ABI v1

Entry contract: x0 points to the 80-byte `ORBIAR64` handoff, x1 is its exact
length, and SP is 16-byte aligned within the supplied stack range. The record
contains the AArch64 machine ID, kernel range and entry, stack range, and an
optional DTB range. All ranges must fit below the current 48-bit physical
address ceiling and must not overlap.

## FDT validation

The bounded FDT v17 validator checks the header, block bounds, alignment,
reservation-map termination and overlap. The structure validator checks
balanced node tokens, a single root, bounded property payloads, string-table
references and a terminal FDT_END token. It does not yet enforce a complete
device-tree binding policy or validate every semantic property value.

## UEFI memory-map validation

The memory-map validator checks descriptor version and stride, descriptor
count bounds, physical range overflow, descriptor overlap, and ownership of
the kernel (LoaderCode), stack (LoaderData), and optional DTB (LoaderData).
This is a host-tested validation component; it is not yet wired to an AArch64
UEFI loader or a real GetMemoryMap/ExitBootServices sequence.

Do not treat the artifact as bootable on QEMU or physical hardware. Remaining
work includes the AArch64 UEFI loader, PT_LOAD allocation and transfer,
ExitBootServices retry, page-table setup, exception vectors, GICv3, timer and
PSCI integration, followed by a QEMU `virt` boot proof.
