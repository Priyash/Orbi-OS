# Rust and platform CI

Orbi uses `rust-toolchain.toml` as the source of truth for the Rust channel and
required components. GitHub Actions installs that toolchain with
`dtolnay/rust-toolchain@stable` and caches Cargo dependencies/build artifacts
with `Swatinem/rust-cache@v2`.

The workflow intentionally uses one Rust setup strategy rather than combining
`dtolnay/rust-toolchain` with `actions-rust-lang/setup-rust-toolchain`.

Every push and pull request runs:

1. Structural and manifest validation.
2. Python syntax checks and regression suites for the sandbox, supervisor,
   AgentOS, Hardware Fabric, Platform Runtime, Orbi Fabric and OS services.
3. Native Linux supervisor helper compilation.
4. seL4 topology preflight.
5. Rust formatting, workspace build, tests and Clippy with warnings denied.

The workflow has read-only repository permissions, a bounded job timeout and
cancels superseded runs for the same ref.

## Reproducibility note

Keep `rust-toolchain.toml` and the workspace `Cargo.lock` under version control
when the lockfile is generated and reviewed with an installed Rust toolchain.
The current baseline does not contain a `Cargo.lock`; CI therefore resolves
workspace dependencies during the run rather than enforcing a committed lock.
Before treating CI as a release gate, generate, review and commit the lockfile.
