# Orbi OS — Programme Deliverables Register 2.6

This register is the programme source of truth. **Authored**, **built**, **tested**, **validated** and **verified** are distinct states. A document or source scaffold alone never means the deliverable is production complete.

Status labels:
- **Authored** — specification/design/source exists; build/test evidence may be absent.
- **Prototype** — demonstrable early behaviour, not production-backed.
- **In progress** — active implementation with acceptance gaps.
- **Not started** — no implementation yet.
- **Built** — target artifact is produced by the expected toolchain.
- **Tested** — required automated tests pass.
- **Validated** — exercised on the specified hardware or runtime.
- **Verified** — all defined acceptance evidence is recorded and independently reviewable.

## A. Product constitution and native experience

| ID | Deliverable | Acceptance evidence | Status |
|---|---|---|---|
| P-01 | Intent-native product constitution | Approved principles, invariants, non-goals | Authored |
| P-02 | Native object model: Intent, Space, Agent, Capability, Context Capsule, Artifact, Compute Node | Domain contracts and traceability to tests | In progress |
| P-03 | User journeys and task-space lifecycle | End-to-end user journey specs, state diagrams and usability evidence | Authored |
| UX-01 | Intent Horizon and adaptive workspace system | Native UI component library and usability study | Prototype |
| UX-02 | Workspace compositor and typed artifact renderers | Running renderer, artifact contract tests and screenshots | Not started |
| UX-03 | Exact approval and trust-inspection surfaces | Payload-bound approval tests and usability evidence | Not started |
| UX-04 | Multimodal interaction: voice, vision, touch, text, accessibility | Physical-device ASR/TTS/barge-in/vision/accessibility tests | Not started |
| UX-05 | Continuity across form factors and devices | Space migration and audience-bound capability tests | Not started |
| UX-06 | Motion, visual identity, sound and adaptive layout design system | Token/component catalogue, motion guidelines and accessibility review | Not started |

## B. Kernel, boot and assurance foundation

| ID | Deliverable | Acceptance evidence | Status |
|---|---|---|---|
| K-01 | seL4 kernel baseline and pinned configuration | Kernel revision, config, build log and verification-scope record | Authored (plan) |
| K-02 | Microkit reference-system configuration | Pinned SDK/BSP, official-tool-validated static system description and reproducible image | In progress (12-domain SDF, 21 channels, 38 directional mailboxes and 76 mappings; binaries/SDK validation pending) |
| K-03 | Boot chain and platform integrity | Verified boot measurements, image signing and boot log | Not started |
| K-04 | Protection-domain graph and memory map | Reviewed domain/capability topology and generated memory map | In progress (SDF topology and bounded directional mailbox map authored; linker-map validation pending) |
| K-05 | Capability distribution and object lifecycle | Tests for grant derivation, attenuation, revocation and reclamation | In progress (capability scaffold exists; hardware/secure authority remains pending) |
| K-06 | I/O broker and user-mode drivers | Per-driver isolation, fuzz and hardware validation | Not started |
| K-07 | DMA/IOMMU and accelerator assurance | Device-specific threat model, IOMMU config and hardware-in-loop evidence | Not started |
| K-08 | Dynamic agent-domain strategy | Static-slot benchmark plus reviewed direct-seL4 dynamic design, if needed | Not started |
| K-09 | Kernel/system assurance case | Claims, evidence, assumptions, residual risks and independent review | Not started |
| K-10 | Secure update, anti-rollback and recovery | Signed update, failed-update and recovery drills | Not started |
| K-11 | Worker child-domain lifecycle and memory reconstruction | Fault, stop, authority revoke, mailbox clear, private-state rebuild, epoch rotation and restart evidence | In progress (host fail-closed state machine authored; seL4 reset backend not implemented) |
| K-12 | Monotonic clock and event service | Board timer IRQ, monotonic source, deadline tests, wakeup delivery and drift/rollover tests | In progress (`BootClock`, entropy/counter adapter contracts and bounded boot-scoped `DeadlineQueue` authored; BSP counter, IRQ and wakeup integration pending) |

## C. Intent, spaces and orchestration

