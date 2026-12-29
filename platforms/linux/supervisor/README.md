# Orbi Linux Native Supervisor — Milestone 4.0

`native_supervisor.py` is a Linux process-lifecycle adapter intended to be
embedded by the privileged Orbi supervisor. It is not a sandbox on its own.
The command supplied to `start()` must be an absolute, supervisor-approved
sandbox launcher (not an agent-selected executable). The normal integration
is the trusted `platform/linux-sandbox/orbi_sandbox_runner.py` entry point,
with its own signed executable manifest, bubblewrap and seccomp policy.

## Guarantees implemented

- Requires `pidfd_open`; stop signals use `pidfd_send_signal` and therefore
  target the opened process identity rather than a potentially reused PID.
- Creates a cgroup before spawning and attaches the child in `preexec_fn`,
  before `exec`. It does **not** claim the stronger `clone3(CLONE_INTO_CGROUP)`
  guarantee: a small fork-to-attach interval remains.
- Persists a `starting` intent to SQLite WAL before spawning, then records PID
  and `/proc` start ticks before exposing the worker as running.
- On restart, `starting`, `running`, and `stopping` records become
  `quarantined`. Recovery never signals a PID read from disk.
- Shutdown waits for the leader and requires cgroup teardown. Failed teardown
  is an error and the journal remains quarantined.
- `wait()` enforces the configured wall-clock deadline; timeout uses the same
  pidfd and cgroup cleanup path as explicit stop.

## Deployment requirements

- Linux kernel with pidfd support and Python exposing `os.pidfd_open` and
  `signal.pidfd_send_signal`.
- A supervisor-owned, non-symlink SQLite journal directory that is not
  group/world writable; WAL durability uses `synchronous=FULL`.
- A delegated cgroup-v2 subtree with `cpu`, `memory`, and `pids` enabled.
- A trusted launcher and immutable executable manifest. Never pass raw agent
  commands directly to this API.
- Supervisor service manager must restart/reconcile quarantined cgroups under
  explicit policy. This reference backend intentionally does not guess whether
  a recovered PID is still the original worker.

## Remaining production work

The C helper source is now present and the supervisor has an opt-in integration
path. It has only been compiler-tested and fail-closed tested with an invalid
cgroup descriptor in this environment. A successful delegated-cgroup launch,
resource enforcement, signed profile verification at the native boundary,
lease/epoch binding to Rust `orbi-supervisor`, event export and target
systemd/AOSP integration remain release gates.

## Tests

Build the helper with `make -C platform/linux-supervisor/native`. Run
`python3 -m unittest discover -s platform/linux-supervisor -p 'test_*.py' -v`.
Tests use short-lived local child processes and a fake cgroup filesystem. The
native helper test compiles it and confirms invalid cgroup descriptors fail
closed; no successful cgroup placement or real resource enforcement is claimed.
