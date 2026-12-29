# Orbi OS — Intent-Native Operating Environment Specification 2.8

**Status:** Architecture baseline 2.8; implementation is experimental. The repository now includes an x86_64 UEFI bootstrap application/image and host-reference OS Core Services. The bootstrap is not yet a general-purpose OS kernel; kernel, scheduler, compositor, VFS, hardware-backed trust and physical boot validation remain outstanding.  
**Product thesis:** An operating environment organised around human intent, trusted capabilities and outcomes—not applications, icons or windows.

## 1. What Orbi is

Orbi is a personal intelligence operating environment. A person expresses an outcome through voice, text, touch, visual context, or an external signal. Orbi composes a bounded plan, selects the right capabilities and compute resources, performs work under explicit authority, and presents the result as a task-shaped workspace.

Orbi is not a chatbot layered over Android, an iOS launcher replacement, or a conventional app store with an AI assistant. Its operating model changes what the system treats as its primary objects:

- **Intent** is the unit of work. It captures the outcome, constraints, owner, deadline, context policy and approval requirements.
- **Space** is the unit of continuity. It holds the evolving state, artifacts, collaborators and timeline for an outcome.
- **Agent** is a bounded worker. It receives temporary, attenuated capabilities and a resource budget; it is never a root authority.
- **Capability** is the unit of authority. Access is granted to a specific operation on a specific object for a specific purpose and time.
- **Context Capsule** is the unit of data access. It contains only the minimum task-relevant data, not ambient access to a user's digital life.
- **Artifact** is the unit of result. Documents, decisions, visualisations, code, media and external actions are produced as addressable, provenance-bearing outputs.
- **Compute node** is the unit of execution. Work can be placed on a personal device, a trusted nearby node, or an approved remote provider under residency, privacy and cost policy.

Conventional applications may run inside a compatibility environment, but they do not define the native interaction or security model.

## 2. Product laws (non-negotiable invariants)

1. **Intent before application.** The user describes what should happen; Orbi composes a task space and execution plan. There is no mandatory app-launch step.
2. **Authority before execution.** No model plan, prompt, webpage or tool result can mint permission.
3. **Data follows purpose.** A task receives a scoped Context Capsule with source, field, purpose, classification, expiry and egress rules.
4. **Local by default, never cloud by accident.** No remote egress without explicit, matching and unexpired consent.
5. **Agents are disposable and bounded.** Agent workers have no ambient filesystem, network, microphone, camera, contacts or account authority.
6. **One continuous task, many surfaces.** Voice, display, keyboard, wearables and other devices are peer surfaces over one task/session model.
7. **Ambiguous side effects stop for reconciliation.** A timeout is not proof that an external action failed. Non-idempotent work is quarantined rather than replayed blindly.
8. **The user owns continuity and memory.** Context, memory, artifacts and agent authority are inspectable, exportable, revocable and governed by retention rules.
9. **Compatibility is contained.** Legacy Android/Linux applications, where supported, run as lower-trust guests behind brokered interfaces.
10. **The trusted core stays small.** Model runtimes, speech models, third-party skills, compatibility guests and external content are outside the trusted computing base.

## 3. The native experience

### 3.1 No app-first home screen

The native entry surface is the **Intent Horizon**: a calm, adaptive view of current focus, active spaces, commitments and things awaiting the user's decision. It is not an icon grid, feed or dashboard of telemetry.

A user can say or type "prepare a plan for the launch", point at an object, select a message, or invoke a skill. Orbi creates an Intent and a Space. The result is a purpose-built workspace: perhaps a timeline, document, comparison, map, code surface, media canvas or approval review. The workspace is rendered from typed artifacts and available capabilities, rather than opening a predetermined app.

### 3.2 Spaces replace app sessions

A Space persists around an outcome. It contains:
- the user's original intent and constraints;
- a dependency graph and execution state;
- agents and their current authority;
- approved Context Capsules and data lineage;
- artifacts and their provenance;
- decisions awaiting approval;
- costs, resource consumption and an understandable activity history.

A Space can be resumed on another trusted device without granting that device all the original device's permissions. Capabilities are re-issued for the new audience and hardware context.

### 3.3 Interaction grammar