| ID | Deliverable | Acceptance evidence | Status |
|---|---|---|---|
| I-01 | Modality-neutral Intent Envelope | Schema/versioning, validation and compatibility tests | Prototype |
| I-02 | Typed Intent Graph and DAG validator | Cycle, unknown-edge, duplicate, bounds and adversarial tests | Prototype |
| I-03 | Space/continuity store | Restart, migration, device handoff and retention tests | Prototype (SQLite store authored; Rust tests pending) |
| I-04 | Outcome/artifact contract | Typed artifacts, provenance and immutable references | Prototype (append-only metadata contract authored; blob and provenance verification pending) |
| I-05 | Planner/executor separation | Planner output treated as untrusted proposal; validation gates tested | Authored (design) |
| I-06 | Durable scheduler and worker supervisor | Concurrency, lease, cancellation, backpressure, crash/restart tests | In progress (SQLite v3 boot-epoch leases and claim-time quarantine authored; Rust tests pending execution) |
| I-07 | Task checkpoints and dependency recovery | Crash/restart, partial progress, replay and stale-grant tests | Not started |
| I-08 | Event/temporal trigger service | Time, event, condition, dependency and recurring-trigger tests | Not started |
| I-09 | Human approval queue and cancellation | Exact approval, expiry, revoke, cancel and race-condition tests | Not started |
| I-10 | Cross-domain IPC wire contract | Bounded frame codec, strict length/digest checks, sequence/replay tests and Microkit integration | Prototype (host codec and sequence guard authored; Rust tests pending; mapped-memory adapter not implemented) |

## D. Trust fabric, privacy and security

| ID | Deliverable | Acceptance evidence | Status |
|---|---|---|---|
| T-01 | Identity/session and device enrollment | Authentication, recovery, peer attestation and session tests | Not started |
| T-02 | Context Vault | Source-specific adapters, field filtering and retention tests | Prototype (exact-field adapter contract and payload-minimising service authored; trusted source adapters pending) |
| T-03 | Signed Context Capsules | Signature, owner, task, purpose, audience, expiry, class and tamper tests | Prototype (Ed25519 signing/verification and task-bound schema v2 authored; secure-key integration pending) |
| T-04 | Capability Authority and broker | Deny-by-default, object/operation/purpose/audience/time checks | Prototype (approval verifier boundary added; signing/persistence pending) |
| T-05 | Capability attenuation and delegation | No privilege amplification, depth/fan-out and revocation tests | Prototype (subtree revocation and spent-budget settlement authored; Rust tests pending) |
| T-06 | Consent and policy decision point | Verified receipt, purpose/class/provider/region/retention/terms/expiry and live-revocation tests | Prototype (verified-receipt and status-verifier boundaries authored; cryptographic Trust Authority integration pending) |
| T-07 | Secret/key management | Hardware-backed key integration, rotation, revoke, recovery tests | Not started |
| T-08 | Audit/provenance ledger | Integrity, retention, redaction and secret-leak tests | Not started |
| T-09 | Prompt injection and untrusted-content boundary | Adversarial corpus and tool/renderer/model containment tests | Not started |
| T-10 | High-impact exact approval | Payload-bound approval and replay protection | Not started |

## E. Compute and intelligence fabric

| ID | Deliverable | Acceptance evidence | Status |
|---|---|---|---|
| C-01 | Resource/compute node model | Signed attestation verification, device identity and trust-domain validation | Prototype (verifier boundary authored; cryptographic enrollment verifier pending) |
| C-02 | Local/peer/cloud placement | Deterministic tests for resource fit, attestation, exact peer grant, data class, region, retention and cloud consent | Prototype (policy gates authored; cryptographic enrollment/consent verifiers pending) |
| C-03 | Hardware capability discovery | Reproducible RAM/CPU/GPU/NPU/thermal/battery measurements | Not started |
| C-04 | Model registry and signed manifests | Hash/signature/provenance/rollback tests | Not started |
| C-05 | Sandboxed local inference | Model execution, memory/CPU budgets and isolation tests | Not started |
| C-06 | Speech/vision runtime | ASR/TTS/VAD/endpointing/barge-in and offline tests | Not started |
| C-07 | Cloud execution gateway | Egress interception, consent, provider, region and retention enforcement | Not started |
| C-08 | Retrieval and context assembly | Source provenance, injection defence and minimisation tests | Not started |
| C-09 | Resource/energy/cost manager | Quotas, thermal/battery policy, cancellation and backpressure tests | Not started |
| C-10 | Trusted peer execution | Mutual authentication, node revocation and trust-domain isolation | Not started |

