# Orbi OS validation report — milestone 3.2

## Passed in this environment

| Check | Result |
|---|---|
| Linux sandbox Python unit tests | 12 passed |
| Basic Python process under default-deny seccomp | Passed |
| Socket creation denied by seccomp | Passed |
| Cgroup delegated-root preconditions | Passed |
| Structural project validation | 93 checks passed |
| seL4 topology preflight | Passed: 12 PDs, 21 notifications, 38 directional mailboxes / 76 mappings, 4 worker slots |
| Python syntax, Cargo TOML, toolchain TOML, JSON, SDF XML | Passed |

## Not run / blocked

- Rust `cargo fmt`, `cargo test --workspace`, and Clippy: no `rustc` or `cargo` installed. Attempted package installation is blocked by unavailable package-host DNS/network.
- Full bubblewrap worker: `bwrap` is not installed.
- cgroup-v2 enforcement: host `/sys/fs/cgroup` is not writable or delegated.
- Hardware-backed Android TEE/StrongBox or Apple Secure Enclave provider: interfaces and test provider exist; no physical platform adapter is implemented.
- seL4 Microkit ELF builds and boot: 12 referenced service ELF files are still missing; official SDK/BSP validation and target boot have not occurred.

## Rust build route

The repository includes `rust-toolchain.toml`, a `.devcontainer` Rust/Linux image, GitHub Actions Rust CI, and `scripts/ci-local.sh`. Run the full Rust validation in the devcontainer or CI before treating Rust changes as build-verified.

## Security caveats

- Seccomp allowlist is an initial profile and requires per-tool, per-architecture syscall review.
- cgroup attachment happens immediately after process spawn; a production native supervisor should use a race-free clone-into-cgroup or equivalent launch primitive.
- The current Linux runner is not the final Orbi OS worker supervisor.
- No production or formal verification claim is made.
