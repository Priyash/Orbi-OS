/* x86_64 UEFI bootstrap and bounded final memory-map handoff primitive.
 * This is not yet a kernel loader: no image is launched by this application.
 */
typedef unsigned char UINT8;
typedef unsigned short UINT16;
typedef unsigned int UINT32;
typedef unsigned long long UINT64;
typedef unsigned long long UINTN;
typedef void *EFI_HANDLE;
typedef UINT64 EFI_STATUS;
typedef UINT16 CHAR16;
typedef UINT64 EFI_PHYSICAL_ADDRESS;
typedef struct { UINT64 Signature; UINT32 Revision; UINT32 HeaderSize; UINT32 CRC32; UINT32 Reserved; } EFI_TABLE_HEADER;
typedef struct EFI_SIMPLE_TEXT_OUTPUT_PROTOCOL EFI_SIMPLE_TEXT_OUTPUT_PROTOCOL;
struct EFI_SIMPLE_TEXT_OUTPUT_PROTOCOL {
    EFI_STATUS (*Reset)(EFI_SIMPLE_TEXT_OUTPUT_PROTOCOL *, UINT8);
    EFI_STATUS (*OutputString)(EFI_SIMPLE_TEXT_OUTPUT_PROTOCOL *, CHAR16 *);
    void *TestString; void *QueryMode; void *SetMode; void *SetAttribute;
    void *ClearScreen; void *SetCursorPosition; void *EnableCursor; void *Mode;
};
typedef struct {
    UINT32 Type;
    UINT32 Pad;
    EFI_PHYSICAL_ADDRESS PhysicalStart;
    EFI_PHYSICAL_ADDRESS VirtualStart;
    UINT64 NumberOfPages;
    UINT64 Attribute;
} EFI_MEMORY_DESCRIPTOR;
typedef struct {
    EFI_TABLE_HEADER Hdr;
    void *RaiseTPL; void *RestoreTPL; void *AllocatePages; void *FreePages;
    EFI_STATUS (*GetMemoryMap)(UINTN *, EFI_MEMORY_DESCRIPTOR *, UINTN *, UINTN *, UINT32 *);
    EFI_STATUS (*AllocatePool)(UINT32, UINTN, void **);
    EFI_STATUS (*FreePool)(void *); void *CreateEvent; void *SetTimer;
    void *WaitForEvent; void *SignalEvent; void *CloseEvent; void *CheckEvent;
    void *InstallProtocolInterface; void *ReinstallProtocolInterface;
    void *UninstallProtocolInterface; void *HandleProtocol; void *Reserved;
    void *RegisterProtocolNotify; void *LocateHandle; void *LocateDevicePath;
    void *InstallConfigurationTable; void *LoadImage; void *StartImage; void *Exit;
    void *UnloadImage;
    EFI_STATUS (*ExitBootServices)(EFI_HANDLE, UINTN);
} EFI_BOOT_SERVICES;
typedef struct {
    EFI_TABLE_HEADER Hdr;
    CHAR16 *FirmwareVendor;
    UINT32 FirmwareRevision;
    EFI_HANDLE ConsoleInHandle;
    void *ConIn;
    EFI_HANDLE ConsoleOutHandle;
    EFI_SIMPLE_TEXT_OUTPUT_PROTOCOL *ConOut;
    EFI_HANDLE StandardErrorHandle;
    void *StdErr;
    void *RuntimeServices;
    EFI_BOOT_SERVICES *BootServices;
    UINTN NumberOfTableEntries;
    void *ConfigurationTable;
} EFI_SYSTEM_TABLE;

#define EFI_SUCCESS 0ULL
#define EFIERR(code) (0x8000000000000000ULL | (code))
#define EFI_INVALID_PARAMETER EFIERR(2)
#define EFI_BUFFER_TOO_SMALL EFIERR(5)
#define EFI_OUT_OF_RESOURCES EFIERR(9)
#define EFI_ERROR(status) (((status) & (1ULL << 63)) != 0)
#define EFI_LOADER_DATA 2
#define EFI_PAGE_SIZE 4096ULL
#define EFI_MEMORY_MAP_SLACK_DESCRIPTORS 8
#define EFI_MAX_MEMORY_MAP_BYTES (1024ULL * 1024ULL)

