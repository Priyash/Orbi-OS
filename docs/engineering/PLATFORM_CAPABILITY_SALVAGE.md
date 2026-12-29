# Orbi OS — Platform Capability Salvage and Integration Strategy

## Principle

Orbi should reuse mature, well-tested capabilities from Linux, Android, iOS, ChromeOS and desktop operating systems where doing so improves compatibility, reliability, accessibility or hardware coverage. Reuse does not mean copying proprietary implementation code, importing an entire OS service manager, or inheriting an incompatible trust model. Prefer upstream projects with compatible licences, stable interfaces, active maintenance and a clear security boundary. Record provenance, licence, version, patch set, threat model and update owner for every adopted component.

Orbi remains a complete OS with its own boot, process, storage, UI, application, security, accessibility, power and update services. Orbi Fabric remains the cross-device intelligence and workload-distribution layer. Neither is optional or subordinate.

## Capability portfolio

| Capability to adopt or adapt | Provenance / candidate | Orbi integration boundary | Priority |
|---|---|---|---|
| Process supervision and service activation | systemd concepts; s6/runit alternatives | Orbi Supervisor owns lifecycle policy; Linux adapter may use cgroups, pidfds and service activation | P0 |
| Resource isolation | Linux namespaces, cgroup v2, seccomp, Landlock | Capability-scoped worker profiles; kernel-specific backend behind Platform Runtime | P0 |
| Device discovery and hotplug | udev/netlink concepts; Android HAL model | Hardware Fabric discovery broker; signed driver manifests and least-privilege driver services | P0 |
| Filesystems and volume management | Linux VFS, ext4, Btrfs, F2FS, dm-verity | Orbi VFS and Storage Service; select filesystem per device role; verified immutable system partition | P0 |
| Graphics and composition | Wayland protocol, DRM/KMS, Mesa, Vulkan | Orbi Surface Manager with compositor backend; avoid X11 as a new default | P1 |
| Audio and media routing | PipeWire, ALSA, GStreamer | Orbi Audio/Media Fabric with per-session permissions and route continuity | P1 |
| Networking | NetworkManager, wpa_supplicant, iwd, nftables | Orbi Connectivity Service; policy-controlled egress, peer discovery and Fabric transport | P0 |
| Bluetooth and nearby device support | BlueZ | Orbi Peripheral Service; device identity and capability grants separate from pairing | P1 |
| IPC and service discovery | D-Bus concepts, Binder concepts, Unix sockets, shared memory | Versioned Orbi IPC; credentialled endpoints, explicit schemas, bounded messages | P0 |
| App packaging and isolation | Flatpak, Android APK model, OCI concepts | Signed Orbi package format, content-addressed store, capability manifest, rollback-safe install | P1 |
| Compatibility | Waydroid/Android guest concepts, Wine/Proton, containers | Optional isolated compatibility domains; no direct access to Orbi Trust Authority | P2 |
| Accessibility | Android Accessibility APIs, Apple accessibility patterns, AT-SPI | OS-wide semantic tree, screen reader, switch access, captions, magnification, reduced motion | P0 |
| Privacy and permission controls | Android runtime permissions, iOS privacy indicators | Orbi Trust Center; purpose-bound grants, indicators, history, revoke and temporary access | P0 |
| Backup and restore | Android backup, Apple migration, filesystem snapshots | Encrypted user-controlled backup; selective restore; no authority or secret transfer by default | P1 |
| Updates and recovery | A/B OTA, OSTree, RAUC, Mender, dm-verity | Signed manifests, measured boot integration, anti-rollback, staged rollout, recovery slot | P0 |
| Power and thermal policy | Linux power-profiles-daemon, Android Doze/App Standby | Orbi Power Fabric; workload priority, thermal budgets, device-role-specific policy | P0 |
| Observability and diagnostics | journald, auditd, perf, eBPF | Privacy-filtered event ledger, bounded telemetry, user-visible diagnostics; eBPF only on Linux backend with verifier and policy gates | P1 |
| Local AI acceleration | Vulkan compute, OpenCL, NNAPI, Core ML, vendor NPU SDKs | Orbi Inference Runtime provider ABI; signed model/driver metadata, explicit data locality | P1 |
| Printing, scanning and peripherals | CUPS, SANE, IPP | Peripheral service adapters and sandboxed protocol handlers | P2 |
| Input and device policy | libinput, evdev, Android input stack | Unified Orbi Input Service; focus, gestures, remapping, accessibility and secure attention | P1 |
| Desktop/session facilities | logind concepts, portals, XDG desktop portals | Orbi Session Service and app portals; broker access to files, screen capture, camera, audio | P1 |