- **Speak:** natural conversation, interruption, transcript and spoken response.
- **Show:** present a visual or spatial target as context.
- **Shape:** edit constraints, artifacts and plans directly.
- **Delegate:** assign a bounded subtask to an agent or trusted person.
- **Approve:** inspect the exact action, destination, data and consequence before authorising it.
- **Resume:** reopen the task Space, not an application history stack.

Voice is a first-class interface, not the only interface. Orbi remains useful and legible without a microphone.

### 3.4 Progressive disclosure

The primary experience shows the outcome, current state, next meaningful action and trust boundary. Advanced details—model choice, route, capability grants, data lineage, resource budgets and diagnostics—are available when relevant, but hidden by default. No fixed tab bar is required by the product architecture.

## 4. System architecture: five cooperating fabrics

```text
       Human intent: voice / touch / text / vision / events
                              |
                    INTENT FABRIC
             intent graph, constraints, spaces
                              |
                    TRUST FABRIC
       identity, Context Capsules, capability authority
                              |
                    AGENT FABRIC
       planner -> bounded workers -> verified outcomes
                              |
                    COMPUTE FABRIC
        local node <-> trusted peers <-> approved cloud
                              |
                    EXPERIENCE FABRIC
         task-shaped surfaces, artifacts, approvals
```

These fabrics are logical services and trust boundaries, not five monolithic daemons. Each has versioned contracts and can be independently tested.

### 4.6 Orbi Fabric — the universal device layer

**Orbi Fabric is a first-class product pillar, not a mobile companion feature.** It is the shared identity, trust, capability, compute-placement and continuity layer that connects supported consumer electronics into one coherent intelligent environment. Orbi is designed for computers and workstations, phones and tablets, televisions and set-top boxes, home hubs, smart-home controllers, wearables, routers, edge computers, embedded products and selected appliances or peripherals where platform access and owner/vendor policy permit.

The Fabric has three participation modes:
- **Full Orbi system:** boots the complete Orbi environment and native experience.
- **Orbi Node Runtime:** runs a compact, headless or appliance-oriented runtime for enrollment, local services, bounded agents, device brokering and secure participation.
- **Orbi Device Bridge:** exposes a narrow, typed device service from a vendor OS or firmware that cannot host Orbi. It does not pretend that the device runs Orbi OS.

A single Orbi Fabric spans heterogeneous CPU architectures and operating systems through a stable Core ABI and versioned service protocols. A Space can continue across enrolled nodes, but its data, capabilities, approvals and identity are re-evaluated for each destination. No authority, private context or actuator access is inherited merely because devices share a Fabric.

**Two non-negotiable Fabric outcomes**

1. **Run across the entire consumer-electronics ecosystem.** Orbi must be
   architected for computers, phones, tablets, TVs, consoles, set-top boxes,
   home hubs, smart-home controllers, appliances, cameras, audio systems,
   routers, storage appliances, wearables, automotive infotainment, sensors,
   peripherals, SBCs and other embedded products. Each product must have an
   explicit Full System, Node Runtime, Device Bridge or unsupported status.
   The goal is ecosystem-wide participation, not a false promise that every
   locked device can replace its firmware or boot another OS.
2. **Intelligently distribute and move work among nodes.** Orbi Fabric must
   discover eligible enrolled nodes, place each workload using capability,
   latency, resource, power, data-residency, trust and user-policy constraints,
   and continue a Space across nodes. Movement must preserve task continuity
   without moving authority: destination attestation, data policy checks,
   generation fencing and fresh destination-scoped capability issuance are
   mandatory. If a safe destination or verified handoff is unavailable, keep
   work on the source or pause; never silently downgrade privacy.

Fabric principles:
1. Hardware-neutral intent, Space, agent, artifact and capability identities.
2. Explicit node roles and support tiers; no claim of universal binary compatibility.
3. Measured/verified enrollment where platform support exists, with owner-controlled pairing and revocation.
4. Typed device capabilities with least-privilege operations, safety classes and local policy enforcement.
5. Local-first execution and data residency; remote placement is not data consent.
6. Capability negotiation and graceful degradation when a device lacks display, audio, accelerator, secure storage or process isolation.
7. A device can participate without exposing its entire operating system, filesystem, sensors or account.

