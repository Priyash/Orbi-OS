# Linux development sandbox backend — milestone 3.0

## What is implemented

`platform/linux-sandbox/orbi_sandbox_runner.py` is a fail-closed development runner built around bubblewrap (`bwrap`). It refuses to run if bubblewrap is missing; it never falls back to a host shell.

The runner:
- Creates isolated user, mount, PID, IPC, UTS, cgroup and network namespaces using bubblewrap's `--unshare-all`.
- Drops all capabilities in the sandbox.
- Mounts only the executable and the exact runtime libraries/stdlib paths listed in its reviewed manifest; it does not expose the host's complete `/usr` tree. A single task workspace is read/write, with `/proc`, a minimal `/dev` and private tmpfs `/tmp`.
- Uses an allowlisted executable manifest keyed by stable image IDs; each binary is checked against a SHA-256 digest before execution.
- Uses separate argv elements; it does not concatenate a shell command.
- Applies `RLIMIT_CPU`, `RLIMIT_AS`, `RLIMIT_FSIZE`, `RLIMIT_NOFILE`, `RLIMIT_NPROC`, `RLIMIT_CORE`, a restrictive umask and `PR_SET_NO_NEW_PRIVS`.
- Loads a default-deny libseccomp syscall allowlist before `exec`; network socket, mount, namespace mutation, ptrace, BPF and keyring operations are denied by default.
- Requires a supervisor-delegated cgroup-v2 subtree and applies per-worker `memory.max`, `cpu.max`, `pids.max` and `cgroup.kill`.
- Enforces bounded stdin, stdout/stderr, timeout and search results.
- Runs file read/write/search through `worker_helper.py` inside the sandbox. The helper uses directory-relative opens, `O_NOFOLLOW`, regular-file checks and rejects `..`, absolute paths and symlink traversal.
- Requires a private workspace (mode 0700 or stricter) owned by the worker uid.
- Requires a root-owned, non-group/world-writable executable manifest in production. User-owned manifests require an explicit development flag.

## Important limitations

This is a **Linux development isolation backend**, not the final high-assurance Orbi worker runtime:
- Bubblewrap must be installed and user namespaces enabled on the host.
- The syscall allowlist is a development baseline. Each pinned executable and architecture needs a reviewed syscall profile before production.
- cgroup v2 quotas require a supervisor-delegated writable subtree; this authoring host does not expose one, so full worker launch is blocked here.
- The runner still uses host runtime files named by the manifest; production should package them into a pinned immutable minimal root filesystem image.
- The Python runner is a host-side launcher, not a replacement for the Rust supervisor. The `SandboxBackend` trait and IPC Trust Authority client define the integration boundary; production wiring and service supervision remain required.
- Runtime mounts may include interpreters or shared libraries that themselves expose additional functionality. Production should expose a minimal immutable tool image with a reviewed syscall and executable surface.
- This backend is not equivalent to seL4 protection domains and does not provide a formal verification claim.

## Executable manifest

Generate a local manifest:

```bash
python3 platform/linux-sandbox/generate_dev_manifest.py platform/linux-sandbox/orbi-dev-executables.toml
python3 platform/linux-sandbox/orbi_sandbox_runner.py \
  --development-manifest \
  --manifest platform/linux-sandbox/orbi-dev-executables.toml \
  --workspace /path/to/private/task-workspace
```

Production must install a root-owned reviewed manifest and omit `--development-manifest`. Every executable path and SHA-256 digest must be pinned and reviewed.

## RPC boundary

`orbi-trust-client` implements a bounded request/response client over the existing `orbi-ipc` frame codec. It binds task ID, capability reference, data class, sender epoch, correlation sequence and authority decision. `IpcExecutionAuthorizer` adapts this client to the execution harness. The concrete Microkit shared-memory/notification transport remains board/service integration work.
