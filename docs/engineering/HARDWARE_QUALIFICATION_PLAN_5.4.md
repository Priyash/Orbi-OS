# Orbi OS hardware qualification programme — Milestone 5.4

**Status: qualification infrastructure in progress. No physical board is currently certified.**

This programme turns platform bring-up into reproducible, evidence-backed board qualification. QEMU is a development and regression platform, not physical hardware evidence. A passing CI run must never promote a board to a supported tier.

## Reference strategy

- **Primary ISA:** AArch64.
- **Secondary ISA:** x86_64 UEFI.
- **Deterministic virtual target:** QEMU `virt` with AAVMF/EDK2, GICv3, architectural timer and PSCI for AArch64; QEMU/OVMF for x86_64.
- **First physical candidate:** an ARM64 SBC with documented boot chain, accessible serial console, recoverable firmware and maintainable upstream drivers. Raspberry Pi 5B remains a candidate, not a certified reference board; its boot/firmware path and driver coverage must be separately qualified.
- **TPM candidate:** a board with a documented TPM 2.0 device and bus path. An x86_64 UEFI development workstation with firmware TPM can qualify the x86 path; an ARM64 board needs a separately verified TPM2/TEE provider. Do not assume an SBC has a usable TPM.

## Lab setup

For each board, record the exact model, PCB revision, SoC stepping, RAM size, storage model, boot firmware and firmware configuration.

Required lab equipment:
1. Dedicated host workstation running the pinned Orbi toolchain and image builder.
2. UART serial adapter at the board's correct logic voltage (commonly 3.3 V; verify the board documentation before wiring). Never connect RS-232 voltage directly to a logic-level UART.
3. Recoverable boot media and a known-good vendor firmware image.
4. Stable power supply, controlled power-cycle method and temperature monitoring.
5. Network isolation/VLAN and packet capture for network tests.
6. TPM2 test fixture or documented hardware-backed TEE; record device identity and firmware revision without exporting secrets.
7. Optional programmable USB power switch/relay for unattended reset and power-loss tests.

Keep a separate, sacrificial qualification board. Do not run fault-injection, firmware flashing or power-loss tests on a personal daily-use device.

## Qualification stages

| Stage | Tests | Exit evidence |
|---|---|---|
| H0 — inventory | Board identity, revision, CPU features, RAM map, firmware, boot mode, Secure Boot state, TPM/TEE presence | Signed inventory and raw serial/firmware logs |
| H1 — recovery | Vendor recovery path, known-good image restore, boot media integrity, power-cycle behaviour | Repeatable recovery report |
| H2 — firmware | UEFI entry, console, memory map, device tree/ACPI discovery, Secure Boot policy | Serial log and captured firmware metadata |
| H3 — kernel handoff | Signed manifest, image digest, ExitBootServices, reserved ranges, entry ABI, stack and DTB validation | Kernel-entry marker and handoff dump |
| H4 — memory/CPU | MMU activation, W^X, guard pages, allocator, exceptions, timer, SMP start/stop, cache/TLB coherency | Per-test logs and negative-test results |
| H5 — devices | Storage read/write and crash consistency, USB, Ethernet, display/input, audio, sensors, power/thermal | Driver test results, device inventory and stress logs |
| H6 — security | Secure boot tamper tests, TPM session/HMAC, rollback, key rotation/revocation, DMA/IOMMU isolation | TPM transcripts with secrets redacted, tamper and rollback reports |
| H7 — lifecycle | Signed update, interrupted update, rollback, recovery, repeated cold/warm boots | Update/recovery evidence and reliability summary |
| H8 — release | Reproducible build, SBOM, signed artifacts, threat review, known limitations and support ownership | Approved board profile and release sign-off |

Every test must include: test ID, board revision, image/commit SHA, toolchain version, firmware version, timestamp, result, raw evidence path, SHA-256 of each evidence file, and operator or automated runner identity. A test marked pass without evidence is not a pass.

## Support tiers

- **Experimental:** bring-up only; no compatibility promise. QEMU remains experimental regardless of how many CI tests pass.
- **Supported:** physical hardware only. Requires signed image verification, actual kernel handoff, MMU, exception vectors, Secure Boot and tested recovery baseline.
- **Maintained:** physical hardware only. Requires every mandatory gate in the validator, including timer, SMP, storage/network, TPM rollback and IOMMU/DMA evidence, plus named BSP ownership and a recovery procedure.

The validator at `tools/hardware_qualification/validate_profile.py` checks evidence paths and SHA-256 digests and refuses tier promotion when required gates are missing. It validates the integrity and completeness of submitted evidence; it does not prove the tests themselves are correct or independently certify hardware.

## First practical qualification run

1. Keep QEMU AArch64 and x86_64 in CI for fast regression.
2. Select one ARM64 board with a documented, recoverable UEFI-capable boot path; separately select one x86_64 UEFI board with TPM 2.0.
3. Bring up UART logging and recovery first. Confirm the board can always return to vendor firmware before testing Orbi images.
4. Run a non-production, signed test image that stops at each explicit milestone marker. Capture serial logs and hashes.
5. Qualify memory/MMU/interrupt/timer/SMP one subsystem at a time. Do not enable all hardware features simultaneously.
6. Test Secure Boot tampering and TPM rollback only with disposable keys and non-production NV indices. Verify failure is fail-closed.
7. Run update interruption and power-loss recovery repeatedly, then publish the board profile with known limitations.

## Current hard stop

The current AArch64 loader validates an authenticated image but intentionally does not transfer control. MMU activation is not called; the complete exception/interrupt/timer/SMP runtime is not implemented. TPM protected NV authorization and provisioning remain incomplete. Consequently, no physical-board kernel qualification can pass H3–H8 today. We can qualify inventory, serial access, firmware entry and recovery preparation, but must not label a board Orbi-OS supported or maintained yet.

Production boot remains disabled until the boot chain, TPM, memory/CPU, recovery and hardware security gates have independent evidence and review.
