# Orbi OS milestone 3.9 — native worker supervisor control plane

## Objective

Introduce a single trusted owner for the statically provisioned four-worker pool. The supervisor must serialize assignment, bind task identity to a slot generation and sender epoch, reject duplicate task assignment, handle startup uncertainty fail-closed, and permit reuse only through the existing complete worker-reclaim protocol.

## Delivered source

- Added `crates/orbi-supervisor` to the Rust workspace.
- Added a four-slot `WorkerSupervisor` registry protected by a mutex. Registry poisoning is treated as unavailable; it is never silently recovered.
- Added `WorkerLease`, binding slot ID, generation, task ID and sender epoch.
- Added atomic task allocation and duplicate-task rejection.
- Added a platform runtime backend contract for worker startup.
- Startup failure quarantines the slot rather than returning it to the available pool.
- Reclaim requires an exact matching lease and delegates to `orbi-worker-lifecycle`'s stop, revoke, mailbox clear, private address-space rebuild, fresh epoch and restart sequence.
- Added concurrent dispatch, pool exhaustion, duplicate identity, stale lease, startup failure, reclaim failure and successful reuse tests.
- Added an explicit `WorkerSlot::quarantine` transition for uncertain supervisor-side startup.

## Trust and concurrency properties

- Slot allocation and startup are serialized under the registry lock. `start_worker` must be bounded, must not wait for task completion and must not call back into the supervisor.
- The registry does not trust a task ID alone for reclamation; the complete lease identity must match.
- A reset failure leaves the worker quarantined.
- The supervisor does not generate sender epochs. A trusted platform implementation must supply cryptographically random, boot-scoped epochs and ensure they are not reused.
- A production Linux adapter must create the child directly in its delegated cgroup (e.g. clone-into-cgroup or an equivalent race-free mechanism). Spawn-then-move is not accepted as race-free.

## Explicit non-claims

This milestone is a Rust-authored control-plane crate and backend contract. It does not yet implement a native OS process launcher, pidfd monitoring, clone-into-cgroup, bubblewrap integration, seccomp installation, a durable supervisor journal, Android Binder, Microkit notifications or a seL4 supervisor ELF. The backend contract is not itself an isolation boundary.

## Acceptance checks

- Four statically configured slots only.
- Concurrent dispatch cannot allocate one slot twice.
- Duplicate task IDs are rejected.
- Startup uncertainty quarantines the slot.
- Forged/stale leases cannot reclaim a worker.
- Full reset is required before slot reuse.
- Registry poisoning fails closed.
- Rust `cargo fmt`, workspace tests and Clippy must run on a Rust-enabled host before the crate is considered compiler-verified.
