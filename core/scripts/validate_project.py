#!/usr/bin/env python3
"""Offline structural validation for the Orbi OS source tree.

This is not a Rust compiler, Microkit validator, security audit or boot test.
It checks repository structure and machine-readable manifests when Cargo is
unavailable in the authoring environment.
"""
from __future__ import annotations

import json
import pathlib
import sys
import tomllib
import xml.etree.ElementTree as ET

ROOT = pathlib.Path(__file__).resolve().parents[1]
errors: list[str] = []
checks = 0


def check(condition: bool, message: str) -> None:
    global checks
    checks += 1
    if not condition:
        errors.append(message)


try:
    cargo = tomllib.loads((ROOT / "Cargo.toml").read_text())
    members = cargo["workspace"]["members"]
    check(len(members) == len(set(members)), "duplicate Cargo workspace member")
    for member in members:
        crate = ROOT / member
        check((crate / "Cargo.toml").is_file(), f"missing manifest: {member}")
        check((crate / "src/lib.rs").is_file() or (crate / "src/main.rs").is_file(),
              f"missing Rust entry point: {member}")
        if not (crate / "Cargo.toml").is_file():
            continue
        manifest = tomllib.loads((crate / "Cargo.toml").read_text())
        for section in ("dependencies", "dev-dependencies", "build-dependencies"):
            for dep_name, dep in manifest.get(section, {}).items():
                if isinstance(dep, dict) and "path" in dep:
                    dep_path = (crate / dep["path"]).resolve()
                    check((dep_path / "Cargo.toml").is_file(),
                          f"broken path dependency {member}:{dep_name} -> {dep_path}")
except Exception as exc:  # noqa: BLE001 - validator reports parse failures
    errors.append(f"Cargo manifest parse failure: {exc}")

for name in ("package.json", "app.json"):
    try:
        json.loads((ROOT.parent / "apps/intent-horizon" / name).read_text())
        checks += 1
    except Exception as exc:  # noqa: BLE001
        errors.append(f"JSON parse failure (apps/intent-horizon/{name}): {exc}")

try:
    ET.parse(ROOT.parent / "platforms/sel4/orbi-reference.sdf.xml")
    checks += 1
except Exception as exc:  # noqa: BLE001
    errors.append(f"seL4 SDF XML parse failure: {exc}")

required_crates = {"orbi-capability", "orbi-trust-runtime", "orbi-execution", "orbi-keystore", "orbi-trust-client", "orbi-supervisor", "orbi-agent-runtime"}
check(required_crates.issubset({pathlib.Path(item).name for item in members}),
      "missing security/execution milestone crate")
supervisor = (ROOT / "crates/orbi-supervisor/src/lib.rs").read_text()
for phrase in ("WorkerSupervisor", "WorkerLease", "DuplicateTask", "PoolExhausted",
               "RegistryUnavailable", "slot.quarantine()", "sender_epoch",
               "concurrent_dispatch_never_assigns_one_slot_twice"):
    check(phrase in supervisor, f"native supervisor contract missing: {phrase}")
execution = (ROOT / "crates/orbi-execution/src/lib.rs").read_text()
for phrase in ("CapabilityBroker", "SqliteCapabilityAuthority", "validate_relative_path",
               "ExecutableKind", "AuthorizationUnavailable", "NetworkAccess::Denied"):
    check(phrase in execution, f"execution harness contract missing: {phrase}")
keystore = (ROOT / "crates/orbi-keystore/src/lib.rs").read_text()
for phrase in ("OpaqueKeyHandle", "PlatformKeyStore", "domain_message", "KeyPurpose", "revoke"):
    check(phrase in keystore, f"platform key contract missing: {phrase}")

linux_sandbox = ROOT.parent / "platforms/linux/sandbox/orbi_sandbox_runner.py"
helper = ROOT.parent / "platforms/linux/sandbox/worker_helper.py"
tests = ROOT.parent / "platforms/linux/sandbox/test_sandbox.py"
bootstrap = ROOT.parent / "platforms/linux/sandbox/worker_init.py"
for path in (linux_sandbox, helper, tests, bootstrap):
    check(path.is_file(), f"missing Linux sandbox component: {path}")