## Concrete salvage decisions and integration contracts

The portfolio above is now an implementation backlog with explicit Orbi owners. The following extraction decisions are the reference direction:

| Source pattern | What Orbi extracts | Orbi-owned integration | Security/portability constraint |
|---|---|---|---|
| Linux driver model + udev/netlink | Stable device identity, discovery events, hotplug lifecycle | Hardware Fabric Device Discovery and Driver Admission | A bus event never authorizes a driver; signed manifest, signer trust, driver allowlist and capability allowlist required |
| Linux cgroup v2 + namespaces + seccomp + Landlock | Hierarchical resource budgets and process isolation primitives | Orbi Worker Supervisor and Resource Fabric adapters | Backend-specific; fail closed when required control is unavailable; no Linux primitive becomes universal ABI |
| Linux VFS + ext4/Btrfs/F2FS | Filesystem abstraction, snapshots, journaling and integrity options | Orbi VFS and Storage Service | User-space path checks are not a substitute for kernel-enforced mount/descriptor isolation |
| systemd service lifecycle | Dependency ordering, restart policy, watchdogs, activation and scoped resource controls | Orbi Service Manager | Do not import PID 1 or unit-file semantics as Orbi's public API; use native policy and adapters |
| Android HAL and modular services | Stable hardware/service boundary and replaceable vendor implementation | Platform Runtime + Hardware Fabric | Vendor HALs run behind authenticated IPC; never trust a HAL response as authorization |
| Android Keystore / KeyMint | Non-exportable key handles and policy-constrained cryptographic operations | Orbi Keystore provider ABI | Key bytes never cross the provider boundary; hardware-backed status is reported, not inferred |
| Android runtime permission model | Runtime prompts and operation-level authorization | Orbi Trust Center | Grants bind principal, capability, purpose, resource, expiry and revocation epoch |
| iOS privacy indicators and Data Protection | Visible sensor use, data-class protection and keys isolated from general OS memory | Orbi Trust Center + encrypted Storage | Platform-specific secure hardware is optional; no false claim of equivalent protection on unsupported nodes |
| Wayland + DRM/KMS + Mesa | Compositor protocol, display modesetting and graphics provider separation | Orbi Surface Manager / Graphics Fabric | Compositor owns policy; clients never submit privileged display or input operations directly |
| PipeWire + ALSA | Audio graph, per-stream routing, device hotplug and latency management | Orbi Audio Fabric | Mic/camera/screen capture are purpose-bound, visible and revocable |
| portals / Android intents / macOS sandbox extensions | User-mediated file, screen, camera, clipboard and share access | Orbi Capability Portals | Transfer a scoped handle, not ambient path access or a permanent global permission |
| A/B update systems + dm-verity / OSTree patterns | Immutable system image, staged deployment, health confirmation and rollback | Orbi Update & Recovery Manager | Signed metadata, monotonic anti-rollback state and recovery key lifecycle required |
| eBPF / perf / journald / auditd | Low-overhead telemetry and event correlation | Orbi Diagnostics and Audit Fabric | eBPF only on Linux backend with verifier, bounded maps, signed policy and privacy filtering |
| Android Doze + Linux power profiles | Background scheduling, thermal budgets and wakeup accounting | Orbi Power Fabric | Per-device telemetry and policy; never infer battery or thermal sensors from device role |
| CUPS / SANE / BlueZ / NetworkManager | Protocol and peripheral adapters | Orbi Peripheral and Connectivity Services | Sandboxed protocol handlers; pairing/discovery does not grant data access |

### Implemented on this branch

