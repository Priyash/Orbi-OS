# Orbi OS — Engineering Roadmap 2.7

The programme is ordered by dependency and assurance, not by a conventional app feature checklist.

**Architecture direction:** AArch64 is the primary product hardware target; x86_64 remains a maintained secondary target and the current UEFI/QEMU reference; RISC-V is experimental. See `docs/engineering/ARCHITECTURE_DECISION_ARM64.md` and `docs/engineering/HARDWARE_PORTABILITY_STRATEGY.md`.

## Milestone 0 — Product and architecture constitution

- [x] Define intent-native product objects and product laws.
- [x] Separate Intent, Trust, Agent, Compute and Experience fabrics.
- [x] Decide Rust-first trusted services with C/C++/assembly hardware boundaries.
- [x] Establish seL4 reference-platform track and its Microkit/static-system constraints.
- [ ] Validate architecture with a full threat-model and product-design review.

## Milestone 1 — Executable host-side core

- [x] Shared types and deterministic privacy policy scaffold.
- [x] Intent envelope and DAG validation scaffold.
- [x] Side-effect and approval constraints in the graph model.
- [x] Compute placement scaffold with attestation-gated local-first placement, exact peer delegation grants and verified cloud-contract gates.
- [x] Cloud consent binds provider, purpose, data class, exact region, retention ceiling, provider-training prohibition, terms digest and live revocation check.
- [x] Create an initial Microkit SDF structure and manifest-aware preflight for 12 domains, 4 worker child slots, 21 notification channels, 38 directional 4KiB mailboxes and 76 mappings.
- [x] Add bounded v1 IPC frame codec and monotonic sender-epoch sequence guard; target memory/notification adapter still pending.
- [x] SQLite task store with idempotency, hashed leases and quarantine on expiry.
- [ ] Run Cargo format, test and Clippy in Rust-enabled CI; fix all findings.
- [ ] Replace test verifier mocks with Trust Authority-backed signed receipt and revocation adapters.
- [ ] Add migration/restart/concurrency/property tests and a scheduler actor.
- [ ] Implement capability broker, attenuated grants, revocation epochs and signed Context Capsules.
- [ ] Add audit ledger and verified reconciliation adapters.

## Milestone 2 — seL4 reference platform

- [x] Select Microkit 2.4.0 and Raspberry Pi 5B 2GB (`rpi5b_2gb`) as initial candidates from official platform documentation.
- [ ] Pin seL4/Microkit release, board support package, firmware and checksums.
- [ ] Create reproducible AArch64 boot system and serial-console evidence.
- [ ] Add target-specific shared-memory maps, IRQ/device resources and capability derivation; validate SDF with the official Microkit tool.
- [ ] Implement Trust Authority, Context Vault broker and bounded worker pool.
- [ ] Fault-inject worker crashes, IPC abuse and capability revocation.
- [ ] Produce an assurance case and enumerate unverified driver/DMA assumptions.

## Milestone 3 — Native Orbi experience

- [ ] Replace app-first prototype navigation with the Intent Horizon.
- [ ] Build persistent task Spaces and adaptive workspace composer.
- [ ] Implement exact approval surfaces and inspectable capability grants.
- [ ] Add multimodal continuity across voice, visual and keyboard inputs.
- [ ] Validate accessibility, reduced motion, interruption and recovery.

## Milestone 4 — Intelligence and model fabric

- [ ] Hardware discovery and resource telemetry with privacy limits.
- [ ] Model registry, signed model manifests and artifact verification.
- [ ] Local model sandbox and resource budgets.
- [ ] ASR/TTS/vision runtime and barge-in.
- [ ] Approved cloud adapter with egress enforcement and provider-region contract.
- [ ] Prompt-injection, retrieval poisoning and tool-output adversarial tests.

## Milestone 4.1 — Agentic orchestration and trusted delegation

