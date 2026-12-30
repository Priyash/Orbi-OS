# Orbi x86_64 kernel entry foundation

The freestanding kernel artifact is a static ELF64 x86_64 executable with a fixed physical load layout and no relocation/dynamic-loader dependency.

## Entry ABI v2

The active UEFI loader transfers control with:

- `RDI`: pointer to the 152-byte `ORBIHOF1` handoff structure, version 2.
- `RSI`: handoff byte length (152).
- `RSP`: top of a dedicated 16-page EFI LoaderData stack, 16-byte aligned.

The handoff includes firmware memory-map key and descriptor metadata, kernel base/size/entry, framebuffer and ACPI fields, region count, memory-map physical address/byte length, and stack base/size.

Before emitting `ORBI_NATIVE_KERNEL_ENTRY_V1`, entry assembly validates the fixed header and calls the freestanding C validator. The validator checks descriptor count/stride and bounds, sorted non-overlapping physical ranges, map/handoff/stack ownership by EFI LoaderData, kernel entry ownership by EFI LoaderCode, physical-address limits and range separation. The loader validates the same ownership relationships before `ExitBootServices`.

## Build and tests

- `make all` builds the freestanding ELF.
- `make host-test` runs adversarial handoff-map tests against the exact freestanding validator source.
- The GitHub Actions workflow validates the ELF structure, runs host tests and boots the image under QEMU/OVMF. The QEMU test requires both the UEFI loader marker and this kernel-entry marker.

This is the first native kernel-entry foundation, not a complete OS kernel. Page-table activation, guard-page enforcement, GDT/IDT loading, exception stubs, interrupt-controller/timer hardware, scheduler, process isolation, VFS, drivers and userspace are follow-on engineering work. Production trusted boot is separately blocked pending real signature verification and persistent hardware-backed anti-rollback.