## F. Skills, tools and compatibility

| ID | Deliverable | Acceptance evidence | Status |
|---|---|---|---|
| S-01 | Signed Skill Manifest and publisher provenance | Signature, permissions, version and revocation tests | Not started |
| S-02 | Capability-based skill SDK | Typed schemas, sandbox and least-authority examples | Not started |
| S-03 | Tool adapter framework | Contract tests, timeouts, idempotency and reconciliation hooks | Not started |
| S-04 | Legacy compatibility guest | Guest isolation, brokered I/O and escape testing | Not started |
| S-05 | Developer tooling and simulator | Local test environment, trace viewer and fault injection | Not started |

## G. Quality, operations and release

| ID | Deliverable | Acceptance evidence | Status |
|---|---|---|---|
| Q-01 | Rust CI build/test/lint | Clean format, build, unit/integration tests and Clippy | Authored (CI workflow; execution pending) |
| Q-02 | Model/property/state-machine testing | Invariant and property-based test evidence | Not started |
| Q-03 | Fuzzing and fault injection | Reproducible corpus, crash triage and coverage report | Not started |
| Q-04 | Security review and penetration testing | Independent assessment and remediation evidence | Not started |
| Q-05 | Performance/power/thermal benchmarks | Named hardware matrix and reproducible workloads | Not started |
| Q-06 | Accessibility and UX validation | Assistive technology, reduced motion and usability evidence | Not started |
| Q-07 | Supply-chain security and SBOM | Locked dependencies, signatures, SBOM and provenance | Not started |
| Q-08 | Installation, developer and operator docs | Clean-machine build, install, update and recovery walkthrough | In progress |
| Q-09 | Supported hardware matrix | Verified boot, drivers, peripherals and upgrade support per device | Not started |

## Current implementation increment

Authored source now includes:
- `orbi-policy`: verified cloud-consent receipt wrapper, provider/purpose/data-class/region/retention/terms checks and an active-revocation query on every egress decision. The Trust Authority signature/status implementations remain external adapters.
- `orbi-ipc`: bounded v1 cross-domain frame codec, strict length/version/reserved-byte/frame-digest checks, task/capability references and a Trust-Authority-verified sender-epoch sequence guard. Shared-memory mapping and Microkit notification transport remain target-side work.
- `orbi-intent`: modality-neutral intent model, typed dependency graph, bounded graph/identifier validation, cycle detection, non-idempotent approval gate and downstream idempotency-key validation.
- `orbi-resource-fabric`: local-first placement, attestation-gated node eligibility, exact peer-node/purpose/data-class/expiry/retention grants, and cloud placement bound to verified provider contracts, explicit region, retention ceiling, no-training condition, terms digest and live revocation checks; test verifiers are mocks, not cryptographic production verifiers.
- `orbi-capability`: verified-approval adapter boundary for root grants, exact object/operation/purpose/audience/time/budget checks, attenuated child delegation, recursive descendant revocation, expiry sweep and spent-budget settlement; cryptographic signatures and durable authority storage remain future work.
- `orbi-space-store`: SQLite Space persistence, owner-scoped reads, composite owner/Space foreign keys, optimistic revision checks, explicit state transitions, event-key idempotency, immutable artifact metadata, owner-scoped activity timeline and data-class boundary enforcement.
- `orbi-context-vault`: exact source/field selection, approval-before-read ordering, trusted classification ceiling, maximum payload bound, Ed25519 capsule signatures, owner/task/agent/purpose/audience-kind binding (schema v2), Restricted-data local-service boundary, expiry and retention validation, content hashing and payload redaction/zeroisation on drop.
- `orbi-clock`: typed boot-epoch monotonic instants and deadlines, `BootClock` with injected trusted entropy/counter sources, integer counter conversion and regression detection, bounded/cancellable boot-scoped `DeadlineQueue`, boot-change lease reconciliation semantics and verified calendar-time scheduling. Board timer IRQ and wakeup integration remain pending BSP selection.
- `orbi-worker-lifecycle`: a fail-closed worker-slot state machine. A slot returns to `Available` only after child stop, task authority revocation, Vault mailbox clearing, private-state sanitization, fresh sender epoch provisioning and restart; every failed stage quarantines the slot. The platform implementation of private-memory reconstruction is not yet present.
- `orbi-task-store`: SQLite v3 schema; migrations from v1/v2; verified calendar due times; boot-bound monotonic lease expiry; claim-time quarantine of expired/previous-boot leases; DB triggers requiring lease fields for running tasks; CSPRNG-generated 256-bit tokens stored as SHA-256 digests; temporary token zeroisation and explicit evidence-backed reconciliation. Rust tests authored, not executed.
- `orbi-scheduler`: `QUARANTINED` state and transitions.
- seL4 reference-platform design, 12-domain/4-worker Microkit SDF structural draft, 21 notification channels, 38 directional 4KiB mailbox regions, 76 mappings and a manifest-aware local preflight; all ELF images and official Microkit validation remain pending.

