# Validation report — Orbi OS milestone 2.9

Date: 2026-12-28

## Completed local checks

- `python3 scripts/validate_project.py`: PASS, 64 structural checks.
- `python3 platform/sel4/sdf_preflight.py`: PASS, 12 protection domains, 21 notification channels, 38 directional mailbox regions / 76 mappings, 4 worker slots.
- `node --check App.js`: PASS.
- `package.json` and `app.json`: JSON parsing PASS.
- Workspace and crate Cargo manifests: TOML parsing PASS.
- `platform/sel4/orbi-reference.sdf.xml`: XML parsing PASS.
- Source archive integrity: PASS after packaging (73 files; SHA-256 is included in the delivery message).

## New authored source

- `orbi-execution`: bounded per-agent harness for file read/write/search and allowlisted executable images.
- `CapabilityBroker`: direct adapter to the durable SQLite capability authority, with trusted classification resolution and transactional call/byte accounting.
- Supervisor profile verification: harness refuses unsigned/untrusted profiles; profile binds task, worker, workspace, quotas and executable image allowlist.
- Restricted data and direct network access are denied to this untrusted worker harness.
- `orbi-keystore`: opaque key handles, platform key-provider contract, purpose-bound domain separation and software-fallback rejection.

## Not verified

The authoring container has no `cargo`, `rustc` or `rustfmt`. Therefore:
- Rust compilation and unit tests were not run.
- `cargo fmt` and Clippy were not run.
- The fake keystore provider in unit tests is not cryptography.
- No Linux namespace/seccomp/cgroup sandbox has been implemented.
- No seL4 VSpace/CNode backend, image loader or physical memory-reconstruction implementation has been built.
- No hardware-backed key provider has been integrated.
- Official Microkit validation, ELF builds, target boot, serial logs and hardware fault tests remain pending.

## Security and architecture caveats

The `CapabilityBroker` SQLite adapter must run inside the protected Trust Authority domain. In a deployed seL4 system, worker-to-authority calls must cross the declared IPC boundary; the worker must never receive direct access to the authority database or key handles. The generic Rust traits permit both host integration tests and an IPC-backed client adapter, but they do not themselves provide process isolation.

The execution harness is a contract and policy gate, not a sandbox implementation. Its backend must use actual OS isolation. No source-level check can prove filesystem confinement, CPU/memory quotas, network isolation, process-tree cleanup or memory sanitization.

## Gate status

Milestone 2.9 is **authored and structurally validated**. It is not compiled, tested, target-validated or production complete. The next release gate requires Rust CI evidence and target-specific sandbox/key-provider implementations.
