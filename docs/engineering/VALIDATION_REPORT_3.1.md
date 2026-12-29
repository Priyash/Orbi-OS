# Orbi OS validation report — milestone 3.1

Date: 2026-12-29

## Passed

- Linux sandbox Python unit tests: **8 passed**.
- Structural project validation: **89 checks passed**.
- seL4 reference topology preflight: **passed** — 12 protection domains, 21 notification channels, 38 directional mailboxes / 76 mappings, four worker slots.
- Python source syntax: passed.
- Cargo/workspace/toolchain TOML parsing: passed.
- seL4 SDF XML parsing: passed.

## Not run / blocked

- Rust compilation, Rust unit tests, rustfmt and Clippy: **not run**. `rustc`, `cargo` and `rustup` are absent. An installation attempt was made using the system package manager, but package repository DNS resolution failed in this environment. Direct access to the official Rust distribution host also failed DNS resolution. The project now includes `rust-toolchain.toml` (stable, rustfmt, Clippy) and CI commands so a network-enabled runner can install and validate it.
- bubblewrap sandbox execution: not run because `bwrap` is not installed. The runner's fail-closed behavior when bubblewrap is missing is tested.
- seL4 Microkit SDK validation, linker-map checks, BSP integration and boot: not run. The reference SDF still has 12 expected service ELF inputs missing; mailbox virtual addresses are provisional and hardware timer IRQ mapping remains BSP work.
- Device hardware-backed key provisioning and trusted clock implementation: interfaces and policy contracts authored; platform adapters remain outstanding.

## Interpretation

A passing structural check is not a Rust build or security certification. The new Rust code—including Trust IPC and Ed25519 profile verification—must pass `cargo fmt`, `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` on a toolchain-enabled runner before it is considered build-verified.


## Milestone 3.2 addendum

- Linux sandbox unit tests now include live libseccomp tests: basic interpreter startup succeeds under the filter; socket creation is denied.
- Delegated cgroup-v2 manager tests reject invalid worker identifiers and non-writable roots.
- Structural validator covers the seccomp/cgroup policy and Rust development environment files.
- Rust compile/test/Clippy remain pending because rustc/cargo are absent and network package installation is unavailable.
- Full sandbox launch remains untested: bubblewrap is absent and the host cgroup root is not delegated/writable.