### 4.7 Universal Platform Runtime

The Platform Runtime isolates the Orbi Core from board and vendor details. Its versioned adapter contracts cover boot identity and measured state, monotonic time, process/VM lifecycle, memory and resource accounting, IPC, durable storage, networking, power transitions, hardware inventory, device-service transport, accelerators, secure storage and update/recovery. Board-specific BSPs implement the low-level mechanisms; the Core consumes stable contracts and feature negotiation.

The lightweight Orbi Node Runtime supports constrained products that cannot host the full shell. It discovers hardware, validates platform descriptors, obtains fresh challenge-bound attestation, requests Trust Authority enrollment, and advertises only policy-approved device capabilities after enrollment. Revocation removes those advertised capabilities. Cryptographic verification, attestation roots, probing and privileged device operations are production platform services—not Python/manifest booleans or model decisions.

The first reference implementation targets x86_64 UEFI Linux as a Full-node platform, followed by an AArch64 SBC/edge node. RISC-V remains experimental until a concrete board and toolchain are selected. Android/AOSP, TV, router, appliance and wearable integrations are evaluated as separate device families with explicit boot, BSP, vendor permission, driver and certification gates.


### 4.8 Intelligent distribution and Space mobility

The Fabric scheduler evaluates enrolled Full Systems and Node Runtimes against
workload requirements: services, accelerators, memory, power envelope, latency,
region, local-data domains, trust epoch and policy. Device Bridges expose
specific device operations; they are not general-purpose compute destinations.
Placement is a policy decision, not a model-generated permission. Local-only
and restricted data cannot be sent to remote nodes. Cloud placement remains a
separate explicit-consent path.

A Space handoff uses a bounded, integrity-checked checkpoint and a two-phase
protocol. The checkpoint contains task state and artifact references, never
capability grants, credentials, approvals or cryptographic keys. The destination
must validate the checkpoint and return a verifiable receipt. The Trust/Lease
Authority then fences the source generation before issuing fresh, destination-
scoped authority. **Authority is never transferred.** Concurrent or stale
source workers are rejected by generation fencing. Ambiguous commit outcomes
quarantine the Space for reconciliation; do not run both copies. User approvals
are bound to exact operations and are not implicitly portable to a different
node or actuator.


Milestone 4.5 durability contract:
- The initial reference lease authority is a single-writer SQLite WAL store
  using durable commits and serialized generation compare-and-swap. It is not
  a replicated consensus service and must not be deployed as a multi-region
  split-brain solution.
- A handoff first records the destination generation as fenced. Fresh
  destination authority is a separate transition. If the process crashes
  between those transitions, the Space remains fenced and is surfaced for
  explicit recovery; availability is sacrificed rather than allowing two
  active owners.
- Checkpoint transport must use authenticated node sessions and an approved
  AEAD/key provider. The receiver persists ciphertext only, binds chunk
  associated data to transfer, Space, generation and chunk index, supports
  bounded resumable chunks, and exposes a checkpoint only after complete
  ordered assembly and whole-checkpoint digest verification.
- Production deployment requires hardware-backed peer identity where
  available, key rotation and revocation, authenticated transport, replicated
  lease semantics, crash/partition fault injection and native worker
  checkpoint/restore. The host implementation supplies contracts and tests,
  not those production services.

### 4.1 Intent Fabric

- Accepts modality-neutral `IntentEnvelope` objects.
- Maintains a typed task graph with dependencies, preconditions, deadlines and output contracts.
- Treats model-generated plans as proposals. A deterministic validator checks schema, authority, data flow, budgets and allowed transitions.
- Supports clarification and partial completion without losing the user's original intent.
- Produces stable IDs for intents, spaces, artifacts and execution attempts.

### 4.2 Trust Fabric

- Owns identity, consent, capability issuance, attenuation, revocation and policy decisions.
- Enforces object-level access through a narrow capability broker.
- Issues task-scoped Context Capsules; no component receives an unrestricted personal-data API.
- Binds a grant to owner, issuer, principal, object type/scope, operation set, purpose, audience, time window, data-class ceiling, call/byte budget, authorisation receipt, parent lineage and revocation epoch.
- Requires a trusted approval verifier at root grant issuance and trusted object classification at every access.
- Signs Context Capsules with Ed25519 over canonical owner/task/agent/purpose/audience/time/class/source/field/content-hash claims. Recipients must match the exact durable task ID; a capsule is not reusable across tasks.
- Keeps cryptographic keys in a hardware-backed root where available; never treats a signed manifest as a substitute for runtime policy.

