# Milestone 5.1 — Native UEFI kernel loader and first kernel entry

**Status:** In progress — specification, first freestanding x86_64 kernel ELF artifact, entry stub and CI structural validation are in place. No UEFI kernel loading, successful firmware exit or kernel boot is claimed yet.

## Objective

Turn the existing UEFI firmware-entry proof into a real, reproducible firmware-to-kernel path on x86_64. The milestone ends only when a separately built Orbi kernel is authenticated, loaded into loader-owned memory, handed a validated ABI block after a successful `ExitBootServices`, and reaches a native kernel entry marker under QEMU/OVMF.

This is a boot-path milestone, not a production release. Hardware-rooted trust and physical-device qualification remain explicit gates even after QEMU success.

## Starting point

The preceding milestone supplies:
- A PE32+ x86_64 UEFI application and FAT12 removable-media image.
- Host-tested bounded UEFI memory-map capture and stale-key `ExitBootServices` retry primitives.
- A fixed 120-byte C/Rust handoff ABI and range validation.
- SHA-256, signed-manifest and two-phase rollback contracts in the no_std platform runtime.
- Host-tested page allocator, page-table, GDT/TSS, IDT and ordered bring-up contracts.
- Passing Rust and host-platform CI in Orbi OS CI run #215.

None of those contracts currently loads or starts a kernel from `efi_main`.

## Initial implementation completed

- Added `platforms/x86_64/kernel/src/entry.S`, a freestanding 64-bit entry stub. It validates the fixed `ORBIHOF1` v1 handoff header (magic, 120-byte size, version, x86_64 architecture and 16-byte stack alignment) before touching serial output.
- The loader-facing ABI is documented in the assembly source: RDI points to the handoff block, RSI carries its byte length, and RSP is a dedicated 16-byte-aligned kernel stack.
- The stub initializes COM1 and emits `ORBI_NATIVE_KERNEL_ENTRY_V1` only after the header checks pass; invalid input halts.
- Added an ELF64 linker layout at 1 MiB with separate RX and RW load segments and no writable-executable segment.
- Added a Python ELF structural verifier for ELF class/endianness/machine, entry point, program-header bounds, segment bounds, W^X and the native marker.
- CI now builds the freestanding artifact with Clang/LLD and runs the structural verifier. Orbi OS CI run #223 passed on commit `c85484bcdfb94fb42d560086cb9bcc269311635c`.
- This is a separately built kernel artifact and entry contract only. It is not yet loaded by UEFI, and its marker has not been observed from QEMU kernel execution.

## Workstreams

### 5.1-A — Kernel artifact and ABI
- [ ] Define a versioned x86_64 kernel image format and linker layout.
- [ ] Define relocation support or explicitly reject relocations.
- [ ] Specify entry register state, stack alignment, calling convention, handoff pointer and reserved registers.
- [ ] Build a freestanding kernel artifact with deterministic section layout and bounded image size.
- [ ] Add host-side parser tests for malformed headers, section bounds, relocation overflow and invalid entry points.

### 5.1-B — UEFI loader
- [ ] Read the kernel image and signed manifest through UEFI file protocols using bounded allocations.
- [ ] Validate manifest format, architecture, image size, entry offset, digest and rollback index before transfer.
- [ ] Integrate a production-grade signature verifier and trusted key resolver; test doubles must remain test-only.
- [ ] Allocate image pages as EFI LoaderCode/LoaderData and validate all source/destination ranges.
- [ ] Apply only the explicitly supported relocation model; reject unsupported features fail-closed.
- [ ] Construct the handoff block from firmware-owned data and validated platform tables.
- [ ] Integrate bounded final memory-map capture and stale-key `ExitBootServices` retry into the actual entry path.
- [ ] Ensure no UEFI boot-service call occurs after successful `ExitBootServices`.

### 5.1-C — Native kernel entry
- [ ] Add a freestanding x86_64 entry stub with a documented ABI and a dedicated stack.
- [ ] Validate handoff magic, version, size, architecture, map metadata, image bounds and entry provenance before dereferencing pointers.
- [ ] Emit a unique serial marker from native kernel context, distinct from the firmware-entry marker.
- [ ] Halt safely on invalid handoff; never continue with partially validated firmware state.

### 5.1-D — Verification
- [ ] Compile the loader and kernel with warnings-as-errors and reproducible flags.
- [ ] Add negative tests for signature, digest, rollback, malformed image, memory exhaustion and stale map key.
- [ ] Run QEMU/OVMF end-to-end and require both firmware and kernel markers.
- [ ] Capture serial logs and artifact hashes as CI artifacts.
- [ ] Add a failure-path test proving that invalid images never reach kernel entry.
- [ ] Document the exact boundary between QEMU evidence and physical hardware qualification.

## Security invariants

1. Digest verification is not signature authentication.
2. A test verifier, hard-coded development key or in-memory rollback counter cannot satisfy the production trust gate.
3. Kernel pages remain loader-owned and are never admitted to the usable-page allocator.
4. Firmware pointers and image metadata are untrusted until validated against the captured memory map.
5. The final memory map is captured only after all allocations are complete; stale-key retry is bounded.
6. No boot-service call is made after successful firmware exit.
7. Failure at any trust, bounds, allocation or handoff stage halts the boot path without transferring control.

## Definition of done

Milestone 5.1 is complete only when:
- A separate freestanding kernel artifact is built.
- The UEFI application authenticates and loads it using the documented ABI.
- The actual firmware path successfully exits boot services.
- The kernel validates the handoff and emits its native serial marker in QEMU/OVMF.
- Negative tests prove invalid or rolled-back images cannot reach the kernel.
- CI passes all Rust, host, loader, image-inspection and QEMU kernel-boot checks.

Physical hardware boot, hardware-rooted keys and persistent anti-rollback remain P0/P2 production gates and must not be implied by this milestone's QEMU result.

## Out of scope

- Claiming full desktop/mobile OS completeness.
- Declaring hardware support without named-device validation.
- Treating the current UEFI firmware marker as kernel boot.
- Merging to `main` or opening a pull request without explicit authorization.

## Execution rule

Keep all work on `milestone/4.7-5.0-native-os` until the user authorizes a different branch strategy. Preserve `core/` workspace boundaries and architecture. Update this document and the validation report with actual evidence only; do not mark a workstream complete from source presence alone.
