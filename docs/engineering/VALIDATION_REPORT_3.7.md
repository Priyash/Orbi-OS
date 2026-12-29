# Orbi OS v1.12 validation report

Date: 2026-12-29

## Executed checks

| Command | Result | Scope |
|---|---|---|
| `python3 scripts/validate_project.py` | PASS — 122 checks | Structural manifests, path dependencies, JSON/XML and selected contract invariants |
| `python3 -m py_compile platform/linux-sandbox/*.py scripts/*.py` | PASS | Python syntax compilation |
| `python3 -m unittest discover -s platform/linux-sandbox -p 'test_*.py' -v` | PASS — 26 tests | Helper path safety, strict JSON, seccomp runtime, cgroup preconditions and runner contracts |
| `python3 platform/sel4/sdf_preflight.py` | PASS | Structural topology preflight only |

## Not executed / not passed

- Rust format, build, workspace tests and Clippy: `cargo`/`rustc` are absent. Debian package provisioning was attempted and timed out.
- Real bubblewrap worker launch: bubblewrap is unavailable.
- Real delegated cgroup worker lifecycle: no delegated writable cgroup-v2 subtree is available.
- Official Microkit SDF validation, service ELF linking, BSP integration, AArch64 boot and fault injection: not available.
- Android Binder/TEE and Apple Secure Enclave integrations: not implemented or hardware-tested.

## Findings

- Structural validator: 122 checks passed.
- Sandbox test suite: 26 tests passed, including live host seccomp checks for ordinary runtime, thread creation and network socket denial.
- Namespace filter source includes `CLONE_NEWTIME`; the test verifies mask coverage, not an actual privileged time-namespace creation attempt.
- Cgroup preflight now requires `cpu`, `memory` and `pids` in both `cgroup.controllers` and `cgroup.subtree_control`.
- seL4 topology: 12 protection domains, 21 notifications, 38 directional mailboxes / 76 mappings, four worker slots. Twelve service ELF inputs are missing; mailbox virtual addresses remain provisional; hardware timer IRQ is pending BSP integration.

## Release decision

The v1.12 local engineering baseline passes its available offline validation. It is **not production-ready** and is not a bootable Orbi OS release. Rust compiler validation, native supervisor implementation, real Linux isolation, official Microkit validation, hardware-backed keys, platform services and device boot remain release blockers.
