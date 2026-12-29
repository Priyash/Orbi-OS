"""Portable hardware inventory and driver admission reference for Orbi OS.

This is a policy/manifest layer, not a hardware driver or bootloader. Platform
bring-up still requires a board support package and verified vendor firmware.
"""
from __future__ import annotations
from dataclasses import dataclass
from enum import Enum
from typing import Protocol
import re

class HardwareError(ValueError): pass
class Architecture(str, Enum):
    X86_64 = "x86_64"
    AARCH64 = "aarch64"
    RISCV64 = "riscv64"
class NodeRole(str, Enum):
    FULL = "full"
    EDGE = "edge"
    APPLIANCE = "appliance"
    PERIPHERAL = "peripheral"
class SupportTier(str, Enum):
    TIER_1 = "tier_1"  # upstream CI + maintained BSP + security updates
    TIER_2 = "tier_2"  # community/vendor BSP, limited validation
    TIER_3 = "tier_3"  # experimental bring-up; no production claim
class DriverPrivilege(str, Enum):
    USER = "user"
    DEVICE_SERVICE = "device_service"
    KERNEL = "kernel"

_ID = re.compile(r"^[a-zA-Z0-9][a-zA-Z0-9._-]{0,95}$")

@dataclass(frozen=True)
class HardwareProfile:
    profile_id: str
    architecture: Architecture
    role: NodeRole
    support_tier: SupportTier
    boot_chain: str
    bsp_id: str
    kernel_abi: str
    required_subsystems: tuple[str, ...]
    available_subsystems: tuple[str, ...]
    secure_boot: bool
    verified_boot_measurements: bool
    memory_mb: int
    storage_mb: int
    accelerator_apis: tuple[str, ...] = ()

    def validate(self) -> None:
        for value in (self.profile_id, self.boot_chain, self.bsp_id, self.kernel_abi):
            if not isinstance(value, str) or not _ID.fullmatch(value):
                raise HardwareError("invalid hardware profile identity or ABI")
        if self.memory_mb < 16 or self.storage_mb < 16:
            raise HardwareError("hardware resource declaration below minimum")
        if len(set(self.required_subsystems)) != len(self.required_subsystems):
            raise HardwareError("duplicate required subsystem")
        missing = set(self.required_subsystems) - set(self.available_subsystems)
        if missing:
            raise HardwareError("required hardware subsystem unavailable: " + ",".join(sorted(missing)))
        if self.support_tier == SupportTier.TIER_1 and not (self.secure_boot and self.verified_boot_measurements):
            raise HardwareError("Tier 1 requires secure boot and measured boot evidence")
        if self.role == NodeRole.FULL and (self.memory_mb < 2048 or self.storage_mb < 8192):
            raise HardwareError("full node resource floor not met")

@dataclass(frozen=True)
class DriverManifest:
    package_id: str
    version: str
    architecture: Architecture
    kernel_abi: str
    subsystem: str
    privilege: DriverPrivilege
    signed_payload_sha256: str
    publisher_key_id: str
    permissions: tuple[str, ...]
    minimum_firmware: str | None = None

class ManifestVerifier(Protocol):
    def verify(self, manifest: DriverManifest) -> bool: ...

@dataclass(frozen=True)
class AdmittedDriver:
    manifest: DriverManifest
    isolation_domain: str

class DriverAdmission:
    """Admit only verified, ABI-matched drivers with explicit device authority."""
    def __init__(self, profile: HardwareProfile, verifier: ManifestVerifier):
        profile.validate(); self.profile=profile; self.verifier=verifier; self._drivers={}

    def admit(self, manifest: DriverManifest) -> AdmittedDriver:
        if not _ID.fullmatch(manifest.package_id) or not _ID.fullmatch(manifest.version):
            raise HardwareError("invalid driver package identity")
        if manifest.architecture != self.profile.architecture or manifest.kernel_abi != self.profile.kernel_abi:
            raise HardwareError("driver architecture or kernel ABI mismatch")
        if manifest.subsystem not in self.profile.available_subsystems:
            raise HardwareError("driver targets unavailable subsystem")
        if not re.fullmatch(r"[0-9a-f]{64}", manifest.signed_payload_sha256):
            raise HardwareError("invalid signed payload digest")
        if not manifest.publisher_key_id or not manifest.permissions or len(manifest.permissions)>32:
            raise HardwareError("driver permissions or publisher identity invalid")
        if len(set(manifest.permissions)) != len(manifest.permissions):
            raise HardwareError("duplicate driver permission")
        if not self.verifier.verify(manifest):
            raise HardwareError("driver signature verification failed")
        # Third-party code is never admitted as an unrestricted kernel module.
        if manifest.privilege == DriverPrivilege.KERNEL and manifest.subsystem not in {"boot", "storage", "display", "input", "network"}:
            raise HardwareError("kernel driver privilege not permitted for subsystem")
        domain = "kernel-reviewed" if manifest.privilege == DriverPrivilege.KERNEL else f"device-service:{manifest.package_id}"
        admitted=AdmittedDriver(manifest,domain); self._drivers[manifest.package_id]=admitted
        return admitted

    def inventory(self) -> tuple[AdmittedDriver, ...]:
        return tuple(self._drivers[k] for k in sorted(self._drivers))

@dataclass(frozen=True)
class ComputeRequest:
    minimum_memory_mb: int
    required_accelerator: str | None = None
    requires_local_data: bool = False

@dataclass(frozen=True)
class NodeOffer:
    node_id: str
    profile: HardwareProfile
    online: bool
    trust_enrolled: bool
    free_memory_mb: int

class NodePlacement:
    """Select only enrolled, compatible nodes; placement never transfers authority."""
    @staticmethod
    def eligible(offer: NodeOffer, request: ComputeRequest) -> bool:
        p=offer.profile
        try: p.validate()
        except HardwareError: return False
        if not offer.online or not offer.trust_enrolled or offer.free_memory_mb < request.minimum_memory_mb:
            return False
        if request.required_accelerator and request.required_accelerator not in p.accelerator_apis:
            return False
        if request.requires_local_data and p.role == NodeRole.PERIPHERAL:
            return False
        return True

    @classmethod
    def choose(cls, offers: list[NodeOffer], request: ComputeRequest) -> NodeOffer | None:
        candidates=[o for o in offers if cls.eligible(o,request)]
        # Prefer local/full nodes, then the smallest sufficient resource envelope.
        candidates.sort(key=lambda o: (o.profile.role != NodeRole.FULL, o.free_memory_mb, o.node_id))
        return candidates[0] if candidates else None