- [x] Deterministic Rust orchestration core (`orbi-agent-runtime`) with bounded DAGs, delegation, exact approval gates and generation-bound leases.
- [x] Host AgentOS loop with strict planner-proposal validation, bounded agent roster/fan-out, explicit per-agent tool/operation/resource scopes and fixed tool registry.
- [x] Live authorization at admission/dispatch boundary, exact-operation approval revalidation and fail-closed revocation adapter contract.
- [x] Durable SQLite WAL plan/node/approval/schedule state, recurring fresh instances, hash-chained audit events and restart quarantine (host reference; production encryption pending).
- [x] Dependency-driven autonomous run-until-blocked loop, failed-dependency propagation and non-idempotent uncertainty quarantine.
- [x] Content-addressed Space artifact sink contract and isolated ToolExecutor contract.
- [x] Native C `clone3(CLONE_INTO_CGROUP | CLONE_PIDFD)` helper source, compiler test, and opt-in Linux supervisor integration; invalid cgroup descriptors fail closed.
- [x] Host regression suites: AgentOS 21 tests, Linux supervisor 7 tests, Linux sandbox 29 tests.
- [ ] Connect production model planner to `orbi-inference-router` with explicit local/cloud consent and real model runtime.
- [ ] Connect production ToolExecutor, Authority, ApprovalVerifier and ArtifactSink to authenticated Trust Authority IPC, worker supervisor, signed profiles and encrypted Space Store.
- [ ] Demonstrate successful clone3 cgroup placement, cgroup quotas, bubblewrap/seccomp and cancellation on a delegated target Linux host.
- [ ] Run full Rust formatting/tests/Clippy in Rust-enabled CI; compiler results remain unverified locally.
- [ ] Complete adversarial prompt injection/retrieval poisoning, concurrency/property testing, and a user-visible workflow on named target hardware.

## Milestone 4.4 — Intelligent Orbi Fabric distribution and Space mobility

- [x] Make whole consumer-electronics ecosystem coverage a non-negotiable product requirement.
- [x] Define explicit Full System, Node Runtime, Device Bridge and unsupported participation for each device family.
- [x] Add host-reference workload placement across heterogeneous enrolled nodes.
- [x] Enforce trust epoch, local-only, data classification, region, data-domain, service, accelerator and resource constraints.
- [x] Add checkpoint-based Space handoff with receipt verification, source-generation fencing and fresh destination-scoped authority.
- [ ] Replace in-memory reference contracts with durable Trust Authority leases and authenticated node-to-node transport.
- [ ] Add encrypted checkpoint storage, resumable transfer, deduplication and crash reconciliation.
- [ ] Demonstrate a real Space moving between x86_64 Full node and AArch64 Node Runtime.
- [ ] Demonstrate TV/home hub/appliance Device Bridge integrations with real vendor APIs.
- [ ] Validate scheduling under node loss, network partition, power constraints and stale attestations.

## Milestone 5 — Device and distributed compute fabric

- [ ] Device I/O broker and selected user-mode drivers.
- [ ] Audio, camera, network, storage and power-management integration.
- [ ] Production enrolled-peer discovery, mutual authentication and trust-domain policy.
- [ ] Production encrypted context handoff and task continuation across devices.
- [ ] DMA/IOMMU and accelerator assurance; GPU/NPU adapter path.

## Milestone 5.1 — Native UEFI kernel loader and first kernel entry

- [x] Define a versioned x86_64 static ELF64 image/linker ABI, entry register/stack contract and explicit no-relocation policy.
- [x] Build a separate freestanding kernel artifact with deterministic layout and bounded size.
- [x] Implement bounded UEFI file loading for the development kernel image.
- [x] Define and test the fixed 168-byte kernel-manifest v1 parser and 110-byte canonical signature-message serializer; include the parser in EFI images.
- [x] Wire manifest loading, parser, SHA-256 digest and ELF-entry correspondence checks into the development UEFI path; reject corrupted digests before kernel segment allocation.
- [x] Link the pinned no_std Ed25519 verifier into UEFI; verify the development manifest signature before segment allocation.
- [x] Integrate production key resolution and revoked-key lookup through a Secure Boot authenticated UEFI variable; Secure Boot hardware qualification and keyset provisioning tooling remain open.
- [x] Integrate production Ed25519 manifest verification using the resolved keyset.
- [ ] Integrate persistent TPM-backed anti-rollback and complete production cryptographic review.
- [x] Load development PT_LOAD segments into EFI LoaderCode pages, allocate the kernel stack in LoaderData, and validate all ranges.
- [x] Integrate final memory-map capture and bounded `ExitBootServices` retry into the active UEFI entry path.
- [x] Add a kernel entry stub that validates handoff ABI v2, the actual memory-map descriptor array and stack ownership before emitting a native serial marker.
- [x] Require QEMU/OVMF to observe both UEFI-loader and native-kernel markers; retain serial logs and boot artifacts.
- [x] Add adversarial host tests for malformed ELF, memory-map metadata, descriptor ordering, physical-range overflow and stack/entry provenance.
- [x] Prove corrupted manifest digest and corrupted Ed25519 signature never reach native kernel entry in QEMU/OVMF development boots.
- [ ] Prove production unknown/bad-key, revoked-key and rollback paths never reach kernel entry on Secure Boot + TPM test firmware.
- [ ] Complete reproducible production signing/provenance and physical x86_64 UEFI qualification.

