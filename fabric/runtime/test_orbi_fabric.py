import unittest
from dataclasses import replace
from orbi_fabric import (
    DataClass, DeviceFamily, FabricError, FabricNode, FabricPlacement,
    HandoffPlan, NodeKind, SpaceCheckpoint, SpaceHandoff, WorkloadRequest,
)

class Verifier:
    def verify_destination_receipt(self, plan, receipt):
        return receipt == b"verified:" + plan.handoff_id.encode()

class Authority:
    def __init__(self): self.fenced=[]; self.issued=[]; self.allow=True
    def fence_source_and_advance(self, space, source, expected, dest, nxt):
        if self.allow: self.fenced.append((space, source, expected, dest, nxt))
        return self.allow
    def issue_fresh_destination_authority(self, space, dest, generation, epoch):
        self.issued.append((space, dest, generation, epoch))

class FabricTests(unittest.TestCase):
    def setUp(self):
        self.desktop = FabricNode("desktop", NodeKind.FULL_SYSTEM, DeviceFamily.DESKTOP,
            "x86_64", True, True, 3, 16384, frozenset({"npu"}),
            frozenset({"llm", "display", "storage"}), frozenset({"home"}),
            frozenset({"personal-vault"}), "mains")
        self.edge = FabricNode("hub", NodeKind.NODE_RUNTIME, DeviceFamily.HOME_HUB,
            "aarch64", True, True, 2, 2048, frozenset(),
            frozenset({"automation", "zigbee"}), frozenset({"home"}),
            frozenset({"home-state"}), "mains")
        self.request = WorkloadRequest("summarize", 1024, frozenset({"llm"}),
            frozenset({"npu"}), DataClass.PERSONAL, frozenset({"home"}),
            frozenset({"personal-vault"}), True, False, False, 2)
        self.checkpoint = SpaceCheckpoint("space-1", "desktop", 4, 17, "a"*64,
            DataClass.PERSONAL, frozenset({"personal-vault"}))

    def test_place_workload_on_compatible_enrolled_node(self):
        self.assertEqual(FabricPlacement.rank((self.edge, self.desktop), self.request), (self.desktop,))

    def test_unenrolled_node_never_eligible(self):
        self.assertFalse(FabricPlacement.eligible(replace(self.desktop, enrolled=False), self.request))

    def test_no_accidental_cloud_or_bridge_placement(self):
        bridge = replace(self.desktop, node_id="bridge", kind=NodeKind.DEVICE_BRIDGE)
        self.assertFalse(FabricPlacement.eligible(bridge, self.request))

    def test_sensitive_data_requires_full_system(self):
        req = replace(self.request, data_class=DataClass.SENSITIVE, local_only=True)
        self.assertFalse(FabricPlacement.eligible(self.edge, req))

    def test_restricted_data_cannot_be_remote(self):
        with self.assertRaises(FabricError):
            replace(self.request, data_class=DataClass.RESTRICTED, local_only=False).validate()

    def test_prepare_does_not_transfer_authority(self):
        auth=Authority(); handoff=SpaceHandoff(Verifier(), auth)
        plan=handoff.prepare("move-1", self.checkpoint, self.desktop, self.request)
        self.assertEqual(plan.next_generation, 5)
        self.assertEqual(auth.fenced, []); self.assertEqual(auth.issued, [])

    def test_commit_fences_source_then_reissues_destination_authority(self):
        auth=Authority(); handoff=SpaceHandoff(Verifier(), auth)
        handoff.prepare("move-1", self.checkpoint, self.desktop, self.request)
        handoff.commit("move-1", b"verified:move-1")
        self.assertEqual(auth.fenced, [("space-1", "desktop", 4, "desktop", 5)])
        self.assertEqual(auth.issued, [("space-1", "desktop", 5, 3)])

    def test_bad_receipt_does_not_fence_source(self):
        auth=Authority(); handoff=SpaceHandoff(Verifier(), auth)
        handoff.prepare("move-1", self.checkpoint, self.desktop, self.request)
        with self.assertRaises(FabricError): handoff.commit("move-1", b"bad")
        self.assertEqual(auth.fenced, [])

    def test_fencing_failure_does_not_issue_destination_authority(self):
        auth=Authority(); auth.allow=False; handoff=SpaceHandoff(Verifier(), auth)
        handoff.prepare("move-1", self.checkpoint, self.desktop, self.request)
        with self.assertRaises(FabricError): handoff.commit("move-1", b"verified:move-1")
        self.assertEqual(auth.issued, [])

    def test_residency_mismatch_rejects_handoff(self):
        auth=Authority(); handoff=SpaceHandoff(Verifier(), auth)
        wrong=replace(self.desktop, local_data_domains=frozenset({"other"}))
        with self.assertRaises(FabricError): handoff.prepare("move-1", self.checkpoint, wrong, self.request)

    def test_checkpoint_cannot_be_replayed_with_same_handoff_id(self):
        auth=Authority(); handoff=SpaceHandoff(Verifier(), auth)
        handoff.prepare("move-1", self.checkpoint, self.desktop, self.request)
        with self.assertRaises(FabricError): handoff.prepare("move-1", self.checkpoint, self.desktop, self.request)

    def test_abort_discards_pending_handoff(self):
        auth=Authority(); handoff=SpaceHandoff(Verifier(), auth)
        handoff.prepare("move-1", self.checkpoint, self.desktop, self.request)
        handoff.abort("move-1")
        with self.assertRaises(FabricError): handoff.commit("move-1", b"verified:move-1")

if __name__ == "__main__": unittest.main()
