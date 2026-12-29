# Orbi Trust Runtime — Increment 2.7

## Revocation is a protocol, not a boolean

A grant being marked revoked in an application database is not sufficient. A worker may already possess derived kernel capabilities and may already have sensitive bytes in private memory. Orbi therefore uses this ordered protocol:

1. Persist a revocation intent before any side effect.
2. Deny the grant in the application-level capability ledger so no new broker authorization can race with revocation.
3. Snapshot the affected worker/task/generation inventory.
4. Revoke the kernel capability derivation tree rooted at the grant.
5. Fence each affected worker and wait for the supervisor to confirm that exact generation stopped.
6. Quarantine any worker that does not acknowledge stop, or if the worker inventory is ambiguous.
7. Persist complete/incomplete outcome.
8. Rebuild private memory and restart only through the separate worker lifecycle protocol.

The kernel capability revoke removes derived authority; it does not erase data already copied into a worker's RAM. Worker fencing and private address-space reconstruction remain separate required steps.

## Restart recovery

Every pending or incomplete revocation is replayed before worker admission. The whole worker pool is quarantined first. Replaying the kernel revoke must be idempotent. The journal record is finalized only after the affected worker inventory is known and every worker confirms stopped. A recovered worker remains quarantined until `orbi-worker-lifecycle` has rebuilt its private address space from a clean verified image and provisioned a fresh sender epoch.

## seL4 mapping

The production backend must arrange each application grant as a revocable root in the Trust Authority's CSpace and mint only attenuated descendants into worker CSpaces. The platform adapter then uses the seL4 capability derivation tree to revoke those descendants. The exact CNode layout, badge scheme, slot allocator, kernel API version and Microkit integration are target-build artefacts, not implemented by this host crate.

## Context Capsule delivery

An Ed25519 signature proves capsule integrity and issuer identity. It does not prove the approval remains active. `CapsuleVerifier::verify_for_delivery` therefore rechecks the approval/revocation status on every delivery, bound to the hash of the authorization reference, owner, task, audience and current time. `decode_and_verify_for_delivery` applies a strict serialized-size limit before parsing untrusted JSON.

Restricted data is rejected at verification time unless the audience is a `TrustedLocalService`; it is never accepted for an ordinary local agent, enrolled peer or cloud audience.

## Worker memory reconstruction

The lifecycle backend method is explicitly `rebuild_private_address_space_from_clean_image`. The target implementation must revoke old frame capabilities, unmap old writable mappings, discard old stack/heap/register state, scrub or retire old physical frames using a platform-appropriate mechanism, then map fresh memory populated from an immutable verified worker image. Cache maintenance, DMA buffers and accelerator-visible memory require separate target-specific handling. A Microkit PD restart alone is not memory sanitization.

## Current status

The Rust host contracts and test cases are authored. No seL4 CNode adapter, real worker-stop transport, protected persistent store, physical memory scrubber, secure key store, or target image exists yet. The current authoring environment has no Rust toolchain, so Rust compilation and tests remain unverified.