- fabric/hardware/device_discovery.py adds a host-reference hotplug admission boundary. It verifies signed device manifests through an injected trust provider, binds the signature to canonical device metadata, rejects unlisted driver packages and capabilities, enforces monotonically increasing event sequences, and preserves explicit removed/quarantined states.
- services/core/system_services.py exposes device_discovery only when a device profile explicitly advertises signed-manifest support; sensitive admission and quarantine operations require explicit grants.
- services/core/core_services.py now checks the exact purpose string at permission-use time. A grant for a camera video call cannot be reused for background recording.

These are reference contracts and tests, not a production USB/PCIe enumerator, driver loader, persistent permission ledger, hardware-backed signature verifier or native OS daemon.

### Additional high-value capabilities to adopt next

1. Crash-safe service manager: dependency graph, restart budgets, watchdog heartbeats, socket activation, health gates and crash-loop quarantine.
2. VFS and mount broker: file descriptor-based access, mount namespaces, immutable system mounts, quotas, snapshots and atomic replacement.
3. Device I/O broker: per-device leases, exclusive/shared modes, hot-unplug cancellation, DMA/IOMMU policy and driver restart.
4. Network policy engine: per-workload egress rules, DNS policy, captive portal state, metered-network awareness, peer discovery and reconnect-safe sessions.
5. Graphics and media graph: compositor isolation, frame pacing, color management, per-app audio graphs, camera pipelines and hardware codec providers.
6. OS portals: explicit user-mediated screen capture, clipboard, file picker, print, camera and audio access using short-lived handles.
7. Observability plane: privacy-filtered structured events, boot timeline, crash reports, trace IDs, resource attribution and exportable support bundles.
8. Compatibility guests: optional Linux/Android guest environments with one-way brokered access to Orbi services, never direct Trust Authority access.

Every implementation must preserve the device participation tiers: Full System, Node Runtime, Device Bridge or Unsupported. A locked television or appliance must not be described as running Orbi merely because a bridge can communicate with it.

## What not to inherit wholesale

- Do not make systemd, D-Bus, Linux namespaces, eBPF or any one Linux interface the cross-platform Orbi ABI. They are Linux backend options, not universal contracts.
- Do not run third-party drivers or arbitrary eBPF programs with unrestricted kernel authority. Prefer user-mode drivers; use kernel modules only where hardware requires them and with signed provenance and a narrow interface.
- Do not let Android compatibility or Linux containers bypass Orbi capability grants, data classification, local-only inference policy or audit.
- Do not copy proprietary Apple, Google or OEM code. Extract product behaviours and public API concepts; reuse code only under verified licence terms.
- Do not assume every appliance can run a full OS. Use Full System, Node Runtime, Device Bridge or Unsupported participation tiers.

## Adoption gates

Every candidate must pass: licence and provenance review; maintenance/security history review; threat-model mapping; ABI and portability assessment; resource/boot impact measurement; fuzzing and regression tests; SBOM inclusion; signed update path; and a rollback plan. Components that cannot meet these gates remain experimental or are excluded.

## Orbi-native services that should own the user experience

1. Orbi Boot and Recovery Manager.
2. Orbi Supervisor and Service Manager.
3. Orbi Process, Memory and Resource Manager.
4. Orbi VFS, Storage and Package Manager.
5. Orbi IPC and Service Discovery.
6. Orbi Surface Manager, Window Manager and compositor.
7. Orbi Input, Accessibility, Audio and Media services.
8. Orbi Connectivity and Peripheral services.
9. Orbi Trust Center, Identity, Permissions and Audit.
10. Orbi Power, Thermal and Background Execution manager.
11. Orbi Update, Backup and Recovery services.
12. Orbi Fabric placement, mobility, discovery and distributed execution.

## First implementation sequence

- P0: process/service lifecycle, namespaces/cgroups/seccomp/Landlock adapter, VFS/storage, networking, device discovery, privacy, accessibility baseline, power and secure updates.
- P1: compositor, audio/media, Bluetooth, packages/portals, backup, diagnostics and inference providers.
- P2: compatibility guests, printing/scanning and long-tail peripherals.

This portfolio is a design and adoption plan. Listing a project does not mean it has been integrated, validated or shipped in Orbi.
