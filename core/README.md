# Orbi OS — Intent-Native Operating Environment

Orbi is being designed as an operating environment organised around **intent, spaces, bounded agents, capabilities, user-owned context and outcomes**—not around app icons, application sessions or a chatbot overlay.

## Programme status

This repository is an experimental architecture and systems prototype. It now builds an x86_64 UEFI bootstrap image, but it is not yet a bootable general-purpose OS kernel or production-ready device image. The current React Native UI is a disposable interaction experiment; the product's native shell is intended to become a task-shaped Intent Horizon and adaptive workspace, not an Android/iOS-style tabbed application shell.

Read these first:
- [`SPECIFICATION.md`](SPECIFICATION.md) — product and system requirements baseline
- [`docs/REVOLUTIONARY_PRODUCT_CONSTITUTION.md`](docs/REVOLUTIONARY_PRODUCT_CONSTITUTION.md) — product laws and native computing model
- [`docs/ORBI_OS_ARCHITECTURE_2.7.md`](docs/ORBI_OS_ARCHITECTURE_2.7.md) — Intent, Trust, Agent, Compute and Experience fabrics
- [`docs/SPACES_AND_ARTIFACTS.md`](docs/SPACES_AND_ARTIFACTS.md) — durable outcome Spaces, immutable artifacts and continuity invariants
- [`docs/CONTEXT_VAULT.md`](docs/CONTEXT_VAULT.md) — signed, purpose-bound context release contract
- [`docs/IPC_AND_MAILBOX_PROTOCOL.md`](docs/IPC_AND_MAILBOX_PROTOCOL.md) — bounded cross-domain message and shared-memory protocol
- [`docs/SEL4_REFERENCE_PLATFORM.md`](docs/SEL4_REFERENCE_PLATFORM.md) — kernel-level reference programme
- [`docs/DELIVERABLES.md`](docs/DELIVERABLES.md) — acceptance criteria and honest status
- [`docs/ROADMAP.md`](docs/ROADMAP.md) — engineering sequence
- [`docs/MILESTONE_4.8.md`](docs/MILESTONE_4.8.md) — x86_64 UEFI bootstrap and native Platform Runtime contracts
- [`docs/MILESTONE_4.9.md`](docs/MILESTONE_4.9.md) — Orbi OS Core Services
- [`docs/VALIDATION_REPORT_4.8_4.9.md`](docs/VALIDATION_REPORT_4.8_4.9.md) — validation and production boundaries

## Technology direction

- **seL4** is the planned high-assurance kernel foundation for a reference platform. Microkit is the initial static-system framework; dynamic agent domains need a separately designed direct-kernel path.
- **Rust** is the default language for trusted user-space services: intent graph validation, policy, capability authority, scheduler, task state and compute placement.
- **C/C++ and assembly** are used at narrow hardware, boot, driver, accelerator and inference-runtime boundaries.
- **JavaScript/React Native** is currently a prototype-only UI layer, not a trusted-core dependency.
- **JSON** is a data interchange/configuration format only. It does not execute code or confer authority.

## Rust workspace

