# Orbi OS — Foundational Architecture and Product Specification
**Version:** 1.5  
**Status:** Architecture baseline / implementation in progress  
**Date:** 28 December 2026

## 1. Product vision

Orbi OS is a voice-first, visually clear, privacy-preserving intelligent computing environment. It combines natural interaction, autonomous agents, adaptive local/cloud model execution and user-controlled system capabilities.

It must feel like one coherent operating environment rather than a chatbot, a collection of AI tools, or a crowded telemetry dashboard.

**Product promise:** Tell Orbi what outcome you want. Orbi chooses permitted intelligence, coordinates work, shows what is happening, and keeps you in control.

## 2. Non-goals and platform truth

- The current React Native project is a UI prototype, not a bootable OS.
- An iOS app cannot replace iOS, its kernel, or run an unrestricted persistent agent daemon.
- An Android app cannot obtain privileged OS-level scheduling or arbitrary device access merely by being called an OS.
- The first practical mobile experience is an app/companion. A future Android/AOSP distribution is the route to system-level integration.
- No autonomous feature may bypass operating-system permissions, user consent or Orbi's policy layer.

## 3. Product pillars

1. **Interaction OS:** voice, touch, keyboard and visual workspace over shared context.
2. **Intelligence Fabric:** local-first and consent-gated cloud inference.
3. **AgentOS:** durable scheduled work, delegation and orchestration.
4. **Privacy Kernel:** identity, data classification, Context Capsules, capability grants and audit.
5. **Execution Kernel:** resource management, sandboxing, process lifecycle, recovery and platform adapters.

## 4. Architecture decision: Rust-first, C/C++ integration

### 4.1 Decision

Use Rust for new trusted Orbi services. Keep C/C++ for mature inference engines, hardware APIs, drivers, vendor libraries and platform integration where it is the appropriate native interface.

### 4.2 Rationale

Rust's ownership model and memory-safety guarantees reduce classes of memory and concurrency defects in the services that enforce privacy and permissions. C/C++ remain necessary because the native inference and device ecosystem is extensive. A wholesale rewrite of mature native components would create risk without a demonstrated benefit.

### 4.3 Language allocation

| Component | Language |
|---|---|
| Shared domain model and policy types | Rust |
| Privacy policy and capability broker | Rust |
| Agent scheduler and orchestration | Rust |
| Adaptive inference routing | Rust |
| Durable task engine | Rust |
| Model/runtime adapters | Rust facade, C/C++ FFI where needed |
| Vendor accelerator integration | C/C++ / platform APIs |
| Android system integration | Rust + C++ + Kotlin boundary |
| iOS companion and audio | Swift + shared Rust core |
| Prototype UX | React Native; reassess for production shell |

### 4.4 Kernel strategy

Do not immediately write a new kernel. Evaluate:
- **AOSP/Linux:** strongest practical first route for hardware, drivers, app compatibility and Android device bring-up.
- **seL4:** high-assurance microkernel research baseline for isolation-critical components; evaluate integration and device ecosystem costs.
- **Rust-for-Linux:** evaluate as it matures for selected kernel components, not as an assumption that all drivers can be rewritten.

A kernel decision is a later evidence-based gate, after user-space services and hardware requirements are understood.

## 5. System architecture

### 5.1 Data/control flow

```text
Voice / Touch / Keyboard / Visual Context
                  |
          Interaction Session
                  |
       Intent + Context Assembler
                  |
       Privacy / Consent Gate
                  |
       Adaptive Inference Router
                  |
        Model Execution Fabric
                  |
        Agent Orchestrator
                  |
      Capability Broker / Tools
                  |
         Result Verification
                  |
       Visual Workspace + Voice
```

### 5.2 Trusted computing base

Keep the trusted control plane small:
- Identity/session manager
- Policy decision point
- Context Capsule manager
- Capability broker
- Scheduler admission controller
- Secret/key manager
- Audit/provenance service

Models, agent plans, retrieved documents, webpages, plugins and tool output are untrusted. Model output is never an authorization token.

### 5.3 Service boundaries

Use versioned, typed local IPC. Each service receives only the operations and data required. Avoid one giant privileged process. Use process isolation and OS sandboxing for model workers and agent runtimes.

## 6. Interaction and UX specification

### 6.1 Design principle

**Quiet surface, powerful depth.** The primary interface should present one obvious next action and a small amount of relevant context. Complexity is progressively disclosed.

### 6.2 Navigation

