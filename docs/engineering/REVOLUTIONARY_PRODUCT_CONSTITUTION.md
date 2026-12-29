# Orbi OS — Product Constitution 2.1

## The thesis

Orbi is not another operating system with a chatbot attached. It changes the primitive around which computing is organised.

Traditional personal computing is organised around applications, files and windows. Orbi is organised around **intent, authority, continuity and outcomes**. Applications become optional compatibility packages or specialised capabilities. The native system understands a goal, assembles a task space, obtains only the authority required, chooses an appropriate execution location and returns a usable result.

## What must feel fundamentally different

1. A person begins with an outcome, not an app icon.
2. The system creates a persistent Space around the outcome, not a temporary app session.
3. Work can move across local hardware and trusted nodes without moving blanket permissions.
4. Data access is a short-lived, purpose-bound capability, not a permanent app permission.
5. Agents are visible, inspectable workers with bounded authority—not invisible processes.
6. The interface assembles around the work. It does not force every task into a pre-existing app shell.
7. Trust is part of the interaction. The user can understand what data is used, what action will happen, where compute runs and what requires approval.
8. The system is voice-first but never voice-only; visual, tactile, keyboard and assistive access are first-class.

## What Orbi is not

- Not an Android skin, iOS clone, launcher, chatbot wrapper or dashboard full of model metrics.
- Not an always-listening surveillance agent.
- Not a cloud-dependent shell that silently uploads personal context.
- Not a free-roaming agent framework with broad, persistent credentials.
- Not a promise that a single microkernel automatically solves driver, GPU, modem, safety or application-compatibility problems.

## Agentic OS as a first-class operating model

Orbi is agentic by design, not merely compatible with agents. Agents are
first-class OS principals scheduled by the system and governed by Trust
Authority. A user intent may be decomposed into a bounded dependency graph,
then delegated to specialist agents that can work concurrently where safe.
The system owns admission, scheduling, capability issuance, execution budgets,
interruption, approval, revocation, provenance and recovery.

Agent autonomy is bounded rather than unrestricted:
- Models may propose plans; deterministic validators admit or reject them.
- Every agent has a distinct identity, purpose, parent relationship and
  short-lived capability scope. Children never inherit ambient authority.
- Fan-out, delegation depth, runtime, data classification and resource budgets
  are enforced by the runtime.
- High-impact or non-idempotent actions require exact, expiring human approval.
- Users can pause, cancel or revoke work; uncertain side effects are quarantined
  until reconciled.
- Agents produce inspectable artifacts and provenance inside durable Spaces.

## The native objects

| Object | Meaning | Owner / authority |
|---|---|---|
| Intent | Desired outcome plus constraints | User |
| Space | Durable context and state for an outcome | User |
| Agent | Bounded worker for one task or subtask | Scheduler under delegated authority |
| Capability | Authority to perform a specific operation | Trust Authority; revocable |
| Context Capsule | Purpose-bound subset of user data | Context Vault; expiring |
| Artifact | Result, evidence or output object | User, with provenance |
| Node | Device or compute environment | Enrolled principal / trust domain |
| Skill | Signed, versioned capability package | Publisher, sandboxed by Orbi |

## Experience principles

- Show the next useful decision, not all system internals.
- Present outcomes and artifacts before tool and model details.
- Make agent activity legible but not noisy.
- Use animation to communicate state, continuity and causality—not decoration.
- Make approval screens exact: payload, recipient, data, effect and expiry.
- Provide a coherent workspace that adapts from phone-sized to large-screen and ambient surfaces.

## Non-negotiable trust rules

- The model is never the security principal.
- The planner cannot grant itself authority.
- Untrusted content cannot change policy.
- Revoked authority cannot be restored from a checkpoint.
- Ambiguous writes are quarantined pending reconciliation.
- Cloud egress requires purpose/data/provider/expiry-specific consent.
- The user's personal data is not used to train external models by default.


## The operating model

Orbi is an **outcome environment**, not a collection of applications. The Intent Horizon is a continuously composed view of the user's priorities, active Spaces, pending decisions and completed artifacts. It is not a home screen that launches app containers. A Space is a persistent, migratable execution context: it holds the goal, constraints, work graph, approvals, artifacts and provenance while individual agents and compute nodes may come and go.

