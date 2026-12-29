"""Board-neutral Platform Runtime and Orbi Node Runtime reference contracts.

This module is a host-testable contract layer. It does not probe hardware,
launch privileged workers, verify cryptographic attestations, or load drivers.
Those operations are injected platform/Trust Authority services in production.
"""
from __future__ import annotations

from dataclasses import dataclass
from enum import Enum
from typing import Protocol
import re

_ID = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._:-]{0,127}$")


class PlatformError(ValueError):
    pass


class DeviceClass(str, Enum):
    COMPUTER = "computer"
    MOBILE = "mobile"
    TELEVISION = "television"
    HOME_HUB = "home_hub"
    APPLIANCE = "appliance"
    WEARABLE = "wearable"
    ROUTER = "router"
    VEHICLE_EDGE = "vehicle_edge"
    INDUSTRIAL_EDGE = "industrial_edge"
    EMBEDDED = "embedded"
    PERIPHERAL = "peripheral"
    SET_TOP_BOX = "set_top_box"
    SMART_HOME_CONTROLLER = "smart_home_controller"
    CAMERA = "camera"
    AUDIO_SYSTEM = "audio_system"
    AUTOMOTIVE_INFOTAINMENT = "automotive_infotainment"
    SENSOR = "sensor"
    SMART_DISPLAY = "smart_display"
    GAME_CONSOLE = "game_console"
    PRINTER = "printer"
    STORAGE_APPLIANCE = "storage_appliance"
    OTHER_EMBEDDED = "other_embedded"


class RuntimeFeature(str, Enum):
    PROCESS_ISOLATION = "process_isolation"
    SECURE_STORAGE = "secure_storage"
    TRUSTED_TIME = "trusted_time"
    DEVICE_BROKER = "device_broker"
    DISPLAY_SURFACE = "display_surface"
    AUDIO_SURFACE = "audio_surface"
    NETWORK = "network"
    ACCELERATOR = "accelerator"
    OTA_RECOVERY = "ota_recovery"


class EnrollmentState(str, Enum):
    DISCOVERED = "discovered"
    ATTESTED = "attested"
    ENROLLED = "enrolled"
    REVOKED = "revoked"


@dataclass(frozen=True)
class PlatformDescriptor:
    platform_id: str
    architecture: str
    kernel_family: str
    kernel_abi: str
    bsp_id: str
    device_class: DeviceClass
    features: frozenset[RuntimeFeature]
    memory_mb: int
    storage_mb: int
    firmware_measurement: str

    def validate(self) -> None:
        for value in (self.platform_id, self.architecture, self.kernel_family,
                      self.kernel_abi, self.bsp_id, self.firmware_measurement):
            if not isinstance(value, str) or not _ID.fullmatch(value):
                raise PlatformError("invalid platform descriptor identity")
        if self.memory_mb < 16 or self.storage_mb < 16:
            raise PlatformError("platform resource declaration below minimum")
        if not self.features:
            raise PlatformError("platform must declare at least one runtime feature")


@dataclass(frozen=True)
class DeviceObservation:
    device_id: str
    subsystem: str
    device_class: str
    vendor_id: str
    product_id: str
    firmware_version: str
    removable: bool = False

    def validate(self) -> None:
        for value in (self.device_id, self.subsystem, self.device_class,
                      self.vendor_id, self.product_id, self.firmware_version):
            if not isinstance(value, str) or not _ID.fullmatch(value):
                raise PlatformError("invalid device observation")


@dataclass(frozen=True)
class DeviceCapability:
    device_id: str
    capability: str
    operations: tuple[str, ...]
    safety_class: str


@dataclass(frozen=True)
class EnrollmentEvidence:
    node_id: str
    platform_id: str
    nonce: str
    measurement: str
    issuer: str
    signature: bytes


class HardwareProbe(Protocol):
    def platform_descriptor(self) -> PlatformDescriptor: ...
    def enumerate_devices(self) -> tuple[DeviceObservation, ...]: ...
    def enrollment_evidence(self, nonce: str) -> EnrollmentEvidence: ...


class EvidenceVerifier(Protocol):
    def verify(self, evidence: EnrollmentEvidence, expected_nonce: str,
               descriptor: PlatformDescriptor) -> bool: ...


