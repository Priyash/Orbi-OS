# Milestone 4.6 — Authenticated Orbi Fabric Node Protocol

**Status:** Transport-independent host protocol reference and adversarial tests implemented. This is not a production network transport.

## Delivered
- Versioned, length-prefixed peer frames with a strict 1 MiB upper bound.
- Canonical JSON serialization, duplicate-key rejection, non-finite number rejection and exact field allowlist.
- Explicit message-kind allowlist; no arbitrary command or shell execution message.
- Authenticated peer-session interface, sender/recipient binding and monotonic replay/out-of-order rejection.
- Session teardown resets peer and sequence state.
- Hardened checkpoint receiver: SQLite foreign keys enabled, transfer identifiers constrained to avoid canonical-encoding delimiter injection, and decrypted chunk size checked before extending the aggregate buffer.

## Production boundary
- Real mTLS/QUIC transport, certificate/attestation validation, hardware-backed keys, key rotation, network partition behavior, distributed quorum lease authority and native worker migration remain target integration gates.
- The injected authenticator and test cipher are test contracts, not production cryptography.

## Acceptance
- [x] Bounded and versioned frame codec.
- [x] Strict JSON and duplicate-key rejection.
- [x] Authenticated peer interface and route binding.
- [x] Replay and out-of-order rejection.
- [x] Checkpoint receiver hardening regression tests.
- [ ] Production authenticated transport and hardware identity.
- [ ] Production AEAD and distributed lease consensus.