static CHAR16 banner[] = L"Orbi OS UEFI Bootstrap\r\n"
    L"INTELLIGENCE, IN MOTION\r\n"
    L"Firmware entry verified. Native kernel loading is not enabled yet.\r\n"
    L"Kernel handoff is fail-closed until signed image and ABI integration is complete.\r\n";

typedef struct {
    EFI_MEMORY_DESCRIPTOR *Descriptors;
    UINTN MapBytes;
    UINTN BufferCapacity;
    UINTN MapKey;
    UINTN DescriptorSize;
    UINT32 DescriptorVersion;
} ORBI_MEMORY_MAP;

/* Capture a bounded firmware map. The caller must not allocate/free or print
 * between this capture and ExitBootServices because those operations can
 * invalidate the firmware map key.
 */
EFI_STATUS orbi_capture_memory_map(EFI_BOOT_SERVICES *bs, ORBI_MEMORY_MAP *map) {
    UINTN bytes = EFI_MAX_MEMORY_MAP_BYTES, key = 0, descriptor_size = 0;
    UINT32 descriptor_version = 0;
    EFI_STATUS status;
    EFI_MEMORY_DESCRIPTOR *buffer = (EFI_MEMORY_DESCRIPTOR *)0;
    if (bs == (EFI_BOOT_SERVICES *)0 || map == (ORBI_MEMORY_MAP *)0 ||
        bs->GetMemoryMap == 0 || bs->AllocatePool == 0) {
        return EFI_INVALID_PARAMETER;
    }
    map->Descriptors = (EFI_MEMORY_DESCRIPTOR *)0;
    map->MapBytes = 0;
    map->BufferCapacity = 0;
    map->MapKey = 0;
    map->DescriptorSize = 0;
    map->DescriptorVersion = 0;
    status = bs->AllocatePool(EFI_LOADER_DATA, EFI_MAX_MEMORY_MAP_BYTES, (void **)&buffer);
    if (EFI_ERROR(status)) return status;
    if (buffer == (EFI_MEMORY_DESCRIPTOR *)0) return EFI_OUT_OF_RESOURCES;
    status = bs->GetMemoryMap(&bytes, buffer, &key, &descriptor_size, &descriptor_version);
    if (EFI_ERROR(status) || descriptor_size < sizeof(EFI_MEMORY_DESCRIPTOR) ||
        descriptor_size == 0 || bytes == 0 || bytes > EFI_MAX_MEMORY_MAP_BYTES) {
        if (bs->FreePool != 0) bs->FreePool(buffer);
        return EFI_INVALID_PARAMETER;
    }
    map->Descriptors = buffer;
    map->MapBytes = bytes;
    map->BufferCapacity = EFI_MAX_MEMORY_MAP_BYTES;
    map->MapKey = key;
    map->DescriptorSize = descriptor_size;
    map->DescriptorVersion = descriptor_version;
    return EFI_SUCCESS;
}


#define ORBI_MAX_MEMORY_REGIONS 256U
#define ORBI_MAX_KERNEL_BYTES (512ULL * 1024ULL * 1024ULL)
#define ORBI_MAX_PHYSICAL_ADDRESS ((1ULL << 52) - 1ULL)
#define ORBI_HANDOFF_MAGIC "ORBIHOF1"
#define ORBI_HANDOFF_VERSION 1U

typedef struct {
    UINT8 Magic[8];
    UINT16 Version;
    UINT16 StructureSize;
    UINT32 Architecture;
    UINT64 MemoryMapKey;
    UINT32 DescriptorVersion;
    UINT32 DescriptorSize;
    UINT64 KernelBase;
    UINT64 KernelSize;
    UINT64 KernelEntry;
    UINT8 KernelSha256[32];
    UINT64 FramebufferBase;
    UINT64 FramebufferSize;
    UINT64 AcpiRsdp;
    UINT32 MemoryRegionCount;
} ORBI_KERNEL_HANDOFF;

typedef char ORBI_HANDOFF_SIZE_MUST_BE_120[(sizeof(ORBI_KERNEL_HANDOFF) == 120) ? 1 : -1];
typedef char ORBI_HANDOFF_KERNEL_BASE_OFFSET_MUST_BE_32[
    (__builtin_offsetof(ORBI_KERNEL_HANDOFF, KernelBase) == 32) ? 1 : -1];

