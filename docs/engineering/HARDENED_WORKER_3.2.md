# Milestone 3.2 — hardened Linux worker and supervisor key lifecycle

## Implemented in source

### Default-deny seccomp
`seccomp_policy.py` uses libseccomp with an `EPERM` default action and an explicit userspace syscall allowlist. Network socket creation, mount operations, namespace mutation, ptrace, BPF, keyring, io_uring and process-memory syscalls are not allowlisted. The worker process applies `PR_SET_NO_NEW_PRIVS` and loads this filter before `exec`.

The allowlist is a development baseline and must be validated against each pinned tool image and target architecture. A production profile should be generated from syscall traces, reviewed, and tested per executable.

### cgroup v2 worker quotas
`cgroup_v2.py` manages one delegated cgroup per worker and enforces:
- `memory.max` and `memory.oom.group`
- `cpu.max`
- `pids.max`
- `cgroup.kill` and bounded teardown

The runner now requires an explicitly delegated writable cgroup-v2 subtree. It never writes to the host root cgroup. It attaches the spawned process to its cgroup and kills the process if attachment fails. Aggregate cgroup quotas complement per-process rlimits.

### Platform keystore integration
- Added `ExecutionProfile` as a distinct key purpose.
- Added a public-key-only provider method; private keys never leave the provider.
- Added `KeystoreProfileSigner` for supervisor-side profile signing through opaque handles.
- Added `KeystoreProfileKeyResolver`, which resolves only non-revoked keys with the correct purpose and hardware protection.
- Profile signatures use the same domain-separated keystore message on signing and verification.
- Added a test-only Ed25519 provider for signer/resolver/revocation round-trip tests.

## Runtime validation performed

Python tests verify:
- Basic Python startup under seccomp.
- Network socket creation is denied by seccomp.
- Cgroup manager rejects unsafe IDs and non-delegated/non-writable roots.
- Existing path traversal, symlink, output, workspace and manifest checks.

This environment has libseccomp available and seccomp tests ran successfully. The host's cgroup v2 root is not writable/delegated, and bubblewrap is absent; therefore the full worker runner correctly refuses to launch here. No claim is made that an actual namespace+cgroup worker was started.

## Rust toolchain paths

The environment still lacks `rustc` and `cargo`, and package-host DNS is unavailable. The project now includes:
- `rust-toolchain.toml` selecting stable + rustfmt + Clippy.
- `.devcontainer/` with a Rust/Linux development image including SQLite and libseccomp headers.
- `scripts/ci-local.sh` to run structural checks, sandbox tests, formatting, Rust tests and Clippy.
- GitHub Actions triggers for Rust, scripts and sandbox changes.

The new Rust keystore adapter and signature tests are authored but not compiled in this environment. GitHub Actions or the devcontainer must run the Rust commands before merging/deploying.