**Verification limitation:** the current authoring container has no `cargo` or `rustc`. These crates and tests are authored but not compiled or executed here. SQLite behaviour is not claimed as Rust-level test evidence; the database schema and transaction flow still need to be exercised by the workspace tests. The CI workflow is present but has not run. The architecture and code are not a bootable image or verified operating system.

## Definition of done

Orbi OS is not release-ready until all critical product invariants map to automated tests; the pinned seL4/Microkit configuration builds reproducibly; the named hardware target boots; Trust/Context/Agent domains pass isolation and adversarial tests; real hardware I/O/driver/DMA assumptions are documented and tested; the native Intent Horizon and workspace system are usable and accessible; local inference and voice work within budgets; cloud egress is consent-enforced; updates/rollback/recovery pass; and an independent security review closes critical findings.


## Increment 2.3 — worker lifecycle and task-bound context

| Deliverable | Status | Acceptance condition |
|---|---|---|
| `orbi-worker-lifecycle` crate | **Authored; host tests pending execution** | Worker may return to `Available` only after all six trusted reset stages succeed; any failure quarantines it. |
| Task-bound Context Capsule schema v2 | **Authored; Rust tests pending execution** | Signed capsule contains `task_id`; verification rejects a different task ID. |
| Nested Microkit worker hierarchy | **Structural preflight passes** | Four child worker PDs are nested under `agent_supervisor`; SDF matches topology manifest. |
| Target worker memory reconstruction | **Not implemented — release blocker** | Lower-level backend proves private address space, writable pages, stack, heap and saved state are sanitized/reconstructed before reuse. |


| Clock and lease continuity | Status | Acceptance condition |
|---|---|---|
| Monotonic/Calendar time separation | **Authored; Rust tests pending execution** | Lease time uses a boot-bound monotonic counter; calendar triggers require verified wall time; boot change produces reconciliation. |
| Task-store boot epoch migration | **Authored; Rust tests pending execution** | SQLite v3 persists `lease_boot_id` and `lease_expires_monotonic_ns`; calendar `due_at` remains separate; claim and recovery quarantine leases from another boot. |


## Increment 2.5 — boot-aware durable scheduling

| Deliverable | Status | Acceptance condition |
|---|---|---|
| SQLite task-store schema v3 | **Authored; SQLite smoke-tested** | `due_at` is calendar time; `lease_boot_id` and `lease_expires_monotonic_ns` are separate boot-bound lease fields. |
| v1/v2 migrations | **Authored; v2→v3 and fresh-schema SQL smoke-tested** | Legacy running tasks are quarantined; plaintext lease tokens are cleared by v1→v2; no old wall-clock lease is treated as valid. |
| Claim-time stale lease quarantine | **Authored; Rust tests pending execution** | Before a claim, expired and previous-boot running tasks are quarantined, never replayed. |
| Running-task lease invariants | **Authored; SQLite trigger smoke-tested** | A task cannot enter `running` without worker, token hash, monotonic expiry and boot ID. |


## Increment 2.6 — executable clock-service contract

