# Orbi OS — Cross-Domain IPC and Mailbox Protocol 1.0

## Purpose

This contract defines the first bounded message format used between Orbi's statically isolated Microkit protection domains. A notification is a wake-up signal, not a message queue. The payload lives in a separate one-way shared-memory page. Each direction has a distinct page so the sender can write and the receiver can only read.

The current SDF uses 21 notification channels, 38 directional mailbox regions and 76 mappings. Each mailbox is one 4KiB page. The writer receives `rw`; the reader receives `r`. Context Vault-to-worker transfer is intentionally push-only: workers cannot ask the Vault for additional data over that channel. The local preflight validates this topology against `topology-plan.toml`, but the official Microkit tool has not validated the SDF yet.

## Frame layout (little-endian)

| Offset | Bytes | Field | Rule |
|---:|---:|---|---|
| 0 | 4 | Magic | ASCII `ORBI` |
| 4 | 2 | Version | `1` |
| 6 | 2 | Message kind | Enumerated, unknown values rejected |
| 8 | 4 | Flags | Reserved; must be zero in v1 |
| 12 | 8 | Sequence | Non-zero, monotonic per sender epoch and direction |
| 20 | 16 | Task ID | Non-zero opaque identifier |
| 36 | 32 | Capability reference | Digest/reference only; never a bearer token |
| 68 | 4 | Payload length | Exact byte count, bounded by one page |
| 72 | 1 | Data class | Public=0, Personal=1, Sensitive=2, Restricted=3 |
| 73 | 7 | Reserved | Must be zero |
| 80 | 16 | Sender epoch | Fresh, Trust-Authority-provisioned epoch bound to sender and channel |
| 96 | 32 | SHA-256 frame digest | Covers header bytes 0–95 plus payload; detects corruption but does not authenticate a sender |
| 128 | variable | Payload | Maximum 3,968 bytes |

A v1 frame is exactly `128 + payload_length` bytes. Trailing bytes are rejected. The receiver validates frame version, kind, lengths, reserved bits, task identifier, data-class code and payload digest before parsing the payload. Every message kind has its own bounded, versioned payload schema; the frame codec does not execute or interpret payloads.

Message kinds currently reserved: `SubmitIntent`, `AdmitTask`, `ContextCapsule`, `ExecuteTool`, `ToolResult`, `ArtifactReady`, `ApprovalRequired`, `CancelTask`, `ReconcileTask`, and `FaultReport`.

## Single-writer protocol

1. Trust Authority provisions the channel and sender epoch. The receiver does not accept a new epoch merely because a worker claims one.
2. The sender writes one complete frame into its direction-specific page, then publishes the sequence and performs the required platform memory-ordering operation before notifying the receiver.
3. The receiver wakes, validates the frame and checks the channel's sender epoch and exact next sequence. It copies any payload it needs into its task-scoped working set.
4. For duplex channels, the receiver acknowledges over the reverse-direction mailbox. The sender must not overwrite the page until acknowledgement for that sequence is received. For the Context Vault-to-worker push-only channel there is no reverse mailbox: the Vault publishes at most one capsule for the admitted task, and the page is cleared as part of task teardown after the Supervisor reports completion, cancellation or fault through the Trust Authority.
5. A notification may coalesce; the sequence and mailbox contents are authoritative. A sender may have only one unacknowledged frame per directional mailbox. Queueing and backpressure happen in the trusted supervisor, not by overwriting shared memory.
6. On worker release, the Supervisor stops the child, asks the Trust Authority to revoke task capabilities, and the Trust Authority instructs the Vault to clear the task's capsule page. The private worker memory must then be reconstructed or sanitized by the platform reset adapter. A new sender epoch is provisioned only after all of those steps succeed.

`orbi-ipc` implements the bounded frame codec and requires a Trust-Authority-verified sender/channel epoch before a monotonic sequence guard can be created. The guard binds the incoming frame epoch to that fixed channel peer. It does not yet implement actual mapped-memory atomics, cache maintenance, Microkit notification calls, acknowledgement transport or the production epoch verifier. Those belong in the target-specific IPC adapter and must be validated against the compiled memory map and hardware.

## Worker-slot reuse and sanitization

The four worker slots are nested child protection domains of `agent_supervisor`. This gives the supervisor the Microkit child lifecycle boundary for fault handling, stop and restart. It does **not** make restart a memory wipe. The official API describes `microkit_pd_restart` as restarting a child at an entry point; the Orbi design must not infer that private stack, heap, saved registers or task data are erased by that operation.

The `orbi-worker-lifecycle` crate now encodes a fail-closed release sequence:

1. Stop the child protection domain.
2. Revoke all task-scoped capabilities through Trust Authority.
3. Clear the task's Context Vault mailbox pages through the Vault.
4. Reconstruct or sanitize the child's complete private execution state, including writable pages, stack, heap and saved register state.
5. Provision a fresh Trust-Authority sender epoch.
6. Restart the child and only then return the slot to `Available`.

Any failed or uncertain stage moves the slot to `Quarantined`; it cannot accept another task. The host state machine and fake-backend tests are authored, but the privileged seL4 reset backend and proof that it reconstructs all child memory are not implemented. Until that backend exists, the reference platform must treat worker slots as non-reusable after a task and keep them quarantined. This is a release blocker, not an optional cleanup optimisation.

## Security invariants

- Notification channels are pairwise; no multi-party shared channel is assumed.
- Every payload region has one writer and one read-only receiver.
- A Context Capsule is delivered only after Vault approval; worker domains never receive source-store handles.
- Capability reference is an identifier, not authority. The recipient asks Trust Authority to validate the referenced grant at the point of use.
- A valid digest is not proof of origin. Sender identity derives from the seL4 capability/channel topology and the authenticated Trust Authority epoch; frame task and capability references still require live authorization checks.
- Restricted data remains within an explicitly trusted local domain. The mailbox's data-class byte is a routing assertion only; the receiver must independently verify signed capsule claims and the capability grant.
- Malformed, oversized, out-of-order, replayed or unbound frames are rejected and recorded without logging payload contents.
- No worker may map another worker's mailbox page.

## Build-time assumptions still to validate

- Mailbox virtual addresses are currently provisional, starting at `0x60000000` with `0x10000` spacing per protection domain. They must be checked against the final linker maps and ELF segment layouts.
- Actual release builds must use the official Microkit 2.4.0 tool and the pinned AArch64 BSP; local XML checks are not sufficient.
- The target-specific implementation must establish the correct memory barriers and cache-coherency behaviour. DMA must never be allowed to write these pages unless separately isolated and verified.
- Payload encryption is not implied by shared-memory isolation. Sensitive page contents must be zeroed on slot release; any cross-device transport requires a separate authenticated encrypted protocol.
