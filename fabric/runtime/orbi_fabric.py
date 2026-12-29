"""Orbi Fabric distributed placement and Space handoff reference contracts.

Host-reference policy only: transport, cryptographic receipts, durable leases,
checkpoint encryption and process migration must be supplied by production
platform/Trust Authority adapters. A checkpoint never carries capabilities.
"""
from __future__ import annotations
from dataclasses import dataclass
from enum import Enum
from typing import Protocol
import re

_ID = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._:-]{0,127}$")
_DIGEST = re.compile(r"^[0-9a-f]{64}$")


class FabricError(ValueError):
    pass


class NodeKind(str, Enum):
    FULL_SYSTEM = "full_system"
    NODE_RUNTIME = "node_runtime"
    DEVICE_BRIDGE = "device_bridge"


class DeviceFamily(str, Enum):
    DESKTOP = "desktop"
    LAPTOP = "laptop"
    PHONE = "phone"
    TABLET = "tablet"
    TELEVISION = "television"
    SET_TOP_BOX = "set_top_box"
    HOME_HUB = "home_hub"
    SMART_APPLIANCE = "smart_appliance"
    WEARABLE = "wearable"
    ROUTER = "router"
    CAMERA = "camera"
    AUDIO = "audio"
    AUTOMOTIVE_INFOTAINMENT = "automotive_infotainment"
    EDGE_COMPUTER = "edge_computer"
    SBC = "single_board_computer"
    PERIPHERAL = "peripheral"
    OTHER_EMBEDDED = "other_embedded"


class DataClass(str, Enum):
    PUBLIC = "public"
    PERSONAL = "personal"
    SENSITIVE = "sensitive"
    RESTRICTED = "restricted"


@dataclass(frozen=True)
class FabricNode:
    node_id: str
    kind: NodeKind
    family: DeviceFamily
    architecture: str
    enrolled: bool
    online: bool
    trust_epoch: int
    free_memory_mb: int
    accelerators: frozenset[str]
    services: frozenset[str]
    regions: frozenset[str]
    local_data_domains: frozenset[str]
    power_budget: str = "normal"  # constrained | normal | mains

    def validate(self) -> None:
        if not _ID.fullmatch(self.node_id) or not _ID.fullmatch(self.architecture):
            raise FabricError("invalid node identity or architecture")
        if self.trust_epoch < 0 or self.free_memory_mb < 0:
            raise FabricError("invalid node resource or trust epoch")
        if self.power_budget not in {"constrained", "normal", "mains"}:
            raise FabricError("invalid power budget")
        if self.kind == NodeKind.DEVICE_BRIDGE and self.services and self.free_memory_mb < 0:
            raise FabricError("invalid bridge descriptor")


@dataclass(frozen=True)
class WorkloadRequest:
    workload_id: str
    required_memory_mb: int
    required_services: frozenset[str]
    required_accelerators: frozenset[str] = frozenset()
    data_class: DataClass = DataClass.PERSONAL
    allowed_regions: frozenset[str] = frozenset()
    required_data_domains: frozenset[str] = frozenset()
    local_only: bool = True
    allow_node_runtime: bool = True
    allow_device_bridge: bool = False
    min_trust_epoch: int = 0

    def validate(self) -> None:
        if not _ID.fullmatch(self.workload_id) or self.required_memory_mb < 0:
            raise FabricError("invalid workload identity or memory requirement")
        if self.min_trust_epoch < 0:
            raise FabricError("invalid trust epoch requirement")
        if self.data_class == DataClass.RESTRICTED and not self.local_only:
            raise FabricError("restricted data cannot be remotely placed")
        if self.allow_device_bridge and self.data_class in {DataClass.SENSITIVE, DataClass.RESTRICTED}:
            raise FabricError("sensitive workloads cannot execute through a device bridge")


