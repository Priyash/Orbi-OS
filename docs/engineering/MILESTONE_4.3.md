# Milestone 4.3 — Orbi Fabric and Universal Platform Runtime

**Status:** Host-reference contracts implemented; production platform adapters and device ports remain open.

## Product objective

Promote Orbi Fabric from a portability strategy into a first-class operating
model across consumer electronics. Orbi must not be scoped as a mobile-only OS.
The Fabric connects supported computers, mobile devices, televisions, home
hubs, smart-home controllers, wearables, routers, edge/embedded systems and
selected appliances through three honest participation modes: Full Orbi System,
Orbi Node Runtime, and Orbi Device Bridge.

## Delivered in this increment

- Updated `SPECIFICATION.md` to baseline 2.7 with Orbi Fabric and Universal
  Platform Runtime as explicit architecture pillars.
- Updated the Product Constitution and Hardware Portability Strategy with
  consumer-electronics coverage, participation modes, trust boundaries and
  realistic hardware compatibility constraints.
- Added `platform/platform-runtime/orbi_platform_runtime.py`:
  - board-neutral platform descriptor and feature negotiation contract;
  - bounded device inventory observations and duplicate identity rejection;
  - challenge-bound platform attestation verification interface;
  - Trust Authority enrollment and revocation interface;
  - device capabilities are withheld before enrollment and removed on revocation;
  - compact Orbi Node Runtime lifecycle;
  - platform adapter contract for time, device services, power and isolated workers.
- Added 12 host tests for discovery, challenge binding, attestation rejection,
  enrollment, inventory limits, capability gating and revocation.
- Updated the roadmap and validation scripts.

## Validation boundary

The Python reference uses fake probe, verifier, authority and device policy in
unit tests. It does not probe real hardware, implement production cryptography,
perform measured boot, load drivers, start privileged workers, or communicate
with a real Trust Authority. The Platform Runtime Protocol is an adapter seam,
not a working Linux/AOSP/UEFI backend.

## Acceptance status

- [x] Orbi Fabric is explicitly named as a core product pillar in the spec.
- [x] Consumer-electronics target scope includes full computers, mobile, TV,
      home hubs, smart-home, wearables, routers, appliances, embedded and edge.
- [x] Full OS, Node Runtime and Device Bridge participation modes distinguished.
- [x] Board-neutral Platform Runtime contracts authored.
- [x] Discovery is separate from authorization; no device capabilities pre-enrollment.
- [x] Challenge-bound attestation interface and Trust Authority enrollment contract.
- [x] Revocation removes advertised device capabilities.
- [x] Host tests cover primary lifecycle and fail-closed cases.
- [ ] Production Linux/UEFI platform adapter and x86_64 bootable image.
- [ ] Native Rust Platform Runtime ABI and authenticated IPC adapter.
- [ ] TPM/TEE-backed attestation and enrollment authority integration.
- [ ] Driver service broker, signed driver lifecycle and hardware inventory probe.
- [ ] Real device bridge SDK and first smart-home/TV/home-hub integration.
- [ ] AArch64 edge node bring-up and RISC-V experimental CI.
- [ ] OTA update, rollback, recovery and security response validation.

## Next engineering sequence

1. Build the x86_64 UEFI/Linux Full-node image and prove boot/recovery in QEMU.
2. Implement native Rust platform adapter traits and stable versioned ABI.
3. Connect device inventory to signed driver-service manifests and Trust Authority.
4. Build a small Orbi Node Runtime image for an AArch64 edge board.
5. Define the Device Bridge SDK and implement one non-safety-critical home-device
   integration as the first cross-vendor Fabric demonstration.
6. Add conformance tests for enrollment, revocation, offline operation, feature
   negotiation, firmware update and capability-safe Space continuity.

No PR or PR branch is part of this milestone.
