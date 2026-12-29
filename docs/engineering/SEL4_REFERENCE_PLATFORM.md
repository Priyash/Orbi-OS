# Orbi OS — seL4 Reference Platform Plan

## Decision

Build an seL4-backed reference platform as a first-class Orbi OS engineering track. Do not present the current mobile prototype as the future operating system. The seL4 demonstrator is the first kernel-level proof that Orbi's security model can be enforced below application code.

## Why seL4

seL4 provides a small microkernel with capability-based access control, isolation primitives and formal-verification work for specific configurations. Its kernel does not supply a complete device ecosystem or finished smartphone operating system. Drivers and most system services live outside the kernel and must be supplied by the system builder.

## Starting framework and first SDK candidate

The official release page currently lists **Microkit SDK 2.4.0** as a release. The supported-platform table lists Raspberry Pi 5B as `rpi5b_2gb`. Support does not mean every kernel configuration, driver, firmware path or Orbi service is formally verified. Before a reproducible build, verify the exact SDK archive signature, board revision, boot firmware and configuration.

- SDK candidate: `microkit-sdk-2.4.0-linux-x86-64.tar.gz` for this Linux x86-64 build host.
- Target candidate: Raspberry Pi 5B 2GB, Microkit platform `rpi5b_2gb`.
- Before pinning: verify the release signature using the publisher key published on the official release page, record the archive SHA-256, and save the exact toolchain/BSP/firmware versions in the build manifest.

Microkit reduces the complexity of constructing protection domains, memory regions and communication channels. It is designed for statically described systems. The official Getting Started guidance recommends Microkit for static architectures and the lower-level seL4 API for dynamic systems. Do not imply that Microkit natively gives Orbi an unlimited dynamic process/agent model.

### Dynamic workload strategy

**Phase A — static proof:** a fixed control plane and a bounded pool of pre-created worker domains. The supervisor schedules tasks into those slots after checking capability, memory, CPU-time and data-class budgets.

**Phase B — dynamic design research:** evaluate direct seL4 APIs or an alternate component framework for dynamic agent creation. Require a written assurance case for capability minting/derivation, object lifecycle, memory reclamation, scheduling and fault containment before adoption.

## Reference domains

| Protection domain | Responsibility | Data / authority rule |
|---|---|---|
| Root / platform bootstrap | Initialisation and static capability distribution | Holds only bootstrap authority; no user content |
| Trust Authority | Identity, consent and grant lifecycle | Sole authority for capability issue/revoke |
| Context Vault | Personal data source filtering | Reads sources; releases minimal capsules only |
| Agent Supervisor | Admission, budgets, lease state and worker lifecycle | Cannot bypass Trust Authority decisions |
| Worker pool | Bounded task execution | No ambient filesystem, network or device capabilities |
| Model runtime | Inference | Receives only supplied payload; no keys or broad context handles |
| I/O brokers | Device, audio and network mediation | Narrow device capabilities; egress checked by policy |
| Experience renderer | Present task spaces and artifacts | No privileged data access or tool authority |

## Initial hardware candidate

Raspberry Pi 5B is a candidate AArch64 reference board because it is listed in the current Microkit supported platforms. This selection is for an early kernel/system proof and does not commit Orbi to Raspberry Pi as a consumer product. A later smartphone-class target requires separate BSP, secure boot, modem, GPU/NPU, audio, camera, power management and update work.

## Drivers, DMA and accelerators

Evaluate the seL4 Device Driver Framework (sDDF) for eligible high-assurance user-level driver paths rather than starting every driver from scratch. Confirm its current maturity and board support against the exact BSP before adoption. The current seL4 FAQ states that device drivers run in user mode and that the kernel verification assumptions place DMA outside the verified memory-control boundary unless the device path is separately assured.


Treat all DMA-capable devices as a separate trust boundary. Kernel verification does not automatically verify a vendor driver, DMA engine, IOMMU setup, firmware or accelerator runtime. Require IOMMU isolation where available, explicit device assignment, bounded shared-memory protocols and independent evidence for the hardware path.

## Current SDF structural draft

