# Orbi x86_64 UEFI bootstrap image

This target builds a PE32+ x86_64 UEFI application and a FAT12 removable-media image containing:

- `EFI/BOOT/BOOTX64.EFI`
- `KERNEL.ELF` in the FAT12 root

## Build targets

- `make all` builds the **production** EFI application. Unsigned kernel loading is disabled and the entry returns `EFI_SECURITY_VIOLATION` until a production signature verifier, trusted key resolver and persistent anti-rollback provider are integrated.
- `make image` builds the production EFI application and FAT12 image.
- `make qemu-image` builds a separate development EFI application with the explicit `ORBI_DEV_UNSIGNED_BOOT=1` flag.
- `make qemu-test` boots the development image under QEMU/OVMF and requires both the UEFI loader and native kernel serial markers.
- `make host-test` runs the freestanding ELF validator and native UEFI handoff harnesses.

## Handoff

The active loader reads a bounded static ELF64 image, allocates PT_LOAD segments as EFI LoaderCode, zeroes BSS, allocates a dedicated 16-page EFI LoaderData stack, validates the final memory map and exits boot services with a bounded stale-key retry. Handoff ABI v2 passes the memory-map address/length and stack range to the kernel. The kernel validates these ranges and descriptor provenance before emitting its native-entry marker.

## Security and qualification boundary

The QEMU development path is a boot-path proof, not production Secure Boot. The development image is intentionally unsigned. Production boot remains fail-closed until signature authentication, a hardware-rooted trust policy, key revocation/rotation and persistent hardware-backed anti-rollback are wired into the active loader.

A QEMU/OVMF pass does not prove physical-device compatibility, page-table activation, interrupt/timer initialization, scheduler readiness, a general-purpose OS, or production readiness. Physical x86_64 UEFI qualification is still required.

Build prerequisites: clang with the x86_64 Windows COFF target, `lld-link`, Python 3, QEMU and OVMF for smoke testing.