Requires Rust stable and Cargo:
```bash
cargo fmt --all -- --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

The current authoring container has no `cargo` or `rustc`; Rust compilation, tests, formatting and Clippy have not been executed here. CI is configured to run them in a Rust-enabled environment. Python sandbox tests and the Orbi seL4 topology preflight are run separately and do not replace Rust or official Microkit validation.

## Current source map

- `crates/orbi-types` — common data and execution types
- `crates/orbi-clock` — typed monotonic boot epochs, lease deadlines and separately trusted calendar scheduling time
- `crates/orbi-ipc` — bounded v1 IPC frame codec, payload digest checks and sequence/replay guard
- `crates/orbi-worker-lifecycle` — fail-closed worker stop/revoke/scrub/epoch/restart state machine; platform reset adapter still pending
- `crates/orbi-policy` — verified, purpose-bound cloud contracts with region, retention, provider-training and live-revocation checks
- `crates/orbi-scheduler` — task state machine, admission and quarantine state
- `crates/orbi-task-store` — SQLite v3 persistence, calendar/monotonic time separation, boot-bound leases and reconciliation gate
- `crates/orbi-inference-router` — local-first model routing
- `crates/orbi-intent` — modality-neutral intents, DAG validation and side-effect gates
- `crates/orbi-resource-fabric` — local/peer/cloud placement with signed attestation, exact peer grants and verified cloud contracts
- `crates/orbi-capability` — object capability issue/attenuation/revocation/budget semantics scaffold with verified-approval adapter boundary
- `crates/orbi-space-store` — durable owner-scoped Spaces, revisioned lifecycle, append-only artifacts, provenance metadata and activity timeline
- `crates/orbi-context-vault` — exact-field Context Capsules with Ed25519 signing, task binding, live approval/revocation recheck, bounded wire decoding and classification checks
- `crates/orbi-trust-runtime` — serialized revocation coordinator, durable SQLite journal, kernel-capability-revoke-first ordering, worker stop acknowledgements and fail-closed quarantine
- `crates/orbi-trust-service` — connection-bound Trust Authority authorization RPC with trusted-clock decisions and transactional capability-budget charging
- `crates/orbi-trust-client` — bounded worker-side RPC client with correlation, epoch and sequence checks
- `crates/orbi-agent-runtime` — deterministic multi-agent DAG orchestration, bounded delegation, per-agent capability scopes, exact approval gates and generation-bound leases
- `crates/orbi-supervisor` — bounded worker registry with generation/task/epoch-bound leases and fail-closed reclamation contract
- `platform/linux-sandbox` — bubblewrap development runner, immutable executable digest manifest, no-follow workspace helper, default-deny seccomp and delegated cgroup-v2 quotas; real cgroup/bubblewrap execution still requires a provisioned host
- `platform/linux-supervisor` — pidfd-based Linux process lifecycle adapter, child-side cgroup attachment, SQLite WAL launch journal, deadlines and restart quarantine; clone-into-cgroup native helper and target validation remain pending
- `platform/sel4` — seL4 Microkit SDF draft including `clock_service` and a bounded worker hierarchy with 21 notifications, 38 directional 4KiB mailboxes, topology manifest and structural preflight; not yet SDK-validated or bootable

## Important boundaries

Context Capsule Ed25519 signing is now prototyped for a host-side key; hardware-backed signing and trusted source adapters are not yet integrated. No real local model execution, microphone pipeline, speech recognition, speech synthesis, durable signed capability authority, secure hardware key storage, cryptographic node enrollment, peer discovery, cloud adapter, native compositor, device driver, seL4 image or physical-device validation is complete. Do not confuse authored source or a passing host test with a verified platform feature.


## Prior engineering increment (2.4)

- Added `orbi-worker-lifecycle`: a fail-closed state machine that refuses to reuse a worker slot unless stop, authority revocation, Vault mailbox clearing, private-state sanitization, fresh epoch provisioning and restart all succeed.
- Bound signed Context Capsule schema v2 to the exact durable task ID.
- Nested the four static worker child protection domains under `agent_supervisor` in the seL4 SDF and made the local preflight validate that parent/child topology.
- Explicitly documented that Microkit child restart is not proof of memory wiping; the lower-level worker memory-reconstruction backend remains a release blocker.

- Added `orbi-clock` typed boot epochs, monotonic deadlines and calendar-time trust checks; rebooted leases are explicitly marked for reconciliation rather than compared against a reset monotonic counter.
- Added a dedicated `clock_service` protection domain and Supervisor event channel. The hardware timer IRQ remains pending exact BSP selection.


## Latest engineering increment (2.6)

- Upgraded `orbi-task-store` to SQLite schema v3: calendar `due_at` is separate from `lease_expires_monotonic_ns`, and each running lease is bound to `lease_boot_id`.
- Added v1/v2 migrations that quarantine legacy running work rather than guessing lease validity.
- Claim-time recovery quarantines expired or previous-boot leases before selecting new work.
- Added SQLite triggers requiring all boot-scoped lease fields whenever a task enters `running`.
- Added tests for rebooted leases, untrusted calendar time and the v2→v3 migration; the Rust suite still requires execution in a Rust-enabled environment.


- Added `BootClock` with injected entropy and stable-counter interfaces, integer nanosecond conversion and monotonic-regression rejection.
- Added a bounded `DeadlineQueue` with cancellation, deterministic ordering, per-boot isolation and bounded event delivery.
- Kept physical MMIO, timer IRQ, always-on counter guarantees and wakeup integration in the platform BSP boundary.


## Latest engineering increment (2.7)

- Added `orbi-trust-runtime`: durable revocation intent journal and serialized coordinator. Kernel capability derivation-tree revocation precedes worker fencing; workers that cannot confirm stop are quarantined. Pending/incomplete intents are replayed on restart after global worker quarantine.
- Added Context Vault live-approval checks on every capsule delivery, including bounded parsing before decoding untrusted capsule JSON.
- Changed worker reuse contract to require rebuilding the private address space from a clean verified image; generic “sanitize” and Microkit restart are no longer accepted as evidence.
- Added `docs/TRUST_RUNTIME_2.7.md` with the target seL4 mapping and remaining hardware integration gates.
- Rust compilation/tests remain pending because this authoring environment has no `cargo` or `rustc`.


## Latest engineering increment: 2.8

The Trust Authority now has an authored SQLite-backed capability ledger with transactional budget consumption, persisted grant lineage and revocation epochs, restore-time integrity checks, and a concrete adapter into the revocation coordinator. See `docs/TRUST_RUNTIME_2.8.md`, `docs/ORBI_OS_ARCHITECTURE_2.8.md` and `docs/VALIDATION_REPORT_2.8.md`. Rust compilation/tests remain pending because this authoring environment does not provide the Rust toolchain.


## Latest engineering increment — 2.9

Milestone 2.9 adds:
- `orbi-execution`: task/worker/workspace-bound execution harness for read, write, search and allowlisted shell/tool execution, with strict path/argument/runtime/output limits and a direct adapter to the durable SQLite capability authority.
- `orbi-keystore`: opaque platform-key provider contract with purpose-bound, domain-separated signing for capsule, capability-approval, attestation and update keys.
- Execution and key-provider integration requirements documented in `docs/EXECUTION_HARNESS_2.9.md` and `docs/PLATFORM_KEY_BOUNDARY_2.9.md`.

These are host-side contracts and tests, not a claim that a production process sandbox or hardware-backed key provider exists. Linux namespace/seccomp/cgroup and seL4 VSpace/CNode backends remain platform integration work.


## Latest increment — 3.0: isolated worker runtime boundary

- Added `orbi-trust-client`: worker-side Trust Authority RPC over bounded Orbi IPC frames, with task/capability binding, verified sender epochs, sequence/replay checks and correlated decisions.
- Added `IpcExecutionAuthorizer`: the execution harness can call Trust Authority over the transport boundary rather than owning the authority database.
- Added `Operation::Search` to capability grants and durable operation serialization.
- Added a fail-closed Linux development sandbox runner using bubblewrap namespaces, dropped capabilities, no-new-privileges, rlimits, digest-pinned executable manifests, private task workspaces and symlink-safe file helper operations.
- Added 7 Python sandbox tests. This host lacks bubblewrap, so the runner refuses unsandboxed execution as intended.


## Milestone 3.1 — signed execution profiles

Execution workers now require a supervisor-signed Ed25519 profile in production. The signature covers task/worker/workspace identity, data-class ceiling, file/network policy, quotas, expiry and executable allowlist using canonical domain-separated encoding. The trusted key resolver is an explicit platform boundary; hardware-backed key provisioning and revocation remain platform integration work.


## Local validation

Run the platform-independent checks:

```bash
python3 scripts/validate_project.py
python3 -m unittest discover -s platform/linux-sandbox -p 'test_*.py' -v
python3 platform/sel4/sdf_preflight.py
```

With a Rust stable toolchain and network access to crates.io:

```bash
cargo fmt --all -- --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