Four primary destinations:
- **Home:** primary composer, voice affordance, a few suggested intents, current task and small status summary.
- **Agents:** scheduled/active agents, purpose, schedule, access scope and pause/resume.
- **Activity:** understandable task/audit timeline and approvals.
- **Settings:** Intelligence, Privacy, Memory and Security.

Do not put model inventory, token counts, GPU utilization, scheduler queues, raw logs or low-level diagnostics in primary navigation. Place these in an optional developer/diagnostics area later.

### 6.3 Home screen

- One primary intent composer.
- One clearly visible voice control.
- At most three contextual suggested actions.
- A compact "Your space" section with Agents, Intelligence and Privacy status.
- One current-task card only when a task is active.
- No feed, news cards, decorative dashboards or multiple competing hero panels.

### 6.4 Voice

Voice and graphical UI are peer interfaces over the same task/session:
- Clear listening/processing/speaking states.
- Streaming editable transcript.
- Barge-in and cancellation.
- No always-on microphone by default.
- Sensitive content is not spoken aloud automatically in public contexts.
- Voice command does not itself authorize consequential actions.

### 6.5 Agent UX

Agent cards show only:
- Agent purpose/name
- Schedule or trigger
- Current state
- Data access scope
- Pause/resume and details

Advanced controls (budget, model, child delegation, retention) live behind a details screen.

### 6.6 Activity UX

Show trigger, execution route, model/provider, data-source identifiers, capability decisions, tool operations and outcome. Do not expose raw private content in notifications or logs by default.

### 6.7 Visual language

- Dark neutral foundation with one restrained cool accent.
- Typography and spacing carry hierarchy; avoid excessive gradients, glows, badges and animated decoration.
- Use animation only to explain state transitions and provide feedback.
- Meet accessibility contrast, dynamic type, VoiceOver/TalkBack, reduced motion and touch target requirements.
- The Orbi mark should be simple and recognizable at small sizes.

## 7. Voice and multimodal subsystem

Voice pipeline:
1. Platform audio session and explicit microphone permission.
2. Voice activity detection and endpointing.
3. Local speech recognition where suitable.
4. Shared transcript and interaction session.
5. Intent/context assembly.
6. Policy and consent gate.
7. Adaptive inference router.
8. Response generation.
9. Speech synthesis and visual response.
10. Interrupt/barging-in and task cancellation handling.

Speech processing uses the same privacy and cloud-routing policy as language models. No hidden audio retention or training use. Cloud speech processing requires disclosed provider and explicit consent.

## 8. Adaptive Inference Router

### 8.1 Inputs

- Device memory and available memory budget
- CPU/GPU/NPU capability and load
- Model fit, quantization, context window and task capability
- Battery and thermal state
- Connectivity, latency and metered network status
- Task sensitivity and data classification
- User mode and provider consent
- Provider retention/training terms and region where known
- Task cost and latency constraints

### 8.2 Modes

- **AUTO:** use local if suitable; otherwise consider approved cloud only when policy permits.
- **LOCAL ONLY:** no remote egress, even if local execution cannot complete.
- **CLOUD ALLOWED:** approved providers may be used within specific data, purpose and expiry limits. This is not blanket permission.

### 8.3 Routing invariants

1. Local suitable model wins in AUTO.
2. Local-only can never be overridden by a model or service.
3. No matching consent means cloud denied.
4. Consent must match provider, purpose, data class and expiry.
5. No hidden cloud fallback.
6. Derived data inherits source sensitivity unless explicitly declassified.
7. Cloud disclosure includes provider, service, data categories, purpose, retention terms where known and cost.
8. Model output cannot rewrite routing policy.

### 8.4 Split execution

Sensitive retrieval, filtering and redaction may stay local. Only a minimized representation may be sent to an approved cloud model when policy and user consent explicitly allow it.

## 9. AgentOS

### 9.1 Agent definition

Each agent has a stable identity, owner, purpose, version, trust level, memory namespace, capability grants, trigger policy, budgets and retention rules.

### 9.2 Triggers

- One-shot schedule
- Recurring schedule with timezone and missed-run semantics
- Approved event subscription
- Bounded condition evaluation
- Dependency on another task

### 9.3 Lifecycle

`DRAFT → AUTHORIZED → SCHEDULED → READY → RUNNING → COMPLETED`

Other states: `WAITING_FOR_APPROVAL`, `PAUSED`, `CANCEL_REQUESTED`, `CANCELLED`, `FAILED`, `EXPIRED`, `REVOKED`, `QUARANTINED`.

### 9.4 Admission

`authorized && capabilities_valid && budget_available && quota_available && data_policy_satisfied && executor_trusted`.

