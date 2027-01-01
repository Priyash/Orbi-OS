import hashlib
import tempfile
import unittest
from pathlib import Path

from validate_profile import ProfileError, validate_profile


class HardwareQualificationTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        evidence = self.root / "serial.log"
        evidence.write_bytes(b"ORBI: hardware test evidence\n")
        self.digest = hashlib.sha256(evidence.read_bytes()).hexdigest()
        self.profile = {
            "board_id": "vendor-board-rev-a",
            "board_revision": "A",
            "architecture": "aarch64",
            "firmware_version": "1.0.0",
            "support_tier": "experimental",
            "physical": True,
            "tests": {
                "uefi_firmware_entry": {
                    "status": "pass", "evidence": "serial.log", "sha256": self.digest
                }
            }
        }

    def tearDown(self):
        self.temp.cleanup()

    def test_accepts_physical_experimental_with_hashed_evidence(self):
        self.assertEqual(validate_profile(self.profile, self.root),
                         ["uefi_firmware_entry"])

    def test_rejects_missing_evidence(self):
        self.profile["tests"]["uefi_firmware_entry"]["evidence"] = "missing.log"
        with self.assertRaisesRegex(ProfileError, "not found"):
            validate_profile(self.profile, self.root)

    def test_rejects_tampered_evidence(self):
        (self.root / "serial.log").write_text("tampered", encoding="utf-8")
        with self.assertRaisesRegex(ProfileError, "SHA-256 mismatch"):
            validate_profile(self.profile, self.root)

    def test_rejects_path_traversal(self):
        self.profile["tests"]["uefi_firmware_entry"]["evidence"] = "../outside.log"
        with self.assertRaisesRegex(ProfileError, "stay inside"):
            validate_profile(self.profile, self.root)

    def test_rejects_virtual_supported_claim(self):
        self.profile["physical"] = False
        self.profile["support_tier"] = "supported"
        with self.assertRaisesRegex(ProfileError, "virtual platforms"):
            validate_profile(self.profile, self.root)

    def test_maintained_requires_all_hardware_gates(self):
        self.profile["support_tier"] = "maintained"
        with self.assertRaisesRegex(ProfileError, "missing passing gates"):
            validate_profile(self.profile, self.root)

    def test_supported_requires_boot_and_recovery_baseline(self):
        self.profile["support_tier"] = "supported"
        with self.assertRaisesRegex(ProfileError, "missing baseline gates"):
            validate_profile(self.profile, self.root)

    def test_rejects_failed_gate_even_at_experimental_tier(self):
        self.profile["tests"]["timer_interrupt"] = {"status": "fail"}
        with self.assertRaisesRegex(ProfileError, "timer_interrupt: failed"):
            validate_profile(self.profile, self.root)

    def test_virtual_profile_cannot_claim_physical_gate(self):
        self.profile["physical"] = False
        self.profile["tests"]["uefi_firmware_entry"]["status"] = "not_run"
        self.profile["tests"]["qemu_firmware_entry"] = {
            "status": "pass", "evidence": "serial.log", "sha256": self.digest
        }
        self.assertEqual(validate_profile(self.profile, self.root),
                         ["qemu_firmware_entry"])


if __name__ == "__main__":
    unittest.main()