static int bytes_are_zero(const UINT8 *bytes, UINTN length) {
    UINTN i;
    for (i = 0; i < length; ++i) if (bytes[i] != 0) return 0;
    return 1;
}

/* UEFI memory type values are translated into the stable Orbi handoff classes. */
static UINT32 orbi_memory_kind(UINT32 uefi_type) {
    switch (uefi_type) {
        case 1: case 2: return 7; /* EfiLoaderCode/Data -> loader-owned */
        case 7: return 1;  /* EfiConventionalMemory -> Usable */
        case 9: return 5;  /* EfiACPIReclaimMemory -> AcpiReclaimable */
        case 10: return 6; /* EfiACPIMemoryNVS -> AcpiNvs */
        case 11: case 12: return 4; /* MMIO */
        case 0: case 8: case 14: case 15: return 2; /* Reserved */
        default: return 3; /* Other firmware-owned memory classes */
    }
}

/* Validate the firmware map before a native kernel handoff. This does not
 * authenticate the image; the signed-manifest verifier must run first.
 */
int orbi_validate_kernel_handoff(const ORBI_MEMORY_MAP *map,
                                 const ORBI_KERNEL_HANDOFF *handoff) {
    UINTN count, i;
    UINT64 previous_end = 0, kernel_end;
    int kernel_loader_owned = 0, framebuffer_reserved = 0;
    if (map == (const ORBI_MEMORY_MAP *)0 || handoff == (const ORBI_KERNEL_HANDOFF *)0 ||
        map->Descriptors == (EFI_MEMORY_DESCRIPTOR *)0 ||
        map->MapKey == 0 || map->DescriptorVersion != 1 ||
        map->BufferCapacity == 0 || map->BufferCapacity > EFI_MAX_MEMORY_MAP_BYTES ||
        map->MapBytes > map->BufferCapacity ||
        map->DescriptorSize < sizeof(EFI_MEMORY_DESCRIPTOR) ||
        map->MapBytes == 0 || map->MapBytes % map->DescriptorSize != 0 ||
        handoff->MemoryMapKey != map->MapKey ||
        handoff->DescriptorVersion != map->DescriptorVersion ||
        handoff->DescriptorSize != map->DescriptorSize ||
        handoff->Version != ORBI_HANDOFF_VERSION ||
        handoff->StructureSize != sizeof(ORBI_KERNEL_HANDOFF) ||
        handoff->Architecture != 0x8664 || handoff->MemoryRegionCount == 0 ||
        handoff->MemoryRegionCount > ORBI_MAX_MEMORY_REGIONS ||
        handoff->KernelBase == 0 || handoff->KernelSize == 0 ||
        handoff->KernelSize > ORBI_MAX_KERNEL_BYTES ||
        handoff->AcpiRsdp > ORBI_MAX_PHYSICAL_ADDRESS ||
        bytes_are_zero(handoff->KernelSha256, 32)) return 0;
    {
        static const UINT8 expected_magic[8] = {'O', 'R', 'B', 'I', 'H', 'O', 'F', '1'};
        for (i = 0; i < 8; ++i) if (handoff->Magic[i] != expected_magic[i]) return 0;
    }
    if (handoff->KernelBase > ORBI_MAX_PHYSICAL_ADDRESS ||
        handoff->KernelSize - 1 > ORBI_MAX_PHYSICAL_ADDRESS - handoff->KernelBase) return 0;
    kernel_end = handoff->KernelBase + handoff->KernelSize;
    if (handoff->KernelEntry < handoff->KernelBase ||
        handoff->KernelEntry >= kernel_end) return 0;
    if ((handoff->FramebufferBase == 0) != (handoff->FramebufferSize == 0)) return 0;
    if (handoff->FramebufferSize != 0 &&
        (handoff->FramebufferBase > ORBI_MAX_PHYSICAL_ADDRESS ||
         handoff->FramebufferSize - 1 > ORBI_MAX_PHYSICAL_ADDRESS - handoff->FramebufferBase)) return 0;

    count = map->MapBytes / map->DescriptorSize;
    if (count != handoff->MemoryRegionCount || count > ORBI_MAX_MEMORY_REGIONS) return 0;
    for (i = 0; i < count; ++i) {
        EFI_MEMORY_DESCRIPTOR *d = (EFI_MEMORY_DESCRIPTOR *)(
            (UINT8 *)map->Descriptors + i * map->DescriptorSize);
        UINT64 length, end;
        UINT32 kind;
        if (d->NumberOfPages == 0 || d->NumberOfPages > (~0ULL / EFI_PAGE_SIZE)) return 0;
        length = d->NumberOfPages * EFI_PAGE_SIZE;
        if (d->PhysicalStart > ORBI_MAX_PHYSICAL_ADDRESS ||
            length - 1 > ORBI_MAX_PHYSICAL_ADDRESS - d->PhysicalStart) return 0;
        end = d->PhysicalStart + length;
        if (i != 0 && d->PhysicalStart < previous_end) return 0;
        previous_end = end;
        kind = orbi_memory_kind(d->Type);
        if (kind == 7 && d->PhysicalStart <= handoff->KernelBase && kernel_end <= end)
            kernel_loader_owned = 1;
        if (handoff->FramebufferSize != 0 && (kind == 2 || kind == 4) &&
            d->PhysicalStart <= handoff->FramebufferBase &&
            handoff->FramebufferBase + handoff->FramebufferSize <= end)
            framebuffer_reserved = 1;
    }
    if (handoff->FramebufferSize == 0) framebuffer_reserved = 1;
    if (!kernel_loader_owned || !framebuffer_reserved) return 0;
    if (handoff->FramebufferSize != 0 &&
        handoff->FramebufferBase < kernel_end &&
        handoff->KernelBase < handoff->FramebufferBase + handoff->FramebufferSize) return 0;
    return 1;
}

