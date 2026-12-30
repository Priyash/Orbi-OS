# Orbi Hardware Fabric — device-agnostic platform strategy

## Product objective

Orbi is intended to span consumer computing and electronics, not only phones:
workstations, laptops, tablets, TVs, set-top boxes, home hubs, smart-home
controllers, SBCs, routers, industrial/edge computers, wearables, embedded
products, appliances and peripherals. A product may participate through a full
Orbi image, a lightweight Orbi Node Runtime, or a narrow device bridge over its
existing vendor OS/firmware when replacement is not possible.

The same Orbi identity, Spaces, agents, trust model and capability semantics
must work across nodes. A device does not need to run the complete Orbi user
experience to participate in the Orbi Fabric.

## Ecosystem-wide coverage requirement

The supported-device matrix must explicitly evaluate desktops, laptops,
workstations, phones, tablets, TVs, game consoles, set-top boxes, smart
displays, home hubs, appliances, smart-home controllers, cameras, audio
systems, routers, NAS/storage appliances, wearables, automotive infotainment,
sensors, printers, peripherals, SBCs and other embedded electronics. Every
family is assigned Full System, Node Runtime, Device Bridge or unsupported
status. A Device Bridge is a secure integration path, not a claim that the
vendor device runs Orbi OS.

## The honest portability boundary

"Any hardware with minimal modification" is not technically achievable as a
universal guarantee. Hardware differs in CPU ISA, boot ROM, secure boot chain,
firmware, memory map, interrupt controller, power management, buses, device
interfaces, GPU/NPU drivers, modem certification and vendor lock-down. Some
consumer devices do not permit third-party OS images at all.

Orbi therefore targets **portable architecture + reusable platform adapters**,
not a single binary that runs on every board. Each new board needs a Board
Support Package (BSP), boot integration and verified drivers. The goal is to
make that work modular, testable and reusable across a family of devices.

## Orbi Fabric participation modes

- **Full Orbi system:** complete OS/runtime, native experience, local agents and Spaces.
- **Orbi Node Runtime:** compact headless/appliance runtime with enrollment,
  policy-gated local services, bounded agents and a device broker.
- **Orbi Device Bridge:** a narrow integration service hosted by an existing
  vendor OS or firmware. It exposes only explicit device capabilities; it is
  not represented as an Orbi OS installation.

Fabric membership is opt-in, challenge-bound and revocable. Device discovery is
not authorization. Capabilities are advertised only after trusted enrollment,
and each operation is re-authorized locally or by the Trust Authority.

## Architecture layers

1. **Orbi Core ABI:** architecture-neutral intents, Spaces, agent lifecycle,
   capability grants, policy, audit, scheduling and IPC contracts.
2. **Platform Runtime:** process/VM lifecycle, memory, timers, IPC, storage,
   networking, power and device discovery adapters.
3. **Hardware Fabric:** node identity, resource inventory, trust enrollment,
   capability advertisement and compute placement. Placement never transfers
   data or authority implicitly.
4. **BSP:** boot chain, memory map, interrupt/timer, clocks, power states,
   storage, display, input, networking and board-specific initialization.
5. **Driver Services:** default to isolated user-space/device-service drivers.
   Kernel drivers require upstream review, ABI compatibility and explicit
   subsystem policy. Third-party drivers never receive ambient system authority.
6. **Firmware/TEE adapters:** secure boot measurement, TPM/TEE/StrongBox or
   platform keystore, firmware update and anti-rollback integration.
7. **Experience surfaces:** adaptive phone, desktop, TV, appliance and
   headless/voice surfaces over the same native objects.

## Supported architecture strategy

**AArch64 is the primary product hardware architecture.** x86_64 remains a
maintained secondary architecture and the current UEFI/QEMU kernel bring-up
reference. RISC-V 64-bit remains experimental. This is an architecture
direction, not a claim that the AArch64 native kernel or complete driver stack
is already bootable.

The AArch64 bring-up sequence is:
- QEMU `virt` as the deterministic CI and early kernel platform, with UEFI
  firmware, ACPI/Device Tree discovery, GICv3, architectural timer and PSCI.
- Raspberry Pi 5B as an early physical BSP candidate for serial, storage,
  USB, networking, display and input experiments. It is not yet the final
  production reference board and must pass boot-chain, firmware, driver and
  recovery qualification.
- A later production reference device must provide a documented boot chain,
  maintainable firmware, hardware-backed key storage/rollback, usable
  interrupt and IOMMU/DMA isolation, and an upstreamable driver path. ARM64
  phones/tablets are candidates only when bootloader unlock and vendor driver
  access are viable.

