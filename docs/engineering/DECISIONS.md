# Orbi OS — Architecture Decision Log

## ADR-001: Rust-first trusted core

**Decision:** Implement new security-sensitive control-plane services in Rust. Use C/C++ through narrow adapters for established inference runtimes, accelerators, drivers and vendor SDKs.

**Reasoning:** Rust provides memory-safety guarantees and explicit ownership for policy, orchestration, capability and scheduler services. C/C++ remains necessary where platform and inference ecosystems already depend on native interfaces. Avoid rewriting mature hardware/runtime components without a measurable security or product benefit.

## ADR-002: JavaScript is a prototype/presentation technology, not a trusted-core dependency

**Decision:** Keep JavaScript confined to the current React Native/Expo prototype. Do not place policy decisions, secret handling, capability authorization, or trusted scheduler state transitions in JavaScript. Production Android system UI should move toward native platform UI; the iOS companion should use Swift. Shared security-sensitive domain logic remains in Rust behind narrow interfaces.

**Reasoning:** The prototype benefits from fast UI iteration. A production OS integration needs native lifecycle, accessibility, audio, permissions, IPC and platform services. The UI is an untrusted client of the trusted control plane.

## ADR-003: JSON is a serialization/configuration format, not an execution runtime

**Decision:** Use JSON only at explicit data boundaries (development configuration, manifests, IPC payloads where appropriate, and serialized task specs). Validate schemas, versions, size limits and trust provenance. Never treat model-generated JSON as authorization. Prefer typed Rust domain structures internally and signed/validated formats for security-sensitive manifests.

**Reasoning:** JSON is portable and inspectable but has no inherent type safety, authenticity, confidentiality or authorization semantics. Parsing must not grant capabilities.

## ADR-004: Local-first inference with consent-gated cloud routing

**Decision:** AUTO prefers suitable local execution. LOCAL ONLY prohibits cloud egress. CLOUD ALLOWED permits only provider-, purpose-, data-class- and time-bound consent. No implicit fallback.

**Reasoning:** Privacy and predictable data boundaries take precedence over convenience or latency.

## ADR-005: Do not write a new kernel as the first milestone

**Decision:** Validate the product and trusted services on Android/AOSP first. Evaluate Linux/AOSP and seL4 against device support, driver ecosystem, isolation needs and measurable requirements before choosing a long-term kernel strategy.

**Reasoning:** Hardware enablement, updates, recovery and security maintenance are substantial engineering work. A new kernel would delay product validation without proving a user benefit.