The repository CI workflow runs the Rust commands on GitHub Actions. A local environment without `rustc`/`cargo` cannot establish Rust compile/test success.


## Milestone 3.2 — hardened worker and supervisor key lifecycle

- Added a default-deny libseccomp syscall profile with network and namespace operations denied by omission.
- Added delegated cgroup-v2 worker quota lifecycle for memory, CPU, process count and worker teardown.
- Integrated supervisor profile signing and public-key resolution with the platform keystore boundary.
- Added an Orbi Rust devcontainer, stable toolchain file and `scripts/ci-local.sh`.
- Host validation: seccomp runtime tests pass; actual worker launch is intentionally blocked because this environment has no bubblewrap and no writable delegated cgroup subtree.


## Milestone 3.2 validation

The current host ran 12 Linux sandbox tests, including live seccomp allow/deny checks, and 98 structural checks. The seL4 topology preflight also passes. Rust compilation is still pending: this host has no Rust compiler and cannot reach package registries. Use the supplied devcontainer or GitHub Actions. Full bubblewrap+cgroup launch is blocked by missing bubblewrap and lack of a delegated writable cgroup subtree.


### Running Rust without a preinstalled compiler

Open this repository in the supplied `.devcontainer` (Docker/VS Code Dev Containers or a compatible cloud workspace). The image provides Rust, Cargo, rustfmt, Clippy, SQLite and libseccomp development dependencies. Alternatively, push to a GitHub repository and run the configured Rust Actions workflow. The current authoring host cannot run Docker or download Rust packages, so neither environment was started here.


