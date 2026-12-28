# Orbi OS security status

Orbi OS is an experimental engineering baseline. It is not a production operating system, certified sandbox, or audited security product.

## Implemented reference boundaries

- Rust capability and policy crates with fail-closed defaults.
- Durable revocation journal and worker epoch fencing contracts.
- Signed execution-profile verification boundary.
- Bounded IPC framing and response correlation.
- Linux bubblewrap/seccomp/cgroup-v2 reference launcher.
- seL4 protection-domain structural preflight.
- Host-side Trust Authority adapter and trusted-time authorization path (milestone 3.3).

## Not yet production validated

- Full Rust workspace CI has not yet passed in this environment.
- No production Android StrongBox/TEE or Apple Secure Enclave adapter exists.
- No production Binder or seL4 Microkit transport integration exists.
- No complete seL4 service ELF set, boot image, or hardware boot validation exists.
- Linux cgroup and bubblewrap execution requires a delegated host configuration and has not been exercised end-to-end here.
- The seccomp allowlist requires per-binary and per-architecture review.

## Release gate

Do not label any build production-ready until CI is green, platform integration tests pass on target hardware, revocation and isolation are adversarially tested, and an independent security review is complete.