### 4.3 Agent Fabric

- Separates planning from execution.
- Uses durable queues, leases, checkpoints, bounded fan-out and deterministic admission. A dedicated clock/event service supplies monotonic deadlines and wakeups; it is separate from wall-clock time and is driven by a platform timer interrupt.
- Agents get attenuated subsets of parent authority, task-bound Context Capsules, isolated scratch state and explicit budgets. Worker slots are not reusable until the trusted platform reset backend has revoked authority, cleared Vault mailboxes and reconstructed/sanitized the complete private execution state.
- Supports human approval gates and cancellation at every side-effect boundary.
- Quarantines ambiguous external effects until a tool-specific reconciliation query establishes whether replay is safe.

### 4.4 Compute Fabric

- Treats the personal device as the policy anchor, not necessarily the machine that performs every operation.
- Discovers eligible local and user-owned peer nodes through signed enrollment attestations validated by the protected device-enrollment authority.
- Places workloads using sensitivity, residency, model fit, memory, accelerator availability, thermal state, energy, network, latency and cost.
- Keeps raw sensitive context on the source node unless a separately authorised data transformation permits egress.
- Allows cloud execution only through a verified provider contract bound to exact provider, purpose, data classes, permitted regions, retention ceiling, no-training condition, terms digest, expiry and live revocation status.
- Allows peer execution only through a verified grant bound to one enrolled node, trust domain, purpose, data class, retention ceiling and expiry; no blanket peer permission exists.
- Records why a route was selected and what data left each trust boundary.

### 4.5 Experience Fabric

- Renders workspaces from typed artifacts and interaction capabilities.
- Keeps task continuity independent from the currently visible display.
- Provides voice, visual, keyboard, accessibility and assistive technology adapters.
- Presents meaningful system state and approvals, not raw service metrics.
- Supports multiple form factors without requiring an Android/iOS-style app navigation shell.

## 5. Runtime and trusted computing base

The initial trusted software set is intentionally small:

- boot and platform integrity verifier;
- kernel and minimal memory/interrupt/timer support;
- Trust Authority and capability broker;
- Context Vault broker;
- scheduler/admission authority;
- audit metadata service;
- narrow device I/O brokers.

Models, agent planners, skill packages, retrieval, UI renderers, speech stacks, inference libraries, cloud connectors and compatibility guests are untrusted or separately isolated execution domains. Model output never becomes a capability.

## 6. Kernel strategy: seL4-backed reference platform

### 6.1 Decision

Orbi will maintain two complementary platform tracks: (1) a Linux/UEFI-based Universal Platform Runtime for the first broadly useful x86_64 Full-node image and subsequent consumer-electronics ports; and (2) a seL4 reference-platform track for high-assurance isolation research and selected trusted domains. Neither track alone guarantees support for every consumer product.

Use Linux/AOSP where broad hardware enablement, vendor drivers and application compatibility are necessary. Use seL4 where kernel-enforced address-space separation, capability-controlled resource access and controlled IPC justify its smaller supported hardware ecosystem. Keep policy and system services in user space, primarily Rust, with C/C++ for hardware and mature runtime boundaries.

### 6.2 Microkit and dynamic agents

Microkit is the starting point for a statically described reference system. Its protection domains, memory regions and communication channels are assigned at system initialisation. That makes it appropriate for the fixed trusted control plane and a bounded worker-slot prototype.

Dynamic agent creation is not to be faked as an unrestricted Microkit feature. The first prototype will use a predeclared pool of isolated worker slots. A later dynamic runtime can use the lower-level seL4 API and must preserve capability derivation, memory quotas and auditability. A dynamic architecture must be justified by measured requirements and separately verified.

### 6.3 First platform and hardware reality

