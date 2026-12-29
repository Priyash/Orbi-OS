# Orbi OS security and validation status

Last authored baseline: v1.12 (local engineering workspace). This document separates implemented contracts from platform evidence.

## Implemented in source

- Rust workspace split into 18 crates covering shared types, trusted clock, bounded IPC, worker lifecycle, privacy policy, scheduler, durable task store, inference routing, intent graph, resource fabric, capabilities, Spaces, Context Vault, trust runtime, execution harness, keystore, trust client and Trust Authority service.
- Capability authority supports scoped/attenuated grants, budgets, revocation and durable state. Execution is bound to task, worker, workspace and signed supervisor profile.
- Context Capsules are bounded, task/audience/purpose-bound and signed; delivery rechecks authorization status.
- Cloud placement is policy-gated and requires explicit provider/purpose/data-class/region/retention/terms constraints. Local-only policy does not silently fall back to cloud.
- Linux development runner uses bubblewrap namespaces, resource limits, a reviewed executable manifest, bounded I/O and delegated cgroup v2. The outer pre-exec hook attaches the process to its cgroup before bubblewrap starts; the in-sandbox bootstrap applies no-new-privileges and default-deny seccomp after bubblewrap has completed namespace and mount setup, immediately before worker exec.
- Production-mode launches require root-owned helper/bootstrap/seccomp files; user-owned copies are accepted only in explicit development mode. Cgroup teardown errors propagate as task failures, leaving an unemptied group for supervisor quarantine rather than reporting success while descendants may remain.
- File helper read/search limits use strict integer validation, excluding boolean values.
- Seccomp filters namespace-creating flags, including `CLONE_NEWTIME`, from legacy `clone`; `clone3` returns `ENOSYS` to trigger libc fallback to the filtered path. Ordinary thread creation is regression-tested.
- Outer runner and in-sandbox helper reject duplicate JSON object keys and non-finite numeric constants.
- Cgroup preflight rejects symlink roots and requires `cpu`, `memory` and `pids` controllers to be both available and enabled in the delegated subtree.
- seL4 Microkit SDF draft has an Orbi structural preflight for 12 domains, 21 notifications, 38 directional mailboxes, 76 mappings and four worker slots.

## Validation performed in this workspace

| Check | Result | Meaning |
|---|---:|---|
| `scripts/validate_project.py` | PASS, 122 checks | Structure/manifests/selected invariants only |
| Linux sandbox unit tests | PASS, 26 tests | Helper path safety, seccomp behavior, strict JSON, cgroup delegation and runner contracts |
| Python bytecode compilation | PASS | Syntax check for Linux sandbox Python modules |
| seL4 SDF structural preflight | PASS | Orbi topology consistency only; not official Microkit validation |

## Not yet evidenced; release blockers

- Rust toolchain is not installed in the current authoring container. Provisioning via Debian package repositories was attempted but network access timed out. `cargo fmt`, `cargo test --workspace` and Clippy have not been run here. The Rust code must not be called compiler-verified until CI or a Rust-enabled devcontainer passes all three.
- No real bubblewrap+cgroup worker was launched in this environment; bubblewrap and a delegated writable cgroup v2 subtree are unavailable. The in-sandbox bootstrap was executed under the host kernel, but this is not an end-to-end namespace test.
- No official Microkit SDF validation, target ELF build, AArch64 boot, serial-console evidence or seL4 fault-injection run exists. SDK signature, checksum, BSP, board revision, firmware, linker maps and timer IRQ are not pinned.
- No Android Binder service, StrongBox/TEE provider or Apple Secure Enclave provider has been integrated or hardware-tested.
- Trust Authority transport is currently a host-development adapter/contract; no authenticated Microkit mailbox or Android Binder production transport is shipped. Object classification must come from a trusted registry, and actual byte usage must be metered by the trusted broker rather than asserted by a worker.
- No secure boot/OTA, anti-rollback, reproducible target image, SBOM enforcement, penetration test, formal assurance case or device performance/thermal/battery evidence exists.

## Security invariants

1. Missing trust, clock, key, transport, cgroup, sandbox or authorization evidence fails closed.
2. Workers never supply authoritative time, classification, identity, capability policy or cloud consent.
3. A signed profile or capsule proves integrity/issuer only; revocation and audience authorization are rechecked at use.
4. Worker-reported byte counts are not trusted metering. Trusted brokers must charge actual observed usage.
5. Worker slots remain quarantined until a target reset backend proves private memory/register reconstruction and fresh channel epochs.
6. A host structural preflight is never described as official Microkit validation or kernel-level assurance.

## Release decision

**Not production-ready.** The current v1.12 deliverable is an engineering baseline with host-side contracts and partial Linux reference hardening. The next hard gate is a Rust-enabled CI pass, followed by real Linux sandbox execution and then a pinned seL4/Microkit target build.

## Milestone 3.8 update — worker fencing and epoch freshness

