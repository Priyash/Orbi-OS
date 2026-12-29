# Validation report — Milestone 5.0

Date: 2026-12-29

## Results
- Structural project validation: PASS (320 checks).
- Kernel/UEFI handoff contract suite: PASS (10 Python tests); native platform runtime: 23 Rust unit tests pass, including handoff, SHA-256, service lifecycle and physical page allocator coverage.
- Existing platform regression suites: PASS.
- Native Linux supervisor helper: compiles with warnings-as-errors and hardening flags.
- UEFI PE32+ EFI application: builds; FAT12 image generated and image tests pass.
- seL4 structural preflight: PASS (12 protection domains, 21 notifications, 38 directional mailboxes / 76 mappings, 4 worker slots).

## Not run / not demonstrated
- Rust format, workspace tests and Clippy: PASS in GitHub Actions run #44 on branch `milestone/4.7-5.0-native-os` (commit `760ffec58d40d9a9aa977eed4678ef7193c36892`).
- QEMU/OVMF boot and physical x86_64 hardware boot: not demonstrated; the native UEFI loader, kernel ELF, page tables and `ExitBootServices` path are still outstanding.
- Successful cgroup-v2 isolated launch: host has no writable delegated cgroup-v2 subtree.
- Bubblewrap worker end-to-end: bubblewrap is unavailable.
- Official Microkit validation, physical hardware boot, secure/measured boot, hardware-backed keys, production mTLS/QUIC and penetration testing: not performed.

## Interpretation
Milestone 5.0 now has both the Python reference contract and a native no_std Rust handoff ABI with an allocation-free SHA-256 implementation. CI validates formatting, workspace tests and Clippy. It still does not upgrade the existing UEFI bootstrap into a bootable general-purpose operating system: signed native loading, `ExitBootServices`, page tables, allocator, interrupts, scheduler, QEMU/OVMF and physical hardware validation remain open.

## Branch continuation status
- Authored native Rust handoff ABI validation and allocation-free SHA-256 implementation; standard SHA-256 vectors and handoff negative cases are included as Rust unit tests.
- Added signed device-discovery host reference tests and purpose-bound permission regression coverage.
- Execution status is pending the branch's Rust and host-platform GitHub Actions runs. No native UEFI kernel loader or physical/QEMU boot is claimed.