class FabricPlacement:
    """Policy-only placement; remote/cloud consent is never inferred from reachability."""
    @staticmethod
    def eligible(node: FabricNode, request: WorkloadRequest) -> bool:
        try:
            node.validate(); request.validate()
        except FabricError:
            return False
        if not node.enrolled or not node.online or node.trust_epoch < request.min_trust_epoch:
            return False
        if node.free_memory_mb < request.required_memory_mb:
            return False
        if not request.required_services.issubset(node.services):
            return False
        if not request.required_accelerators.issubset(node.accelerators):
            return False
        if request.required_data_domains and not request.required_data_domains.issubset(node.local_data_domains):
            return False
        if request.allowed_regions and not (request.allowed_regions & node.regions):
            return False
        if request.local_only and node.kind == NodeKind.DEVICE_BRIDGE:
            return False
        if node.kind == NodeKind.NODE_RUNTIME and not request.allow_node_runtime:
            return False
        if node.kind == NodeKind.DEVICE_BRIDGE and not request.allow_device_bridge:
            return False
        if request.data_class in {DataClass.SENSITIVE, DataClass.RESTRICTED} and node.kind != NodeKind.FULL_SYSTEM:
            return False
        return True

    @classmethod
    def rank(cls, nodes: tuple[FabricNode, ...], request: WorkloadRequest) -> tuple[FabricNode, ...]:
        candidates = [n for n in nodes if cls.eligible(n, request)]
        # Prefer a local full system, then a node runtime; avoid bridge execution.
        priority = {NodeKind.FULL_SYSTEM: 0, NodeKind.NODE_RUNTIME: 1, NodeKind.DEVICE_BRIDGE: 2}
        candidates.sort(key=lambda n: (priority[n.kind], n.power_budget == "constrained",
                                       n.free_memory_mb, n.node_id))
        return tuple(candidates)


@dataclass(frozen=True)
class SpaceCheckpoint:
    space_id: str
    source_node_id: str
    source_generation: int
    sequence: int
    state_digest: str
    data_class: DataClass
    data_domains: frozenset[str]
    # Deliberately no capability grants, approvals, credentials or keys.

    def validate(self) -> None:
        if not _ID.fullmatch(self.space_id) or not _ID.fullmatch(self.source_node_id):
            raise FabricError("invalid checkpoint identity")
        if self.source_generation < 1 or self.sequence < 0 or not _DIGEST.fullmatch(self.state_digest):
            raise FabricError("invalid checkpoint generation, sequence or digest")


@dataclass(frozen=True)
class HandoffPlan:
    handoff_id: str
    checkpoint: SpaceCheckpoint
    destination_node_id: str
    destination_trust_epoch: int
    next_generation: int


class HandoffReceiptVerifier(Protocol):
    def verify_destination_receipt(self, plan: HandoffPlan, receipt: bytes) -> bool: ...


class LeaseAuthority(Protocol):
    def fence_source_and_advance(self, space_id: str, source_node_id: str,
                                 expected_generation: int, destination_node_id: str,
                                 next_generation: int) -> bool: ...
    def issue_fresh_destination_authority(self, space_id: str, destination_node_id: str,
                                          generation: int, trust_epoch: int) -> None: ...


class SpaceHandoff:
    """Two-phase continuity handoff. State moves; authority is separately re-issued."""
    def __init__(self, receipt_verifier: HandoffReceiptVerifier, authority: LeaseAuthority):
        self._verifier = receipt_verifier
        self._authority = authority
        self._pending: dict[str, HandoffPlan] = {}

    def prepare(self, handoff_id: str, checkpoint: SpaceCheckpoint,
                destination: FabricNode, request: WorkloadRequest) -> HandoffPlan:
        if not _ID.fullmatch(handoff_id) or handoff_id in self._pending:
            raise FabricError("invalid or duplicate handoff identity")
        checkpoint.validate(); request.validate(); destination.validate()
        if checkpoint.data_class != request.data_class:
            raise FabricError("checkpoint and workload data classifications differ")
        if not checkpoint.data_domains.issubset(destination.local_data_domains):
            raise FabricError("destination cannot satisfy checkpoint data residency")
        if not FabricPlacement.eligible(destination, request):
            raise FabricError("destination is not eligible for this workload")
        plan = HandoffPlan(handoff_id, checkpoint, destination.node_id,
                           destination.trust_epoch, checkpoint.source_generation + 1)
        self._pending[handoff_id] = plan
        return plan

    def commit(self, handoff_id: str, destination_receipt: bytes) -> HandoffPlan:
        plan = self._pending.get(handoff_id)
        if plan is None:
            raise FabricError("unknown handoff")
        if not self._verifier.verify_destination_receipt(plan, destination_receipt):
            raise FabricError("destination checkpoint receipt rejected")
        cp = plan.checkpoint
        # The source is fenced before fresh, destination-scoped authority is issued.
        if not self._authority.fence_source_and_advance(
                cp.space_id, cp.source_node_id, cp.source_generation,
                plan.destination_node_id, plan.next_generation):
            raise FabricError("source lease fencing or generation advance failed")
        self._authority.issue_fresh_destination_authority(
            cp.space_id, plan.destination_node_id, plan.next_generation,
            plan.destination_trust_epoch)
        del self._pending[handoff_id]
        return plan

    def abort(self, handoff_id: str) -> None:
        if handoff_id not in self._pending:
            raise FabricError("unknown handoff")
        del self._pending[handoff_id]