if linux_sandbox.is_file():
    runner_text = linux_sandbox.read_text()
    for phrase in ("--unshare-all", "--die-with-parent", "--cap-drop", "refusing unsandboxed execution",
                   "RLIMIT_CPU", "RLIMIT_AS", "RLIMIT_NPROC", "worker_init.py",
                   "WorkerCgroup", "--cgroup-root"):
        check(phrase in runner_text, f"Linux sandbox runner missing required control: {phrase}")
trust_client = ROOT / "crates/orbi-trust-client/src/lib.rs"
if trust_client.is_file():
    client_text = trust_client.read_text()
    for phrase in ("TrustAuthorityClient", "SequenceGuard", "AuthorizationDecision", "WrongCorrelation"):
        check(phrase in client_text, f"Trust IPC client missing invariant: {phrase}")

execution_source = ROOT / "crates/orbi-execution/src/lib.rs"
if execution_source.is_file():
    execution_text = execution_source.read_text()
    for phrase in ("Ed25519HarnessProfileVerifier", "canonical_profile_message",
                   "new_signed", "TrustedProfileKeyResolver", "ORBI-EXECUTION-PROFILE-V1"):
        check(phrase in execution_text, f"Signed execution profile invariant missing: {phrase}")

toolchain = ROOT / "rust-toolchain.toml"
if toolchain.is_file():
    check('channel = "stable"' in toolchain.read_text(), "Rust toolchain must track stable")

seccomp = ROOT.parent / "platforms/linux/sandbox/seccomp_policy.py"
cgroup = ROOT.parent / "platforms/linux/sandbox/cgroup_v2.py"
sandbox_tests = ROOT.parent / "platforms/linux/sandbox/test_sandbox.py"
for path in (seccomp, cgroup, sandbox_tests):
    check(path.is_file(), f"missing sandbox security component: {path}")
if bootstrap.is_file():
    bootstrap_text = bootstrap.read_text()
    for phrase in ("PR_SET_NO_NEW_PRIVS", "install_default_deny", "os.execv"):
        check(phrase in bootstrap_text, f"worker bootstrap missing security control: {phrase}")
if seccomp.is_file():
    policy_text = seccomp.read_text()
    for phrase in ("SCMP_ACT_ERRNO", "seccomp_load", "socket", "mount", "ptrace", "bpf"):
        check(phrase in policy_text, f"seccomp policy invariant missing: {phrase}")
if cgroup.is_file():
    cgroup_text = cgroup.read_text()
    for phrase in ("memory.max", "cpu.max", "pids.max", "cgroup.kill"):
        check(phrase in cgroup_text, f"cgroup v2 control missing: {phrase}")

keystore_source = ROOT / "crates/orbi-keystore/src/lib.rs"
if keystore_source.is_file():
    keystore_text = keystore_source.read_text()
    for phrase in ("ExecutionProfile", "public_key", "from_provider", "KeyRevoked"):
        check(phrase in keystore_text, f"platform keystore invariant missing: {phrase}")
devcontainer = ROOT / ".devcontainer/devcontainer.json"
if devcontainer.is_file():
    try:
        json.loads(devcontainer.read_text())
        check(True, "Rust devcontainer JSON parses")
    except json.JSONDecodeError:
        check(False, "Rust devcontainer JSON parses")
check((ROOT / "rust-toolchain.toml").is_file(), "stable Rust toolchain file exists")
check((ROOT / "scripts/ci-local.sh").is_file(), "local Rust CI script exists")


