# Orbi OS Milestone 3.4 — Linux worker launch hardening

## Objective

Remove the post-spawn interval in which a child process could begin executing before it was attached to the supervisor-delegated cgroup, and make the development runner's output-capture path executable and testable.

## Changes

- Added the missing `tempfile` import used for bounded stdout/stderr capture.
- Changed the resource-limit pre-exec closure to attach the forked child PID to its worker cgroup before applying seccomp and before `exec`.
- Removed the parent-side attachment after `Popen` returns. Descendants inherit the worker's cgroup membership.
- Preserved fail-closed behavior when the cgroup cannot be configured or the worker cannot be started.
- Reject JSON values other than objects at the runner boundary.
- Added a regression test asserting cgroup attachment occurs before seccomp activation.
- Expanded CI path filters and added Python sandbox syntax/tests plus seL4 topology preflight.
- Added a consolidated security status report and updated README/roadmap.

## Validation evidence

- `python3 scripts/validate_project.py`: PASS, 98 structural checks.
- `python3 -m py_compile platform/linux-sandbox/*.py`: PASS.
- `python3 -m unittest discover -s platform/linux-sandbox -p 'test_*.py' -v`: PASS, 13 tests.
- `python3 platform/sel4/sdf_preflight.py`: PASS, 12 domains, 21 notifications, 38 directional mailboxes / 76 mappings, four worker slots.

## Limitations

This is a Python development runner, not the production Rust supervisor. Python `preexec_fn` is suitable only while the parent runner is single-threaded; production must use a native launcher with atomic clone-into-cgroup semantics or an equivalent kernel-supported primitive. The current environment has no Rust toolchain, bubblewrap executable or delegated writable cgroup-v2 subtree. Therefore Rust compile/test/Clippy, real worker execution and aggregate quota enforcement have not been demonstrated. The cgroup teardown path must be exercised under process-tree fault injection on a provisioned Linux host.

The seL4 preflight is structural only. No official Microkit validation, service ELF, board-specific memory map, timer IRQ, boot image or hardware evidence is included.

## Exit decision

Milestone 3.4 source changes and offline tests are complete. The overall Orbi OS programme is **not production-ready**; platform and compiler validation gates remain open as listed in `SECURITY_STATUS.md`.
