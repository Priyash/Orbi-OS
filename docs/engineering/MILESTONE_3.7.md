# Orbi OS Milestone 3.7 — sandbox boundary validation hardening

## Objective

Tighten the Linux development runner's syscall and input-validation boundaries and reject incomplete cgroup delegation before accepting work.

## Changes

- Added `CLONE_NEWTIME` to the namespace-creation flag mask used by the legacy `clone` seccomp rule. `clone3` remains forced to `ENOSYS`, so libc falls back to the filtered legacy syscall path.
- Added strict JSON decoding at both the outer runner and in-sandbox helper boundaries. Duplicate object keys and non-finite numeric constants (`NaN`, `Infinity`) are rejected rather than silently interpreted.
- Cgroup roots are now rejected when supplied through a symlink.
- Cgroup preflight now verifies that `cpu`, `memory` and `pids` are both available and enabled in the delegated subtree before a worker request is accepted. A writable directory alone is no longer treated as sufficient delegation.
- Added regression tests for namespace-mask coverage, duplicate JSON keys, non-finite JSON numbers, symlinked cgroup roots and incomplete controller delegation.

## Validation evidence

- `python3 scripts/validate_project.py`: PASS, 122 structural checks.
- `python3 -m py_compile platform/linux-sandbox/*.py scripts/*.py`: PASS.
- `python3 -m unittest discover -s platform/linux-sandbox -p 'test_*.py' -v`: PASS, 26 tests.
- `python3 platform/sel4/sdf_preflight.py`: PASS, 12 protection domains, 21 notifications, 38 directional mailboxes / 76 mappings, four worker slots.

## Limitations

- Rust compiler/toolchain is absent. Attempted package provisioning timed out; `cargo fmt`, `cargo test --workspace` and Clippy have not been run.
- bubblewrap and a delegated writable cgroup-v2 subtree are unavailable, so no real worker was launched end-to-end.
- The launcher remains a Python development reference using `Popen(preexec_fn=...)`; it is not the production native Rust supervisor. Production needs a native launcher with race-free cgroup placement and a narrowly audited syscall boundary.
- seL4 preflight remains structural only. No official Microkit validation, target ELFs, board build or boot evidence exists.

## Exit decision

Milestone 3.7 host-side source hardening and offline tests are complete. Overall Orbi OS remains **not production-ready**. Compiler, native supervisor, end-to-end Linux isolation, Android hardware security and seL4 target gates remain open.