# Agentic runtime invariants: bounded delegation, live authorization, exact approval, leases and quarantine.
agent_runtime = ROOT / "crates/orbi-agent-runtime/src/lib.rs"
check(agent_runtime.is_file(), "missing agent runtime crate")
if agent_runtime.is_file():
    agent_text = agent_runtime.read_text()
    for phrase in ("CapabilityAuthorizer", "ApprovalVerifier", "register_child", "max_children_per_agent",
                   "max_agents", "max_depth", "operation_fingerprint", "generation", "NodeState::Quarantined",
                   "refresh_ready", "agent_capabilities", "fn revoke"):
        check(phrase in agent_text, f"agentic runtime invariant missing: {phrase}")
    check(agent_text.count("#[test]") >= 9, "agent runtime must include at least nine authored unit tests")
    check("node.required_capabilities.iter().any(|required| !scoped.contains(required))" in agent_text,
          "agent runtime must enforce capability scope at claim time")
    check("total_runtime > policy.max_runtime_seconds" in agent_text,
          "agent runtime must enforce aggregate plan runtime budget")

# Linux native supervisor host-adapter invariants (not target-kernel validation).
native_supervisor = ROOT.parent / "platforms/linux/supervisor/native_supervisor.py"
native_tests = ROOT.parent / "platforms/linux/supervisor/test_native_supervisor.py"
native_readme = ROOT.parent / "platforms/linux/supervisor/README.md"
for path in (native_supervisor, native_tests, native_readme):
    check(path.is_file(), f"missing Linux native supervisor component: {path}")
if native_supervisor.is_file():
    native_text = native_supervisor.read_text()
    for phrase in ("pidfd_open", "pidfd_send_signal", "CLONE_INTO_CGROUP",
                   "synchronous=FULL", "quarantined", "preexec_fn",
                   "journal.reserve", "timeout_seconds"):
        check(phrase in native_text, f"Linux native supervisor invariant missing: {phrase}")


# AgentOS host reference: durable orchestration, bounded tool registry and recovery.
agent_host = ROOT.parent / "services/agent-os/reference/orbi_agent_runtime.py"
agent_host_tests = ROOT.parent / "services/agent-os/reference/test_agent_runtime.py"
for path in (agent_host, agent_host_tests):
    check(path.is_file(), f"missing AgentOS runtime component: {path}")
if agent_host.is_file():
    host_text = agent_host.read_text()
    for phrase in ("class AgentOrchestrator", "class AgentJournal", "class ToolRegistry",
                   "verify_chain", "node_quarantined_after_restart", "operation_digest",
                   "Trust Authority denied execution", "cyclic graph", "MAX_NODES"):
        check(phrase in host_text, f"AgentOS runtime invariant missing: {phrase}")
if agent_host_tests.is_file():
    check(agent_host_tests.read_text().count("def test_") >= 10, "AgentOS host runtime needs at least ten tests")


# Native clone3 launcher source and opt-in supervisor integration.
clone3_source = ROOT.parent / "platforms/linux/supervisor/native/orbi-clone3-launcher.c"
clone3_makefile = ROOT.parent / "platforms/linux/supervisor/native/Makefile"
check(clone3_source.is_file(), "missing clone3 native launcher source")
check(clone3_makefile.is_file(), "missing clone3 native launcher build file")
if clone3_source.is_file():
    clone_text = clone3_source.read_text()
    for phrase in ("CLONE_INTO_CGROUP", "CLONE_PIDFD", "SYS_clone3", "SYS_pidfd_send_signal", "PR_SET_PDEATHSIG", "execve"):
        check(phrase in clone_text, f"native clone3 launcher invariant missing: {phrase}")
if native_supervisor.is_file():
    check("native_launcher" in native_supervisor.read_text(), "Linux supervisor native launcher integration missing")


# Milestone 4.2 service boundary and cross-device Hardware Fabric.
agent_service = ROOT.parent / "services/agent-os/reference/orbi_agent_service.py"
agent_service_tests = ROOT.parent / "services/agent-os/reference/test_agent_service.py"
hardware_fabric = ROOT.parent / "fabric/hardware/hardware_fabric.py"
hardware_tests = ROOT.parent / "fabric/hardware/test_hardware_fabric.py"
for path in (agent_service, agent_service_tests, hardware_fabric, hardware_tests):
    check(path.is_file(), f"missing Milestone 4.2 component: {path}")