Use an x86_64 UEFI Linux desktop/laptop/mini-PC as the first general-purpose Full-node reference image because it offers a broad, reproducible boot and driver baseline. Follow with an AArch64 SBC/edge node; select a specific board only after confirming boot, firmware, BSP and upstream driver support. RISC-V remains an experimental port. This sequence does not imply that every consumer device can be unlocked or re-imaged.

GPU/NPU, camera, microphone, modem, Wi-Fi and storage support are separate user-level driver and integration projects. DMA and IOMMU behaviour require independent assurance; seL4 kernel proofs do not automatically prove the behaviour of arbitrary devices, drivers or DMA paths.

### 6.4 Legacy compatibility

Android/Linux compatibility may be offered as a contained guest environment on hardware where the seL4 virtualisation and device-assignment path is supported. The guest is not the authority for Orbi identity, Context Vaults or capabilities. Its apps access Orbi resources only through explicit brokered bridges. Compatibility must not expand the trusted computing base by default.

## 7. Security and privacy model

Data classes: `PUBLIC`, `PERSONAL`, `SENSITIVE`, `RESTRICTED`.

A Context Capsule includes owner, agent, purpose, source identifiers, exact allowed fields, aggregate and per-field data classes, recipient/audience type, creation time, expiry, retention deadline, hashed approval receipt and Ed25519 signature. `RESTRICTED` data is not released to ordinary agents, peers or cloud runtimes; only a trusted local service audience may receive it. Derived data inherits the most restrictive source classification unless an explicit, auditable declassification rule applies.

Capability checks are deny-by-default and include:

`owner + issuer + principal + object + operation + purpose + audience + time + data_class_ceiling + budget + approval_receipt + lineage + revocation_epoch`.

High-impact operations—external communication, payment/purchase, publication, destructive deletion, account/security changes and legal/financial commitments—require exact human approval. Approval shows the exact payload, recipient, data and consequence.

Logs store event metadata and provenance, not raw private content by default. Secrets and tokens are never emitted in logs or Debug output. Revocation is checked immediately before side effects, not only at task admission.

## 8. Execution correctness

The system distinguishes:
- **At-most-once admission:** the same logical intent cannot be admitted twice under the same idempotency key.
- **At-least-once internal processing:** workers can resume eligible computations from checkpoints.
- **Effectively-once external effect:** possible only when the downstream system offers idempotency or definitive reconciliation; never assumed by Orbi.

A worker lease expiring while an external operation may be in flight moves the task to `QUARANTINED`. It is not automatically returned to the ready queue. A reconciliation record must cite a downstream operation lookup, idempotency receipt or other durable evidence before it can be requeued, completed or failed.

## 9. Technology allocation

| Layer | Primary technology | Boundary |
|---|---|---|
| Trusted policy, scheduler, capability authority | Rust | No model-controlled policy mutation |
| seL4 kernel integration, low-level boot and selected drivers | C / assembly / Rust where supported | Minimal privileged code; audited low-level boundary |
| Inference and accelerator runtimes | C/C++ libraries behind Rust adapters | Untrusted worker domain; bounded memory/IPC |
| Experience shell | Native rendering stack chosen per reference device | Not part of the security authority |
| Legacy compatibility | Isolated VM/guest where supported | Brokered access only |
| Protocols and manifests | Versioned schemas; JSON only at suitable external boundaries | Validate and canonicalise before trusted use |
| Durable state | SQLite for prototype; encrypted transactional store for platform | Migrations, crash tests, key lifecycle required |

JavaScript/React Native is permitted only as a disposable UX prototype. It is not a dependency of the Orbi kernel or trusted control plane. JSON is a wire/configuration serialization format, not a runtime or source of authority. The current Context Vault signing key is a host-side development key; real secure-key, IPC and source-adapter integrations remain incomplete.

## 10. Cross-domain IPC and seL4 mailbox contract

The current Microkit system-description draft has 12 protection domains, 21 notification channels and 38 directional 4KiB mailbox regions, including the `clock_service` and four child worker domains nested under `agent_supervisor`. A mailbox is mapped read/write into exactly one sender and read-only into exactly one receiver. The Context Vault-to-worker path is push-only. `orbi-ipc` implements a bounded v1 frame codec with exact lengths, a frame digest, task and capability references, a data-class label, and a monotonic sequence guard tied to a Trust-Authority-verified sender epoch. The digest detects corruption but is not sender authentication; authority still comes from the seL4 channel topology and live Trust Authority checks.