| Deliverable | Status | Acceptance condition |
|---|---|---|
| `BootClock` authority | **Authored; Rust tests pending execution** | Fresh per-boot epoch from trusted entropy; stable counter converted to nanoseconds with integer arithmetic; fail closed on source failure, invalid frequency, overflow or regression. |
| Bounded deadline queue | **Authored; Rust tests pending execution** | Capacity bound, unique task IDs, cancellation, deterministic deadline ordering, bounded event drains, and rejection of cross-boot/backward-time input. |
| Board timer/IRQ adapter | **Not implemented — BSP gate** | Hardware counter frequency, suspend semantics, IRQ trigger, wake path and board register access are validated on the selected board. |


## Increment 2.7 — live Trust Authority revocation and worker memory reconstruction contract

| Deliverable | Status | Acceptance condition |
|---|---|---|
| `orbi-trust-runtime` revocation coordinator | **Authored; Rust tests pending execution** | Durable intent precedes side effects; kernel capability derivation tree is revoked before worker fencing; every affected worker must confirm stopped; non-responders and ambiguous inventory are quarantined; completion is journaled. |
| SQLite revocation journal | **Authored; Rust tests pending execution** | Pending/complete/incomplete transitions are durable and only pending rows can be finalized. |
| Context Capsule live revocation gate | **Authored; Rust tests pending execution** | Every delivery rechecks active approval bound to owner/task/audience; signature validity alone is not treated as live authorization. |
| Bounded untrusted capsule decoder | **Authored; Rust tests pending execution** | Serialized capsule size is checked before JSON deserialization; signature, task, owner, agent, purpose, audience, expiry and retention are verified. |
| Worker private address-space rebuild contract | **Authored; Rust tests pending execution** | Worker slot cannot be reused unless platform backend destroys old private mappings/backing and reconstructs from a clean verified image; Microkit restart alone is not accepted. |
| seL4 kernel-capability adapter | **Not implemented — target integration gate** | On pinned Microkit/seL4 build, adapter revokes the correct CNode derivation tree and tests that copied/minted descendants lose authority. |
| Physical memory rebuild adapter | **Not implemented — target integration gate** | Target test demonstrates old frame capabilities/mappings are revoked, private writable pages are rebuilt, and no old task data survives worker reuse. |


## Milestone 2.9 — execution harness and platform key boundary

| Deliverable | Status | Acceptance / caveat |
|---|---|---|
| `orbi-execution` harness contract | Authored; Rust tests pending | Task/worker/workspace binding; bounded read/write/search/execute; path traversal rejection; executable image allowlist; no arbitrary executable path |
| `CapabilityBroker` integration | Authored; Rust tests pending | Maps read/write/search/execute to durable SQLite capability authority; trusted resource classification and budget consumption happen before backend dispatch |
| Sandbox backend interface | Authored | Backend must implement OS isolation; current code does not spawn host processes or claim sandbox enforcement |
| `orbi-keystore` opaque key contract | Authored; Rust tests pending | No private-key export; purpose-bound domain-separated signing; provider reports protection class and supports revocation |
| Hardware-backed key provider | Not implemented — target integration gate | StrongBox/TEE/secure element integration, key rotation and attestation on selected hardware |
| Linux development sandbox | Not implemented | namespaces, seccomp, cgroups, no-new-privileges, immutable images and private workspace |
| seL4 execution backend | Not implemented | VSpace/CNode/frame construction, filesystem service, immutable image loader, quotas and teardown |

See `docs/VALIDATION_REPORT_2.9.md` for the exact checks executed and explicit non-claims.


## Milestone 3.0 — isolated worker runtime and Trust IPC

| Deliverable | Status | Acceptance / caveat |
|---|---|---|
| Worker-side Trust Authority RPC | Authored; Rust tests pending | Bounded IPC frame, task/capability binding, correlation, verified epoch and replay/gap checks |
| IPC execution authorizer adapter | Authored; Rust tests pending | Worker calls Trust Authority through a transport abstraction; direct database remains inside Trust domain |
| Search capability operation | Authored | Added to enum and durable string encoding/decoding |
| Linux bubblewrap development runner | Authored; Python tests passed | Namespaces, no network namespace sharing, capability drop, no-new-privileges, rlimits, digest-pinned executable manifest |
| In-sandbox workspace helper | Authored; Python tests passed | Read/write/search with directory-relative no-follow opens and traversal/symlink rejection |
| Seccomp-BPF allowlist | Not implemented | Required for hardened Linux worker deployment |
| cgroup v2 worker quotas | Not implemented | Required for enforceable per-worker aggregate CPU/memory/process quotas |
| Immutable minimal worker root image | Not implemented | Current runner mounts host `/usr` read-only; reduce tool surface before production |
| Microkit mailbox/notification transport | Not implemented | Board/service-specific implementation required |
| End-to-end Rust CI | Pending | Cargo/rustc absent in authoring environment |



