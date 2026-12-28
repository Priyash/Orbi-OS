# Milestone 3.3 — Trust Authority integration

## Objective

Establish a concrete, bounded host-side Trust Authority boundary between agent workers and privileged capability state. Workers must not receive database handles, signing keys, or direct access to the capability authority.

## Security invariants

1. Every request is bounded before parsing and authorization.
2. Authorization binds the authenticated worker, task, grant, audience, operation, object classification, and trusted-time validity window.
3. Worker-provided timestamps are never authoritative.
4. Capability and budget updates are transactional; failed requests do not partially consume or expand authority.
5. Revocation and epoch changes fail closed. Uncertain revocation state quarantines the affected worker.
6. The worker-facing transport exposes only a narrow request/response protocol; it never exposes SQLite or key-provider handles.
7. Network access remains denied unless a separately approved capability and sandbox policy explicitly allow it.

## Implementation scope

The v1.8 workspace contains the Trust Authority request path, bounded Unix-stream adapter, trusted-clock integration, and transactional budget accounting. The transport adapter is a host integration/reference boundary, not a production Android Binder or seL4 Microkit transport.

## Validation status

The Python structural and sandbox checks were run in the authoring environment. Rust compilation, workspace tests, formatting, and Clippy were not run there because the Rust toolchain was unavailable. GitHub Actions is configured to run those checks when the full Rust workspace is pushed.

## Remaining acceptance gates

- Run the Rust CI workflow and resolve all compiler, test, format, and lint failures.
- Add adversarial protocol fuzzing and concurrency tests for budget accounting and revocation races.
- Implement Android Binder transport and a production platform keystore adapter.
- Implement and validate seL4 service ELFs, loader, memory map, and lifecycle.
- Exercise the Linux worker under a delegated cgroup v2 subtree and bubblewrap on a supported host.
- Conduct independent security review before any production claim.