if agent_service.is_file():
    service_text = agent_service.read_text()
    for phrase in ("class AgentOSService", "AuthenticatedPrincipal", "PrincipalVerifier", "principal_verifier.verify", "agent.intent.create",
                   "agent.execute", "agent.approve", "agent.cancel", "agent.schedule",
                   "plan owner mismatch", "MAX_REQUEST_BYTES"):
        check(phrase in service_text, f"AgentOS service boundary missing: {phrase}")
if hardware_fabric.is_file():
    fabric_text = hardware_fabric.read_text()
    for phrase in ("class HardwareProfile", "class DriverAdmission", "class NodePlacement",
                   "X86_64", "AARCH64", "RISCV64", "secure_boot", "kernel_abi",
                   "trust_enrolled", "device-service:"):
        check(phrase in fabric_text, f"Hardware Fabric invariant missing: {phrase}")
check((ROOT.parent / "docs/engineering/HARDWARE_PORTABILITY_STRATEGY.md").is_file(), "missing hardware portability strategy")
check((ROOT.parent / "docs/engineering/MILESTONE_4.2.md").is_file(), "missing Milestone 4.2 documentation")
profile_template = ROOT.parent / "fabric/hardware/profiles/hardware-profile.template.toml"
check(profile_template.is_file(), "missing hardware profile template")
if profile_template.is_file():
    try:
        tomllib.loads(profile_template.read_text())
        check(True, "hardware profile template TOML parses")
    except Exception:
        check(False, "hardware profile template TOML parses")

# Milestone 4.3: Orbi Fabric and board-neutral Platform/Node Runtime contracts.
platform_runtime = ROOT.parent / "platforms/common/runtime/orbi_platform_runtime.py"
platform_runtime_tests = ROOT.parent / "platforms/common/runtime/test_platform_runtime.py"
for path in (platform_runtime, platform_runtime_tests):
    check(path.is_file(), f"missing Platform Runtime component: {path}")
if platform_runtime.is_file():
    runtime_text = platform_runtime.read_text()
    for phrase in ("class PlatformDescriptor", "class OrbiNodeRuntime", "class PlatformRuntime",
                   "class EnrollmentEvidence", "class EvidenceVerifier", "class EnrollmentAuthority",
                   "attest_and_enroll", "EnrollmentState.ENROLLED", "EnrollmentState.REVOKED",
                   "capabilities_for", "enumerate_devices", "open_device_service"):
        check(phrase in runtime_text, f"Platform Runtime contract missing: {phrase}")
if platform_runtime_tests.is_file():
    check(platform_runtime_tests.read_text().count("def test_") >= 10,
          "Platform Runtime must include at least ten host tests")
specification = ROOT.parent / "docs/product/SPECIFICATION.md"
if specification.is_file():
    spec_text = specification.read_text()
    for phrase in ("Orbi Fabric — the universal device layer", "Universal Platform Runtime",
                   "Orbi Node Runtime", "Orbi Device Bridge", "consumer electronics"):
        check(phrase in spec_text, f"Orbi Fabric specification missing: {phrase}")
check((ROOT.parent / "docs/engineering/MILESTONE_4.3.md").is_file(), "missing Milestone 4.3 documentation")
check((ROOT / "scripts/validate_milestone_4_3.sh").is_file(), "missing Milestone 4.3 validation script")


# Milestone 4.4: cross-electronics placement and authority-safe Space handoff.
fabric_runtime = ROOT.parent / "fabric/runtime/orbi_fabric.py"
fabric_tests = ROOT.parent / "fabric/runtime/test_orbi_fabric.py"
for path in (fabric_runtime, fabric_tests):
    check(path.is_file(), f"missing Orbi Fabric distributed runtime component: {path}")
if fabric_runtime.is_file():
    fabric_text = fabric_runtime.read_text()
    for phrase in ("class FabricPlacement", "class SpaceHandoff", "fence_source_and_advance",
                   "issue_fresh_destination_authority", "local_only", "DEVICE_BRIDGE",
                   "data_domains", "destination_receipt"):
        check(phrase in fabric_text, f"Orbi Fabric distributed invariant missing: {phrase}")
if fabric_tests.is_file():
    check(fabric_tests.read_text().count("def test_") >= 10,
          "Orbi Fabric requires at least ten placement/handoff regression tests")