Mailbox virtual addresses are provisional and must be checked against final linker maps. The host codec does not implement actual mapped-memory atomics, memory barriers, cache maintenance, notification delivery or hardware epoch provisioning. See `docs/IPC_AND_MAILBOX_PROTOCOL.md`.

## 11. Delivery programme and definition of done

A feature is **authored** when source exists, **built** when a compiler/toolchain produces an artifact, **tested** when automated tests pass, **validated** when exercised on its target environment, and **verified** only when the defined acceptance evidence is recorded. These labels must never be collapsed.

The programme register in `docs/DELIVERABLES.md` is authoritative. A bootable kernel demo is not a complete consumer OS. Production readiness additionally requires a named hardware matrix, device drivers, secure boot/update/recovery, usable experience shell, model runtimes, accessibility, privacy/security review and operational support.

## Worker lifecycle and fail-closed reuse

The seL4 reference design places four statically provisioned worker protection domains under `agent_supervisor`. The supervisor must own their fault, stop and restart lifecycle. A restart operation alone is not accepted as evidence that a child's private memory has been cleared.

The `orbi-worker-lifecycle` contract requires stop -> revoke task capabilities -> clear Context Vault mailbox -> sanitize/reconstruct the entire private execution state -> provision a fresh sender epoch -> restart. Any failure quarantines the slot. The platform adapter that actually reconstructs the worker VSpace, writable pages, stack, heap and saved register state remains unimplemented; therefore target worker reuse is disabled until that implementation is independently tested.

Context Capsule schema v2 signs the exact durable `task_id` and requires the receiver to verify it. This closes same-agent/same-purpose cross-task replay.


## Clock and event plane

The durable scheduler must not depend on an application timer or an OS sleep API. On the Microkit track, `clock_service` is a separate protection domain responsible for monotonic time, deadline queues and scheduled wake events. It sends bounded events to `agent_supervisor`; it does not decide task authority or execute agent code. The actual timer IRQ, counter source, interrupt trigger and power-state interaction must be selected and validated against the board BSP. Wall-clock/RTC time is a distinct source used only for calendar semantics; monotonic time drives timeout and lease correctness. Each monotonic reading carries a CSPRNG boot epoch. A persisted lease from another boot epoch is `RECONCILE_AFTER_REBOOT`, never an ordinary expired lease. The `orbi-clock` crate contains a `BootClock` over injected monotonic-counter and entropy sources, integer tick-to-nanosecond conversion, regression detection, and a bounded/cancellable boot-scoped `DeadlineQueue`. SQLite task-store schema v3 persists `lease_boot_id` and `lease_expires_monotonic_ns` separately from calendar `due_at`; a claim quarantines expired and previous-boot leases before admitting work. The board-specific counter, entropy service, timer IRQ and wakeup path remain BSP integration tasks. Rust tests remain authored but unexecuted in the current environment.


## 2.7 — Trust runtime and worker isolation gate

The Trust Authority must journal revocation intent before side effects, revoke the seL4 capability derivation tree before worker stop, wait for supervisor-confirmed worker fencing, quarantine non-responders, and replay pending/incomplete revocations before admitting workers after restart. Capsule delivery must revalidate live approval/revocation state on every delivery; signature verification alone is insufficient. Worker reuse requires private address-space reconstruction from a clean verified image, not a PD restart. See `docs/TRUST_RUNTIME_2.7.md`.


## 2.8 — durable capability authority

The Trust Authority MUST persist root/delegated grants, parent lineage, owner revocation epochs, budget reservations, consumed usage and revocation state. Grant admission, budget consumption and durable persistence MUST be serialized in one transaction. Storage unavailability or integrity failure MUST deny access. On restore, the authority MUST validate parent/child attenuation and ensure active-child reservations exactly match the parent's reserved budget before serving requests. The host implementation is `orbi-capability::SqliteCapabilityAuthority`; the Trust revocation coordinator is wired through `orbi-trust-runtime::DurableTrustBackend`. The SQLite file must reside in protected Trust-domain storage; platform-backed integrity and signing keys remain required. See `docs/TRUST_RUNTIME_2.8.md`.