## Milestone 3.3 — Trust Authority service boundary

The workspace now includes `orbi-trust-service`, which validates bounded authorization RPC frames, binds them to provisioned task/grant/principal identities and sender epochs, uses a Trust-domain clock instead of worker timestamps, and returns transactionally charged remaining budgets. `orbi-trust-client` also includes a bounded Unix-stream adapter for host integration tests only. See [`docs/TRUST_AUTHORITY_SERVICE_3.3.md`](docs/TRUST_AUTHORITY_SERVICE_3.3.md) and [`docs/VALIDATION_REPORT_3.3.md`](docs/VALIDATION_REPORT_3.3.md). Rust compilation and tests remain pending on a Rust-enabled CI runner.


## Latest engineering increment: 3.4 / local baseline v1.9

- Closed the Linux runner's post-spawn cgroup attachment window by attaching the child in the pre-exec hook before seccomp and executable startup.
- Fixed bounded output capture's missing `tempfile` import, rejected non-object JSON requests, and added a regression test for cgroup-before-seccomp ordering.
- Extended CI triggers and checks to include Linux sandbox Python tests and the seL4 structural preflight.
- Added `docs/SECURITY_STATUS.md` as the single source of truth for implemented controls, validation evidence and remaining release blockers.
- Current local checks: 98 structural checks, 13 sandbox tests, Python syntax compilation and seL4 topology preflight pass. Rust CI, real bubblewrap+cgroup execution, official Microkit validation, target boot and hardware integrations remain unverified.


## Milestone 3.5 — Linux sandbox launch-order hardening (v1.10)