for phrase in ("consumer electronics", "Orbi Fabric", "Intelligent distribution and Space mobility", "authority is never transferred"):
    check(phrase.lower() in (ROOT.parent / "docs/product/SPECIFICATION.md").read_text().lower(),
          f"specification missing core Fabric requirement: {phrase}")
check((ROOT.parent / "docs/engineering/MILESTONE_4.4.md").is_file(), "missing Milestone 4.4 documentation")


# Milestone 4.5 durable distributed Fabric contracts.
durable_fabric = ROOT.parent / "fabric/runtime/durable_fabric.py"
durable_fabric_tests = ROOT.parent / "fabric/runtime/test_durable_fabric.py"
for path in (durable_fabric, durable_fabric_tests):
    check(path.is_file(), f"missing durable Fabric component: {path}")
if durable_fabric.is_file():
    durable_text = durable_fabric.read_text()
    for phrase in ("class SQLiteLeaseAuthority", "PRAGMA synchronous=FULL", "BEGIN IMMEDIATE",
                   "authority_state='fenced'", "pending_authority", "class ResumableCheckpointReceiver",
                   "class PeerAuthenticator", "class CheckpointCipher", "MAX_CHUNK_BYTES",
                   "MAX_TOTAL_BYTES", "ORBI-FABRIC-CHECKPOINT-V1", "plaintext_sha256",
                   "ciphertext BLOB"):
        check(phrase in durable_text, f"durable Fabric invariant missing: {phrase}")
if durable_fabric_tests.is_file():
    check(durable_fabric_tests.read_text().count("def test_") >= 10,
          "durable Fabric must include at least ten authored tests")
check((ROOT.parent / "docs/engineering/MILESTONE_4.5.md").is_file(), "missing Milestone 4.5 documentation")
check((ROOT.parent / "docs/engineering/VALIDATION_REPORT_4.5.md").is_file(), "missing Milestone 4.5 validation report")


# Signed device discovery: hotplug events cannot inject unsigned drivers or capabilities.
device_discovery = ROOT.parent / "fabric/hardware/device_discovery.py"
device_discovery_tests = ROOT.parent / "fabric/hardware/undefined"
for path in (device_discovery, device_discovery_tests):
    check(path.is_file(), f"missing signed device discovery component: {path}")
if device_discovery.is_file():
    discovery_text = device_discovery.read_text()
    for phrase in ("class DeviceDiscovery", "class ManifestVerifier", "canonical_manifest",
                   "replayed or out-of-order", "allowed_driver_packages", "allowed_capabilities",
                   "DeviceState.QUARANTINED"):
        check(phrase in discovery_text, f"device discovery invariant missing: {phrase}")
if device_discovery_tests.is_file():
    check(device_discovery_tests.read_text().count("def test_") >= 9,
          "device discovery requires six adversarial regression tests")

# Milestone 5.0: kernel image and firmware handoff reference contract.
boot_contract = ROOT.parent / "platforms/common/kernel-boot/boot_contract.py"
boot_contract_tests = ROOT.parent / "platforms/common/kernel-boot/test_boot_contract.py"
for path in (boot_contract, boot_contract_tests):
    check(path.is_file(), f"missing kernel boot contract component: {path}")
if boot_contract.is_file():
    boot_text = boot_contract.read_text()
    for phrase in ("class KernelImage", "class BootHandoff", "MAX_MEMORY_RANGES",
                   "memory_map_key", "MemoryKind.USABLE", "digest mismatch",
                   "physical address width"):
        check(phrase in boot_text, f"kernel boot contract invariant missing: {phrase}")
if boot_contract_tests.is_file():
    check(boot_contract_tests.read_text().count("def test_") >= 10,
          "kernel boot contract requires at least ten regression tests")
