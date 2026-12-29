import unittest

from device_discovery import (
    DeviceDiscovery, DeviceManifest, DeviceState, DiscoveryError, canonical_manifest,
)


class AcceptVerifier:
    def verify(self, signer_id, message, signature):
        return signer_id == "platform-root" and signature == b"valid"


class DeviceDiscoveryTests(unittest.TestCase):
    def setUp(self):
        self.verifier = AcceptVerifier()
        self.discovery = DeviceDiscovery(
            "node-a", self.verifier, frozenset({"orbi-usb-driver"}),
            frozenset({"audio.capture", "audio.playback", "storage.read"}),
        )
        self.manifest = DeviceManifest(
            "usb-audio-1", "audio", 0x1234, 0x5678, "orbi-usb-driver",
            ("audio.capture", "audio.playback"), "platform-root", b"valid",
        )

    def test_accepts_signed_allowlisted_device_and_records_generation(self):
        record = self.discovery.observe(1, self.manifest)
        self.assertEqual(record.state, DeviceState.PRESENT)
        self.assertEqual(record.node_id, "node-a")
        self.assertEqual(record.generation, 1)

    def test_signature_covers_all_security_relevant_fields(self):
        changed = DeviceManifest(
            self.manifest.device_id, self.manifest.hardware_class, self.manifest.vendor_id,
            self.manifest.product_id, self.manifest.driver_package,
            ("storage.read",), self.manifest.signer_id, self.manifest.signature,
        )
        self.assertNotEqual(canonical_manifest(self.manifest), canonical_manifest(changed))

    def test_rejects_bad_signature_and_unknown_driver(self):
        bad = DeviceManifest(
            "usb-audio-1", "audio", 1, 2, "orbi-usb-driver",
            ("audio.capture",), "untrusted", b"bad",
        )
        with self.assertRaisesRegex(DiscoveryError, "signature"):
            self.discovery.observe(1, bad)
        bad_driver = DeviceManifest(
            "usb-audio-1", "audio", 1, 2, "unlisted",
            ("audio.capture",), "platform-root", b"valid",
        )
        with self.assertRaisesRegex(DiscoveryError, "fields"):
            self.discovery.observe(1, bad_driver)

    def test_rejects_unapproved_capabilities_and_duplicate_capabilities(self):
        bad = DeviceManifest(
            "usb-audio-1", "audio", 1, 2, "orbi-usb-driver",
            ("kernel.root",), "platform-root", b"valid",
        )
        with self.assertRaisesRegex(DiscoveryError, "allowlisted"):
            self.discovery.observe(1, bad)
        duplicate = DeviceManifest(
            "usb-audio-1", "audio", 1, 2, "orbi-usb-driver",
            ("audio.capture", "audio.capture"), "platform-root", b"valid",
        )
        with self.assertRaisesRegex(DiscoveryError, "duplicate"):
            self.discovery.observe(1, duplicate)

    def test_rejects_replayed_events(self):
        self.discovery.observe(5, self.manifest)
        with self.assertRaisesRegex(DiscoveryError, "replayed"):
            self.discovery.remove(5, "usb-audio-1")

    def test_remove_and_quarantine_are_explicit_states(self):
        self.discovery.observe(1, self.manifest)
        removed = self.discovery.remove(2, "usb-audio-1")
        self.assertEqual(removed.state, DeviceState.REMOVED)
        quarantined = self.discovery.quarantine("usb-audio-1")
        self.assertEqual(quarantined.state, DeviceState.QUARANTINED)


    def test_quarantined_device_cannot_be_re_admitted(self):
        self.discovery.observe(1, self.manifest)
        self.discovery.quarantine("usb-audio-1")
        with self.assertRaisesRegex(DiscoveryError, "quarantined"):
            self.discovery.observe(2, self.manifest)

    def test_malformed_types_fail_closed(self):
        malformed = DeviceManifest(
            "usb-audio-1", "audio", True, 2, "orbi-usb-driver",
            ("audio.capture",), "platform-root", b"valid",
        )
        with self.assertRaisesRegex(DiscoveryError, "fields"):
            self.discovery.observe(1, malformed)

    def test_verifier_exception_fails_closed(self):
        class BrokenVerifier:
            def verify(self, signer_id, message, signature):
                raise RuntimeError("keystore offline")
        discovery = DeviceDiscovery(
            "node-a", BrokenVerifier(), frozenset({"orbi-usb-driver"}),
            frozenset({"audio.capture", "audio.playback", "storage.read"}),
        )
        with self.assertRaisesRegex(DiscoveryError, "unavailable"):
            discovery.observe(1, self.manifest)

if __name__ == "__main__":
    unittest.main()
