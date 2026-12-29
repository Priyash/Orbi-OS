# Milestone 4.1 — AgentOS Orchestration and Native Worker Launch

## Goal

Make autonomous agents a first-class OS runtime principal while preserving the
Orbi promise: minimum context, minimum authority, minimum retention.

## Delivered in this source increment

### AgentOS orchestration
- Deterministic DAG admission, dependency progression and autonomous
  run-until-blocked execution loop.
- Bounded agent roster, one root, explicit parent/depth, per-parent fan-out,
  and exact tool/operation/resource capability declarations.
- Fixed tool registry; planner cannot invent executable code or tools.
- Live authority checks before claim and again at dispatch.
- Exact-action approval receipts with expiry and pre-dispatch re-verification.
- Durable SQLite WAL plans, node generations, attempts, approvals, schedules,
  recurring trigger instances and hash-chained audit events.
- Restart quarantine for in-flight work; no automatic replay of uncertain
  non-idempotent operations.
- Content-addressed `ArtifactSink` interface for persistent Space artifacts.
- Strict JSON duplicate-key and non-finite-number rejection; graph, node,
  argument and output budgets.

### Native Linux worker launcher
- Added a small C helper using `clone3(CLONE_INTO_CGROUP | CLONE_PIDFD)`.
- Worker enters the delegated cgroup at process creation; no fork-to-attach
  interval exists on this path.
- Helper holds the worker pidfd, waits on pidfd readiness, handles bounded
  termination escalation and fails closed if clone3 or cgroup placement fails.
- Linux supervisor can opt into the native helper via `native_launcher`; the
  older Python pre-exec attachment remains explicitly development-only.
- Native helper builds with `-Wall -Wextra -Werror`, stack protector, FORTIFY,
  and RELRO/NOW linker flags.

## Validation executed in this environment

- AgentOS Python tests: 21 passing.
- Native Linux supervisor tests: 7 passing, including native C helper compile,
  invalid-cgroup-FD rejection and no-fallback supervisor integration.
- Linux sandbox regression suite: 29 passing.
- Structural validation: 185 checks passed; Python syntax, Node syntax, manifest
  parsing and seL4 structural preflight passed.

## Explicit limitations

- This host environment cannot grant a delegated writable cgroup-v2 subtree.
  Therefore a successful `clone3(CLONE_INTO_CGROUP)` worker launch and actual
  cgroup resource enforcement have not been demonstrated here.
- Native helper is a trusted bootstrap component. It still needs a reviewed
  installation/ownership model, signed binary or reproducible build, parent
  death and worker-tree teardown validation on target kernels.
- `ToolExecutor`, `Authority`, `ApprovalVerifier`, `ArtifactSink`, and `Planner`
  are integration boundaries. The host test executor is not an isolated worker;
  production adapters must connect the Rust Trust Authority, inference router,
  supervisor, execution harness, scheduler and Space Store through authenticated
  IPC.
- SQLite WAL in the host reference is not encrypted. Production persistence
  must be protected by the platform keystore and Trust Authority boundary.
- No Rust compilation, Rust unit tests, Clippy, Microkit validation, seL4 image,
  Android Binder integration, device boot or hardware security test is claimed.

## Acceptance status

- [x] Durable bounded agent orchestration reference.
- [x] Model-proposal validation and static tool allowlist.
- [x] Exact approval and live authorization boundaries.
- [x] Durable scheduling, recurring instances and restart quarantine.
- [x] Content-addressed artifact integration contract.
- [x] Native clone3/pidfd/cgroup helper source and compiler test.
- [x] Supervisor opt-in integration for native helper.
- [ ] Production model planner connected to inference router.
- [ ] Production tool executor connected to Trust Authority and worker supervisor.
- [ ] Production encrypted journal and Space Store artifact adapter.
- [ ] Successful cgroup-v2 clone3 launch and sandbox integration on target Linux.
- [ ] Rust CI, device integration and security review.

This is an implementation milestone with host-reference evidence, not a
production-complete AgentOS or bootable operating system.