class EnrollmentAuthority(Protocol):
    def enroll(self, evidence: EnrollmentEvidence,
               descriptor: PlatformDescriptor) -> bool: ...
    def revoke(self, node_id: str, reason: str) -> None: ...


class DevicePolicy(Protocol):
    def capabilities_for(self, observation: DeviceObservation) -> tuple[DeviceCapability, ...]: ...


@dataclass(frozen=True)
class NodeRuntimeSnapshot:
    descriptor: PlatformDescriptor
    devices: tuple[DeviceObservation, ...]
    capabilities: tuple[DeviceCapability, ...]
    enrollment_state: EnrollmentState


class OrbiNodeRuntime:
    """Minimal node runtime for devices that cannot host the full Orbi shell."""

    def __init__(self, probe: HardwareProbe, verifier: EvidenceVerifier,
                 authority: EnrollmentAuthority, policy: DevicePolicy):
        self._probe = probe
        self._verifier = verifier
        self._authority = authority
        self._policy = policy
        self._descriptor: PlatformDescriptor | None = None
        self._devices: tuple[DeviceObservation, ...] = ()
        self._state = EnrollmentState.DISCOVERED
        self._node_id: str | None = None

    def discover(self) -> NodeRuntimeSnapshot:
        descriptor = self._probe.platform_descriptor()
        descriptor.validate()
        observations = self._probe.enumerate_devices()
        if len(observations) > 512:
            raise PlatformError("device inventory exceeds limit")
        seen: set[str] = set()
        for observation in observations:
            observation.validate()
            if observation.device_id in seen:
                raise PlatformError("duplicate device identity in inventory")
            seen.add(observation.device_id)
        self._descriptor = descriptor
        self._devices = tuple(observations)
        return self.snapshot()

    def attest_and_enroll(self, nonce: str) -> NodeRuntimeSnapshot:
        if self._descriptor is None:
            raise PlatformError("discover platform before enrollment")
        if not isinstance(nonce, str) or not re.fullmatch(r"[0-9a-f]{32,128}", nonce):
            raise PlatformError("invalid enrollment challenge")
        evidence = self._probe.enrollment_evidence(nonce)
        if evidence.nonce != nonce or evidence.platform_id != self._descriptor.platform_id:
            raise PlatformError("enrollment evidence challenge or platform mismatch")
        if not self._verifier.verify(evidence, nonce, self._descriptor):
            raise PlatformError("platform attestation rejected")
        self._state = EnrollmentState.ATTESTED
        if not self._authority.enroll(evidence, self._descriptor):
            raise PlatformError("Trust Authority refused node enrollment")
        self._node_id = evidence.node_id
        self._state = EnrollmentState.ENROLLED
        return self.snapshot()

    def revoke(self, reason: str) -> NodeRuntimeSnapshot:
        if self._state != EnrollmentState.ENROLLED or self._node_id is None:
            raise PlatformError("node is not enrolled")
        if not isinstance(reason, str) or not reason.strip() or len(reason) > 256:
            raise PlatformError("invalid revocation reason")
        self._authority.revoke(self._node_id, reason)
        self._state = EnrollmentState.REVOKED
        return self.snapshot()

    def snapshot(self) -> NodeRuntimeSnapshot:
        if self._descriptor is None:
            raise PlatformError("platform has not been discovered")
        capabilities: list[DeviceCapability] = []
        if self._state == EnrollmentState.ENROLLED:
            for observation in self._devices:
                capabilities.extend(self._policy.capabilities_for(observation))
        return NodeRuntimeSnapshot(self._descriptor, self._devices,
                                   tuple(capabilities), self._state)


class PlatformRuntime(Protocol):
    """OS adapter seam. Concrete Linux/AOSP/UEFI/BSP implementations live elsewhere."""
    def monotonic_time_ns(self) -> int: ...
    def enumerate_devices(self) -> tuple[DeviceObservation, ...]: ...
    def open_device_service(self, capability: DeviceCapability) -> object: ...
    def request_power_transition(self, target: str) -> bool: ...
    def start_isolated_worker(self, profile_id: str, task_id: str) -> str: ...
