# Validation report — Milestones 4.9 and 5.0

Date: 2026-12-29

## Branch and revision
- Branch: milestone/4.7-5.0-native-os
- Validated code commit: b9768236a18ea8ffc9e6c212e9ad755b11d0e365
- GitHub Actions: [run #52544082964](https://github.com/Priyash/Orbi-OS/actions/runs/52544082964)
- Result: both required jobs passed.

## Milestone 4.9 — Native core-service contracts
- Bounded owner-scoped notification centre with priority-descending retrieval, oldest-first tie breaking, priority-aware eviction and critical interruption during quiet mode.
- Quiet-mode changes use an injected verifier; caller-supplied authorization booleans are not accepted.
- Purpose-digest-bound privacy grants use a trusted monotonic clock, exact capability/purpose matching, one-shot consumption, expiry and verifier-authorized revocation.
- Bounded owner-scoped surface focus/close lifecycle.
- Accessibility input validation with per-owner monotonic sequence/replay protection and bounded payload sizes.
- Thermal/battery/external-power-aware CPU, memory and background budgets.
- Lexical relative-path validation plus exact owner/path/operation file grant verifier.
- Existing Python host-reference tests continue to cover application lifecycle/quarantine, audit ledger, notification ownership, privacy policy, and service regression behavior.

## Milestone 5.0 — Native kernel handoff and bring-up contracts
- Allocation-free SHA-256 with known-answer, padding-boundary and multi-block tests.
- Domain-separated signed-kernel manifest verification contract binds architecture, image bounds, entry offset, rollback index, key id and image digest; signature verification and rollback storage are injected fail-closed adapters.
- Two-phase anti-rollback: stage before handoff, confirm only after healthy boot.
- Fixed 120-byte x86_64 handoff ABI validates descriptor metadata, ordered non-overlapping ranges, loader-owned kernel placement, framebuffer reservation, address bounds and image digest.
- EFI LoaderCode/LoaderData map to loader-owned memory; Conventional Memory alone is allocator-visible usable RAM.
- Fixed-capacity physical page allocator with live-allocation tracking, contiguous allocation, reservation/release checks and range coalescing.
- Four-level 4 KiB page-table builder validates canonical addresses, NX support, physical bounds, user/supervisor mappings and W^X including physical aliases.
- GDT/TSS descriptor builder validates kernel/user selectors, TSS base, aligned canonical RSP/IST stacks and 104-byte TSS layout.
- IDT builder validates all 256 vectors, canonical handlers, ring-0 selectors, critical IST assignments and IDTR encoding.
- CPU feature gate and ordered kernel bring-up state machine require firmware services to exit before memory, paging, segments, exceptions, interrupt controller, timer and scheduler readiness.

## CI evidence
Run #52544082964 passed:
- Rust formatting check.
- Locked Rust workspace tests (including the native service, GDT/TSS, kernel state, memory, paging, IDT and boot-security tests).
- Clippy with warnings denied.
- Consolidated structural, Python host-reference, Fabric, service and UEFI validation.
- Native helper compilation, UEFI image build/inspection, native C handoff tests and QEMU/OVMF firmware-entry smoke test.
- Intent Horizon source and manifest validation.

## Explicit remaining production gates
- The Rust signature verifier and rollback store are contracts; no production Ed25519 verifier, hardware-rooted key resolver, TPM/secure-element counter or persistent rollback backend is wired into UEFI.
- GDT/IDT descriptors and page tables are built as data/contracts but not loaded on target hardware; CR3, control-register setup, assembly exception stubs, APIC/PIC, timer and scheduler are not initialized.
- The UEFI entry app does not load a kernel, invoke ExitBootServices in its real boot path or transfer control to a kernel. The C ExitBootServices retry primitive is host-tested only.
- No QEMU kernel boot or physical x86_64 hardware boot is claimed.
- Native notification/privacy daemons, encrypted persistent permission ledger, compositor, VFS, package manager, speech/caption accessibility, hardware input/audio/network/storage drivers, DMA/IOMMU and device integrations remain open.

Batch 2 delivers the host-verifiable native core-service and kernel bring-up contracts. It does not claim a bootable or production-secure general-purpose OS.

No pull request was opened and no merge was performed.