- Moved `PR_SET_NO_NEW_PRIVS` and default-deny seccomp installation into a read-only in-sandbox bootstrap. The outer pre-exec hook now only attaches the child to the delegated cgroup and applies inherited rlimits, so seccomp cannot block bubblewrap's namespace and mount setup.
- Both helper operations and approved executable launch pass through the bootstrap. Python and its runtime dependencies are explicit manifest dependencies; missing bootstrap/runtime components fail closed.
- Enforced `max_output_bytes` as a combined stdout+stderr budget.
- Fixed structural validator accounting so all checks are executed before PASS is printed; validation now reports 122 checks.
- Added regression coverage for bootstrap execution, cgroup/seccomp ordering and combined output limits. Current sandbox suite: 15 passing tests.
- Rust compilation, actual bubblewrap+cgroup execution, official Microkit validation and hardware platform work remain release gates.

## Milestone 3.6 — teardown integrity and bootstrap provenance (v1.11)

- Production-mode Linux launches now require root-owned worker bootstrap, helper and seccomp policy files; user-owned files are accepted only with the explicit development-manifest switch.
- Cgroup teardown failures are no longer swallowed. A worker result is not reported as successful if descendants may remain; the still-populated cgroup is retained for supervisor quarantine and inspection.
- Cgroup termination is idempotent, including timeout teardown followed by the outer cleanup guard.
- File helper read/search limits reject booleans masquerading as integers.
- Added regression coverage for boolean limits and idempotent cgroup cleanup.
- Current host checks: 122 structural checks and 18 Linux sandbox tests. Rust compilation and real bubblewrap+cgroup integration remain unverified in this environment.


## Milestone 3.7 — sandbox boundary validation hardening (v1.12)

- Added `CLONE_NEWTIME` to the seccomp namespace flag mask; `clone3` continues to fail with `ENOSYS` so libc falls back to the filtered `clone` path.
- Added strict JSON parsing at the runner and helper boundaries, rejecting duplicate keys and non-finite numeric constants.
- Cgroup preflight now rejects symlink roots and requires `cpu`, `memory` and `pids` controllers to be available and enabled in the delegated subtree.
- Added regression coverage for each boundary.
- Current host validation: 122 structural checks, 26 Linux sandbox tests, Python syntax compilation and seL4 structural preflight pass. Rust formatting/build/tests/Clippy remain unverified because Rust provisioning timed out. Real bubblewrap+cgroup execution, native Rust supervisor, official Microkit validation, target boot and hardware integrations remain release blockers.
- See [`docs/MILESTONE_3.7.md`](docs/MILESTONE_3.7.md) and [`docs/SECURITY_STATUS.md`](docs/SECURITY_STATUS.md).

## Latest engineering increment: milestone 3.8

Milestone 3.8 hardens timeout teardown (direct-child fencing followed by
mandatory cgroup-wide cleanup) and worker-slot reuse (reject reused sender
epochs; quarantine on generation exhaustion). See
`docs/MILESTONE_3.8.md` and `docs/VALIDATION_REPORT_3.8.md`.

The Rust workspace remains uncompiled in environments without the Rust
toolchain. The Linux runner remains a development reference and requires a
real bubblewrap + delegated cgroup-v2 environment for end-to-end validation.


## Milestone 3.9 — native worker supervisor control plane (v1.14)

- Added `orbi-supervisor`, a four-slot worker registry with serialized task allocation, duplicate-task rejection, generation/task/epoch-bound leases, startup-failure quarantine and exact-lease reclamation.
- Reclamation delegates to the full worker lifecycle sequence; failed stop/revoke/mailbox-clear/address-space-rebuild/epoch/restart stages keep the slot quarantined.
- Added concurrency, pool exhaustion, stale lease, startup failure and reset failure tests.
- The platform runtime trait is an integration seam, not a process launcher. A production Linux implementation must use race-free cgroup placement, pidfd-based monitoring, seccomp and bubblewrap; the seL4 implementation requires Microkit channels and real memory reconstruction.
- Current host evidence: 125 structural checks and 29 Linux sandbox tests pass; TOML/JSON/XML parsing and `node --check App.js` pass. Rust compilation, tests, formatting and Clippy remain unverified because this host has no Rust toolchain.
- See `docs/MILESTONE_3.9.md` and `docs/VALIDATION_REPORT_3.9.md`.