## Engineering milestone 2.9 — isolated execution and platform-key boundary

Every agent worker operates through a task-bound execution harness. The harness supports workspace file reads/writes, bounded search, and execution of allowlisted executable images. It never accepts arbitrary executable paths or arbitrary filesystem roots. Shell commands are passed as argv and stdin to an approved shell image, never concatenated into a host command string.

The harness requires a supervisor-verified profile and checks task, worker, workspace, expiry, resource bounds and data-class ceiling before dispatch. Restricted-data profiles and direct-network-enabled profiles are rejected. Each operation is authorized through `CapabilityBroker`, which maps the operation to the durable `SqliteCapabilityAuthority` and consumes budget transactionally. A trusted object-classification resolver determines sensitivity. The default network policy is deny; network access remains a separate brokered capability.

The platform key boundary uses opaque key handles. Keys are purpose-bound and signatures include protocol domain separation. Production hardware-backed providers are still required; a software fallback must be explicitly reported and must not silently satisfy Restricted-data policy.

The milestone is authored and packaged. Rust compilation/tests, Linux sandbox implementation, seL4 worker image loader/VSpace backend and hardware key provider validation remain open.


## Engineering milestone 3.0 — isolated worker runtime and Trust IPC

Workers use a narrow `TrustAuthorityClient` over the versioned Orbi IPC frame. Authorization requests bind the task, capability reference, worker epoch, operation, resource identity, purpose, audience, data-class ceiling, timestamp and byte budget. Responses are correlated to the request, bound to the same task/capability and accepted only through a Trust-Authority-verified sender epoch and sequence guard. A concrete Microkit mailbox/notification transport is still required on target.

The Linux development runner uses bubblewrap namespaces, a private task workspace, read-only runtime mounts, dropped capabilities, no-new-privileges, resource limits and an executable manifest whose entries are digest checked. It refuses to execute when bubblewrap is unavailable. File operations run inside the namespace and use directory-relative no-follow opens. This runner is a development isolation backend only; seccomp-BPF, delegated cgroup v2 quotas, immutable minimal runtime images and Rust supervisor integration remain open before production use.


## Milestone 3.1 — signed worker profiles

The production execution harness is constructed only from a supervisor-signed Ed25519 `SignedHarnessProfile`. A canonical, domain-separated message binds all policy-bearing fields, including executable image IDs and resource ceilings. Verification requires a trusted key resolver and enforces issue time, expiry and maximum lifetime. Unsigned profile construction is restricted to unit-test builds. The platform resolver must enforce key revocation, rotation and rollback protection using verified boot / hardware-backed trust.


## Milestone 3.2 — hardened worker runtime and key lifecycle

The Linux worker must run with a default-deny seccomp filter, a private bubblewrap namespace and a delegated per-worker cgroup v2. The cgroup enforces aggregate CPU, memory and process-count limits; seccomp denies unapproved syscalls, including network and namespace mutation. The launcher fails closed if any isolation prerequisite is missing.

Supervisor execution profiles are signed and verified through the platform keystore using a distinct `ExecutionProfile` key purpose. The provider exposes opaque signing handles and public verification keys only; key resolution checks purpose, protection class and revocation. Hardware provider implementations and target validation remain platform work.


## Milestone 3.2 validation boundary

A worker launch is permitted only when bubblewrap, libseccomp and a delegated cgroup-v2 subtree are all available. Missing isolation prerequisites cause a fail-closed error. The Rust devcontainer and CI are the supported build paths when the developer host has no Rust installation.

## Engineering milestone 3.3 — Trust Authority service boundary

The Trust Authority now has a trusted-side handler for the bounded `AuthorizeOperation` frame. A connection is provisioned with task, capability reference, grant, principal, audience, data-class ceiling, sender epoch and monotonic sequence state. The handler rejects any mismatch before policy dispatch. It resolves the current time from a Trust-domain clock and ignores the worker-supplied timestamp. Authorization and budget consumption execute in one SQLite `IMMEDIATE` transaction, and the response reports the actual remaining call and byte budgets.

