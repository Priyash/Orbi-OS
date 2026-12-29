# Validation Report — Milestones 4.6 and 4.7

**Scope:** host-reference protocol, OS capability catalog, regression tests and static repository checks.

## Results
- AgentOS runtime/service: 29 tests.
- Hardware Fabric: 16 tests.
- Platform Runtime: 12 tests.
- Durable Orbi Fabric + placement/handoff: 37 tests.
- Node peer protocol: 11 tests.
- Native OS service catalog: 5 tests.
- Linux supervisor: 7 tests.
- Linux sandbox: 29 tests.
- **Total: 146 unique host tests passed.**
- Structural validation: 285 checks passed.
- Python bytecode compilation: passed.
- Native C launcher warning-as-error compile: passed as part of Linux supervisor tests.

## Bugs found and corrected
1. Checkpoint receiver had not enabled SQLite foreign-key enforcement. Added `PRAGMA foreign_keys=ON` and a regression test.
2. Transfer IDs were newline-delimited in the manifest encoding but allowed newline characters, permitting ambiguous encodings. Restricted identity alphabet and added a regression test.
3. Decrypted chunk output was appended before its individual size was checked, allowing an injected/buggy cipher provider to allocate an oversized result. Validate chunk type/size and aggregate bound before extending the plaintext buffer.
4. Peer frame validation could treat boolean `true` as protocol version 1 and could raise an unhandled `TypeError` for an unhashable message kind. Explicitly reject booleans and validate message-kind type; regression tests added.

## Performance and resource controls
- Peer frames are length-prefixed and capped at 1 MiB; strict parsing rejects duplicate keys and non-finite values.
- Checkpoint ciphertext and plaintext are bounded; chunks are limited to 256 KiB and total checkpoint to 64 MiB.
- Durable state uses SQLite WAL with `synchronous=FULL`; this favours integrity over peak throughput.
- A local CPython microbenchmark on this authoring host processed 20,000 131-byte heartbeat frames at approximately 118,644 encodes/s and 85,821 decodes/s. This is a parser-only microbenchmark, not a target-device or end-to-end network result. Before production, benchmark checkpoint throughput, fsync latency, memory peak, concurrent node sessions and handoff latency on x86_64 and AArch64.

## Production gates still open
- Cargo/Rust compile, tests, fmt and Clippy: unavailable (`cargo`/`rustc` absent).
- QEMU/physical boot and target-kernel validation: unavailable (`qemu-system-x86_64` absent).
- Production mTLS/QUIC, hardware-backed identity/attestation, AEAD provider and key rotation: not integrated.
- Replicated consensus lease authority and network partition fault testing: not implemented.
- Native process/VM checkpoint restore and x86_64-to-AArch64 migration: not implemented.
- Full OS daemons, shell/window manager, package manager, filesystem integration, drivers, telephony and physical TV/appliance bridges: not implemented.
- seL4 Microkit validation, SBOM, penetration test and independent security review: not performed.

These are explicit blockers, not passed gates. The completed work is a tested host-reference foundation and specification expansion, not a production-ready operating system.
