# Milestone 4.4 — Intelligent Orbi Fabric Distribution and Space Mobility

**Status:** Host-reference placement and handoff contracts implemented. No production transport, durable lease authority or physical multi-device demonstration is claimed.

## Non-negotiable product requirements

1. Orbi targets the entire consumer-electronics ecosystem, not mobile devices alone: computers, phones, tablets, TVs, consoles, set-top boxes, home hubs, appliances, smart-home controllers, cameras, audio systems, routers, storage appliances, wearables, automotive infotainment, sensors, printers, peripherals, SBCs and embedded products. Each family must be classified as Full Orbi System, Node Runtime, Device Bridge or unsupported.
2. Orbi Fabric intelligently distributes and moves work among enrolled nodes. Placement considers resource fit, services, accelerators, power, trust, data residency and locality. Spaces continue across nodes without implicitly transferring permissions, secrets or approvals.

## Delivered

- Added `platform/orbi-fabric/orbi_fabric.py` with a deterministic host-reference placement policy for heterogeneous nodes.
- Added node families and participation modes for Full System, Node Runtime and Device Bridge.
- Enforced enrollment, online status, trust epoch, memory, service and accelerator requirements, region/data-domain constraints, data classification and local-only policy.
- Device Bridges are not general compute destinations and cannot receive sensitive/restricted workload placement.
- Added Space checkpoint contracts that intentionally exclude capability grants, approvals, credentials and keys.
- Added two-phase handoff: prepare destination, verify destination receipt, fence source generation, then issue fresh destination-scoped authority.
- Failed receipt/fencing does not issue destination authority; duplicate handoff IDs are rejected.
- Expanded platform device classes and updated the specification, product constitution, hardware strategy and roadmap.

## Validation boundary

The reference implementation uses injected verifier and lease-authority interfaces and an in-memory pending-handoff map. It does not implement authenticated networking, durable distributed consensus, encrypted checkpoint transport, production cryptography, real process migration, or crash-safe two-phase commit. The host tests validate policy behavior only.

## Acceptance

- [x] Whole-electronics ecosystem explicitly in product specification and roadmap.
- [x] Intelligent workload placement across eligible heterogeneous enrolled nodes.
- [x] Local-only and data-residency constraints fail closed.
- [x] Space checkpoint excludes authority material.
- [x] Source fencing precedes fresh destination authority.
- [x] Failure paths do not issue destination authority.
- [ ] Durable, authenticated production lease authority and node transport.
- [ ] Encrypted checkpoint transfer, resumability and crash reconciliation.
- [ ] Real x86_64 to AArch64 Space mobility demonstration.
- [ ] Real integrations across TV, hub, appliance and other vendor ecosystems.

No PR or PR branch is part of this milestone.