### 9.5 Delegation

Child agents receive a strict subset of parent authority, separate memory, lower/equal budgets, bounded depth and fan-out. Delegation cannot bypass approvals or create new privileges.

### 9.6 Reliability

Use durable task state, leases, checkpoints, idempotency keys, event deduplication and reconciliation. Never blindly retry non-idempotent side effects after ambiguous timeouts. Revalidate all permissions on resume.

## 10. Privacy and security

### 10.1 Data classes

- Public
- Personal
- Sensitive
- Restricted

Derived data retains source sensitivity by default.

### 10.2 Context Capsules

Each run gets a purpose-bound, time-limited capsule listing allowed sources, fields, data class, expiry, retention deadline and egress policy. Agents cannot enumerate the entire user data store.

### 10.3 Capability tiers

- Observe public/synthetic data
- Scoped read
- Prepare drafts/proposals
- Reversible write with rollback
- Consequential actions require exact per-action approval

### 10.4 Defaults

- Local-first
- No ambient access
- No global agent memory
- No network for model workers by default
- No cloud fallback without consent
- No training use of private user data
- Sensitive notification previews hidden
- Inspectable, exportable and deletable agent memory
- Minimized audit records and secret redaction

## 11. Rust workspace implementation baseline

Workspace crates:
- `orbi-types`: shared domain types
- `orbi-policy`: deterministic cloud consent evaluation
- `orbi-scheduler`: task state machine and fail-closed admission
- `orbi-inference-router`: local-first route selection with explicit cloud consent

The current source includes unit tests for:
- No cloud without explicit consent
- Local-only cannot be overridden by cloud consent
- Purpose/data-class mismatch denied
- Local model preferred in AUTO
- No silent cloud fallback
- Cloud provider consent match
- Scheduler cannot skip authorization
- Admission fails closed
- Revocation transition

These are foundational policy tests, not proof of production security. They require compilation and execution on a Rust-enabled CI runner.

## 12. Platform implementation

### Android
- Begin as app/companion.
- WorkManager for deferrable persistent work; eligible foreground service for user-noticeable ongoing work.
- Native audio and model adapter.
- AOSP system integration only after device strategy and security model are established.
- Future system scheduler can provide stronger lifecycle control than an ordinary app.

### iOS
- Swift-native shell, audio and permissions.
- Shared Rust core behind narrow FFI.
- BGTaskScheduler for opportunistic background tasks; timing is OS-controlled.
- No unrestricted always-on agent daemon or replacement OS claim.

## 13. Quality and verification gates

### Correctness
- State-machine transition tests
- Property tests for scheduler/retry/deduplication
- Fuzzing for IPC and capsule parsing
- Database migration and crash recovery tests

### Privacy/security
- Prompt injection and data exfiltration tests
- Cloud egress policy tests
- Capability attenuation and revocation races
- Memory namespace isolation
- Secret/log redaction
- Threat-model and external review

### Performance
- Local inference latency and quality
- RAM, GPU/NPU utilization
- Battery and thermal impact
- Voice end-of-speech-to-response latency
- Task recovery time
- Cloud bytes and cost

### UX
- Time to first useful action
- Voice task completion and interruption success
- Permission comprehension
- Error recovery and accessibility
- Home-screen visual density and navigation clarity

## 14. Delivery status and next gates

### Built in current source package
- Restrained React Native UI with Home, Agents, Activity and Settings.
- Rust workspace scaffold.
- Deterministic policy, scheduler and inference routing modules.
- Unit tests authored.
- CI workflow for Rust formatting, tests and Clippy.
- Architecture and security documentation.

### Not yet built or verified
- Rust compilation/test execution (no Rust toolchain in authoring environment).
- Android/iOS native build and simulator verification.
- Actual voice capture, ASR, TTS and barge-in.
- Real local inference, cloud adapters or hardware discovery.
- Durable database-backed scheduler and platform background jobs.
- Cryptographic capsule signatures, secure key storage and production capability broker.
- AOSP fork, kernel, drivers or bootable OS image.
- Formal verification, external security audit or production readiness.

### Next implementation order
1. Compile and test the Rust workspace in CI; fix all failures.
2. Add SQLite persistence, migrations, leases and idempotent task store.
3. Add signed Context Capsules and capability broker.
4. Add real local model adapter and device capability discovery.
5. Add cloud provider adapter behind egress policy.
6. Implement native voice pipeline on Android and iOS.
7. Implement real platform scheduling and recovery.
8. Begin AOSP system integration after app-layer services are stable.
