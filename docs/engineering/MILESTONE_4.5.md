# Milestone 4.5 — Durable Distributed Orbi Fabric

**Status:** Host-reference durability and encrypted-checkpoint receiver contracts implemented. Production networking, cryptographic providers and cross-device execution remain open.

## Product requirements carried forward

1. Orbi targets the entire supported consumer-electronics ecosystem, not only mobile hardware.
2. Orbi Fabric intelligently places work and moves Space continuity among eligible enrolled nodes.
3. State may move; credentials, approvals, capability grants and actuator authority never move implicitly.

## Delivered

- Added `platform/orbi-fabric/durable_fabric.py`.
- Added `SQLiteLeaseAuthority` with WAL and `synchronous=FULL`, serialized `BEGIN IMMEDIATE` generation transitions, compare-and-swap source fencing, idempotent fencing retries, durable fenced state, and separately issued destination authority.
- A crash after source fencing but before destination authority issuance leaves the Space fenced. `pending_authority()` exposes recovery work; recovery can re-issue only to the already-recorded destination and generation. This is fail-closed and may temporarily reduce availability.
- Added `ResumableCheckpointReceiver`: authenticated-peer gate on every operation, immutable transfer manifest, bounded chunk count/size/total bytes, ciphertext-only persistence, idempotent identical chunk retries, conflict rejection, restart resume, per-chunk associated-data binding to transfer/Space/generation/index, complete ordered chunk requirement and plaintext SHA-256 verification before completion.
- Cryptography and authenticated transport are injected interfaces. No custom encryption, fake production authentication, or implicit network fallback is included.
- Added regression tests for lease races/recovery, stale generations, authority ordering, peer rejection, interrupted transfer resume, chunk conflicts, size limits, digest mismatch and successful authenticated decryption through a test-only cipher.

## Follow-on hardening in Milestone 4.6
- Enabled SQLite foreign-key enforcement in the checkpoint receiver.
- Restricted transfer IDs to a canonical safe alphabet because manifest encoding is newline-delimited.
- Validate decrypted chunk type and per-chunk size before appending to the bounded aggregate buffer.

## Validation boundary

This is a host reference. Test doubles do not establish production cryptographic assurance. No production QUIC/TLS/mTLS channel, hardware-backed peer identity, AEAD provider, distributed consensus, native worker migration, physical x86_64-to-AArch64 handoff, TV/appliance integration, bootable image, Rust build, or hardware test is claimed. A single SQLite lease authority is a single-writer authority, not a multi-region consensus system.

## Acceptance

- [x] Durable local lease state and generation fencing.
- [x] Stale source generation cannot transfer ownership.
- [x] Destination authority issued only after source fencing.
- [x] Crash recovery can identify fenced Spaces awaiting authority activation.
- [x] Authenticated-peer interface gates transfer operations.
- [x] Ciphertext-only resumable chunk persistence with bounded resource use.
- [x] Transfer manifest and chunk associated data bind identity and generation.
- [x] Finalization requires all chunks and verifies the complete plaintext digest.
- [ ] Production mutual-authenticated node transport and hardware-backed identities.
- [ ] Production AEAD/key rotation and secure checkpoint key lifecycle.
- [ ] Replicated lease authority with quorum/partition semantics and formal failure testing.
- [ ] Real native worker checkpoint/restore and cross-architecture compatibility.
- [ ] Demonstrated x86_64 Full Node to AArch64 Edge Node mobility.
- [ ] Real TV, home hub and appliance Device Bridge integrations.

No PR or PR branch is part of this milestone.
