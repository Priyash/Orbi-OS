# Orbi OS milestone 3.8 — worker fencing and epoch freshness

## Scope

This increment hardens the Linux development runner's timeout teardown and the
shared worker-slot lifecycle contract. It does not claim a native Rust process
supervisor or a target seL4 memory-reconstruction backend.

## Linux timeout path

A timeout now fences the direct child immediately, waits for its exit with a
bounded deadline, and then requires cgroup-wide teardown. The cgroup operation
is still mandatory because descendants may survive the direct child. A direct
child kill error does not skip the cgroup teardown attempt. Any cgroup cleanup
failure, or a leader that remains alive after the bounded wait, fails the task
instead of returning a successful timeout result.

## Worker-slot reuse

A slot is reusable only after stop, task-authority revocation, mailbox clearing,
private-address-space reconstruction, fresh epoch provisioning and restart.
The lifecycle now additionally rejects a zero epoch and an epoch equal to the
previous sender epoch. It quarantines the slot and never restarts the worker if
the epoch is reused. Generation overflow also quarantines the slot before a new
epoch is provisioned or a restart is attempted.

The entropy provider remains a trusted platform responsibility. This check
prevents accidental epoch reuse; it is not a substitute for a CSPRNG or a
platform boot-epoch construction.

## Validation

- Linux sandbox regression suite: 29 tests passed in the authoring environment.
- Structural validation: 122 checks passed.
- seL4 topology preflight: passed (12 protection domains, 21 notifications,
  38 directional mailboxes / 76 mappings, four worker slots).
- Rust compilation, formatting, Rust unit tests and Clippy: not run because the
  environment has no Rust toolchain.
- Real bubblewrap/cgroup worker execution: not run because bubblewrap is absent
  and no delegated cgroup subtree is available.
- Official Microkit build, service ELFs and target boot: not run.

## Security boundary

The Rust worker lifecycle remains a policy contract with fake-backend tests
until a trusted platform backend implements and demonstrates the stop, revoke,
mailbox clear, physical memory rebuild, epoch provisioning and restart sequence
on the selected seL4 target. No worker slot should be reused on a target until
that backend is independently validated.