`platform/sel4/orbi-reference.sdf.xml` captures 12 protection domains, 21 pairwise notification channels, 38 directional 4KiB mailbox regions and 76 mappings. The four worker slots are nested child protection domains of `agent_supervisor`, which will own child fault, stop and restart handling. A separate `clock_service` protection domain is included for monotonic time, deadlines and scheduled wakeups. Its board-neutral host contract now includes `BootClock` (trusted entropy plus stable counter adapter), counter-to-nanosecond conversion, regression checks and a bounded deadline queue; hardware MMIO, IRQ and wake delivery are still BSP work. Each mailbox is writable by one sender and read-only to its receiver; the Context Vault-to-worker boundary is push-only. `platform/sel4/sdf_preflight.py` validates the XML against `topology-plan.toml`, including domain/channel correspondence, unique channel IDs, mailbox sizes, mapping permissions and four worker slots. The mailbox virtual addresses are provisional and not yet checked against linker maps. Device IRQs, physical device mappings, final scheduling and BSP layout remain absent. All 12 referenced ELF images are missing, and the official Microkit tool has not validated the SDF. The preflight is a limited Orbi check, not a replacement for Microkit. Microkit itself does not provide timers or a sleep API, so `clock_service` must be connected to a board timer interrupt through the selected BSP. The SDF has its logical channel to `agent_supervisor`, but the hardware IRQ number and trigger configuration are deliberately still unassigned until the exact board revision and BSP are locked. Worker reuse is not yet safe on target: Microkit stop/restart APIs do not establish that private stack, heap, writable pages and saved registers have been erased. `orbi-worker-lifecycle` models the required ordered teardown and quarantines a slot if private-state sanitization or any other reset stage fails. SQLite task-store schema v3 binds leases to a CSPRNG boot epoch and monotonic deadline, separate from calendar due times; claim-time recovery quarantines previous-boot work. A lower-level seL4 backend must rebuild/sanitize the worker execution state before slot reuse can be enabled.

The Microkit 2.4.0 manual defines its SDF as XML rooted at `<system>`, with protection domains, memory regions, channels and optional domain scheduling. A channel connects exactly two protection-domain endpoints with per-domain channel IDs; these are the syntactic rules used for this draft. The Raspberry Pi 5B `rpi5b_2gb` platform is listed in official supported-platform documentation.

## Build artefacts to create

1. Exact seL4/Microkit SDK version and checksum.
2. Hardware board support package and firmware/boot chain notes.
3. Official-Microkit-validated static system description, generated shared-memory map and I/O resource map; validate provisional mailbox virtual addresses against linker maps.
4. Protection-domain graph and capability-distribution table.
5. Minimal Trust Authority and worker-slot demo.
6. IPC protocol specification and fuzz tests.
7. Boot log, fault-injection results and reproducible image.
8. Assurance case mapping each Orbi security invariant to kernel mechanisms, user-level code and residual assumptions.

## IPC contract

See [`IPC_AND_MAILBOX_PROTOCOL.md`](IPC_AND_MAILBOX_PROTOCOL.md) for the frame layout, sender-epoch and sequence rules, one-writer/read-only-receiver mapping and the outstanding target-specific memory-ordering work. The host crate `orbi-ipc` implements the byte codec and sequence guard only; it is not yet connected to Microkit mapped memory or notifications.

## Current external references

- [Microkit 2.4.0 release and signed SDKs](https://docs.sel4.systems/releases/microkit)
- [Microkit supported platforms](https://docs.sel4.systems/projects/microkit/platforms.html)
- [seL4 Getting Started](https://docs.sel4.systems/getting-started.html)
- [seL4 verified configurations](https://docs.sel4.systems/projects/sel4/verified-configurations.html)
- [seL4 FAQ: device drivers and DMA](https://sel4.net/About/FAQ.html)

## Explicit non-goals for the first demonstrator

- A full phone OS or commercial mobile image.
- Full GPU/NPU or cellular stack.
- Android application compatibility.
- Unbounded dynamic process creation.
- Claims that seL4 proves the correctness of Orbi services, models, drivers or hardware.


The `BootClock` is only as trustworthy as its injected sources. Do not expose its constructor to untrusted clients. The entropy adapter must be rooted in the platform entropy service, and the counter adapter must use a stable counter whose suspend behaviour and rollover handling are documented for the chosen board.
