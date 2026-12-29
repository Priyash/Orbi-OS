"""Orbi native OS service catalog and capability-gated availability model.

Feature inspiration is drawn from established mobile/desktop OS capabilities;
this is an original service contract, not copied UI, assets or proprietary code.
"""
from __future__ import annotations
from dataclasses import dataclass
from enum import Enum

class ServiceError(ValueError): pass

class Surface(str, Enum):
    DISPLAY = "display"
    TOUCH = "touch"
    KEYBOARD = "keyboard"
    VOICE = "voice"
    HEADLESS = "headless"

@dataclass(frozen=True)
class DeviceProfile:
    device_id: str
    role: str
    surfaces: frozenset[Surface]
    features: frozenset[str]
    secure_storage: bool
    background_execution: bool

@dataclass(frozen=True)
class SystemService:
    service_id: str
    category: str
    description: str
    required_features: frozenset[str] = frozenset()
    required_surfaces: frozenset[Surface] = frozenset()
    sensitive_operations: frozenset[str] = frozenset()

SERVICES = (
    SystemService("notifications", "communication", "Unified, priority-aware notification routing with quiet modes."),
    SystemService("quick_controls", "interaction", "Contextual system controls for connectivity, audio, display and power.", required_surfaces=frozenset({Surface.DISPLAY})),
    SystemService("privacy_dashboard", "trust", "Live sensor-use indicators, permission history and revocation.", required_features=frozenset({"secure_storage"}), sensitive_operations=frozenset({"inspect_sensor_history", "revoke_permission"})),
    SystemService("permission_manager", "trust", "Per-service, per-purpose, time-bounded permissions with one-time grants.", required_features=frozenset({"secure_storage"}), sensitive_operations=frozenset({"grant", "revoke"})),
    SystemService("accessibility", "accessibility", "Screen reader, captions, magnification, switch access and reduced motion."),
    SystemService("multitasking", "experience", "Concurrent Spaces, picture-in-picture surfaces and resumable task switching.", required_features=frozenset({"process_isolation"})),
    SystemService("files_and_sharing", "productivity", "User-visible file spaces, scoped sharing and provenance-aware transfers.", sensitive_operations=frozenset({"read_user_file", "share_file"})),
    SystemService("backup_restore", "continuity", "Encrypted, user-controlled backup, selective restore and export.", required_features=frozenset({"secure_storage"})),
    SystemService("device_continuity", "fabric", "Nearby handoff, shared input and Space continuation across enrolled nodes.", required_features=frozenset({"fabric_peer"})),
    SystemService("power_manager", "system", "Battery health, adaptive power budgets, thermal policy and background limits."),
    SystemService("update_recovery", "system", "Signed updates, A/B rollback, recovery and update transparency.", required_features=frozenset({"verified_boot", "secure_storage"})),
    SystemService("app_compatibility", "compatibility", "Contained guest application runtime with brokered system APIs.", required_features=frozenset({"process_isolation", "guest_runtime"})),
    SystemService("device_discovery", "hardware", "Signed hotplug discovery with driver and capability allowlists.", required_features=frozenset({"signed_device_manifests"}), sensitive_operations=frozenset({"admit_device", "quarantine_device"})),
    SystemService("input_and_peripherals", "hardware", "Keyboard, pointer, controller, audio, camera and peripheral routing."),
    SystemService("network_manager", "connectivity", "Wi-Fi, Ethernet, Bluetooth and per-workload network policy."),
    SystemService("account_and_identity", "identity", "Local identity, passkeys, device enrollment and account recovery.", required_features=frozenset({"secure_storage"}), sensitive_operations=frozenset({"enroll_device", "manage_identity"})),
    SystemService("spatial_and_widgets", "experience", "Adaptive widgets, glanceable surfaces and spatial layouts.", required_surfaces=frozenset({Surface.DISPLAY})),
    SystemService("voice_assistant", "interaction", "Wake-word-optional voice interaction, interruption and transcript continuity.", required_surfaces=frozenset({Surface.VOICE})),
    SystemService("automation", "agentic", "User-authored automations with bounded triggers, budgets and approval gates.", required_features=frozenset({"background_execution"})),
)

class SystemServiceRegistry:
    def __init__(self, profile: DeviceProfile):
        if not isinstance(profile, DeviceProfile):
            raise ServiceError("invalid device profile")
        if (not isinstance(profile.device_id, str) or not profile.device_id
                or len(profile.device_id) > 128
                or not isinstance(profile.role, str) or not profile.role
                or len(profile.role) > 64):
            raise ServiceError("invalid device identity or role")
        if (not isinstance(profile.surfaces, frozenset)
                or any(not isinstance(surface, Surface) for surface in profile.surfaces)
                or not isinstance(profile.features, frozenset)
                or any(not isinstance(feature, str) or not feature or len(feature) > 96
                       or not all(ch.islower() or ch.isdigit() or ch in "_-" for ch in feature)
                       for feature in profile.features)
                or not isinstance(profile.secure_storage, bool)
                or not isinstance(profile.background_execution, bool)):
            raise ServiceError("invalid device capabilities")
        self.profile = profile
        self._services = {s.service_id: s for s in SERVICES}

    def available(self) -> tuple[str, ...]:
        result=[]
        features=set(self.profile.features)
        features.discard("secure_storage")
        features.discard("background_execution")
        if self.profile.secure_storage: features.add("secure_storage")
        if self.profile.background_execution: features.add("background_execution")
        for service in SERVICES:
            if service.required_features.issubset(features) and service.required_surfaces.issubset(self.profile.surfaces):
                result.append(service.service_id)
        return tuple(result)

    def authorize(self, service_id: str, operation: str, granted_operations: frozenset[str]) -> bool:
        if (not isinstance(service_id, str) or not isinstance(operation, str)
                or not operation or len(operation) > 128
                or not isinstance(granted_operations, frozenset)
                or any(not isinstance(item, str) or not item or len(item) > 128
                       for item in granted_operations)):
            raise ServiceError("invalid authorization request")
        service=self._services.get(service_id)
        if service is None: raise ServiceError("unknown system service")
        if service_id not in self.available():
            raise ServiceError("system service unavailable on this device")
        if operation in service.sensitive_operations:
            return operation in granted_operations
        return operation in {"use", "inspect"}

    def service(self, service_id: str) -> SystemService:
        try: return self._services[service_id]
        except KeyError as exc: raise ServiceError("unknown system service") from exc
