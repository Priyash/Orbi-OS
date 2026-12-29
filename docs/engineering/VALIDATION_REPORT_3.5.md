# Orbi OS milestone 3.5 validation report

Date: 2026-12-29
Baseline: v1.10

## Passed in this authoring environment

- `python3 scripts/validate_project.py`: 122 structural checks passed.
- `python3 -m py_compile platform/linux-sandbox/*.py scripts/*.py`: passed.
- `python3 -m unittest discover -s platform/linux-sandbox -p 'test_*.py' -v`: 15 tests passed.
- `python3 platform/sel4/sdf_preflight.py`: topology preflight passed (12 protection domains, 21 notifications, 38 directional mailboxes / 76 mappings, four worker slots).
- Worker bootstrap was executed under the host kernel, installed no-new-privileges and seccomp, and exec'd `/usr/bin/true` successfully.

## Defects addressed

1. Seccomp had been applied in the `Popen` pre-exec hook. That hook runs before bubblewrap's `execve`, so the filter would deny namespace and mount setup needed by bubblewrap. The filter and no-new-privileges setup now happen in `worker_init.py` inside the completed bubblewrap namespace.
2. The cgroup attach remains in the outer pre-exec hook, before bubblewrap starts, preventing the post-spawn quota window.
3. Executable stdout and stderr are now bounded by one combined output budget.
4. Structural validator reporting was moved after all checks; previously it could print PASS before running later checks.
5. Timeout and output budget JSON values reject booleans masquerading as integers.

## Not passed / not run

- Rust formatting, compilation, workspace tests and Clippy: `cargo` and `rustc` are not installed in this environment.
- Actual bubblewrap+cgroup integration: bubblewrap is unavailable and no delegated writable cgroup v2 subtree is available.
- Official Microkit SDF validation, service ELF builds, board boot and fault injection: not run; 12 service ELF inputs are still missing.
- Android Binder, StrongBox/TEE and Apple Secure Enclave provider integration: not implemented or hardware-tested.

## Release assessment

This is a local engineering baseline, not a production-ready OS. The most important next gate is a Rust-enabled CI run, followed by an end-to-end bubblewrap+cgroup test on a Linux host with delegated cgroup v2. Platform bring-up still requires a pinned Microkit SDK, board/BSP and actual service binaries.
