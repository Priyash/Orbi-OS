# Validation report — Milestone 4.2

## Host tests

- AgentOS runtime: 21 tests.
- AgentOS service facade: 8 tests.
- Hardware Fabric policy: 16 tests.
- Linux native supervisor: 7 tests.
- Linux sandbox: 29 tests.

Total: 81 tests, subject to the final run recorded in the delivery response.

## Static checks

The complete suite is reproducible with `scripts/validate_milestone_4_2.sh`.

- Structural validator includes the new service and hardware-fabric files.
- Python syntax compilation covers all platform and script Python files.
- JSON/TOML/XML checks and seL4 structural preflight remain in the project validator.

## Not validated

- Rust compile, rustfmt, Clippy or Rust unit tests (toolchain availability).
- Real Trust Authority authenticated IPC or Android Binder/Microkit transport.
- Production planner/model inference integration.
- Encrypted journal or production Space Store artifact backend.
- Successful native clone3 into a writable delegated cgroup.
- Bubblewrap/seccomp/cgroup worker execution on a provisioned host.
- Hardware driver loading, boot, secure boot, OTA rollback or physical boards.

The Python service facade is a host reference boundary; its principal verifier is a fake in tests. `ManifestVerifier` is
an injected signature-verification contract; tests use a fake verifier. The
Hardware Fabric package does not probe hardware or load drivers.