- Linux/AOSP may be used as an initial hardware-enablement and compatibility
  substrate, but it is not the Orbi kernel ABI and must not become a hidden
  dependency of the native system.
- seL4 remains a high-assurance research/isolated-domain target and a useful
  AArch64 reference for capability and fault-containment experiments; it is
  not the first general-purpose consumer hardware route.
- WebAssembly/WASI-style components are candidates for portable untrusted
  apps and services whose device access is brokered.
- C/C++ is appropriate for vendor drivers, firmware interfaces and accelerator
  libraries behind narrow audited FFI boundaries.
- Rust is the default for new trusted Orbi services, driver services and policy.

## Node roles

- **Full node:** runs complete Orbi shell, local agents, Spaces and services.
- **Edge node:** runs selected services/inference/agents with bounded resources.
- **Appliance node:** provides a specific function and narrow device API.
- **Peripheral node:** exposes a sensor/actuator capability through a broker;
  it does not receive broad user context or agent authority.

## Support tiers

- **Tier 1 — maintained:** reproducible image, secure/measured boot, signed
  updates, CI on target, driver/BSP ownership, security response and recovery.
- **Tier 2 — supported with limitations:** bootable image and maintained BSP,
  but reduced validation or hardware feature coverage.
- **Tier 3 — experimental:** bring-up or community port; no production promise.

The reference `platform/hardware-fabric` package validates declared hardware
profiles, driver signature decisions, architecture/kernel ABI matching,
subsystem availability and node placement eligibility. It is not a driver
loader, signature implementation, BSP or hardware probe. Production signature
verification must use `orbi-keystore`/Trust Authority, not a manifest boolean.

## Security and safety invariants

- An enrolled node gets an identity and explicit trust posture before it joins.
- Remote compute receives only task-specific data capsules and capabilities.
- Device access is represented as typed capabilities, not raw device handles.
- Peripheral/actuator operations require policy and, where consequential,
  user approval. Safety-critical control loops remain deterministic and local.
- Firmware and driver packages require publisher verification, compatibility
  checks, rollback protection and staged recovery.
- A node's hardware inventory is advisory until measured by a trusted probe.
- A device with locked bootloader or unavailable drivers is not advertised as
  supported merely because its CPU architecture is compatible.

## Portability acceptance for a new board

1. Identify SoC/board revision and confirm bootloader unlock/signing path.
2. Build and boot minimal kernel/userspace with serial recovery.
3. Implement BSP: memory, interrupts, timer, storage, power, networking,
   display/input as applicable.
4. Bring up secure boot measurement and keystore/TEE provider.
5. Validate driver isolation and hardware capability broker.
6. Run conformance suite, fault injection, update rollback and recovery tests.
7. Publish a signed hardware profile and support tier with known limitations.

## Initial device families to evaluate

1. AArch64 SBCs, home hubs and edge computers with documented boot and upstream drivers (primary platform bring-up).
2. x86_64 UEFI desktops/laptops/workstations/mini PCs (maintained secondary reference).
3. AOSP-capable ARM64 phones/tablets (one surface among many).
4. ARM64 TVs and set-top boxes, subject to bootloader and vendor restrictions.
5. Smart-home controllers, selected appliances and routers through Node Runtime
   or Device Bridge where firmware access and security review permit.
6. Wearables and low-power embedded products through constrained Node Runtime
   or a device bridge; full Orbi shell is not assumed.
7. RISC-V development boards as an experimental architecture port.

Closed smart TVs, locked routers, appliances, automotive ECUs and safety-critical
products may only be bridge candidates or unsupported. Automotive and safety-
critical devices require certification, hazard analysis and deterministic
isolation; agents must not replace safety controllers or hard real-time loops.


## Intelligent distribution and Space mobility

The Fabric scheduler must select among enrolled nodes using workload service
requirements, accelerator availability, memory, power, latency, region, data
residency and trust posture. Local-only workloads stay within the approved local
trust domain. Device Bridges expose device capabilities and are not treated as
general compute nodes.

Space movement is a two-phase handoff: destination validation and checkpoint
receipt first; source lease fencing and a new destination-scoped authority epoch
second. Checkpoints carry continuity state and artifact references only, never
permissions, credentials, keys or reusable approvals. If destination validation,
receipt verification or source fencing fails, the source remains authoritative
or the Space is quarantined for reconciliation.
