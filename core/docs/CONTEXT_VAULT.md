# Context Vault — Service Contract 1.0

## Purpose

Context Vault is the only broad personal-data reader in Orbi. A worker cannot open a mailbox, contacts database, photo library, account store or device sensor directly. It asks for a narrowly defined Context Capsule tied to one intent and one recipient.

## Request contract

A `CapsuleRequest` binds:

- capsule, durable task, owner and agent identifiers;
- exact purpose and audience identifier/type;
- a maximum permitted data classification;
- a finite list of source IDs and field names;
- an absolute expiry and retention deadline;
- a byte budget; and
- an opaque approval/policy receipt.

Source IDs and field names are validated and canonicalised before the trusted approval verifier evaluates the request. The verifier must bind the full request—not merely acknowledge that the user once consented to an application.

## Release algorithm

1. Validate the request, identifier grammar, uniqueness, selection count, expiry, retention and byte ceiling.
2. Canonicalise source and field ordering.
3. Ask the protected Trust Authority to verify the exact approval receipt.
4. Only after approval, invoke each trusted source adapter with the owner ID and exact allowed-field list.
5. Reject missing fields, extra fields, duplicate fields, classification above the approved ceiling, or bytes above the request/system limit.
6. Hash each returned field and create an ordered capsule claim set.
7. Sign the canonical claims with the Context Vault signing key.
8. Zeroise temporary source buffers and capsule payload buffers when their owning object is dropped.

No source adapter may return more fields than requested. Adapters must authenticate the owner independently, and their field classification must come from trusted source metadata—not agent-supplied labels.

## Signed claims

The signed payload uses schema version 2 and includes signing-key ID, hashed approval reference, capsule/task/owner/agent IDs, purpose, audience ID and audience kind, issue time, expiry, retention deadline, aggregate data class, and each `(source, field, field class, content hash, content)` tuple. The consumer must match the exact `task_id` as well as owner, agent, purpose and audience; matching only the agent and purpose is insufficient.

The consumer verifies the signature against a pinned/rotatable trusted public key and checks the task, owner, agent, purpose, audience ID, audience kind, expiry and retention at the time of use. It must verify the signature again after deserialization and before each access boundary; a previously verified object is not proof that a later operation remains authorised.

## Data release rules

- `PUBLIC`, `PERSONAL` and `SENSITIVE` data can be released only when the exact approval and egress policy permit the recipient.
- `RESTRICTED` data can be released only to a `TrustedLocalService` audience. It is rejected for ordinary local agent workers, enrolled peers and cloud runtimes.
- Derived data inherits the highest source classification unless a separate, auditable declassification process changes it.
- The system maximum capsule payload is 1 MiB in this prototype. A request may choose a smaller ceiling.
- Capsules expire independently of their parent Space. Space persistence must not extend capsule authority.

## Current Rust implementation

`crates/orbi-context-vault` provides:

- exact source/field selection and canonical ordering;
- approval-before-read ordering;
- missing/extra/duplicate-field rejection;
- source-classification ceiling and maximum payload checks;
- Ed25519 signature generation and strict verification;
- owner/task/agent/purpose/audience-kind/time binding (signed schema v2);
- content SHA-256 integrity checks;
- redacted Debug output and zeroising buffers.

## Not yet production complete

The crate uses a host-provided Ed25519 seed for tests and development. It does not yet use an seL4-protected key service, secure element, TPM or hardware-backed key. The approval verifier and source adapters are interfaces; there are no real mail, contacts, photos, files, calendar, microphone or sensor adapters. There is no durable nonce/replay ledger, key rotation protocol, encrypted inter-domain transport, remote attestation integration or retention sweeper. Do not place this prototype in front of untrusted processes as a complete security boundary.


Cloud and peer egress are governed separately by `orbi-policy` and `orbi-resource-fabric`; possession of a valid Context Capsule does not grant the holder permission to execute remotely. The receiving compute audience must independently pass the current placement and consent decision.

## Worker-slot teardown

A capsule page is single-task state. The Vault clears that page when the Trust Authority signals task revocation after the Supervisor stops or completes the worker. The worker's own copy is a separate issue: the Supervisor must not return the slot to service until the platform backend has reconstructed or sanitized the child private address space, stack, heap and saved register state. `microkit_pd_restart` alone is not evidence of that sanitization. See [`IPC_AND_MAILBOX_PROTOCOL.md`](IPC_AND_MAILBOX_PROTOCOL.md) and the `orbi-worker-lifecycle` contract.