## Milestone 3.1 — signed worker profiles

| Deliverable | Status | Acceptance / caveat |
|---|---|---|
| Canonical signed profile encoding | Authored | Domain separated; binds all policy-bearing profile fields |
| Ed25519 verifier | Authored; Rust tests pending | Uses trusted key resolver; expiry and max lifetime checked |
| Production harness constructor | Authored | `new_signed`; unsigned constructor compiled only for tests |
| Key rotation/revocation database | Platform integration pending | Resolver must source verified boot / hardware-backed trust |
| Rust compile/test/Clippy | Blocked in this environment | rustc/cargo absent and package network DNS unavailable |

| Trusted clock binding | Authored; Rust tests pending | Profile acceptance and every operation use platform clock; worker timestamp ignored; clock failure denies execution |


## Milestone 3.2 — hardened worker and supervisor key lifecycle

| Deliverable | Status | Acceptance / caveat |
|---|---|---|
| Default-deny seccomp policy | Authored; runtime tests passed | Basic Python works; socket creation denied; per-tool syscall review still required |
| Delegated cgroup-v2 lifecycle | Authored; unit tests passed | CPU/memory/pids quotas, kill and bounded teardown; no writable delegated subtree on authoring host |
| Supervisor keystore signer | Authored; Rust tests pending | Ed25519 profile signing via opaque handle |
| Keystore public-key resolver | Authored; Rust tests pending | Purpose/protection/revocation checks |
| Rust devcontainer | Authored; not built here | Stable toolchain + SQLite/libseccomp dependencies |
| GitHub Actions Rust validation | Configured | Must run on remote CI before accepting Rust changes |
| Actual bubblewrap+cgroup worker | Not run | Host lacks bubblewrap and delegated cgroup write access |


## Rust toolchain delivery

| Deliverable | Status | Acceptance / caveat |
|---|---|---|
| Stable Rust toolchain declaration | Added | rust-toolchain.toml installs rustfmt and Clippy |
| Rust devcontainer | Added | Rust 1.85 base with SQLite/libseccomp build dependencies |
| Local CI script | Added | Runs Python structural/sandbox tests, cargo fmt, workspace tests and Clippy |
| GitHub Actions triggers | Updated | Runs when Rust, scripts, sandbox or toolchain files change |
| Local Rust compile | Blocked | No compiler and no package-network access in this session |


## 3.3 Trust Authority service boundary

- `crates/orbi-trust-service`: trusted-side authorization RPC handler and wire validation.
- `crates/orbi-capability`: budget-aware authorization result.
- `crates/orbi-trust-client`: bounded Unix-stream host-development transport.
- `docs/TRUST_AUTHORITY_SERVICE_3.3.md`: invariants and deployment limitations.
- `docs/VALIDATION_REPORT_3.3.md`: verification status and CI gate.


## Milestone 3.9 — native worker supervisor control plane

| Deliverable | Status | Acceptance / caveat |
|---|---|---|
| Four-slot worker registry | Authored | Mutex-serialized allocation; poisoned registry fails closed |
| Task/generation/epoch-bound lease | Authored | Exact lease required for reclaim |
| Duplicate task and pool exhaustion handling | Authored; Rust tests pending | No duplicate task assignment; fixed four-slot pool |
| Startup failure quarantine | Authored; Rust tests pending | Uncertain startup never returns slot to Available |
| Full lifecycle reclaim integration | Authored; Rust tests pending | Delegates stop/revoke/clear/rebuild/fresh epoch/restart to lifecycle backend |
| Native Linux process backend | Not implemented | Requires race-free cgroup placement, pidfd monitoring, bubblewrap/seccomp and real integration tests |
| Microkit/seL4 supervisor backend | Not implemented | Requires generated child handles, notifications, capability revocation and physical memory reconstruction |
| Rust compile/test/Clippy | Not run | Rust toolchain unavailable in this environment |