## Latest engineering increment (4.0)

- Added a Linux process lifecycle adapter with pidfd-targeted shutdown, bounded deadlines, cgroup-v2 placement before exec, durable launch-intent journaling and fail-closed restart quarantine.
- Five supervisor tests and 29 existing sandbox tests pass; structural validation passes 144 checks.
- This is a host adapter, not a production-secure native launcher. `clone3(CLONE_INTO_CGROUP)`, pidfd-at-creation, real delegated-cgroup/bubblewrap validation and Rust integration remain open. See `docs/MILESTONE_4.0.md` and `docs/VALIDATION_REPORT_4.0.md`.


## Milestone 4.1 — agentic orchestration

Orbi now includes a deterministic Rust orchestration core and an executable
host AgentOS reference. It validates untrusted planner proposals, bounds agent
identity/delegation/capability scope, drives dependency graphs until approval or
failure boundaries, checks live authority at dispatch, supports exact-action
approval, durable schedules, recurring plan instances, restart quarantine,
content-addressed Space artifact contracts and hash-chained audit events. Tool
execution is behind a supervisor-facing executor contract, not model-selected
inline code. A native C helper now uses `clone3(CLONE_INTO_CGROUP | CLONE_PIDFD)`
and is integrated as an opt-in Linux supervisor backend. See
`docs/MILESTONE_4.1.md`, `docs/VALIDATION_REPORT_4.1.md` and
`platform/agent-runtime/README.md`. Host tests pass, but successful delegated
cgroup placement, Rust CI, production Trust/Space/inference adapters and target
device validation remain release gates.

## Cross-device Hardware Fabric (Milestone 4.2)

Orbi's target is broader than mobile: x86_64 workstations/laptops, AArch64
phones/tablets/TVs/SBCs, RISC-V development systems, edge computers, home hubs
and selected appliances. A shared Orbi Core and Hardware Fabric sit above
board-specific BSPs, firmware and drivers. Device roles include full, edge,
appliance and peripheral nodes. Driver admission and remote compute placement
are policy-gated; placement never transfers blanket authority or private data.

This is a portability architecture and host policy reference, not a claim that
Orbi currently boots on those device families. Every board still requires a
boot path, BSP, compatible drivers, trusted firmware and target validation.
See [`docs/HARDWARE_PORTABILITY_STRATEGY.md`](docs/HARDWARE_PORTABILITY_STRATEGY.md)
and [`docs/MILESTONE_4.2.md`](docs/MILESTONE_4.2.md).

Run the available Milestone 4.2 host regression suite:
```bash
./scripts/validate_milestone_4_2.sh
```

## Orbi Fabric — beyond mobile

Orbi is designed as one intelligent environment across supported consumer
electronics: computers, phones/tablets, TVs/set-top boxes, home hubs,
smart-home controllers, wearables, routers, edge/embedded systems and selected
appliances. A device may run the full Orbi system, a lightweight Orbi Node
Runtime, or a narrow Device Bridge over its existing vendor OS. Fabric
membership is explicit and revocable; discovery never grants authority, and
Spaces do not carry blanket permissions between devices. Hardware-specific
BSPs, boot chains, firmware and drivers remain real support gates.

Milestone 4.3 adds host-reference Platform Runtime and Node Runtime contracts.
Run the expanded validation suite with:
```bash
./scripts/validate_milestone_4_3.sh
```
See [`docs/MILESTONE_4.3.md`](docs/MILESTONE_4.3.md) and
[`SPECIFICATION.md`](SPECIFICATION.md).


## Orbi Fabric: whole-electronics ecosystem and intelligent mobility

