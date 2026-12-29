#include <assert.h>
#include <stdlib.h>
#include <string.h>

#include "../src/orbi_boot.c"

static UINTN get_map_calls;
static UINTN exit_calls;

static EFI_MEMORY_DESCRIPTOR mock_descriptors[2] = {
    {7, 0, 0x100000, 0, 0x400, 0},
    {11, 0, 0x800000, 0, 0x100, 0},
};

static EFI_STATUS mock_allocate_pool(UINT32 type, UINTN size, void **out) {
    (void)type;
    *out = malloc((size_t)size);
    return *out == NULL ? EFI_OUT_OF_RESOURCES : EFI_SUCCESS;
}

static EFI_STATUS mock_allocate_pool_fail(UINT32 type, UINTN size, void **out) {
    (void)type;
    (void)size;
    *out = NULL;
    return EFI_OUT_OF_RESOURCES;
}

static EFI_STATUS mock_free_pool(void *buffer) {
    free(buffer);
    return EFI_SUCCESS;
}

static EFI_STATUS mock_get_memory_map(UINTN *bytes, EFI_MEMORY_DESCRIPTOR *buffer,
                                      UINTN *key, UINTN *descriptor_size,
                                      UINT32 *descriptor_version) {
    const UINTN required = sizeof(mock_descriptors);
    ++get_map_calls;
    if (*bytes < required) {
        *bytes = required;
        return EFI_BUFFER_TOO_SMALL;
    }
    memcpy(buffer, mock_descriptors, sizeof(mock_descriptors));
    *bytes = required;
    *key = get_map_calls == 1 ? 7 : 8;
    *descriptor_size = sizeof(EFI_MEMORY_DESCRIPTOR);
    *descriptor_version = 1;
    return EFI_SUCCESS;
}

static EFI_STATUS mock_exit_boot_services(EFI_HANDLE image, UINTN key) {
    (void)image;
    ++exit_calls;
    if (exit_calls == 1) {
        assert(key == 7);
        return EFI_INVALID_PARAMETER;
    }
    assert(key == 8);
    return EFI_SUCCESS;
}

static ORBI_KERNEL_HANDOFF valid_handoff(void) {
    ORBI_KERNEL_HANDOFF handoff = {0};
    memcpy(handoff.Magic, "ORBIHOF1", 8);
    handoff.Version = ORBI_HANDOFF_VERSION;
    handoff.StructureSize = (UINT16)sizeof(handoff);
    handoff.Architecture = 0x8664;
    handoff.MemoryMapKey = 7;
    handoff.DescriptorVersion = 1;
    handoff.DescriptorSize = sizeof(EFI_MEMORY_DESCRIPTOR);
    handoff.KernelBase = 0x200000;
    handoff.KernelSize = 0x20000;
    handoff.KernelEntry = 0x201000;
    handoff.KernelSha256[0] = 0x5a;
    handoff.FramebufferBase = 0x800000;
    handoff.FramebufferSize = 0x100000;
    handoff.AcpiRsdp = 0x90000;
    handoff.MemoryRegionCount = 2;
    return handoff;
}

static void test_native_handoff_validation(void) {
    ORBI_MEMORY_MAP map = {
        mock_descriptors, sizeof(mock_descriptors), sizeof(mock_descriptors),
        7, sizeof(EFI_MEMORY_DESCRIPTOR), 1
    };
    ORBI_KERNEL_HANDOFF handoff = valid_handoff();
    assert(orbi_validate_kernel_handoff(&map, &handoff) == 1);

    handoff.KernelEntry = handoff.KernelBase + handoff.KernelSize;
    assert(orbi_validate_kernel_handoff(&map, &handoff) == 0);
    handoff = valid_handoff();
    handoff.MemoryMapKey++;
    assert(orbi_validate_kernel_handoff(&map, &handoff) == 0);
    handoff = valid_handoff();
    handoff.FramebufferBase = 0x700000;
    assert(orbi_validate_kernel_handoff(&map, &handoff) == 0);
    handoff = valid_handoff();
    map.BufferCapacity = 1;
    assert(orbi_validate_kernel_handoff(&map, &handoff) == 0);
    map.BufferCapacity = sizeof(mock_descriptors);
    mock_descriptors[1].PhysicalStart = 0x300000;
    assert(orbi_validate_kernel_handoff(&map, &handoff) == 0);
    mock_descriptors[1].PhysicalStart = 0x800000;
}

static void test_memory_map_capture_and_exit_retry(void) {
    EFI_BOOT_SERVICES services = {0};
    EFI_BOOT_SERVICES failing_services = {0};
    ORBI_MEMORY_MAP failed_map = {
        mock_descriptors, 80, 80, 7, sizeof(EFI_MEMORY_DESCRIPTOR), 1
    };
    ORBI_MEMORY_MAP map = {0};
    failing_services.GetMemoryMap = mock_get_memory_map;
    failing_services.AllocatePool = mock_allocate_pool_fail;
    assert(orbi_capture_memory_map(&failing_services, &failed_map) == EFI_OUT_OF_RESOURCES);
    assert(failed_map.Descriptors == NULL);
    assert(failed_map.MapKey == 0);
    assert(failed_map.BufferCapacity == 0);

    services.GetMemoryMap = mock_get_memory_map;
    services.AllocatePool = mock_allocate_pool;
    services.FreePool = mock_free_pool;
    services.ExitBootServices = mock_exit_boot_services;

    get_map_calls = 0;
    exit_calls = 0;
    assert(orbi_exit_boot_services_retry((EFI_HANDLE)0x1, &services, &map) == EFI_INVALID_PARAMETER);
    assert(exit_calls == 0);
    assert(orbi_capture_memory_map(&services, &map) == EFI_SUCCESS);
    assert(map.MapKey == 7);
    assert(map.DescriptorVersion == 1);
    assert(map.DescriptorSize == sizeof(EFI_MEMORY_DESCRIPTOR));
    assert(orbi_exit_boot_services_retry((EFI_HANDLE)0x1, &services, &map) == EFI_SUCCESS);
    assert(exit_calls == 2);
    assert(get_map_calls == 2);
    assert(map.MapKey == 8);
    free(map.Descriptors);
}

int main(void) {
    test_native_handoff_validation();
    test_memory_map_capture_and_exit_retry();
    return 0;
}