## Increment 4.1 — agentic orchestration core

| Deliverable | Status | Acceptance condition |
|---|---|---|
| `orbi-agent-runtime` bounded DAG coordinator | Authored; Rust tests pending execution | Dependency-aware readiness and no execution before admission |
| Agent delegation tree and capability scopes | Authored; Rust tests pending execution | Bounded total/fan-out/depth; no ambient child inheritance; claim-time scope check |
| Exact approval gate | Authored; Rust tests pending execution | Owner/Space/plan/node/action digest and trusted-time expiry verified |
| Lease, revocation and quarantine semantics | Authored; Rust tests pending execution | Stale generation rejected; ambiguous non-idempotent and revoked running work quarantined |
| Persistent agent recovery and real tool execution | Not implemented | Durable reconciliation and end-to-end target demonstration |

## Milestone 4.1 — AgentOS runtime and native launcher (v1.17 source increment)

| Deliverable | Status | Acceptance / caveat |
|---|---|---|
| Rust `orbi-agent-runtime` coordinator | Authored; Rust compiler/tests unavailable | Bounded DAG, delegated identities, exact approval, generation-bound lease and quarantine contracts |
| Host AgentOS orchestration loop | Implemented; 21 tests pass | Strict planner proposal validation, fixed tool registry, dependency execution, live authorization, exact approval recheck |
| Durable plan and agent state | Implemented in host SQLite WAL; tests pass | Plan/node state, approvals, schedules, recurring fresh instances, restart quarantine; DB encryption remains production work |
| Audit/provenance | Implemented in host reference; tests pass | Hash-chained events and tamper detection; not signed against an attacker with DB rewrite access |
| Tool execution boundary | Interface implemented | Production `ToolExecutor` must use authenticated IPC, signed profiles and isolated supervisor workers; test executor is in-process |
| Space artifact boundary | Interface implemented; test passes | Content-addressed `ArtifactSink`; actual Rust Space Store/protected blob integration pending |
| Trigger scheduling | Host reference implemented; tests pass | One-shot and recurring plan instances; production scheduler/event subscription integration pending |
| Native clone3 launcher | C source compiles with warnings-as-errors | `CLONE_INTO_CGROUP | CLONE_PIDFD`; successful cgroup launch not possible on authoring host |
| Linux supervisor native path | Opt-in integration authored; fail-closed test passes | No fallback to pre-exec path when native helper selected; target cgroup tests pending |
| AgentOS host tests | PASS, 21 tests | Covers approval, scope, graph, persistence, scheduling, revocation and recovery |
| Linux supervisor tests | PASS, 7 tests | Includes C helper compilation and invalid-cgroup no-fallback checks |
| Linux sandbox tests | PASS, 29 tests | Host reference only; bubblewrap not installed here |
| Rust CI | Pending | cargo/rustc/rustfmt absent in authoring host |

See `docs/MILESTONE_4.1.md`, `docs/VALIDATION_REPORT_4.1.md`, and
`platform/agent-runtime/README.md` for detailed evidence and release gates.

## Milestone 4.2 — AgentOS service boundary and Hardware Fabric

| Deliverable | Status | Acceptance / caveat |
|---|---|---|
| AgentOS service facade | Host reference implemented; tests pass | Intent/run/approve/cancel/schedule/status API; transport must inject verified principal |
| Principal verification boundary | Contract implemented | Production verifier must validate Trust Authority receipt over authenticated IPC; test verifier is fake |
| Owner isolation and operation permissions | Host tests pass | Owner identity is never accepted from intent request payload |
| Hardware profile policy | Host reference implemented | x86_64/AArch64/RISC-V architecture identifiers; full/edge/appliance/peripheral roles |
| Driver admission policy | Host tests pass | Signature verifier injected; architecture, kernel ABI, subsystem, digest and privilege checks |
| Node placement policy | Host tests pass | Requires online, enrolled node and sufficient resources; no implicit authority transfer |
| Hardware portability strategy | Documented | BSP/firmware/driver work remains board-specific; no universal hardware claim |
| Production authenticated IPC + Trust Authority adapter | Pending | Must use real platform transport and Trust Authority-backed principal/operation receipts |
| Production model/inference adapter | Pending | Real local inference and consent-gated cloud path required |
| Encrypted journal and Space Store adapter | Pending | Platform keystore and protected artifact storage required |
| Physical device ports | Pending | No x86_64/AArch64/RISC-V target image or hardware boot is claimed |