Orbi is designed to span consumer electronics beyond mobile hardware: computers,
phones, TVs, consoles, home hubs, appliances, cameras, audio, routers, wearables,
automotive infotainment, sensors, peripherals and embedded products. Each device
participates as a Full Orbi System, Node Runtime, Device Bridge or remains
unsupported. Orbi Fabric distributes work among eligible enrolled nodes and
continues Spaces through verified handoffs; state continuity never transfers
permissions or secrets.

Milestone 4.4 host validation: `./scripts/validate_milestone_4_4.sh`.
See [`docs/MILESTONE_4.4.md`](docs/MILESTONE_4.4.md).

## Milestone 4.5 — durable Orbi Fabric mobility

Milestone 4.5 adds a WAL-backed single-authority lease reference with generation
fencing and crash recovery, plus a resumable checkpoint receiver that persists
ciphertext only and validates authenticated peer, manifest, chunk bounds,
associated-data binding and final plaintext digest. Production transport,
cryptography, quorum leases and physical cross-architecture execution remain
explicit gates. Run `./scripts/validate_milestone_4_5.sh`.
See [`docs/MILESTONE_4.5.md`](docs/MILESTONE_4.5.md) and
[`docs/VALIDATION_REPORT_4.5.md`](docs/VALIDATION_REPORT_4.5.md).

## Complete OS capability baseline
Orbi is intended to provide full operating-system functionality, not only agent orchestration. The baseline spans notifications, quick controls, privacy and permission management, accessibility, multitasking, files and sharing, backup/restore, device continuity, power/thermal management, signed updates/recovery, application compatibility, networking, peripherals, identity, widgets, voice and automation. See `docs/MILESTONE_4.7.md` and `platform/os-services/` for the device-profile-aware service reference.

Orbi Fabric peer protocol reference and tests live in `platform/orbi-fabric/node_protocol.py`; it is transport-independent and requires production mTLS/QUIC plus hardware-backed identity integration before deployment.


## Latest engineering increment
Milestones 4.6 and 4.7 add the bounded Orbi Fabric peer-protocol reference and a device-profile-aware native OS service catalog. Run `scripts/validate_milestone_4_7.sh` for the complete host regression suite. See `docs/VALIDATION_REPORT_4.6_4.7.md` for corrected bug findings, performance measurements and outstanding production gates.

## Continuous integration

The Rust and platform CI design, including toolchain setup, caching and required
validation gates, is documented in [docs/RUST_CI.md](docs/RUST_CI.md).


## Latest increment — Milestones 4.8 and 4.9

- Added a reproducible x86_64 UEFI PE32+ bootstrap and FAT12 removable-media image (`make -C platform/uefi-boot image`). This confirms the UEFI application entry path only; kernel handoff is not yet implemented.
- Added the no_std `orbi-platform-runtime` Rust crate with boot/recovery phases and firmware/process/storage/IPC adapter contracts. Rust compilation remains a CI gate.
- Added an allowlisted Orbi reference shell and Intent Horizon command.
- Added signed-update manifest verification, anti-rollback and A/B recovery state-machine contracts. Production key verification and slot backend remain injected platform adapters.
- Added host-reference notification, privacy, surface, app lifecycle, accessibility/input, scoped-file and power services.
- Added mutual-TLS Orbi Fabric transport and a two-node integration test using test CA certificates.
- Validation: 158 host tests and 287 structural checks pass; native C and UEFI bootstrap build checks pass. QEMU/OVMF and physical boot validation are not available here.

Run `scripts/validate_milestones_4_8_4_9.sh` for the complete locally available validation.


## Current engineering baseline

The current local baseline extends through Orbi OS v1.25 (Milestones 4.8–4.9) and includes the initial Milestone 5.0 kernel/UEFI handoff contract and its 10-test regression suite. This is not yet a bootable general-purpose kernel. See `docs/MILESTONE_5.0.md` and `docs/PLATFORM_CAPABILITY_SALVAGE.md`.
