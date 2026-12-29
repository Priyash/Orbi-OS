# Milestone 5.0 — Kernel bring-up and firmware handoff contract

## Objective
Move beyond the UEFI entry-path proof by specifying and testing the boundary between firmware and a future Orbi x86_64 kernel. This milestone establishes a strict host-verifiable contract; it does **not** claim a bootable kernel.

## Delivered in this increment
- Typed reference model for x86_64 kernel image bounds, entry offset and SHA-256 integrity verification.
- Bounded UEFI memory-map handoff model with descriptor metadata, ordered non-overlapping physical ranges and explicit memory classifications.
- Validation that the kernel image is contained in EFI LoaderCode/LoaderData memory (never allocator-visible Conventional Memory), and that framebuffer and ACPI pointers are within the supported physical-address width.
- Negative tests for digest mismatch, invalid entry point, overlapping/reserved memory, malformed map metadata, range-count exhaustion, architecture mismatch and address overflow.
- Native no_std Rust handoff ABI with fixed-width x86_64 metadata, ordered memory-region validation, loader-owned kernel placement, framebuffer bounds and fail-closed malformed-map handling.
- Fixed-capacity no_std physical page allocator that admits only aligned Conventional/usable RAM, tracks live allocations, rejects releases of unallocated/reserved/out-of-map pages, and coalesces returned adjacent pages. Kernel pages are already classified as loader-owned by UEFI and therefore never enter the allocator's free set.
- Allocation-free SHA-256 implementation in the trusted Rust platform runtime, with standard empty-input, abc, padding-boundary and multi-block test vectors plus image-length/digest mismatch tests.
- Native UEFI C implementation of bounded memory-map capture, map-key/descriptor validation, C/Rust handoff layout checks, and bounded `ExitBootServices` stale-key retry. The retry is host-tested but is not called by the firmware entry point until a verified kernel is available.
- Executable host C tests exercise valid/invalid handoff ranges, framebuffer containment, memory-map buffer failures and the stale-key retry sequence.

## Required native implementation before a boot claim
1. A real UEFI loader that opens the signed system manifest and kernel image, verifies signature and digest against a hardware-rooted trust policy, and rejects rollback.
2. Correct PE/ELF or a deliberately selected kernel image ABI, relocation policy, page-table construction, W^X permissions and stack/guard-page setup.
3. Integrate the host-tested UEFI memory-map capture and final `ExitBootServices` retry primitive into a signed kernel loader; no firmware boot-service calls after successful exit.
4. A documented register/stack handoff ABI and a kernel entry that validates the handoff block before using any pointer.
5. Kernel-owned physical page allocator, interrupt controller and timer setup, exception handling, scheduler, and serial/console diagnostics.
6. QEMU/OVMF boot tests plus physical x86_64 UEFI hardware evidence.

## Security invariants
- Firmware-provided pointers are untrusted until range-checked.
- The kernel image must be digest-verified before handoff and reside in loader-owned pages; digest verification alone is not signature authentication.
- Reserved, firmware, MMIO, ACPI NVS and usable memory remain distinct.
- Memory-map key and descriptor version are part of the handoff evidence.
- No kernel launch or privilege transition is authorized by this Python model.

## Validation boundary
The Python model is a reference contract and regression suite only. No native kernel loader, kernel ELF, page tables, successful `ExitBootServices` handoff, secure boot chain, scheduler, QEMU boot or physical hardware validation is delivered by this increment.

## Branch continuation
- Added a C-layout x86_64 handoff structure with magic/version/size checks, memory-map metadata, ordered non-overlapping ranges, usable-kernel containment, framebuffer/ACPI address checks and a bounded descriptor count.
- Added allocation-free SHA-256 and kernel image length/digest verification to the no_std platform runtime, with known-answer tests.
- Added the native UEFI memory-map capture and bounded stale-key `ExitBootServices` retry primitive, with a fixed 1 MiB descriptor buffer. The retry primitive is not yet called by the entry point.
- Added a C/Rust handoff ABI layout check and C-side validation for descriptor version, memory-map key, sorted non-overlapping descriptor ranges, loader-owned kernel containment, reserved/MMIO framebuffer containment, and physical-address bounds.
- Added regression tests for handoff ABI layout and source-level UEFI map/exit invariants.
- The branch now runs CI on `milestone/**` pushes, without creating or updating a pull request.
- This still does not authenticate a signed system manifest, load a kernel image, invoke `ExitBootServices` as part of a real boot, construct page tables, enter a native kernel, start a scheduler or demonstrate hardware boot.

- Added a domain-separated signed-kernel manifest contract binding format version, architecture, image size, entry offset, rollback index, key identifier and image digest. The verifier is an injected platform cryptographic adapter; the test verifier is deliberately not a production signature scheme.
- Added two-phase anti-rollback semantics: verify and stage a candidate before handoff, then advance the accepted rollback floor only after healthy-boot confirmation. A failed boot must leave the previous accepted floor intact.
- Added a bounded four-level x86_64 page-table builder for 4 KiB pages. It validates canonical virtual addresses and physical bounds, requires NX support, enforces W^X per mapping and across physical aliases, distinguishes user/supervisor pages, and supports checked translation and unmapping.
- The physical page allocator can now be initialized from a validated handoff. EFI LoaderCode/LoaderData ranges remain outside the usable free set, so the kernel image is excluded before the allocator is exposed without a second reservation pass.

- Added a fixed-size x86_64 IDT descriptor builder for all 256 vectors, including canonical handler and ring-0 GDT selector validation, explicit DPL/IST fields, required exception-vector coverage, dedicated IST stacks for double fault/NMI/machine check, and exact 10-byte IDTR operand encoding. It does not execute `lidt` or provide assembly exception stubs.


## Native kernel bring-up contracts added in this batch
- Added a 64-bit GDT descriptor builder with kernel/user code and data descriptors, a 16-byte TSS descriptor, and a byte-exact 104-byte TSS layout with validated aligned canonical RSP/IST stacks and disabled I/O bitmap.
- Added a kernel CPU-feature gate requiring long mode, NX, SSE2, SYSCALL and local APIC support.
- Added an ordered KernelBringUp state machine: handoff validated, firmware services exited, memory ready, paging ready, segments ready, exceptions ready, interrupt controller ready, timer ready, scheduler ready and running. Invalid skips and post-recovery advancement fail closed.
- Existing IDT builder validates all exception vectors, canonical handlers, ring-0 selectors and dedicated IST assignments; page-table builder enforces NX/W^X and rejects writable-executable physical aliases.

## Remaining native boot gates
No target code yet loads the GDT/IDT, switches CR3, configures APIC/PIC/timer hardware, installs assembly exception stubs or starts a scheduler. The signed manifest verifier and rollback store remain injected adapters; no production signature algorithm, hardware-rooted keyring or protected rollback counter is wired to UEFI. The UEFI app still does not load a kernel or call ExitBootServices in its real boot path. This milestone remains a host-verifiable kernel handoff/bring-up contract, not a bootable kernel release.
