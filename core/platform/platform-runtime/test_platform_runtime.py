import unittest
from dataclasses import replace

from orbi_platform_runtime import (
    DeviceCapability, DeviceClass, DeviceObservation, EnrollmentEvidence,
    EnrollmentState, OrbiNodeRuntime, PlatformDescriptor, PlatformError,
    RuntimeFeature,
)


class Probe:
    def __init__(self):
        self.descriptor = PlatformDescriptor(
            "living-room-hub", "aarch64", "linux", "linux-6", "bsp-hub-v1",
            DeviceClass.HOME_HUB,
            frozenset({RuntimeFeature.PROCESS_ISOLATION, RuntimeFeature.DEVICE_BROKER,
                       RuntimeFeature.SECURE_STORAGE, RuntimeFeature.TRUSTED_TIME}),
            4096, 65536, "a" * 32)
        self.devices = (DeviceObservation("zigbee-radio-1", "radio", "zigbee",
                                           "vendor-1", "product-1", "fw-1"),)
        self.evidence = None

    def platform_descriptor(self): return self.descriptor
    def enumerate_devices(self): return self.devices
    def enrollment_evidence(self, nonce):
        return self.evidence or EnrollmentEvidence("node-1", self.descriptor.platform_id,
                                                   nonce, self.descriptor.firmware_measurement,
                                                   "test-issuer", b"test-signature")


class Verifier:
    def verify(self, evidence, expected_nonce, descriptor):
        return (evidence.nonce == expected_nonce and
                evidence.measurement == descriptor.firmware_measurement and
                evidence.signature == b"test-signature")


class Authority:
    def __init__(self): self.enrolled = []; self.revoked = []
    def enroll(self, evidence, descriptor): self.enrolled.append(evidence.node_id); return True
    def revoke(self, node_id, reason): self.revoked.append((node_id, reason))


class Policy:
    def capabilities_for(self, observation):
        return (DeviceCapability(observation.device_id, "device:zigbee",
                                 ("read", "commission"), "ordinary"),)


class PlatformRuntimeTests(unittest.TestCase):
    def setUp(self):
        self.probe = Probe(); self.authority = Authority()
        self.runtime = OrbiNodeRuntime(self.probe, Verifier(), self.authority, Policy())

    def test_discovery_does_not_grant_device_capabilities(self):
        snapshot = self.runtime.discover()
        self.assertEqual(snapshot.enrollment_state, EnrollmentState.DISCOVERED)
        self.assertEqual(snapshot.capabilities, ())

    def test_enrollment_requires_discovery(self):
        with self.assertRaises(PlatformError): self.runtime.attest_and_enroll("a" * 32)

    def test_invalid_challenge_rejected(self):
        self.runtime.discover()
        with self.assertRaises(PlatformError): self.runtime.attest_and_enroll("not-a-nonce")

    def test_verified_enrollment_exposes_brokered_capabilities(self):
        self.runtime.discover()
        snapshot = self.runtime.attest_and_enroll("a" * 32)
        self.assertEqual(snapshot.enrollment_state, EnrollmentState.ENROLLED)
        self.assertEqual(snapshot.capabilities[0].operations, ("read", "commission"))

    def test_tampered_attestation_rejected(self):
        self.runtime.discover()
        self.probe.evidence = EnrollmentEvidence("node-1", self.probe.descriptor.platform_id,
            "b" * 32, self.probe.descriptor.firmware_measurement, "test-issuer", b"bad")
        with self.assertRaises(PlatformError): self.runtime.attest_and_enroll("a" * 32)

    def test_platform_mismatch_rejected(self):
        self.runtime.discover()
        self.probe.evidence = EnrollmentEvidence("node-1", "other-platform", "a" * 32,
            self.probe.descriptor.firmware_measurement, "test-issuer", b"test-signature")
        with self.assertRaises(PlatformError): self.runtime.attest_and_enroll("a" * 32)

    def test_duplicate_devices_rejected(self):
        self.probe.devices = (self.probe.devices[0], self.probe.devices[0])
        with self.assertRaises(PlatformError): self.runtime.discover()

    def test_inventory_limit_enforced(self):
        self.probe.devices = tuple(replace(self.probe.devices[0], device_id=f"dev-{i}")
                                   for i in range(513))
        with self.assertRaises(PlatformError): self.runtime.discover()

    def test_revocation_removes_advertised_capabilities(self):
        self.runtime.discover(); self.runtime.attest_and_enroll("a" * 32)
        snapshot = self.runtime.revoke("owner requested removal")
        self.assertEqual(snapshot.enrollment_state, EnrollmentState.REVOKED)
        self.assertEqual(snapshot.capabilities, ())
        self.assertEqual(self.authority.revoked, [("node-1", "owner requested removal")])

    def test_revocation_requires_enrollment(self):
        self.runtime.discover()
        with self.assertRaises(PlatformError): self.runtime.revoke("remove")

    def test_descriptor_requires_features(self):
        bad = replace(self.probe.descriptor, features=frozenset())
        with self.assertRaises(PlatformError): bad.validate()

    def test_descriptor_rejects_understated_resources(self):
        bad = replace(self.probe.descriptor, memory_mb=1)
        with self.assertRaises(PlatformError): bad.validate()


if __name__ == "__main__": unittest.main()
