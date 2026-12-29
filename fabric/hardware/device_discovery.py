"""Signed, bounded host-reference device discovery for Orbi Hardware Fabric.

This is a contract for platform adapters, not a hardware bus driver.
"""
from __future__ import annotations

from dataclasses import dataclass
from enum import Enum
from typing import Protocol


MAX_DEVICE_ID = 128
MAX_DRIVER_ID = 128
MAX_CAPABILITIES = 32
MAX_CAPABILITY_BYTES = 64
ALLOWED_CLASSES = frozenset({
    "audio", "camera", "display", "input", "network", "storage",
    "bluetooth", "usb", "sensor", "accelerator", "power",
})


class DiscoveryError(ValueError):
    pass


class DeviceState(str, Enum):
    PRESENT = "present"
    REMOVED = "removed"
    QUARANTINED = "quarantined"


@dataclass(frozen=True)
class DeviceManifest:
    device_id: str
    hardware_class: str
    vendor_id: int
    product_id: int
    driver_package: str
    capabilities: tuple[str, ...]
    signer_id: str
    signature: bytes


class ManifestVerifier(Protocol):
    def verify(self, signer_id: str, message: bytes, signature: bytes) -> bool: ...


@dataclass(frozen=True)
class DeviceRecord:
    manifest: DeviceManifest
    state: DeviceState
    node_id: str
    generation: int


def canonical_manifest(manifest: DeviceManifest) -> bytes:
    fields = (
        manifest.device_id, manifest.hardware_class, str(manifest.vendor_id),
        str(manifest.product_id), manifest.driver_package, manifest.signer_id,
        *manifest.capabilities,
    )
    return b"ORBI-DEVICE-MANIFEST-V1\0" + b"\0".join(
        field.encode("utf-8") for field in fields
    )


class DeviceDiscovery:
    """Accept only verified, allowlisted device descriptions and fresh events."""

    def __init__(
        self,
        node_id: str,
        verifier: ManifestVerifier,
        allowed_driver_packages: frozenset[str],
        allowed_capabilities: frozenset[str],
    ):
        if not isinstance(node_id, str) or not node_id or len(node_id) > MAX_DEVICE_ID:
            raise DiscoveryError("invalid node identity")
        self.node_id = node_id
        self._verifier = verifier
        self._drivers = allowed_driver_packages
        self._capabilities = allowed_capabilities
        self._generation = 0
        self._last_sequence = 0
        self._records: dict[str, DeviceRecord] = {}

    def _validate_manifest(self, manifest: DeviceManifest) -> None:
        if not isinstance(manifest, DeviceManifest):
            raise DiscoveryError("invalid device manifest")
        if (not isinstance(manifest.device_id, str) or not manifest.device_id
                or len(manifest.device_id) > MAX_DEVICE_ID
                or not isinstance(manifest.hardware_class, str)
                or manifest.hardware_class not in ALLOWED_CLASSES
                or not isinstance(manifest.vendor_id, int) or isinstance(manifest.vendor_id, bool)
                or not 0 <= manifest.vendor_id <= 0xffff
                or not isinstance(manifest.product_id, int) or isinstance(manifest.product_id, bool)
                or not 0 <= manifest.product_id <= 0xffff
                or not isinstance(manifest.driver_package, str) or not manifest.driver_package
                or len(manifest.driver_package) > MAX_DRIVER_ID
                or manifest.driver_package not in self._drivers
                or not isinstance(manifest.signer_id, str) or not manifest.signer_id
                or len(manifest.signer_id) > MAX_DEVICE_ID
                or not isinstance(manifest.signature, bytes) or not 1 <= len(manifest.signature) <= 512
                or not isinstance(manifest.capabilities, tuple)
                or not 1 <= len(manifest.capabilities) <= MAX_CAPABILITIES):
            raise DiscoveryError("device manifest fields rejected")
        if any(not isinstance(capability, str) for capability in manifest.capabilities):
            raise DiscoveryError("device capability is not allowlisted")
        if len(set(manifest.capabilities)) != len(manifest.capabilities):
            raise DiscoveryError("duplicate device capability")
        for capability in manifest.capabilities:
            if (not capability or len(capability.encode("utf-8")) > MAX_CAPABILITY_BYTES
                    or capability not in self._capabilities):
                raise DiscoveryError("device capability is not allowlisted")
        try:
            verified = self._verifier.verify(
                manifest.signer_id, canonical_manifest(manifest), manifest.signature
            )
        except Exception as exc:
            raise DiscoveryError("device manifest verifier unavailable") from exc
        if verified is not True:
            raise DiscoveryError("device manifest signature rejected")

    def observe(self, sequence: int, manifest: DeviceManifest) -> DeviceRecord:
        if not isinstance(sequence, int) or isinstance(sequence, bool) or sequence <= self._last_sequence:
            raise DiscoveryError("replayed or out-of-order discovery event")
        self._validate_manifest(manifest)
        existing = self._records.get(manifest.device_id)
        if existing is not None and existing.state is DeviceState.QUARANTINED:
            raise DiscoveryError("quarantined device cannot be re-admitted")
        self._last_sequence = sequence
        self._generation += 1
        record = DeviceRecord(manifest, DeviceState.PRESENT, self.node_id, self._generation)
        self._records[manifest.device_id] = record
        return record

    def remove(self, sequence: int, device_id: str) -> DeviceRecord:
        if not isinstance(device_id, str) or not device_id:
            raise DiscoveryError("invalid device identity")
        if not isinstance(sequence, int) or isinstance(sequence, bool) or sequence <= self._last_sequence:
            raise DiscoveryError("replayed or out-of-order discovery event")
        current = self._records.get(device_id)
        if current is None or current.state is not DeviceState.PRESENT:
            raise DiscoveryError("device is not present")
        self._last_sequence = sequence
        self._generation += 1
        record = DeviceRecord(current.manifest, DeviceState.REMOVED, self.node_id, self._generation)
        self._records[device_id] = record
        return record

    def quarantine(self, device_id: str) -> DeviceRecord:
        current = self._records.get(device_id)
        if current is None:
            raise DiscoveryError("unknown device")
        self._generation += 1
        record = DeviceRecord(current.manifest, DeviceState.QUARANTINED, self.node_id, self._generation)
        self._records[device_id] = record
        return record

    def get(self, device_id: str) -> DeviceRecord | None:
        if not isinstance(device_id, str):
            return None
        return self._records.get(device_id)
