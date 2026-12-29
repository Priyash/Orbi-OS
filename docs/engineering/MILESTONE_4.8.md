# Milestone 4.8 — First x86_64 UEFI Full-Node bootstrap

## Delivered
- PE32+ x86_64 UEFI application and FAT12 removable-media image at `platforms/x86_64/uefi/build/orbi-uefi-x86_64.img`.
- Rust `orbi-platform-runtime` no_std contract crate for boot phases, recovery, service descriptors, IPC validation and platform adapter traits.
- Allowlisted reference shell with an Intent Horizon command.
- Signed update/A-B recovery state machine contract with injected signature verifier and slot backend.

## Validation
- EFI binary inspected as PE32+ x86_64 EFI application.
- FAT12 image size, boot signature, FAT label, EFI fallback path and embedded EFI payload verified.
- Rust compilation and QEMU/OVMF boot are not validated in this environment.

## Branch continuation
- Added bounded UEFI memory-map capture using a preallocated fixed-capacity buffer, preserving the firmware map key and descriptor metadata.
- Added a bounded `ExitBootServices` retry primitive that refreshes the memory map only after a stale-key response. It is intentionally not called until a verified kernel image and finalized handoff block are available.
- Added a C-layout kernel handoff structure aligned with the Rust `repr(C)` ABI, plus validation of x86_64 image bounds, memory-map ordering, usable-RAM containment, framebuffer placement and physical-address limits.
- Added source-level regression tests for the native UEFI handoff invariants; compiler/image validation is pending the current branch CI run.

## Explicit non-claims
The UEFI app is a firmware entry proof, not a kernel. Kernel, scheduler, page tables, drivers, VFS, compositor, secure boot measurements and physical hardware boot remain outstanding.
