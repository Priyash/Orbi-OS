# Milestone 4.8 — First x86_64 UEFI Full-Node bootstrap

## Delivered
- Native UEFI memory-map capture and bounded handoff validation are exercised through a host-compiled C regression harness.
- The handoff ABI is fixed at 120 bytes and checked against the Rust `repr(C)` contract; descriptor metadata, sorted/non-overlapping ranges, loader-owned kernel placement, framebuffer reservation and physical-address bounds are validated.
- `ExitBootServices` retry logic refreshes the memory-map key only after `EFI_INVALID_PARAMETER`; tests exercise stale-key retry and allocation failure.
- CI builds the FAT12 image, compiles/runs the native C tests and boots the image under QEMU/OVMF; the firmware-entry marker was observed.
- PE32+ x86_64 UEFI application and FAT12 removable-media image at `platforms/x86_64/uefi/build/orbi-uefi-x86_64.img`.
- Rust `orbi-platform-runtime` no_std contract crate for boot phases, recovery, service descriptors, IPC validation and platform adapter traits.
- Allowlisted reference shell with an Intent Horizon command.
- Signed update/A-B recovery state machine contract with injected signature verifier and slot backend.

## Validation
- QEMU/OVMF smoke test passed in Actions run #52540845255; the EFI application emitted its firmware-entry marker.
- EFI binary inspected as PE32+ x86_64 EFI application.
- FAT12 image size, boot signature, FAT label, EFI fallback path and embedded EFI payload verified.
- Rust formatting, workspace tests and Clippy passed in Actions run #52540845255. QEMU/OVMF bootstrap passed; physical-device boot remains unvalidated.

## Branch continuation
- Added bounded UEFI memory-map capture using a preallocated fixed-capacity buffer, preserving the firmware map key and descriptor metadata.
- Added a bounded `ExitBootServices` retry primitive that refreshes the memory map only after a stale-key response. It is intentionally not called until a verified kernel image and finalized handoff block are available.
- Added a C-layout kernel handoff structure aligned with the Rust `repr(C)` ABI, plus validation of x86_64 image bounds, memory-map ordering, loader-owned memory containment, framebuffer placement and physical-address limits.
- Added source-level and executable host-C regression tests for native UEFI handoff invariants. Clang/lld PE32+ build, FAT12 image inspection, native C handoff tests and all host-platform regressions passed in Actions run #52530042869 (commit `6376dc57f796f47492d4fa1964ef21e8eb38ac8f`).

- Added executable host-C tests for the C/Rust handoff layout, bounded memory-map capture, stale-key retry behavior, allocation failure and reserved/MMIO range checks. The firmware entry point still refuses to exit boot services without an authenticated kernel image and finalized handoff.

## Explicit non-claims
The UEFI app is a firmware entry proof, not a kernel. The tested `ExitBootServices` retry primitive and handoff validator are not invoked by `efi_main` until a signed kernel loader is integrated. Kernel, scheduler, page tables, drivers, VFS, compositor, secure boot measurements and physical hardware boot remain outstanding.
