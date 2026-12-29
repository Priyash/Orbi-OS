#!/usr/bin/env python3
"""Conservative structural preflight for the Orbi Microkit SDF draft.

This is NOT a replacement for the official `microkit` tool. It checks the
architecture manifest, notification topology, bounded mailbox mappings and
missing ELF inputs. It deliberately refuses to describe a structural draft as
an SDK/BSP-validated or bootable system.
"""
from __future__ import annotations

import argparse
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

try:
    import tomllib
except ModuleNotFoundError:  # pragma: no cover - depends on host Python
    tomllib = None

ROOT = Path(__file__).resolve().parent
SDF = ROOT / "orbi-reference.sdf.xml"
MANIFEST = ROOT / "topology-plan.toml"
PAGE_SIZE = 4096


def fail(message: str) -> None:
    print(f"ERROR: {message}", file=sys.stderr)
    raise SystemExit(1)


def parse_u64(value: str, label: str) -> int:
    try:
        return int(value, 0)
    except (TypeError, ValueError):
        fail(f"{label} is not a valid integer: {value!r}")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--require-images", action="store_true", help="fail if any referenced ELF is missing")
    args = parser.parse_args()

    if tomllib is None:
        fail("Python 3.11+ is required to validate topology-plan.toml")

    try:
        root = ET.parse(SDF).getroot()
        manifest = tomllib.loads(MANIFEST.read_text(encoding="utf-8"))
    except (ET.ParseError, OSError, tomllib.TOMLDecodeError) as exc:
        fail(f"cannot parse SDF or topology manifest: {exc}")

    if root.tag != "system":
        fail("SDF root element must be <system>")
    if manifest.get("framework") != "seL4 Microkit":
        fail("topology manifest framework must be 'seL4 Microkit'")
    if manifest.get("worker_pool_slots") != 4:
        fail("this reference topology expects exactly four static worker slots")

    domains: dict[str, ET.Element] = {}
    parents: dict[str, str | None] = {}
    image_paths: list[Path] = []

    def walk_domains(parent: ET.Element, parent_name: str | None = None) -> None:
        for pd in parent.findall("protection_domain"):
            name = pd.get("name", "").strip()
            if not name or name in domains:
                fail(f"protection-domain name is empty or duplicated: {name!r}")
            domains[name] = pd
            parents[name] = parent_name
            walk_domains(pd, name)

    walk_domains(root)
    for name, pd in domains.items():
        try:
            priority = int(pd.get("priority", "0"))
            stack_size = int(pd.get("stack_size", "8192"))
        except ValueError:
            fail(f"priority or stack_size is not an integer for {name}")
        if not 0 <= priority <= 254:
            fail(f"priority out of range for {name}: {priority}")
        if not (4096 <= stack_size <= 16 * 1024 * 1024) or stack_size % 4096:
            fail(f"stack_size must be 4KiB-aligned and between 4KiB and 16MiB: {name}")
        images = pd.findall("program_image")
        if len(images) != 1:
            fail(f"{name} must contain exactly one <program_image>")
        image_path = images[0].get("path", "").strip()
        if not image_path:
            fail(f"{name} has an empty program image path")
        image_paths.append((ROOT / image_path).resolve())
        unexpected = [child.tag for child in pd if child.tag not in {
            "program_image", "map", "irq", "setvar", "protection_domain",
            "virtual_machine", "ioport", "cspace",
        }]
        if unexpected:
            fail(f"unsupported direct child under {name}: {unexpected}")

    if not domains:
        fail("no protection domains declared")

    expected_domains = {entry["id"] for entry in manifest.get("domains", [])}
    if set(domains) != expected_domains:
        fail(f"SDF/manifest protection-domain mismatch: SDF-only={sorted(set(domains)-expected_domains)}, manifest-only={sorted(expected_domains-set(domains))}")

    expected_parent = {entry["id"]: entry.get("parent") for entry in manifest.get("domains", [])}
    child_ids: dict[str, set[int]] = {}
    for name, pd in domains.items():
        actual_parent = parents[name]
        if actual_parent != expected_parent.get(name):
            fail(f"protection-domain parent mismatch for {name}: SDF={actual_parent!r}, manifest={expected_parent.get(name)!r}")
        if actual_parent is not None:
            child_id = parse_u64(pd.get("id", "-1"), f"child id for {name}")
            if not 0 <= child_id < 256:
                fail(f"nested protection-domain id out of range for {name}: {child_id}")
            ids = child_ids.setdefault(actual_parent, set())
            if child_id in ids:
                fail(f"duplicate child protection-domain id {child_id} under {actual_parent}")
            ids.add(child_id)
        elif pd.get("id") is not None:
            fail(f"top-level protection domain {name} must not declare a child id")

    if parents.get("worker_slot_0") != "agent_supervisor" or any(
        parents.get(f"worker_slot_{index}") != "agent_supervisor" for index in range(4)
    ):
        fail("all worker slots must be child protection domains of agent_supervisor")

    # Validate notifications and require an exact one-to-one topology match.
    channel_count = 0
    seen_ids: set[tuple[str, int]] = set()
    observed_pairs: list[tuple[str, str]] = []
    observed_notify: dict[tuple[str, str], dict[str, bool]] = {}
    for channel in root.findall("channel"):
        ends = channel.findall("end")
        if len(ends) != 2:
            fail("each <channel> must contain exactly two <end> elements")
        endpoint_names: list[str] = []
        for end in ends:
            pd_name = end.get("pd", "").strip()
            if pd_name not in domains:
                fail(f"channel references unknown protection domain: {pd_name!r}")
            endpoint_names.append(pd_name)
            notify_value = end.get("notify", "true").lower()
            if notify_value not in {"true", "false"}:
                fail(f"invalid notify value for {pd_name}: {notify_value!r}")
            channel_id = parse_u64(end.get("id", "-1"), f"channel id for {pd_name}")
            if not 0 <= channel_id < 63:
                fail(f"channel id out of range for {pd_name}: {channel_id}")
            key = (pd_name, channel_id)
            if key in seen_ids:
                fail(f"channel id reused in protection domain: {key}")
            seen_ids.add(key)
        if endpoint_names[0] == endpoint_names[1]:
            fail("channel endpoints must belong to different protection domains")
        pair = tuple(sorted(endpoint_names))
        observed_pairs.append(pair)
        observed_notify[pair] = {
            end.get("pd", ""): end.get("notify", "true").lower() == "true"
            for end in ends
        }
        channel_count += 1

    expected_pairs = [tuple(sorted((entry["from"], entry["to"]))) for entry in manifest.get("channels", [])]
    if sorted(observed_pairs) != sorted(expected_pairs):
        fail("SDF notification channels do not match topology-plan.toml")
    if "clock_service" not in domains:
        fail("clock_service protection domain is required for durable deadlines")
    if tuple(sorted(("clock_service", "agent_supervisor"))) not in observed_pairs:
        fail("clock_service must have a notification channel to agent_supervisor")
    if tuple(sorted(("trust_authority", "agent_supervisor"))) not in observed_pairs:
        fail("trust_authority must have a bidirectional revocation/admission channel to agent_supervisor")
    if tuple(sorted(("trust_authority", "context_vault"))) not in observed_pairs:
        fail("trust_authority must have a channel to context_vault for capsule grant/revocation decisions")
    if tuple(sorted(("trust_authority", "network_broker"))) not in observed_pairs:
        fail("trust_authority must have a channel to network_broker for live egress authorization")
    for worker_index in range(4):
        worker_name = f"worker_slot_{worker_index}"
        if tuple(sorted(("agent_supervisor", worker_name))) not in observed_pairs:
            fail(f"agent_supervisor must be able to fence and control {worker_name}")
        if tuple(sorted(("context_vault", worker_name))) not in observed_pairs:
            fail(f"context_vault must have a bounded delivery channel to {worker_name}")
    for entry in manifest.get("channels", []):
        sender, receiver = entry["from"], entry["to"]
        pair = tuple(sorted((sender, receiver)))
        notifications = observed_notify[pair]
        directionality = entry.get("directionality", "duplex")
        if directionality not in {"duplex", "push_only"}:
            fail(f"unsupported channel directionality for {sender}->{receiver}: {directionality}")
        if not notifications.get(sender, False):
            fail(f"channel sender {sender} is not allowed to notify {receiver}")
        expected_receiver_notify = directionality == "duplex"
        if notifications.get(receiver, False) != expected_receiver_notify:
            fail(f"channel {sender}->{receiver} notify direction does not match {directionality} policy")

    # Validate bounded, directional shared-memory mailboxes. Every region is
    # exactly one 4KiB page, mapped read/write by its named sender and read-only
    # by its named receiver. This limits accidental cross-domain mutation.
    regions: dict[str, ET.Element] = {}
    for mr in root.findall("memory_region"):
        name = mr.get("name", "").strip()
        if not name or name in regions:
            fail(f"memory-region name is empty or duplicated: {name!r}")
        size = parse_u64(mr.get("size", "0"), f"size for memory region {name}")
        page_size = parse_u64(mr.get("page_size", str(PAGE_SIZE)), f"page_size for memory region {name}")
        if page_size != PAGE_SIZE or size != PAGE_SIZE:
            fail(f"mailbox {name} must be exactly one explicitly sized 4KiB page")
        regions[name] = mr

    mappings: dict[str, list[tuple[str, int, str]]] = {name: [] for name in regions}
    for pd_name, pd in domains.items():
        used_vaddrs: set[int] = set()
        for mapping in pd.findall("map"):
            mr_name = mapping.get("mr", "").strip()
            if mr_name not in regions:
                fail(f"{pd_name} maps unknown memory region {mr_name!r}")
            vaddr = parse_u64(mapping.get("vaddr", ""), f"mapping vaddr in {pd_name}")
            perms = mapping.get("perms", "rw")
            if vaddr % PAGE_SIZE:
                fail(f"mapping {mr_name} in {pd_name} is not page aligned")
            if perms not in {"r", "rw"}:
                fail(f"mailbox mapping {mr_name} in {pd_name} must be read-only or read/write")
            if vaddr in used_vaddrs:
                fail(f"duplicate mapping virtual address 0x{vaddr:x} in {pd_name}")
            used_vaddrs.add(vaddr)
            mappings[mr_name].append((pd_name, vaddr, perms))

    for name, entries in mappings.items():
        parts = name.removeprefix("mbx_").split("_to_", 1)
        if len(parts) != 2:
            fail(f"mailbox name must encode sender and receiver: {name}")
        sender, receiver = parts
        if len(entries) != 2:
            fail(f"mailbox {name} must be mapped into exactly two protection domains")
        by_pd = {entry[0]: entry[2] for entry in entries}
        if by_pd != {sender: "rw", receiver: "r"}:
            fail(f"mailbox {name} must be writable only by {sender} and read-only by {receiver}: {by_pd}")

    expected_regions: set[str] = set()
    for entry in manifest.get("channels", []):
        sender, receiver = entry["from"], entry["to"]
        expected_regions.add(f"mbx_{sender}_to_{receiver}")
        # Context Vault is intentionally a push-only boundary: workers cannot
        # request additional context by sending back over the same capability.
        if not (sender == "context_vault" and receiver.startswith("worker_slot_")):
            expected_regions.add(f"mbx_{receiver}_to_{sender}")
    if set(regions) != expected_regions:
        fail(f"mailbox manifest mismatch: unexpected={sorted(set(regions)-expected_regions)}, missing={sorted(expected_regions-set(regions))}")

    workers = sorted(name for name in domains if name.startswith("worker_slot_"))
    expected_workers = [f"worker_slot_{index}" for index in range(4)]
    if workers != expected_workers:
        fail(f"expected exactly four static worker slots, found {workers}")

    missing = [str(path) for path in image_paths if not path.is_file()]
    mapping_count = sum(len(entries) for entries in mappings.values())
    print(
        f"SDF structural preflight: PASS ({len(domains)} protection domains, "
        f"{channel_count} notification channels, {len(regions)} directional "
        f"mailboxes / {mapping_count} mappings, {len(workers)} worker slots)"
    )
    if missing:
        print(f"ELF inputs missing: {len(missing)} (expected until service binaries are implemented)")
        if args.require_images:
            fail("one or more ELF program images are missing")
    print("Worker hierarchy: 4 worker child PDs are controlled by agent_supervisor.")
    print("Clock plane: clock_service has a logical event channel; hardware timer IRQ remains BSP-pending.")
    print("NOTE: mailbox vaddrs are provisional; official Microkit validation, linker-map checks, BSP memory map, build and boot are still required.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
