# Orbi OS architecture decision: AArch64 primary

**Decision:** AArch64 is the primary product hardware architecture. x86_64 remains a maintained secondary target and the current native UEFI/QEMU bring-up reference. RISC-V 64-bit remains experimental.

## Why AArch64

Orbi's intended device range includes mobile, tablet, edge, home and embedded products. AArch64 is the common ISA across those device classes and offers a practical path to power-efficient systems, ARM system registers, PSCI, GIC, TrustZone/TEE integrations and modern IOMMU-capable platforms.

This does not mean every ARM64 device can run Orbi. Bootloader locks, vendor firmware, modem/GPU drivers, secure boot ownership and missing public documentation can make a device unsuitable. CPU compatibility alone is not hardware support.

## Target sequence

1. **QEMU `virt` (CI and early kernel work):** deterministic AArch64 UEFI boot, ACPI/Device Tree, GICv3, architectural timer and PSCI testing.
2. **Raspberry Pi 5B (early physical BSP candidate):** useful for serial, USB, storage, network, display and input driver bring-up. It is not declared production-qualified; its firmware/boot chain and secure-storage story require separate assessment.
3. **Production ARM64 reference board:** choose only after validating a documented secure boot chain, recoverable firmware, TPM2/TEE-backed key storage and rollback, IOMMU/DMA isolation, upstream driver availability and long-term BSP maintenance.
4. **ARM64 phones/tablets:** later device-family qualification, only where bootloader unlock, vendor firmware and essential GPU/modem/camera/power drivers are available.

x86_64 QEMU/OVMF remains in CI as a second architecture. The x86_64 loader and manifest format must not be presented as an AArch64 boot implementation; architecture-specific handoff, exception, MMU, interrupt, timer and firmware code is required.

## Kernel architecture

Keep shared policy and mechanisms architecture-neutral:
- process/thread lifecycle, scheduler policy, IPC, capabilities, VFS, service supervision, package admission, update state machine and audit.
- typed abstractions for physical/virtual memory, page tables, interrupts, timers, SMP, cache maintenance, DMA and firmware services.

Keep machine-specific code in separate architecture backends:
- AArch64: exception levels, vector table, translation regimes/page tables, GICv3, generic timer, PSCI, cache/TLB maintenance, ACPI/Device Tree and SMC/HVC firmware calls.
- x86_64: UEFI handoff, GDT/TSS, IDT, APIC, x86 page tables, CPU feature/MSR and ACPI interfaces.

The kernel should use Rust for trusted policy and service logic, with small audited assembly/C boundaries for entry, interrupt stubs, firmware and hardware register access.

## Device and service architecture

The kernel must remain small. Device drivers should run as isolated driver services by default, each receiving explicit capabilities for its device resources, IRQs, DMA/IOMMU mappings and power transitions. Only minimal mechanisms that must execute in privileged context belong in the kernel.

The full system specification includes:
- **Buses and discovery:** ACPI, Device Tree, PCIe, USB, I2C, SPI, GPIO, UART, SD/eMMC, NVMe and hot-plug.
- **Platform drivers:** interrupt controller, timers, clocks, power, thermal, battery, TPM2/TEE, entropy, storage and network.
- **Experience drivers:** display/GPU, audio, keyboard, pointer, multi-touch, stylus, camera and sensors.
- **System services:** service supervisor, capability broker, VFS/storage, network, package/update, notifications, privacy/permissions, power, thermal, diagnostics, audio, sensor and accessibility.
- **Graphics stack:** display discovery/modesetting, GPU memory and submission, compositor, window/surface management, frame scheduling, color and animation.
- **Input/sensor stack:** unified input events and gestures, touch/stylus, screen-reader/switch input, sensor broker, permission/rate limiting and lifecycle.
- **Application framework:** stable app ABI, runtime/event loop, UI toolkit, app sandbox, capability-based APIs, package manager, developer SDK and compatibility tests.

## Delivery rule

No subsystem is considered implemented solely because a Rust trait, mock adapter, manifest or host test exists. Completion requires a working backend on the target architecture, adversarial and fault-injection coverage, CI evidence, documented resource/security boundaries and physical hardware qualification for hardware-dependent behavior.