A bounded Unix-stream adapter is included for host-development integration tests only. It is not a production security boundary: the target implementation must use an authenticated Microkit mailbox / notification channel on seL4 or a platform-authenticated IPC mechanism such as Binder on Android. Workers must never receive the SQLite authority database or platform key handles. The object-classification resolver and byte metering must be owned by trusted services, not supplied by the model or an untrusted worker.

The milestone is implementation-authored but not compiler-verified in the current environment. Rust formatting, workspace tests and Clippy must pass in CI. Production target transports, Android hardware-keystore algorithm negotiation, service ELFs and hardware validation remain open.

## 5. Complete operating-system capability baseline

Orbi is a complete operating-environment ambition, not merely an agent runtime or distributed service. It must provide the core facilities people expect from desktop and mobile operating systems while expressing them through Spaces, intent-native surfaces and capability-scoped services. Feature research across iOS, Android and ColorOS informs capability coverage—not copied source code, branded designs or proprietary assets.

The baseline includes: boot and recovery; process and memory management; storage and files; networking; device and driver management; package/application lifecycle and contained compatibility; notifications and quick controls; multitasking and window/surface management; privacy dashboard and granular permissions; sensor-use indicators; accessibility; input and peripheral routing; camera/audio/media; identity and passkeys; encrypted backup/restore; signed updates and rollback; power, thermal and battery management; widgets and glanceable surfaces; voice interaction; parental/family controls where configured; and automation. Telephony, emergency calling, payment credentials, DRM, automotive safety and regulated radio functions require vendor partnerships, certification and jurisdiction-specific validation.

The service catalog is capability-negotiated per device. A headless appliance must not pretend to offer a display shell; a device without secure storage must not advertise hardware-backed backup or update guarantees. Missing hardware features degrade explicitly rather than silently weakening security. Sensitive service operations require scoped grants, visible audit and revocation. Accessibility and privacy are system-level requirements, not optional applications.

Orbi's distinctive layer is the integration of these OS capabilities with Orbi Fabric: device-local system services remain authoritative on their node, while Spaces and permitted workloads can be distributed among enrolled nodes. A shared Fabric does not merge device accounts, sensor permissions, cryptographic keys or actuator authority.

### 4.8 First x86_64 UEFI Full-Node bootstrap

The first Full Node delivery is a reproducible x86_64 UEFI removable-media bootstrap image. Its fallback path is `EFI/BOOT/BOOTX64.EFI`. The current image is a PE32+ UEFI application that verifies firmware-to-Orbi entry and reports the integration boundary; it is not yet a kernel boot image. A no_std Rust `orbi-platform-runtime` crate defines monotonic boot/recovery phases, bounded service descriptors, ABI-versioned IPC validation, and adapter traits for firmware, process lifecycle, storage and IPC. The reference shell exposes a bounded allowlist of system commands and an Intent Horizon surface; it never executes arbitrary shell input.

System updates use a signed manifest bound to version, image digest, image size and hardware family. The update state machine enforces anti-rollback, signature verification, inactive-slot staging, pending-boot marking, health confirmation and rollback. Production Ed25519/TPM key verification and durable A/B slot metadata must be supplied by platform adapters; the host implementation is not a secure-boot chain.

### 4.9 Orbi OS Core Services

Core services include bounded owner-scoped notifications, quick-control integration points, a purpose-bound privacy centre, revocable and expiring permissions, a window/surface registry, application lifecycle and quarantine, scoped file operations, accessibility/input event validation, and thermal/battery-aware background budgets. Each service remains independent of Orbi Fabric placement: remote execution never inherits local sensor, file, actuator or account authority. The current host reference services are testable contracts; native daemons, compositor, VFS, input drivers, accessibility speech stack and persistent permission ledger remain platform integration gates.

### 4.10 Orbi Fabric authenticated transport

Orbi Fabric peer links require mutual TLS with certificate-chain verification, certificate SAN identity binding to enrolled node IDs, bounded versioned frames, peer route binding and monotonic sequence checks. The host integration test demonstrates a two-node mTLS exchange. Production deployment must replace test CA issuance with Trust Authority enrollment and hardware-backed identity, and add QUIC, key rotation, reconnect and real checkpoint restore. A shared Fabric never implies shared credentials or authority.