**Development boot path and trust-store host policy verified:** [CI run #345](https://github.com/Priyash/Orbi-OS/actions/runs/52592298945). The development image is signed with a fixed public test-vector key and the loader verifies it. Production source now requires the firmware-authenticated `OrbiTrustKeys` variable, but the Secure Boot variable path has not been positively qualified on hardware. TPM-backed anti-rollback remains an explicit P0 gate.

See `docs/engineering/MILESTONE_5.1.md` and `docs/engineering/PRODUCTION_GATE_REVIEW_5.0.md`.

## Milestone 5.2 — TPM2 protected authorization and provisioning security

- [x] Document the password-session confidentiality limitation and explicitly retain the production boot gate.
- [x] Specify TPM2 HMAC/policy session requirements, nonce/KDFa/cpHash/HMAC verification, key zeroization and downgrade rejection.
- [x] Implement standalone TPM2 HMAC-SHA256 and KDFa primitives with known-answer and multi-block host tests (not yet integrated into TPM commands).\n- [ ] Implement the reviewed StartAuthSession/HMAC protected NV command path and remove plaintext NV authorization from broadly readable EFI variables.
- [ ] Deliver device-bound provisioning and rotation tooling.
- [ ] Add deterministic TPM command transcript vectors, swtpm integration and physical TPM qualification.

See `docs/engineering/MILESTONE_5.2_TPM_PROTECTED_AUTH.md`. This milestone is not complete; only the security design and gate are delivered.

## Milestone 5.3 — AArch64 kernel bootstrap foundation

- [x] Add a separate freestanding AArch64 ELF build target and linker layout.
- [x] Define an 80-byte versioned AArch64 handoff ABI with kernel, stack and optional DTB ranges.
- [x] Add a minimal AArch64 entry stub and host-tested range/overlap validation.\n- [x] Add bounded FDT v17 header, block-range, alignment and reservation-map validation.
- [x] Validate the bounded FDT structure token stream, balanced nodes, property payload bounds and string-table references.
- [x] Validate UEFI memory-map descriptor bounds, overlap, physical overflow and LoaderCode/LoaderData ownership for kernel, stack and optional DTB.
- [ ] Implement AArch64 UEFI loader and firmware handoff.
- [ ] Add memory-map ownership, page-table activation, exception vectors, GICv3, timer and PSCI.
- [ ] Prove AArch64 QEMU `virt` boot and negative handoff rejection before claiming native boot.

See `platforms/aarch64/kernel/README.md`. FDT and UEFI memory-map validation are host-tested components only; they are not yet consumed by an AArch64 UEFI loader. This remains a compile/ABI foundation, not a bootable AArch64 OS.

## Milestone 6 — Compatibility and ecosystem

- [ ] Signed skill manifest and capability contract.
- [ ] Skill runtime isolation and publisher provenance.
- [ ] Optional Linux/Android compatibility guest on supported hardware.
- [ ] Brokered legacy-app integration; no direct access to Orbi trust stores.
- [ ] Developer SDK, simulator and test harness.

## Milestone 7 — Production hardening

- [ ] Secure boot, signed OTA, anti-rollback and recovery.
- [ ] Reproducible builds, SBOM, supply-chain policy and vulnerability response.
- [ ] Performance, battery, thermal and cost benchmarks on named hardware.
- [ ] Penetration testing, formal review and incident response playbooks.
- [ ] Supported-device matrix, installation guide and release criteria.

## iOS and Android

Android and iOS remain optional companion/compatibility targets, not the definition of Orbi OS. An iOS companion cannot replace iOS or host an unrestricted persistent agent daemon. Android integration does not constitute the seL4-based Orbi reference OS.

## Newly authored foundation

`orbi-space-store` defines owner-scoped, revisioned outcome Spaces and append-only artifact/provenance metadata. `orbi-resource-fabric` now has exact peer/cloud contract boundaries, and the seL4 track includes an SDF structural draft. All Rust sources remain uncompiled in this authoring environment until Rust-enabled CI passes.


## Immediate hardening gate

Before implementing more agent features, complete the worker reset backend. It must stop child PDs, revoke task authority, clear the Vault-owned capsule pages, reconstruct all private worker memory (including stack/heap/register state), provision fresh channel epochs and only then restart. Until this is proven, worker slots remain quarantined after use. In parallel, run Context Capsule schema v2 tests and full workspace Rust CI as soon as a Rust toolchain is available.


## Clock/task-store integration gate — implementation authored (2.5)

`orbi-clock` defines boot-scoped monotonic deadlines and separately trusted calendar scheduling time. SQLite task-store schema v3 now persists `lease_boot_id` and `lease_expires_monotonic_ns` separately from calendar `due_at`. Claim-time recovery quarantines expired and previous-boot leases before new work is admitted. Migration and Rust tests are authored; SQLite DDL/migration smoke checks pass, but Rust compilation/tests remain pending. On every device restart, previous-boot work still requires downstream side-effect reconciliation before replay.


## Clock-service executable contract — authored (2.6)

The host-side clock authority now has injected entropy and monotonic-counter interfaces, per-boot epoch creation, integer counter conversion and regression detection. A bounded deadline queue supports cancellation, deterministic ordering and bounded due-event batches. The selected BSP must still prove that the counter frequency is stable across supported power states and wire the hardware IRQ/wakeup path; do not implement that against a guessed board.

## Milestone 2.9 — per-agent execution boundary

- [x] Task/worker/workspace-bound harness API.
- [x] Bounded file read, write, search and executable-image dispatch contracts.
- [x] Direct durable capability-authority adapter.
- [x] Opaque platform-key provider contract with signature domain separation.
- [x] Linux development sandbox implementation (bubblewrap runner, no-follow workspace helper, signed executable manifest).
- [ ] seL4 VSpace/CNode worker backend and immutable image loader.
- [ ] Hardware-backed key provider on pinned target.
- [ ] Rust workspace CI execution and recorded logs.

Milestone 2.9 source and offline structural checks are packaged in `docs/VALIDATION_REPORT_2.9.md`; Rust CI and platform backend work remain gates.


## Milestone 3.0 — isolated worker runtime and Trust IPC

- [x] Worker-side Trust Authority RPC frame client and execution-authorizer adapter.
- [x] Add explicit Search capability operation to persistent grant encoding.
- [x] Linux bubblewrap development runner; fail closed if bwrap is unavailable.
- [x] In-sandbox no-follow workspace read/write/search helper.
- [x] Python adversarial path/symlink tests.
- [x] Default-deny libseccomp policy and delegated cgroup-v2 quotas; runtime validation still requires a provisioned host.
- [ ] Immutable minimal worker root filesystem.
- [ ] Microkit transport implementation and target service integration.
- [ ] Rust workspace compilation, tests, formatting and Clippy.


## Milestone 3.1 — signed worker profiles

- [x] Canonical, domain-separated profile signature format.
- [x] Ed25519 signature verification through a trusted key resolver.
- [x] Bind task, worker, workspace, access policy, quotas, expiry and executable allowlist.
- [x] Fail-closed production constructor; unsigned test constructor is test-only.
- [ ] Hardware-backed supervisor signing key and revocation/rotation implementation.
- [ ] Rust workspace build/test/Clippy in a network-enabled toolchain environment.

- [x] Bind profile verification and each operation to trusted platform time; fail closed if unavailable.


## Milestone 3.2 — hardened worker and supervisor key lifecycle

- [x] Default-deny libseccomp profile and tests for allowed runtime / denied networking.
- [x] Delegated cgroup-v2 quota manager with fail-closed preconditions.
- [x] Keystore-backed supervisor profile signer and revocation-aware public-key resolver.
- [x] Stable Rust toolchain and devcontainer path.
- [ ] Run Rust formatting, tests and Clippy in GitHub Actions or the devcontainer.
- [ ] Validate syscall allowlists for each production tool image and architecture.
- [ ] Run real bubblewrap workers under a delegated cgroup on a provisioned Linux host.
- [ ] Implement hardware keystore provider for Android TEE/StrongBox and Apple Secure Enclave.


## Rust toolchain enablement

- [x] Stable toolchain file with rustfmt and Clippy.
- [x] Prebuilt Rust devcontainer.
- [x] One-command local CI script.
- [x] GitHub Actions triggers cover security/runtime changes.
- [ ] Execute full Rust workspace CI and resolve any compiler/test failures.


## Milestone 3.3 — Trust Authority service boundary (authored)

- [x] Add trusted-side authorization RPC handler with connection-bound task/grant/principal/audience identity.
- [x] Enforce sender epoch and monotonic sequence checks.
- [x] Use Trust-domain clock; ignore worker-supplied time for authorization.
- [x] Charge authorization budgets transactionally and return actual remaining budget.
- [x] Add bounded host-development Unix-stream transport adapter.
- [ ] Run Rust format, workspace tests and Clippy in GitHub Actions/devcontainer.
- [ ] Implement authenticated Microkit mailbox and Android Binder adapters.
- [ ] Implement platform-backed object classification registry and real worker service ELF.
- [ ] Integrate Android hardware keystore with explicit algorithm capability negotiation.


## Milestone 3.4 — Linux worker launch race closure (authored)

- [x] Import and exercise the temporary-file capture path used for bounded worker output.
- [x] Attach the forked worker to its delegated cgroup from the child pre-exec hook, before the executable image starts; this removes the parent-side post-spawn attachment window.
- [x] Keep seccomp installation after cgroup attachment and before exec.
- [x] Reject non-object JSON requests before dispatch.
- [x] Add a regression test that asserts cgroup attachment precedes seccomp activation.
- [ ] Execute a real bubblewrap worker with delegated cgroup v2 on a provisioned Linux host.

This is a host-runner hardening milestone, not a production supervisor. Python `preexec_fn` is acceptable only for this single-threaded development runner; a production supervisor should use a native launcher with atomic clone-into-cgroup semantics (or an equivalent kernel-supported mechanism), explicit child lifecycle ownership and audited teardown.

## Milestone 4.0 — Native Linux runtime

Added a Linux host process adapter with pidfd-based identity-safe signalling,
pre-exec cgroup placement, bounded wall-clock deadlines, SQLite WAL launch
intent and restart quarantine. See `docs/MILESTONE_4.0.md` and
`docs/VALIDATION_REPORT_4.0.md`. The source now includes an opt-in C helper using `clone3(CLONE_INTO_CGROUP | CLONE_PIDFD)` and supervisor integration. Compiler and fail-closed tests pass; a successful delegated-cgroup launch, signed-profile/Trust Authority integration and target-kernel validation remain required.

## Milestone 4.2 — Production AgentOS service boundary and Hardware Fabric

- [x] Host reference service facade for intent admission, execution, approval,
  cancellation, scheduling and status, with an injected principal-verifier contract.
- [x] Hardware profile, driver admission and node placement policy reference.
- [x] Device-agnostic architecture for x86_64, AArch64, RISC-V and multiple
  consumer/edge/appliance node roles.
- [ ] Production authenticated IPC, Trust Authority, inference, encrypted
  persistence, Space Store and native worker adapters.
- [ ] Real Linux sandbox execution and first reference hardware image.
- [ ] Board-specific BSPs, driver/firmware verification and device validation.

The Hardware Fabric makes Orbi portable by separating architecture-neutral
services from platform adapters; it does not imply a universal binary or
support for locked consumer devices. See `HARDWARE_PORTABILITY_STRATEGY.md`.

## Milestone 4.3 — Orbi Fabric and Universal Platform Runtime

Orbi Fabric is now a first-class product pillar spanning consumer electronics,
not only mobile hardware. The architecture defines Full Orbi System, lightweight
Orbi Node Runtime and Orbi Device Bridge participation modes, with a common Core
ABI and trust/capability model. A host-reference runtime now models platform
inventory, feature declaration, challenge-bound attestation, enrollment,
capability advertisement and revocation. The first reference image target is
x86_64 UEFI Linux, followed by an AArch64 edge node; RISC-V remains experimental.
No bootable image or production hardware adapter is claimed yet. See
`docs/MILESTONE_4.3.md` and `docs/HARDWARE_PORTABILITY_STRATEGY.md`.

## Milestone 4.5 — Durable Distributed Orbi Fabric

- [x] SQLite WAL lease authority with serialized generation fencing and crash-safe fenced state.
- [x] Separate destination authority activation and recovery enumeration after interruption.
- [x] Authenticated-peer checkpoint receiver contract with resumable ciphertext-only chunk storage.
- [x] Bounded transfer resources, immutable manifests, per-chunk associated-data binding and final digest verification.
- [ ] Production mTLS/QUIC transport, device-backed peer identity and AEAD/key lifecycle.
- [ ] Replicated lease authority and quorum/partition handling; SQLite is single-authority only.
- [ ] Native worker checkpoint/restore and x86_64-to-AArch64 real mobility demonstration.
- [ ] TV, home hub, appliance and vendor Device Bridge integrations.

See `docs/MILESTONE_4.5.md` and `docs/VALIDATION_REPORT_4.5.md`. The host reference is not a production distributed system or a claim of hardware portability validation.

## Milestones 4.6–4.7 — Node protocol and OS capability foundation
- 4.6: bounded versioned peer protocol, authenticated-session contract, replay protection and checkpoint receiver hardening.
- 4.7: complete OS capability baseline and device-profile-aware system-service registry, including privacy, notifications, multitasking, accessibility, power, backup, updates, files, compatibility and continuity.
- Production mTLS/QUIC, hardware-backed attestation, AEAD provider, consensus lease service, real boot images, full OS daemons and physical device integrations remain explicit acceptance gates.

## Milestone 4.8 — First x86_64 UEFI Full-Node bootstrap
- [x] Add a reproducible x86_64 PE32+ UEFI application entry point and FAT12 removable-media image build.
- [x] Add a no_std Rust Platform Runtime crate with monotonic boot phases, recovery transition, bounded service descriptors, and IPC frame validation contracts.
- [x] Define platform adapter traits for firmware, process lifecycle, durable storage and IPC.
- [x] Add an allowlisted Orbi reference shell and Intent Horizon entry surface.
- [x] Add signed-update verification, hardware-family binding, anti-rollback and A/B slot health-confirmation state machine contracts.
- [ ] Integrate a real kernel, page tables, interrupt/timer subsystem, memory allocator, scheduler and userspace loader.
- [ ] Integrate firmware Secure Boot/TPM measured boot and hardware-backed update keys.
- [ ] Boot the image under QEMU/OVMF and on a physical x86_64 UEFI system; capture serial/console evidence.

## Milestone 4.9 — Orbi OS Core Services
- [x] Add bounded, owner-scoped notification centre with priority ordering and dismissal.
- [x] Add purpose-bound, expiring, one-shot and revocable privacy grants for sensitive capabilities.
- [x] Add bounded surface/window registry, owner-scoped focus and close lifecycle.
- [x] Add signed-manifest admission and explicit application lifecycle transitions with terminal quarantine.
- [x] Add bounded accessibility/input event contract for pointer, keyboard, touch, switch, voice and screen-reader sources.
- [x] Add thermal/battery-aware CPU, memory and background-work budgets.
- [x] Add owner-scoped file service with path traversal rejection and authorization gates.
- [x] Add fixed-capacity no_std Rust notification, privacy, surface, accessibility-input, workload-budget and scoped-file contracts with injected authorization verifiers.
- [x] Add priority-ordered notification retrieval/eviction and purpose-bound, expiring, one-shot privacy grants with authorized revocation.
- [ ] Integrate compositor, input drivers, notification daemon, persistent permission ledger, filesystem/VFS, package manager and app sandbox as native OS services.
- [ ] Complete screen-reader speech, captions, magnification, switch scanning, localization and hardware input validation.
- [ ] Validate power/thermal policies against real battery, thermal and suspend/resume hardware.

## Orbi Fabric networking continuation
- [x] Add a mutual-TLS peer transport requiring certificate verification on both ends, SAN-bound node identities, bounded versioned frames and monotonic peer sequence enforcement.
- [x] Add a two-node local integration test exchanging Orbi Fabric heartbeat and checkpoint receipt frames over mTLS.
- [ ] Replace test CA certificates with Orbi Trust Authority enrollment and hardware-backed node identity certificates.
- [ ] Add production QUIC transport, key rotation, network change handling, congestion control and reconnect/resume.
- [ ] Demonstrate encrypted Space checkpoint migration and execution continuation across x86_64 Full Node and AArch64 Edge Node hardware.

**Release boundary:** Milestones 4.8 and 4.9 deliver buildable UEFI bootstrap media and tested host/native service contracts. They do not yet constitute a complete bootable general-purpose OS. The x86_64 milestone 5.1 development path now enters a native kernel under QEMU/OVMF. The full OS remains incomplete: scheduler, production page-table/interrupt activation, compositor, VFS, native service daemons and physical device drivers are still pending.


## Platform capability salvage and OS completeness

See `docs/PLATFORM_CAPABILITY_SALVAGE.md` for the adoption portfolio drawn from Linux, Android, iOS and desktop systems. Priorities cover service lifecycle, process isolation, VFS/storage, device discovery, networking, privacy, accessibility, power, signed updates, graphics, audio, packages, diagnostics and optional compatibility guests. Reuse must pass licence/provenance, security, portability, performance, SBOM and rollback gates. Linux-specific mechanisms remain backend adapters, never the universal Orbi ABI.

## Milestone 5.0 — Kernel bring-up and firmware handoff
- [x] Define and test a bounded x86_64 kernel image and UEFI handoff reference contract.
- [x] Validate kernel bounds, entry offset, digest, memory-map ranges and key metadata.
- [x] Reject overlapping/reserved memory, address overflow, invalid framebuffer and malformed architecture metadata.
- [x] Add domain-separated signed-kernel manifest, digest, signature-verifier and two-phase anti-rollback contracts.
- [x] Add native x86_64 handoff ABI, loader-owned memory classification, fixed-capacity physical allocator and bounded four-level W^X page-table builder.
- [x] Add GDT/TSS and IDT descriptor contracts, CPU-feature gate and ordered kernel bring-up state machine including firmware ExitBootServices completion.
- [x] Implement the x86_64 UEFI signed-kernel loader and first native kernel entry (delivered in milestone 5.1; production trust remains gated).
- [ ] Load GDT/IDT and CR3, configure APIC/PIC/timer hardware, install exception stubs and start the scheduler.
- [ ] Boot the kernel under QEMU/OVMF and validate on physical reference hardware.

This is a contract milestone, not a bootable-kernel release. See `MILESTONE_5.0.md`.


## Milestone 4.7 — Native OS capability foundation
- [x] Add fixed-capacity, device-aware Rust service availability and operation authorization contracts.
- [x] Require injected Trust Authority grant verification for sensitive operations.
- [x] Add owner-scoped service lifecycle state and readiness gates with monotonic generations.
- [x] Validate feature negotiation, headless degradation, service ownership and fail-closed authorization in Rust CI.
- [ ] Implement the actual native notification, compositor, VFS, accessibility, update and device daemons and bind them to production Trust Authority IPC.

## Milestone 4.8 — x86_64 UEFI bootstrap
- [x] Build PE32+ UEFI application and FAT12 removable-media image.
- [x] Exercise native memory-map validation and stale-key `ExitBootServices` retry through a host-compiled C harness.
- [x] Boot the image under QEMU/OVMF and observe the firmware-entry marker in CI.
- [ ] Integrate signed kernel loading, call `ExitBootServices` with a final validated handoff, and boot a real kernel on physical hardware.


## Milestone 5.2 — AArch64 primary platform and kernel port

- [ ] Establish architecture-neutral kernel interfaces for boot handoff, physical memory, virtual memory, interrupts, timers, SMP, atomics, context switching and cache maintenance.
- [ ] Add an AArch64 UEFI/ACPI + Device Tree boot path with a versioned AArch64 handoff ABI; keep x86_64 as a maintained secondary target.
- [ ] Implement EL2/EL1 entry policy, exception vectors, MMU/page tables, W^X mappings, stack guards, PSCI CPU bring-up, GICv3 interrupt routing and the architectural timer.
- [ ] Add QEMU `virt` CI for boot, exception, timer, SMP and memory-map tests; capture serial evidence and negative boot cases.
- [ ] Bring up the Raspberry Pi 5B candidate through a documented BSP and recovery path; do not claim Tier 1 support until firmware, storage, USB, network and display/input tests pass.
- [ ] Define the production ARM64 reference-board acceptance criteria: UEFI or documented secure boot chain, TPM2/TEE-backed keys, rollback storage, IOMMU/DMA isolation, recoverable firmware and upstreamable drivers.
- [ ] Add cross-architecture ABI, manifest and release tests proving architecture mismatch is rejected.

## Milestone 5.3 — Kernel runtime, isolation and system-service foundation

- [ ] Complete physical/virtual memory management, page-table activation, guarded kernel/user stacks, interrupt/exception dispatch and per-CPU state.
- [ ] Implement preemptive scheduler, thread/process lifecycle, address spaces, context switching, timers, SMP synchronization and crash containment.
- [ ] Implement capability-based IPC, shared-memory mapping, notification/wait primitives, service supervisor, restart policy and bounded resource accounting.
- [ ] Implement VFS, block-device abstraction, filesystem mount policy, storage encryption/key integration, crash consistency and recovery.
- [ ] Implement network stack/service interfaces, time/clock service, logging/diagnostics, power/thermal policy and update/recovery service.
- [ ] Bind native services to Trust Authority authorization, revocation, audit and signed package admission; no service receives ambient device authority.

## Milestone 5.4 — Driver framework and hardware fabric

- [ ] Define stable driver-service ABI, device identity, bus enumeration, resource assignment, interrupt routing, DMA/IOMMU mapping, power states and hot-plug lifecycle.
- [ ] Implement isolated user-space driver hosting by default, signed driver admission, capability-scoped register/IRQ/DMA access, watchdogs, reset and recovery.
- [ ] Add BSP adapters for ACPI, Device Tree, PCIe, USB, I2C, SPI, GPIO, UART, SD/eMMC, NVMe, DMA and IOMMU.
- [ ] Bring up reference drivers for serial/console, storage, USB host, Ethernet/Wi-Fi, Bluetooth, display/GPU, audio, keyboard, pointer, touch, camera and platform sensors.
- [ ] Add power, battery, thermal, fan, clock, suspend/resume and wake-source drivers with deterministic safe defaults.
- [ ] Add TPM2/TEE/secure-element adapters and hardware-backed entropy providers; validate firmware measurements and device attestation.
- [ ] Add driver fault injection for malformed descriptors, IRQ storms, DMA boundary violations, device removal, timeout, reset, firmware mismatch and resource exhaustion.

## Milestone 5.5 — Graphics, input, audio and sensor platform

- [ ] Implement display discovery, modesetting, framebuffer/GPU submission, memory budgeting, fence/synchronization and GPU reset recovery.
- [ ] Implement a compositing/window server with isolated surfaces, damage tracking, frame pacing, scaling, color management, multi-display and animation scheduling.
- [ ] Implement a consistent input pipeline for touch, multi-touch, stylus, keyboard, pointer, gamepad, switch devices, gestures and accessibility events.
- [ ] Implement audio routing, mixer, device hot-plug, low-latency paths, capture/playback permissions and audio focus.
- [ ] Implement sensor broker and typed APIs for accelerometer, gyroscope, magnetometer, proximity, ambient light, barometer, camera and orientation; enforce privacy grants and rate limits.
- [ ] Add accessibility services: screen reader, captions, magnification, switch scanning, high contrast, reduced motion and input remapping.
- [ ] Validate frame pacing, touch latency, audio latency, sensor correctness, suspend/resume, thermal throttling and power consumption on physical ARM64 hardware.

## Milestone 5.6 — Application framework, SDK and product surfaces

- [ ] Define stable app ABI, lifecycle, event loop, UI toolkit, layout, text/input, animation, rendering and accessibility contracts.
- [ ] Implement app sandboxing, per-app identity, capability-based permissions, storage namespaces, network policy, resource quotas and revocation.
- [ ] Implement signed package format, repository metadata, install/update/uninstall, dependency resolution, rollback and recovery.
- [ ] Build developer SDK, API documentation, samples, emulator tooling, diagnostics and compatibility test suite.
- [ ] Deliver adaptive phone, tablet, desktop, TV and appliance shells over the same app/service APIs; support headless/voice surfaces without assuming a display.
- [ ] Add app lifecycle, graphics, input, audio, sensor, permission, update and crash-recovery end-to-end tests.

## Cross-milestone hardware and production acceptance

A subsystem is not complete because its interface or host mock exists. Each driver/service milestone must include implementation, ownership and threat model, negative/fault-injection tests, CI coverage, QEMU or simulator evidence, and physical-board qualification where hardware behavior matters. Unsupported boards and unavailable vendor drivers must be reported as unsupported rather than silently emulated or marked complete.
