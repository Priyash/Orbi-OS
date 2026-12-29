# Rust and platform CI

Orbi uses `rust-toolchain.toml` as the source of truth for the Rust channel and
required components. GitHub Actions installs that toolchain with
`dtolnay/rust-toolchain@stable` and caches Cargo dependencies/build artifacts
with `Swatinem/rust-cache@v2`.

For pull requests, CI generates and commits `core/Cargo.lock` when absent or
when dependency manifests change, then applies rustfmt and commits formatting
changes to the PR branch. The same run verifies formatting, runs locked
workspace tests and runs Clippy with warnings denied. Pushes to main verify the
committed lockfile and formatting without modifying main.

The workflow keeps trusted-core Rust checks separate from host platform,
Fabric, service and Intent Horizon validation. The workflow has read-only
permissions by default; only the PR formatter/lockfile job receives repository
contents write permission so it can update the PR branch. Fork pull requests
should not be allowed to write to the upstream repository.

Host validation covers Python regression suites, native Linux supervisor
helper compilation, UEFI bootstrap image generation, seL4 structural preflight,
and Intent Horizon JavaScript/manifest checks.

A green host CI run does not establish physical hardware boot, production
isolation, hardware-backed keys, official Microkit validation or release
security approval.
