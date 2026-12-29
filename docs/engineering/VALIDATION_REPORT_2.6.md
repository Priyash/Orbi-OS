# Orbi OS — Validation Report 2.6

## Checks completed in this authoring environment

| Check | Result | Evidence / boundary |
|---|---|---|
| Intent Horizon JavaScript syntax | PASS | `node --check App.js` |
| App/package JSON syntax | PASS | Python JSON parser |
| Cargo and topology TOML syntax | PASS | Python `tomllib`; all workspace manifests and topology manifest parse |
| seL4 SDF XML well-formedness | PASS | Python XML parser |
| SDF vs topology manifest | PASS | `python3 platform/sel4/sdf_preflight.py` |
| SQLite task-store v3 fresh schema | PASS (SQL smoke test) | Triggers reject running tasks without boot-scoped lease fields |
| SQLite task-store v2→v3 migration | PASS (SQL smoke test) | Legacy running task is quarantined and lease boot/deadline fields remain null |
| SQLite task-store v1→v2→v3 migration | PASS (SQL smoke test) | Legacy plaintext token is cleared; active task quarantined across chained migration |
| Protection-domain topology | PASS (structural only) | 12 PDs; four workers nested under `agent_supervisor`; `clock_service` connected to Supervisor |
| Notification/mailbox topology | PASS (structural only) | 21 notification channels; 38 directional 4 KiB pages; 76 mappings |

## Not executed / not complete

- No `rustc`, `cargo` or `rustfmt` is installed in the authoring environment. **No Rust crate has been compiled, formatted or had its Rust tests executed here.** The CI workflow has not run in this session.
- The `microkit` SDK/tool is not installed. The local SDF checker is an Orbi structural preflight, not official Microkit validation.
- All 12 referenced service ELF images are absent. No seL4 image has been linked, built or booted.
- The Raspberry Pi 5B candidate is not a locked board revision/BSP. The clock service's physical timer IRQ and trigger remain unassigned. Mailbox virtual addresses are provisional and not checked against linker maps.
- The worker memory-reconstruction backend is not implemented. The host lifecycle state machine is a contract only; worker slots must not be reused on target until private address-space, writable pages, stack, heap and saved register state are demonstrably rebuilt or sanitized.
- The boot-epoch clock is integrated into SQLite task-store schema v3. The `BootClock` authority and bounded deadline queue are authored with unit tests, but those Rust tests are not executed. The local SQLite smoke script is not a substitute for the Rust implementation tests.
- No native compositor, real microphone/audio pipeline, local model runtime, cloud gateway, hardware driver, secure key integration, firmware/boot chain or physical-device test is complete.

## Result

The current artefact is an experimental architecture and source baseline 2.6, not a bootable or production-ready operating system. Passing structural checks must not be represented as Rust build success, official Microkit validation, hardware validation or a security proof.
