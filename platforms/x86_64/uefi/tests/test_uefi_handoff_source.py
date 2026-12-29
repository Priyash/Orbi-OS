import pathlib
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[1]
LEGACY_SOURCE = (ROOT / "src/orbi_boot.c").read_text()
LOADER_SOURCE = (ROOT / "src/uefi_kernel_loader.c").read_text()


class UefiHandoffSourceTests(unittest.TestCase):
    def test_memory_map_capture_is_bounded_and_allocates_before_snapshot(self):
        capture = LEGACY_SOURCE.split("EFI_STATUS orbi_capture_memory_map", 1)[1].split(
            "/* UEFI requires a fresh memory-map key", 1
        )[0]
        self.assertIn("EFI_MAX_MEMORY_MAP_BYTES", capture)
        self.assertLess(capture.index("status = bs->AllocatePool"), capture.index("status = bs->GetMemoryMap"))
        self.assertIn("map->BufferCapacity", capture)
        self.assertIn("descriptor_size < sizeof(EFI_MEMORY_DESCRIPTOR)", capture)

    def test_exit_boot_services_retries_only_stale_map_key(self):
        retry = LEGACY_SOURCE.split("EFI_STATUS orbi_exit_boot_services_retry", 1)[1].split(
            "EFI_STATUS orbi_legacy_efi_main", 1
        )[0]
        self.assertIn("attempt < 4", retry)
        self.assertIn("status != EFI_INVALID_PARAMETER", retry)
        self.assertIn("bs->GetMemoryMap", retry)
        self.assertIn("map->BufferCapacity", retry)

    def test_legacy_entry_remains_fail_closed(self):
        entry = LEGACY_SOURCE.split("EFI_STATUS orbi_legacy_efi_main", 1)[1]
        self.assertNotIn("orbi_exit_boot_services_retry(", entry)
        self.assertIn("Kernel handoff is fail-closed", LEGACY_SOURCE)

    def test_active_loader_has_production_fail_closed_gate(self):
        entry = LOADER_SOURCE.split("EFI_STATUS efi_main", 1)[1]
        production_gate = entry.index("#if !ORBI_DEV_UNSIGNED_BOOT")
        kernel_read = entry.index("read_kernel(")
        self.assertLess(production_gate, kernel_read)
        self.assertIn("return EFI_SECURITY_VIOLATION", entry[production_gate:kernel_read])

    def test_active_loader_exits_boot_services_only_after_map_validation(self):
        entry = LOADER_SOURCE.split("EFI_STATUS efi_main", 1)[1]
        validate = entry.index("validate_loader_allocations(")
        exit_call = entry.index("bs->ExitBootServices(")
        transfer = entry.index("jmp *%2")
        self.assertLess(validate, exit_call)
        self.assertLess(exit_call, transfer)
        self.assertIn("if(!exited)return EFI_INVALID_PARAMETER", entry)
        self.assertIn("if(st!=EFI_INVALID_PARAMETER)return st", entry)

    def test_memory_map_snapshot_carries_firmware_key_and_descriptor_metadata(self):
        self.assertIn("map->MapKey = key", LEGACY_SOURCE)
        self.assertIn("map->DescriptorSize = descriptor_size", LEGACY_SOURCE)
        self.assertIn("map->DescriptorVersion = descriptor_version", LEGACY_SOURCE)

    def test_active_handoff_layout_matches_rust_abi_v2(self):
        self.assertIn("sizeof(ORBI_HANDOFF)==152", LOADER_SOURCE)
        self.assertIn("memory_map_address)==120", LOADER_SOURCE)
        self.assertIn("stack_base)==136", LOADER_SOURCE)
        self.assertIn("handoff->version=2", LOADER_SOURCE)
        self.assertIn("ORBI_UEFI_LOADER_ENTRY_V1", LOADER_SOURCE)
        self.assertIn("j<100000", LOADER_SOURCE)

    def test_native_handoff_rejects_bad_ranges_and_untrusted_memory(self):
        validator = LEGACY_SOURCE.split("int orbi_validate_kernel_handoff", 1)[1].split(
            "/* UEFI requires a fresh memory-map key", 1
        )[0]
        self.assertIn("ORBI_MAX_MEMORY_REGIONS", validator)
        self.assertIn("kernel_loader_owned", validator)
        self.assertIn("framebuffer_reserved", validator)
        self.assertIn("NumberOfPages", validator)
        self.assertIn("ORBI_MAX_PHYSICAL_ADDRESS", validator)
        self.assertIn("EfiLoaderCode/Data -> loader-owned", LEGACY_SOURCE)
        self.assertIn("kind == 7", validator)


if __name__ == "__main__":
    unittest.main()