Host validation: 81 Python tests, 212 structural checks, C helper compile,
Python syntax, Node syntax and manifest/XML checks pass. Rust compile/tests,
Clippy, actual cgroup launch, bubblewrap execution and hardware validation remain
unverified. See `docs/VALIDATION_REPORT_4.2.md`.


## Milestone 4.3 — Orbi Fabric and Universal Platform Runtime

| Deliverable | Status | Acceptance / caveat |
|---|---|---|
| Orbi Fabric product pillar | Specified in baseline 2.7 | Full Orbi, Node Runtime and Device Bridge modes; not a universal binary claim |
| Consumer-electronics scope | Specified | Computers, mobile, TV, hubs, smart-home, wearables, routers, appliances, edge and embedded |
| Platform descriptor and feature contract | Host reference implemented | No real hardware probe or platform adapter yet |
| Device inventory validation | Host reference implemented; tests pass | Observations are supplied by injected probe |
| Challenge-bound enrollment lifecycle | Host reference implemented; tests pass | Fake verifier/authority in tests; production TEE/TPM and Trust IPC pending |
| Capability advertisement gating/revocation | Host reference implemented; tests pass | Capabilities hidden before enrollment and after revocation |
| x86_64 UEFI reference image | Pending | No bootable image is claimed |
| AArch64 edge Node Runtime image | Pending | Requires selected board/BSP/firmware bring-up |
| Device Bridge SDK and device integration | Pending | Vendor/platform permission and device safety review required |
| Rust native Platform Runtime ABI | Pending | Current contract is Python host reference |

Host validation for 4.3: 93 Python tests and 236 structural checks pass. Rust
workspace compilation, formatting, Clippy, real hardware discovery, production
attestation, boot images and physical device validation remain unverified.

## Milestone 4.5 — Durable Distributed Orbi Fabric

| Deliverable | Status | Acceptance / caveat |
|---|---|---|
| Durable lease authority | Host reference implemented; tests pass | SQLite WAL, FULL synchronous commits, serialized generation fencing; single authority only, not replicated consensus |
| Crash-safe Space fencing | Host reference implemented; tests pass | Interrupted handoff remains fenced; pending authority can be enumerated for explicit recovery |
| Destination authority issuance | Host reference implemented; tests pass | Separate transition after fencing; no automatic permission transfer |
| Authenticated peer boundary | Interface implemented | Production identity verification/mTLS and hardware-backed attestation pending |
| Resumable checkpoint receiver | Host reference implemented; tests pass | Ciphertext-only persistence, bounded chunks, manifest binding, associated data and digest verification; test cipher only |
| Cross-architecture native worker migration | Pending | No x86_64-to-AArch64 live migration demonstrated |
| Replicated Fabric lease service | Pending | Requires quorum/partition model and fault-injection testing |
| Consumer-device integrations | Pending | TV, hub, appliance and vendor Device Bridge integrations require real devices and SDKs |

Milestone 4.5 validation: 116 host tests and 270 structural checks pass. Rust
compilation, production cryptography/transport, replicated leases, QEMU boot,
physical hardware and native worker migration remain unverified. See
`docs/MILESTONE_4.5.md` and `docs/VALIDATION_REPORT_4.5.md`.

## Milestones 4.8–4.9 additions
- x86_64 UEFI PE32+ bootstrap and FAT12 removable-media image (`platform/uefi-boot/build/orbi-uefi-x86_64.img`); firmware entry path only, not a kernel boot.
- no_std Rust `orbi-platform-runtime` contract crate; Rust compile/test/fmt/Clippy must pass in GitHub Actions.
- Orbi allowlisted reference shell and Intent Horizon entry point.
- Signed update and A/B recovery state machine contract with anti-rollback and health confirmation; production signature and slot adapters pending.
- Host-reference OS services for notifications, quick controls, privacy, surfaces, application lifecycle, scoped files, accessibility/input and power.
- Mutual-TLS two-node Orbi Fabric frame exchange using test certificates; Trust Authority-issued hardware identity and production QUIC remain pending.
