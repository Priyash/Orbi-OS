import unittest
from system_services import DeviceProfile, Surface, SystemServiceRegistry, ServiceError

class SystemServiceTests(unittest.TestCase):
    def test_full_device_gets_full_surface_services(self):
        p=DeviceProfile("desktop-1","full",frozenset({Surface.DISPLAY,Surface.VOICE,Surface.KEYBOARD}),frozenset({"process_isolation","fabric_peer","verified_boot","guest_runtime"}),True,True)
        available=SystemServiceRegistry(p).available()
        self.assertIn("multitasking",available); self.assertIn("update_recovery",available); self.assertIn("voice_assistant",available)
    def test_headless_node_degrades_gracefully(self):
        p=DeviceProfile("hub-1","node",frozenset({Surface.HEADLESS}),frozenset({"fabric_peer"}),False,True)
        available=SystemServiceRegistry(p).available()
        self.assertIn("notifications",available); self.assertNotIn("quick_controls",available); self.assertNotIn("backup_restore",available)
    def test_privacy_operations_require_explicit_grant(self):
        p=DeviceProfile("phone-1","full",frozenset({Surface.DISPLAY}),frozenset(),True,True)
        r=SystemServiceRegistry(p)
        self.assertFalse(r.authorize("permission_manager","grant",frozenset()))
        self.assertTrue(r.authorize("permission_manager","grant",frozenset({"grant"})))
    def test_unknown_service_fails_closed(self):
        p=DeviceProfile("x","edge",frozenset(),frozenset(),False,False)
        with self.assertRaises(ServiceError): SystemServiceRegistry(p).authorize("unknown","use",frozenset())
    def test_secure_features_are_not_inferred_from_role(self):
        p=DeviceProfile("edge","full",frozenset(),frozenset(),False,False)
        self.assertNotIn("update_recovery",SystemServiceRegistry(p).available())


    def test_signed_device_discovery_requires_platform_feature_and_grant(self):
        profile = DeviceProfile(
            "node", "full", frozenset(), frozenset({"signed_device_manifests"}),
            True, True,
        )
        registry = SystemServiceRegistry(profile)
        self.assertIn("device_discovery", registry.available())
        self.assertFalse(registry.authorize("device_discovery", "admit_device", frozenset()))
        self.assertTrue(registry.authorize("device_discovery", "admit_device", frozenset({"admit_device"})))


    def test_invalid_device_profile_fails_closed(self):
        with self.assertRaises(ServiceError):
            SystemServiceRegistry(DeviceProfile("", "full", frozenset(), frozenset(), False, False))
        with self.assertRaises(ServiceError):
            SystemServiceRegistry(DeviceProfile("node", "full", frozenset({"display"}), frozenset(), False, False))
        with self.assertRaises(ServiceError):
            SystemServiceRegistry(DeviceProfile("node", "full", frozenset(), frozenset({"bad feature"}), False, False))
        with self.assertRaises(ServiceError):
            SystemServiceRegistry(DeviceProfile("node", "full", frozenset(), frozenset(), 1, False))

    def test_invalid_authorization_shapes_fail_closed(self):
        profile = DeviceProfile("node", "full", frozenset(), frozenset(), False, False)
        registry = SystemServiceRegistry(profile)
        with self.assertRaises(ServiceError):
            registry.authorize("permission_manager", "grant", None)
        with self.assertRaises(ServiceError):
            registry.authorize("permission_manager", "", frozenset())
        with self.assertRaises(ServiceError):
            registry.authorize([], "grant", frozenset())

    def test_privacy_services_require_secure_storage_even_with_explicit_grants(self):
        profile = DeviceProfile("headless", "node", frozenset({Surface.HEADLESS}),
                                frozenset(), False, True)
        registry = SystemServiceRegistry(profile)
        self.assertNotIn("privacy_dashboard", registry.available())
        self.assertNotIn("permission_manager", registry.available())
        with self.assertRaises(ServiceError):
            registry.authorize("permission_manager", "grant", frozenset({"grant"}))

    def test_declared_feature_cannot_override_missing_platform_capability(self):
        profile = DeviceProfile(
            "untrusted", "full", frozenset({Surface.DISPLAY}),
            frozenset({"secure_storage", "background_execution", "verified_boot"}),
            False, False,
        )
        registry = SystemServiceRegistry(profile)
        self.assertNotIn("backup_restore", registry.available())
        self.assertNotIn("update_recovery", registry.available())
        self.assertNotIn("automation", registry.available())
        with self.assertRaises(ServiceError):
            registry.authorize("privacy_dashboard", "inspect_sensor_history",
                               frozenset({"inspect_sensor_history"}))

    def test_unavailable_surface_service_cannot_be_authorized(self):
        profile = DeviceProfile("headless", "node", frozenset({Surface.HEADLESS}),
                                frozenset(), True, True)
        registry = SystemServiceRegistry(profile)
        with self.assertRaises(ServiceError):
            registry.authorize("voice_assistant", "use", frozenset())

if __name__ == "__main__": unittest.main()
