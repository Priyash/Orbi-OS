# Milestone 4.0 — Native Linux Runtime

## Objective

Advance the v1.14 four-slot Rust supervisor contract with a Linux host process
adapter that manages process identity, cgroup placement, shutdown, deadlines,
and crash uncertainty without treating a PID recovered from disk as trusted.

## Delivered

- `platform/linux-supervisor/native_supervisor.py`: Linux process lifecycle
  adapter requiring `pidfd_open`; process stop uses `pidfd_send_signal`.
- cgroup-v2 creation and child-side attachment before `exec`, with bounded
  memory/CPU/PID settings and mandatory teardown.
- SQLite WAL journal with `synchronous=FULL`; launch intent is persisted before
  cgroup/process setup, and PID plus `/proc` start ticks are committed before
  a worker becomes visible as running.
- bounded argv, absolute executable path, fixed environment, wall-clock task
  deadline, graceful TERM followed by pidfd-targeted KILL.
- restart reconciliation quarantines `starting`, `running`, and `stopping`
  records. Recovery never signals a PID read from the journal.
- five runtime tests covering process startup, child cgroup attachment order,
  pidfd stop, bounded argv, timeout and restart quarantine.

## Security boundaries and non-claims

This is a Python host adapter and integration reference, not the final native
worker launcher. `preexec_fn` attachment still leaves a fork-to-attach interval;
it is not equivalent to `clone3(CLONE_INTO_CGROUP)`. The adapter expects the
caller to provide a trusted, supervisor-approved sandbox launcher. It does not
itself verify the Rust signed execution profile or call the Trust Authority.

The tests use real short-lived child processes and a fake cgroup object. They
do not prove kernel cgroup enforcement, bubblewrap namespace isolation,
seccomp confinement, descendant cleanup on a provisioned delegated subtree,
Microkit correctness, or target hardware behaviour. A native audited helper,
clone-into-cgroup, pidfd-at-creation, signed-profile integration, durable
lease/epoch linkage and production crash-reconciliation policy remain open.

## Acceptance status

| Requirement | Status | Evidence |
|---|---|---|
| Process identity and pidfd stop | Tested (host) | 5 native supervisor tests |
| Durable launch intent and restart quarantine | Tested (host) | SQLite recovery test |
| Wall-clock deadline and bounded shutdown | Tested (host) | timeout and stop tests |
| Cgroup attachment before exec | Tested (fake cgroup) | child writes attachment marker before executable |
| Real cgroup-v2 enforcement | Not validated | delegated subtree unavailable |
| Bubblewrap + cgroup end-to-end launch | Not validated | bubblewrap/delegation unavailable |
| Race-free clone-into-cgroup | Not implemented | native helper required |
| Rust supervisor integration and tests | Not validated | Rust toolchain unavailable |
| seL4/Microkit/target boot | Not validated | official SDK and hardware not available |

## Validation commands

```bash
python3 -m unittest discover -s platform/linux-supervisor -p 'test_*.py' -v
python3 -m unittest discover -s platform/linux-sandbox -p 'test_*.py' -q
python3 -m py_compile platform/linux-supervisor/*.py platform/linux-sandbox/*.py scripts/*.py
python3 scripts/validate_project.py
```
