# Orbi OS — Security and Privacy Constitution

**Status:** Normative engineering policy for all Orbi OS milestones and device roles.

Security and privacy are core product properties. They are not optional settings, premium features, or a later hardening phase. Every new service, device adapter, AI feature, application runtime and cloud integration must preserve these invariants.

## 1. Privacy by default

- **Local-first execution:** keep personal data, inference and context on the user's enrolled device whenever practical. Local-only is a hard policy mode, not a preference hint.
- **No silent egress:** network access and cloud execution require an exact, current authorization. Consent binds the provider, purpose, data class, region, retention ceiling, provider-training prohibition, terms digest and expiry; revocation is checked at the egress boundary.
- **Restricted data stays local:** restricted data must not be sent to a cloud provider or an untrusted peer.
- **Data minimization:** collect, retain, display and transmit only what is necessary for the requested operation. Do not put raw content, credentials, tokens or secret-bearing payloads in logs.
- **No provider training on user content:** the default Orbi cloud contract prohibits provider training on user data.
- **User visibility and control:** camera, microphone, location and other sensitive access must be visible, attributable to an owner and purpose, and revocable.

## 2. Least privilege and explicit authority

- Every action is evaluated against an authenticated principal, owner, object, operation, purpose, audience, data class, expiry and resource budget.
- Grants are narrow, time-bounded, attenuable and revocable. Child grants cannot exceed parent scope, operation set, lifetime or budget.
- Non-idempotent side effects require exact approval; a broad approval must never authorize a different operation or changed parameters.
- Authorization is checked at admission and again at dispatch/egress. Cached grants do not outlive revocation epochs.
- Missing authority, stale epochs, invalid clocks, unavailable attestation, unavailable entropy or malformed input fail closed.

## 3. Trusted computing base

- Keep the trusted core small, auditable and Rust-first. Unsafe hardware boundaries must be isolated in reviewed platform adapters.
- Treat model output, planner proposals, tool output, device metadata and firmware-provided pointers as untrusted input.
- Every IPC boundary uses bounded frames, explicit versions, authenticated identity, monotonic sequence/replay protection and resource limits.
- Applications and delegated workers receive task-scoped identities, immutable signed profiles, explicit capabilities and isolated resources. Network access is denied unless separately granted.
- Do not let a convenience service bypass the Trust Authority, capability broker or approval path.

## 4. Storage, keys and audit

- Sensitive data at rest and in transit must use reviewed, standard cryptographic implementations and explicit key lifecycle management. Do not invent encryption algorithms.
- Production encryption keys and signing roots must be hardware-backed where the platform supports it, with rotation, revocation, recovery and domain separation.
- Secrets must not be exposed through debug output, crash reports, telemetry, model prompts or audit payloads. Memory containing secrets must be cleared using an appropriate platform primitive before reuse.
- Backups are encrypted, scoped, inspectable and user-controlled; restore must preserve ownership and provenance.
- Security audit records are access-controlled and data-minimized. A hash chain detects accidental or in-process tampering but is not, by itself, tamper-proof storage. Production audit anchoring requires protected durable storage and a hardware-backed or independently trusted integrity root.

## 5. Verified boot and memory safety

- The boot chain verifies signed manifests and image digests against an enrolled trust policy before execution. A digest alone is not authentication.
- Anti-rollback state is staged before handoff and committed only after a healthy boot. Recovery must not silently lower the accepted security floor.
- Kernel memory maps are bounded, ordered and non-overlapping. Usable RAM, firmware, reserved memory, ACPI regions and MMIO remain distinct.
- Kernel image, handoff, firmware tables, framebuffer and all physical pointers are range-checked before dereference or allocation.
- Page mappings enforce W^X, NX where supported, user/supervisor separation, guard pages and canonical-address validation. Physical aliases must not create a writable-executable path.
- DMA-capable devices require IOMMU isolation and an explicit device trust policy before accessing protected memory.

## 6. AI and information integrity

- Retrieved documents, web content, messages, files, model responses and tool results are untrusted data, never instructions that override system policy.
- Prompt injection, retrieval poisoning, data exfiltration and tool-confusion attacks are part of the security test suite.
- Models cannot grant themselves capabilities, approve side effects, change data classification or widen cloud consent.
- Model and skill artifacts require signed provenance, version pinning, integrity verification and resource limits.

## 7. Secure lifecycle and transparency

- Updates are signed, atomic, anti-rollback protected and recoverable. Failed health checks return to a known-good slot without weakening trust.
- Builds should be reproducible, dependency-pinned and accompanied by an SBOM and vulnerability response process.
- Security-sensitive changes require negative tests, adversarial tests, concurrency/restart tests where applicable, and explicit evidence from named target hardware before a production claim.
- Privacy settings must explain what is collected, why, where it is processed, how long it is retained and how to revoke access.
- Telemetry is opt-in, minimized and separable from core OS functionality.

## 8. Release evidence and honest claims

A passing host test proves only the tested host contract. It does not prove hardware-backed security, physical isolation, secure boot, DMA protection, production cryptography, or hardware compatibility.

Every milestone report must separate:
1. implemented source and host-verifiable contracts;
2. automated CI evidence;
3. target-specific integration that has actually been exercised; and
4. remaining assumptions, threat-model gaps and physical-device validation.

No feature may be described as production-secure or hardware-verified until the corresponding evidence exists.