### Native experience behaviours

- **Task-shaped surfaces:** Orbi composes the required canvas, document, timeline, map, comparison, media or code workbench from typed artifacts. It does not force a task to open a fixed application.
- **Continuity instead of app history:** moving between devices resumes the Space and its verified artifacts; it does not copy broad permissions or recreate a stack of app sessions.
- **Intent-to-outcome lifecycle:** capture, understand, propose, authorise, execute, verify and preserve continuity are visible phases. The user can edit constraints or interrupt work at each safe boundary.
- **Personal compute fabric:** work may move to an enrolled peer or a cloud provider, but authority and data do not move implicitly. Placement is subordinate to verified grants, classification, region, retention and revocation.
- **Progressive reality:** the simplest intent yields a direct artifact; a complex intent unfolds into a dependency map and bounded agents only when that complexity helps the user.
- **Compatibility as a guest:** legacy applications may run in a contained compatibility environment. They are not the native shell, security principal or data model of Orbi.

### What is revolutionary—and what is not

The differentiator is not merely adding autonomous agents or voice to an existing mobile shell. It is making bounded multi-agent orchestration a native operating-system service while replacing app identity and persistent app permissions with outcome Spaces, short-lived capability authority, user-owned context, cross-device continuity and adaptive task surfaces. A seL4 kernel can strengthen isolation, but the product is only revolutionary if these new primitives shape the entire interaction model and remain usable, accessible and predictable.

## Orbi Fabric: one intelligent environment across electronics

Orbi Fabric is a defining pillar of the product. Orbi is not designed only for
mobile devices or as a phone OS later ported elsewhere. It is a hardware-independent
intelligent operating environment intended to connect the consumer electronics
around a person: desktops, laptops, workstations, phones, tablets, TVs, set-top
boxes, home hubs, smart-home controllers, wearables, routers, edge computers,
embedded products and selected appliances/peripherals where access is permitted.

Every participating product has an honest integration mode: full Orbi system,
lightweight Orbi Node Runtime, or a narrow Orbi Device Bridge over its existing
vendor OS/firmware. These modes must never be conflated. The common Orbi Core ABI,
Trust Fabric, Spaces, agent model and capability semantics remain consistent;
BSPs, boot paths, drivers, firmware and experience surfaces are adapted per device
family. The Fabric is a network of enrolled, policy-governed nodes—not a mechanism
for silently taking over devices or centralising their private data.

The goal is maximum reuse and minimum repeated engineering, not a false promise
that one image runs on every chipset. Locked bootloaders, proprietary firmware,
missing drivers, modem/TV certification, memory limits, safety requirements and
vendor restrictions can make full OS replacement impossible. See
`HARDWARE_PORTABILITY_STRATEGY.md` and `SPECIFICATION.md` for support tiers,
participation modes and bring-up gates.


## Orbi Fabric: one intelligence fabric across consumer electronics

Orbi is designed for the entire consumer-electronics ecosystem, not only mobile
devices. Computers, phones, tablets, televisions, consoles, set-top boxes, home
hubs, smart-home controllers, appliances, cameras, audio systems, routers,
storage appliances, wearables, automotive infotainment, sensors, peripherals
and embedded products must be considered in the platform strategy. A device
participates as a Full Orbi System, Orbi Node Runtime or Orbi Device Bridge;
locked or unsafe platforms may remain unsupported.

The second defining outcome is intelligent distribution and movement. Orbi
Fabric chooses eligible nodes based on resources, accelerators, power, latency,
trust, residency and local-data policy. Spaces can continue across nodes using
verified checkpoints, source-generation fencing and fresh destination-scoped
authority. State continuity never transfers permissions, secrets or approvals.


## Complete operating-system functionality
Orbi must offer the full baseline of expected OS services—notifications, system controls, privacy and permission center, accessibility, multitasking, files, backup/restore, power and thermal management, updates/recovery, app compatibility, networking, peripherals, identity, widgets, voice and automation—adapted to each node role. Feature inspiration from established operating systems is translated into original, interoperable Orbi services.