/* UEFI requires a fresh memory-map key after EFI_INVALID_PARAMETER. No
 * firmware boot-service call may occur after successful ExitBootServices.
 * This primitive is deliberately not invoked until a verified kernel exists.
 */
EFI_STATUS orbi_exit_boot_services_retry(EFI_HANDLE image, EFI_BOOT_SERVICES *bs,
                                           ORBI_MEMORY_MAP *map) {
    UINTN attempt;
    EFI_STATUS status;
    if (bs == (EFI_BOOT_SERVICES *)0 || map == (ORBI_MEMORY_MAP *)0 ||
        bs->ExitBootServices == 0 || bs->GetMemoryMap == 0 ||
        map->Descriptors == (EFI_MEMORY_DESCRIPTOR *)0 || map->MapKey == 0 ||
        map->BufferCapacity == 0 || map->BufferCapacity > EFI_MAX_MEMORY_MAP_BYTES ||
        map->MapBytes == 0 || map->MapBytes > map->BufferCapacity ||
        map->DescriptorSize < sizeof(EFI_MEMORY_DESCRIPTOR) ||
        map->DescriptorVersion != 1) {
        return EFI_INVALID_PARAMETER;
    }
    for (attempt = 0; attempt < 4; ++attempt) {
        status = bs->ExitBootServices(image, map->MapKey);
        if (!EFI_ERROR(status)) return EFI_SUCCESS;
        if (status != EFI_INVALID_PARAMETER) return status;
        map->MapBytes = map->BufferCapacity;
        status = bs->GetMemoryMap(&map->MapBytes, map->Descriptors, &map->MapKey,
                                  &map->DescriptorSize, &map->DescriptorVersion);
        if (EFI_ERROR(status) || map->DescriptorSize < sizeof(EFI_MEMORY_DESCRIPTOR) ||
            map->MapBytes > map->BufferCapacity) return EFI_INVALID_PARAMETER;
    }
    return EFI_INVALID_PARAMETER;
}

EFI_STATUS orbi_legacy_efi_main(EFI_HANDLE image, EFI_SYSTEM_TABLE *system) {
    (void)image;
    if (system == (EFI_SYSTEM_TABLE *)0 || system->ConOut == (void *)0 ||
        system->ConOut->OutputString == (void *)0 || system->BootServices == (void *)0) {
        return EFI_INVALID_PARAMETER;
    }
    system->ConOut->OutputString(system->ConOut, banner);
    /* Do not ExitBootServices without a verified kernel image and finalized
     * handoff block. The retry routine above is reserved for that integration.
     */
    return EFI_SUCCESS;
}
