# Orbi execution harness — milestone 2.9

## Purpose

Each agent worker receives an isolated, task-bound execution harness. The harness is not an unrestricted host shell. It is a policy-enforced interface to a sandbox backend.

The harness profile must pass a trusted supervisor signature verifier; workers/models cannot author their own quotas or executable allowlists. Restricted data profiles are rejected, and this worker harness rejects all network-enabled profiles. The current Rust crate defines and tests the broker contract. It does **not** implement Linux namespaces/seccomp, seL4 VSpace/CNode construction, a filesystem server, or a process loader. Those are platform backends and remain explicit integration gates.

## Request path

`Worker → ExecutionHarness → CapabilityBroker → SqliteCapabilityAuthority → SandboxBackend`

Every operation is authorized immediately before backend dispatch. The capability authority checks live grant state, principal, object scope, operation, purpose, audience, validity window, trusted resource classification and budget. An unavailable authority denies the operation.

## Supported operations

- Read a file beneath the task's broker-owned workspace.
- Write a file, only for a read/write profile.
- Search files beneath a workspace-relative directory.
- Execute a named executable image from a trusted image manifest.

Executables are identifiers (`Bash`, `PosixSh`, `Python3`, `Rustc`, `Cargo`, `Git`), not arbitrary paths. The backend resolves each identifier to a signed/approved image. Arguments remain separate `argv` entries; the broker never concatenates a shell command. Shell scripts may be supplied as stdin to the approved shell image.

## Hard limits

- Task, worker and workspace identity are bound to the profile.
- Profile expiry is checked on every request.
- Relative paths reject absolute paths, backslashes, NUL, empty segments, `.` and `..`.
- Argument count and size, stdin size, search results, read/write bytes, runtime and output are bounded.
- Network is denied in the default profile. Network egress is a separate broker capability and is not provided by this crate.
- Every request consumes a capability call and byte budget through the durable authority.
- Data classification is resolved by a trusted resource resolver; worker-provided labels are not accepted.

## Required platform backend

### seL4 target

A production backend must:
1. Create a worker PD with a clean VSpace and only the minimum frame/endpoint capabilities.
2. Mount a task-scoped workspace through a filesystem service or brokered file protocol.
3. Provide a process/image loader with immutable executable images.
4. Enforce memory, CPU/time, output, process-count and I/O bounds.
5. Deny direct network/device access; expose explicit broker endpoints only.
6. Route stop, fault and teardown through `agent_supervisor`.
7. Reconstruct private address space before slot reuse.

### Linux development backend

A development backend may use a dedicated user, mount namespace, PID namespace, network namespace, read-only base image, private writable workspace, seccomp policy, cgroup limits and `no_new_privs`. It must not be treated as equivalent to seL4 isolation.

## Tests authored

The crate includes tests for read/write/search/shell dispatch, authorization-before-backend ordering, path traversal rejection, executable allowlisting, exact task/worker/workspace binding and default network denial. Rust execution remains pending until a Rust toolchain is available.

## Trust-domain placement

`CapabilityBroker` owns the SQLite authority adapter and therefore belongs inside the protected Trust Authority service, not inside an untrusted worker. The generic `ExecutionAuthorizer` trait is the worker-side seam; a deployed seL4 build must implement it as a bounded IPC client to Trust Authority. The direct `CapabilityBroker` type is for trusted-service composition and host integration tests. The worker never receives the SQLite connection, authority object, or private signing-key handle.
