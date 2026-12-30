# Orbi AArch64 kernel bootstrap foundation

This directory contains the first freestanding AArch64 kernel artifact and a
versioned handoff validation contract. It is a compile/ABI foundation only:
there is no AArch64 UEFI application, firmware-to-kernel transfer, page-table
activation, exception-vector installation, GIC, timer, PSCI or QEMU boot proof.

## Build and test

- `make clean all` cross-compiles a freestanding AArch64 ELF using Clang/LLD.
- `make host-test` runs adversarial handoff validation tests on the CI host.

## Handoff ABI v1

Entry contract: x0 points to the 80-byte `ORBIAR64` handoff, x1 is its exact
length, and SP is 16-byte aligned within the supplied stack range. The record
contains the AArch64 machine ID, kernel range and entry, stack range, and an
optional DTB range. All ranges must fit below the current 48-bit physical
address ceiling and must not overlap.

The bounded FDT header validator checks version, total size, block bounds, alignment, reservation-map termination and overlap. It does not yet validate the complete FDT token stream or memory-reservation policy.

This ABI is not yet consumed by a firmware loader. Do not treat the artifact
as bootable on QEMU or physical hardware. Next work must add an AArch64 UEFI
loader, memory-map ownership and ExitBootServices equivalent, then a QEMU
`virt` boot proof before enabling any device-specific BSP work.