The Linux development runner now kills the direct child before mandatory
cgroup-wide timeout teardown, waits for the leader with a bounded timeout, and
fails closed if either leader exit or cgroup cleanup cannot be established.
The worker-slot lifecycle contract now rejects reused sender epochs and
quarantines on generation exhaustion before restart. See
`docs/MILESTONE_3.8.md` and `docs/VALIDATION_REPORT_3.8.md`.

Validation is limited to Python tests and structural preflight. Rust tests are
not executed; no native supervisor, bubblewrap/cgroup end-to-end run, Microkit
build or target boot is claimed.

## Milestone 3.9 update — worker supervisor control plane

`orbi-supervisor` now owns a four-slot registry, serialized task allocation,
duplicate-task rejection, task/generation/epoch-bound leases, startup-failure
quarantine and exact-lease reclamation through the existing worker lifecycle
sequence. Registry poisoning fails closed. The runtime backend is an interface,
not a native process launcher. No pidfd monitoring, clone-into-cgroup, actual
bubblewrap launch, Microkit transport or hardware epoch source is implemented
by this milestone. See `docs/MILESTONE_3.9.md` and
`docs/VALIDATION_REPORT_3.9.md`.

Current host evidence for v1.14: 144 structural checks, 29 Linux sandbox tests,
Python syntax compilation, Node syntax validation, TOML/JSON/XML parsing pass.
Rust compilation, formatting, tests and Clippy remain unrun because the Rust
toolchain is unavailable. The release remains **not production-ready**.

## Milestone 4.0 — Linux process lifecycle adapter

A Python Linux supervisor adapter now uses pidfds for stop signalling, attaches
children to delegated cgroups in the child-side pre-exec hook, enforces bounded
wall-clock deadlines, and journals launch intent in SQLite WAL. Uncertain
`starting`/`running`/`stopping` records are quarantined on restart; recovery
never signals a PID loaded from disk. Five tests pass using real short-lived
children and a fake cgroup interface. This is not the final native launcher:
pre-exec cgroup placement retains a fork-to-attach race, and no real delegated
cgroup/bubblewrap end-to-end test was available. See `docs/MILESTONE_4.0.md`.


## Milestone 4.1 — agentic orchestration trust boundary

`orbi-agent-runtime` now authors deterministic DAG admission, bounded child
agent delegation, per-agent capability scopes, exact approval verification,
generation-bound leases and fail-closed quarantine/revocation semantics. Model
output remains an untrusted proposal; live Trust Authority and approval
verifiers are required adapters. Nine Rust unit tests are authored but not
executed. Current host evidence: 164 structural checks, 5 Linux supervisor
tests, 29 Linux sandbox tests, Python syntax compilation, Node syntax validation
and TOML/JSON/XML parsing pass. Rust compiler/test/format/Clippy evidence is
still absent. The runtime has no connected model/tool planner or durable agent
plan recovery; do not describe Orbi as a completed autonomous agent OS yet.

## Milestone 4.1 — AgentOS and native launch update (v1.17 source increment)

The host AgentOS reference now validates untrusted planner proposals, bounds
agent identities and fan-out, binds each node to an explicit tool/operation/
resource capability, uses a static tool registry, rechecks live authority at
dispatch, revalidates exact-operation approvals, persists plan and trigger state
in SQLite WAL, quarantines in-flight operations after restart, and records
hash-chained audit events. Tool execution, Trust Authority, approval and Space
artifact access are explicit injected boundaries. The in-process test executor
is not a security boundary, and the host journal is not encrypted.

A native C helper now uses `clone3(CLONE_INTO_CGROUP | CLONE_PIDFD)` and is
available through an opt-in Linux supervisor path. It fails closed on invalid
cgroup descriptors; it does not fall back to an unsandboxed worker launch.
Compilation and fail-closed integration tests pass. A successful worker launch
inside a delegated cgroup and actual resource enforcement remain unverified
because the authoring host has no writable delegated cgroup-v2 subtree.

Current host evidence: 185 structural checks, 21 AgentOS tests, 7 Linux
supervisor tests, 29 Linux sandbox tests, C helper compilation, Python syntax,
Node syntax and seL4 structural preflight pass. Rust compile/test/fmt/Clippy
remain unverified because the toolchain is absent. Bubblewrap, Microkit service
ELFs and target hardware validation remain unavailable. This does not constitute
production AgentOS or a bootable Orbi OS. See `docs/VALIDATION_REPORT_4.1.md`.

## Milestone 4.2 — AgentOS service and Hardware Fabric boundaries

A host-reference `AgentOSService` now gates intent, run, approval, cancellation,
scheduling and status through a verified-principal interface. The production
principal verifier must be backed by Trust Authority and authenticated platform
IPC; the Python dataclass alone is not authentication. Owner identity is taken
from that principal, not request content. Request schemas are bounded and
unknown fields rejected.

The Hardware Fabric policy reference validates hardware profile requirements,
driver signature-verifier results, architecture/kernel ABI compatibility,
subsystem availability, driver privilege class and enrolled-node placement.
The verifier used in host tests is fake; no production cryptographic signature
verification or driver loading is implemented. Hardware inventory remains
untrusted until populated by a measured platform probe. See
`docs/HARDWARE_PORTABILITY_STRATEGY.md`.
