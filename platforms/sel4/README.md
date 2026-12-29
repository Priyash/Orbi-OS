# Orbi OS seL4 Reference Platform (engineering track)

This directory is the starting point for the seL4-backed OS reference build. It is not yet a bootable seL4 image.

## Current decision

- Kernel: seL4.
- Initial SDK/framework: official seL4 Microkit 2.4.0 candidate for the static reference system; verify the archive signature and record its SHA-256 before pinning.
- First hardware candidate: Raspberry Pi 5B 2GB (AArch64), platform identifier `rpi5b_2gb`; confirm exact board revision, boot firmware and BSP before locking the target.
- Trusted services: Rust-first, with narrow C/C++/assembly platform adapters.
- Initial agent execution: fixed, pre-created worker-domain pool. No fake claim of unbounded dynamic process creation.
- Dynamic-domain future: evaluate direct seL4 APIs only after a separate object-capability and resource-reclamation design review.

## Domain topology

See [`../../docs/SEL4_REFERENCE_PLATFORM.md`](../../docs/SEL4_REFERENCE_PLATFORM.md) and [`../../docs/ORBI_OS_ARCHITECTURE_2.1.md`](../../docs/ORBI_OS_ARCHITECTURE_2.1.md).

The official Microkit 2.4.0 manual describes the SDF as XML with `system` root and `protection_domain`, `memory_region`, `channel` and optional `domains` elements. Its supported-platform list includes Raspberry Pi 5B (`rpi5b_2gb`) for AArch64. Verification is configuration-specific and does not extend automatically to Orbi user services, drivers, firmware or DMA devices.

## Microkit system-description draft

`orbi-reference.sdf.xml` is a structural SDF draft using the official Microkit XML concepts: 12 protection domains (including four static worker child domains nested under `agent_supervisor`), 21 notification channels, 38 directional 4KiB mailbox regions and 76 read/write or read-only mappings. `sdf_preflight.py` cross-checks the SDF against `topology-plan.toml`, validates channel IDs, priority/stack bounds and confirms one-writer/read-only-receiver mailboxes:

```bash
python3 platform/sel4/sdf_preflight.py
```

This script is an Orbi-specific preflight, **not** the official Microkit validator. All 12 referenced ELF program images are intentionally absent. Mailbox virtual addresses are provisional and must be checked against final ELF linker maps. A `clock_service` domain provides monotonic time, deadlines and scheduled wakeups. Microkit has no built-in timer or sleep API, so its board timer IRQ remains unassigned until the exact BSP is pinned. The four worker slots are nested under `agent_supervisor` so that its future Microkit fault handler can control their lifecycle. Microkit stop/restart controls execution but is not treated as memory sanitization: the supervisor must use a lower-level reset backend to reconstruct private worker state before reuse. The `orbi-worker-lifecycle` host contract quarantines the slot if any reset stage fails. The draft does not yet define device IRQs, physical device mappings, the Pi 5 memory map, a board boot chain or a final scheduling configuration. Microkit must validate the SDF against the pinned SDK/BSP after real service binaries and memory layout are available. See [`../../docs/IPC_AND_MAILBOX_PROTOCOL.md`](../../docs/IPC_AND_MAILBOX_PROTOCOL.md) for the wire protocol and target implementation requirements.

The first platform build must add:

1. verified SDK signature, pinned seL4 and Microkit revisions, SDK checksum and build-tool versions;
2. board BSP, boot firmware and linker configuration;
3. static Microkit system description and full memory map;
4. protection-domain and capability-distribution graph;
5. minimal Trust Authority, Context Vault broker and worker-slot demo;
6. IPC contract tests, worker memory-reconstruction backend and fault-injection harness;
7. reproducible bootable image and serial boot log;
8. assurance case and a clear list of assumptions outside the kernel proof.