platform_runtime_rust = ROOT / "crates/orbi-platform-runtime/src/lib.rs"
check(platform_runtime_rust.is_file(), "missing native platform runtime")
if platform_runtime_rust.is_file():
    native_boot_text = platform_runtime_rust.read_text()
    for phrase in ("pub struct KernelHandoff", "pub enum MemoryKind", "MAX_BOOT_MEMORY_REGIONS",
                   "pub fn sha256", "verify_kernel_image", "kernel_handoff_rejects_overlapping_and_unsorted_regions",
                   "sha256_matches_standard_vectors", "pub struct ServiceRegistry",
                   "pub enum ServiceState", "required_services_ready",
                   "service_registry_enforces_capacity_identity_and_unique_names"):


        check(phrase in native_boot_text, f"native kernel handoff invariant missing: {phrase}")
    check(native_boot_text.count("#[test]") >= 22,
          "native platform runtime requires at least twenty-two regression tests")
memory_allocator = ROOT / "crates/orbi-platform-runtime/src/memory.rs"
check(memory_allocator.is_file(), "missing native physical page allocator")
if memory_allocator.is_file():
    memory_text = memory_allocator.read_text()
    for phrase in ("pub struct PageAllocator", "from_memory_map", "pub fn reserve",
                   "pub fn allocate_page", "pub fn release_page",
                   "only_aligned_usable_ram_enters_the_allocator",
                   "reserve_splits_a_range_without_releasing_reserved_pages",
                   "contiguous_allocation_returns_exact_page_run"):
        check(phrase in memory_text, f"physical page allocator invariant missing: {phrase}")
    check(memory_text.count("#[test]") >= 5,
          "physical page allocator requires at least five regression tests")
check((ROOT.parent / "docs/engineering/MILESTONE_5.0.md").is_file(), "missing Milestone 5.0 documentation")

# Milestone 4.6/4.7 host-reference invariants.
node_protocol = ROOT.parent / "fabric/runtime/node_protocol.py"
os_services = ROOT.parent / "services/core/system_services.py"
for path in (node_protocol, os_services):
    check(path.is_file(), f"missing OS/Fabric reference component: {path}")
if node_protocol.is_file():
    protocol_text = node_protocol.read_text()
    for phrase in ("MAX_FRAME_BYTES", "object_pairs_hook", "verify_session", "replayed or out-of-order", "ALLOWED_KINDS"):
        check(phrase in protocol_text, f"peer protocol invariant missing: {phrase}")
if os_services.is_file():
    services_text = os_services.read_text()
    for phrase in ("privacy_dashboard", "permission_manager", "accessibility", "multitasking", "backup_restore", "update_recovery", "device_continuity", "background_execution"):
        check(phrase in services_text, f"native OS capability missing: {phrase}")

print(f"Orbi structural validation: PASS ({checks} checks)")
print("Scope: manifests, path dependencies, JSON, XML and selected contract invariants only.")
print("Not covered: Rust compilation/tests, formatting, Clippy, seL4 validation, sandbox or hardware tests.")


# UEFI bootstrap smoke-test runner.
check((ROOT.parent / "platforms/x86_64/uefi/scripts/qemu_boot_smoke.sh").is_file(), "missing QEMU/OVMF UEFI smoke test")

# Native x86_64 kernel handoff support modules are part of the compiled workspace crate.
platform_runtime_root = ROOT / "crates/orbi-platform-runtime/src"
for module in ("boot_security.rs", "gdt.rs", "interrupts.rs", "kernel.rs", "memory.rs", "paging.rs", "services.rs"):
    check((platform_runtime_root / module).is_file(), f"missing native platform runtime module: {module}")
if (platform_runtime_root / "lib.rs").is_file():
    runtime_lib = (platform_runtime_root / "lib.rs").read_text()
    for module in ("pub mod boot_security;", "pub mod gdt;", "pub mod interrupts;", "pub mod kernel;", "pub mod memory;", "pub mod paging;", "pub mod services;"):
        check(module in runtime_lib, f"native platform runtime module is not compiled: {module}")
    for phrase in ("pub struct KernelHandoff", "pub fn sha256", "pub struct SystemServiceRegistry",
                   "kernel_entry", "MAX_BOOT_MEMORY_REGIONS"):
        check(phrase in runtime_lib, f"native platform runtime invariant missing: {phrase}")
