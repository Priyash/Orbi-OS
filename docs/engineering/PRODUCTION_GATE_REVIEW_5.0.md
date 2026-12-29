# Production gate review — Milestones 4.7–5.0

Date: 2026-12-29
Branch: `milestone/4.7-5.0-native-os`
Reviewed revision: `e49fdaffacbd7a0fe9c1cd996ac6e68b15d3fd5f`
CI: [Orbi OS CI run #215](https://github.com/Priyash/Orbi-OS/actions/runs/52544414189) — both jobs passed.

## Executive decision

**Engineering milestone 5.0: host-validated. Production OS release: blocked.**

The successful CI run is meaningful evidence for the Rust trusted-core workspace, host platform/Fabric/service regression suite, UEFI image construction and QEMU/OVMF firmware-entry smoke test. It is not evidence of a native kernel boot, secure boot chain, hardware-backed trust, complete device drivers, or production readiness.

## Verified in the current CI run

| Gate | Evidence | Result |
|---|---|---|
| Rust formatting | `cargo fmt --all -- --check` | PASS |
| Rust workspace tests | `cargo test --workspace --locked` | PASS |
| Rust static analysis | `cargo clippy --workspace --all-targets --locked -- -D warnings` | PASS |
| Host platform/Fabric/services | Consolidated milestone validation | PASS |
| Intent Horizon source/manifests | Node syntax and JSON parsing | PASS |
| UEFI artifact | PE32+ x86_64 EFI application and FAT12 image build/inspection | PASS |
| Native UEFI handoff harness | C/Rust ABI and handoff regression tests | PASS |
| Firmware entry smoke | QEMU/OVMF serial marker check | PASS |
| seL4 topology | Structural preflight only | PASS — not official Microkit validation |

Run #215 completed with two successful jobs: **Trusted core — Rust** and **Host platform, Fabric and service regression**. The QEMU test verifies firmware entry only.

## Production gates and disposition

### P0 — Required before any bootable-kernel claim

| Gate | Current state | Required evidence |
|---|---|---|
| Signed kernel loader | Not implemented in UEFI path | Loader opens a bounded kernel/manifest pair, verifies signature, digest, architecture, entry and rollback policy before allocation or transfer |
| Production signature trust | Contract only; test verifier is not cryptographic | Audited Ed25519 implementation, hardware-rooted key resolver, key rotation/revocation and negative-vector tests |
| Anti-rollback persistence | Injected contract only | TPM/secure-element or equivalent protected monotonic store; power-loss and failed-boot recovery tests |
| Real `ExitBootServices` handoff | Retry helper host-tested, not invoked by `efi_main` | Final memory-map capture and successful firmware exit in the actual loader, including stale-key retry and no subsequent boot-service calls |
| Kernel image ABI | Handoff structure exists; no loaded kernel | Defined ELF/PE ABI, relocation policy, entry/register/stack contract and authenticated image placement |
| Kernel execution | Not implemented | Kernel validates handoff and reaches a serial-visible native entry marker in QEMU/OVMF |
| Memory/paging activation | Data structures/contracts only | Target CR3/control-register setup, allocator activation, NX/W^X mappings, guard pages and fault tests |
| CPU/interrupt/timer bring-up | Descriptor/state contracts only | Loaded GDT/IDT, assembly exception stubs, APIC/PIC setup, calibrated timer and fault diagnostics |
| Scheduler/process lifecycle | State contract only | Actual scheduler, idle task, context switch and isolation regression evidence |

### P1 — Required before a useful general-purpose OS preview

- Native VFS and storage driver with crash-consistent persistence.
- Native input stack and real keyboard/pointer event delivery.
- Compositor/window server and display driver; owner-scoped surfaces connected to actual display output.
- Audio, network, camera and power-management drivers with explicit device support matrix.
- Package/application manager, signed package admission, install/upgrade/rollback and process supervision.
- Persistent encrypted privacy grants/audit ledger and authenticated Trust Authority IPC.
- Accessibility implementations (screen reader, captions, magnification, switch access) tested on target hardware.
- Hardware discovery, DMA/IOMMU policy, accelerator adapters and thermal/battery telemetry.
- Orbi Fabric enrollment and mutual authentication on at least two real nodes; encrypted checkpoint transfer and recovery.

### P2 — Required before production release

- Reproducible builds, pinned toolchains/BSP/firmware, signed artifacts, SBOM and provenance enforcement.
- Official seL4/Microkit build and validation for the pinned target; generated linker maps and boot evidence.
- Physical hardware boot and upgrade/recovery drills on every claimed supported device.
- Penetration testing, fuzzing, fault injection, formal threat-model review and independent security assurance.
- Performance, memory, battery, thermal, latency and reliability benchmarks.
- Accessibility/usability review, installation guide, support matrix and incident response playbooks.

## Scope and claim controls

1. Do not call the current UEFI application a kernel or the repository a production-ready general-purpose OS.
2. Do not treat a passing host contract test as proof that hardware state was initialized.
3. Do not treat structural seL4 preflight as official Microkit validation.
4. Keep test verifiers and in-memory rollback adapters explicitly marked as test/reference implementations.
5. Every production claim must link to a reproducible build, test log and named target/hardware evidence.

## Recommended execution order

1. Milestone 5.1: native UEFI loader, signed image format, kernel entry ABI and first QEMU/OVMF kernel-entry proof.
2. Milestone 5.2: actual memory/paging/exception/interrupt/timer bring-up and minimal scheduler.
3. Milestone 5.3: persistent storage, VFS, input and compositor foundations.
4. Milestone 5.4: Trust Authority/secure storage, device drivers and Fabric integration.
5. Milestone 7: release hardening, independent security review and supported-device qualification.

No pull request was opened and no merge was performed.
