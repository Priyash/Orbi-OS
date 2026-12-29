# Validation report — Milestones 4.9 and 5.0

Date: 2026-12-29

## Branch and revision

- Branch: `milestone/4.7-5.0-native-os`
- Validated code commit: `807bef77dc5945d66d554eef14d4f33fbc1e43ed`
- GitHub Actions: [run #52534467850](https://github.com/Priyash/Orbi-OS/actions/runs/52534467850)
- Result: both required jobs passed.

## Milestone 4.9 — Core service contracts

- Owner-scoped notification, privacy grant, window/surface, application lifecycle, accessibility-input, power-budget and scoped-file contracts remain covered by host regression tests.
- The Rust service lifecycle registry retains owner-scoped lookup/transitions, monotonic generations, required-service readiness and optional-service degradation.
- Privacy permissions support multiple independent purposes for one application/capability, exact-purpose authorization, expiry, one-shot grants and revocation of all matching grants.
- A bounded hash-chained privacy access ledger records grant, allow/deny, expiry and revocation events; purpose strings are stored as digests.
- Privacy dashboard and permission manager are gated on declared secure storage. Contradictory feature strings cannot override explicit device capability flags.

## Milestone 5.0 — Native boot and memory contracts

- Domain-separated signed-kernel manifest binds architecture, image bounds, entry offset, rollback index, key identifier and SHA-256 digest.
- Injected signature-verifier and rollback-store interfaces fail closed; rollback is staged before handoff and confirmed only after healthy boot.
- Bounded x86_64 four-level page-table builder validates canonical addresses and physical ranges, requires NX support, enforces W^X including physical aliases, and separates user/supervisor mappings.
- Physical page allocator initialization from a validated handoff reserves kernel image pages before exposing free memory.
- Fixed-size x86_64 IDT descriptor builder validates 256-vector gates, ring-0 GDT selectors, handler addresses, DPL/IST fields, critical exception IST assignments and 10-byte IDTR encoding.
- Existing UEFI map capture, stale-key ExitBootServices retry primitive, handoff validation and SHA-256 tests remain in place.

## CI evidence

Run #52534467850 passed:
- `cargo fmt --all -- --check`
- `cargo test --workspace --locked`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`
- Consolidated host platform, Fabric, service and UEFI regression validation.
- Native helper compilation, UEFI image build/inspection and Intent Horizon manifest checks.

## Remaining native and security gates

- The manifest verifier and rollback store are injected contracts. No production Ed25519 implementation, hardware-rooted key resolver, TPM/secure-element rollback backend or persistent secure counter is wired to the UEFI app.
- The page-table builder and IDT descriptor table are not yet backed by target hardware adapters. CR3 loading, CPU control-register setup, `lidt`, assembly exception stubs, APIC/PIC, timer and scheduler bring-up remain open.
- The UEFI entry point does not yet load a signed kernel, call ExitBootServices in the actual boot path, or transfer control to a separate kernel image.
- Native VFS, compositor, input/audio/network/storage drivers, DMA/IOMMU policy, device daemons and physical device integrations remain open.
- QEMU/OVMF and physical x86_64 hardware boot evidence is not claimed.

The Security and Privacy Constitution is normative for all future work. Host CI is green, but the repository must not be described as a production-secure or bootable general-purpose OS until the target-specific gates above are demonstrated.

No pull request was opened and no merge was performed.
