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
    EFI_STATUS (*AllocatePool)(UINT32, UINTN, void **);\n    EFI_STATUS (*FreePool)(void *); void *CreateEvent; void *SetTimer;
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

#define EFI_SUCCESS 0
#define EFI_INVALID_PARAMETER 2
#define EFI_BUFFER_TOO_SMALL 5
#define EFI_OUT_OF_RESOURCES 9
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
    UINTN MapKey;
    UINTN DescriptorSize;
    UINT32 DescriptorVersion;
} ORBI_MEMORY_MAP;

/* Capture a bounded firmware map. The caller must not allocate/free or print
 * between this capture and ExitBootServices because those operations can
 * invalidate the firmware map key.
 */
EFI_STATUS orbi_capture_memory_map(EFI_BOOT_SERVICES *bs, ORBI_MEMORY_MAP *map) {
    UINTN bytes = 0, key = 0, descriptor_size = 0;
    UINT32 descriptor_version = 0;
    EFI_STATUS status;
    EFI_MEMORY_DESCRIPTOR *buffer = (EFI_MEMORY_DESCRIPTOR *)0;
    if (bs == (EFI_BOOT_SERVICES *)0 || map == (ORBI_MEMORY_MAP *)0 ||
        bs->GetMemoryMap == (void *)0 || bs->AllocatePool == (void *)0) {
        return EFI_INVALID_PARAMETER;
    }
    status = bs->GetMemoryMap(&bytes, buffer, &key, &descriptor_size, &descriptor_version);
    if (status != EFI_BUFFER_TOO_SMALL || descriptor_size < sizeof(EFI_MEMORY_DESCRIPTOR) ||
        bytes == 0 || bytes > EFI_MAX_MEMORY_MAP_BYTES) {
        return EFI_INVALID_PARAMETER;
    }
    bytes += descriptor_size * EFI_MEMORY_MAP_SLACK_DESCRIPTORS;
    status = bs->AllocatePool(EFI_LOADER_DATA, bytes, (void **)&buffer);
    if (EFI_ERROR(status)) return status;
    status = bs->GetMemoryMap(&bytes, buffer, &key, &descriptor_size, &descriptor_version);
    if (EFI_ERROR(status) || descriptor_size < sizeof(EFI_MEMORY_DESCRIPTOR) ||
        descriptor_size == 0 || bytes > EFI_MAX_MEMORY_MAP_BYTES) {
        if (bs->FreePool != (void *)0) bs->FreePool(buffer);
        return EFI_INVALID_PARAMETER;
    }
    map->Descriptors = buffer;
    map->MapBytes = bytes;
    map->MapKey = key;
    map->DescriptorSize = descriptor_size;
    map->DescriptorVersion = descriptor_version;
    return EFI_SUCCESS;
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
        bs->ExitBootServices == (void *)0 || bs->GetMemoryMap == (void *)0) {
        return EFI_INVALID_PARAMETER;
    }
    for (attempt = 0; attempt < 4; ++attempt) {
        status = bs->ExitBootServices(image, map->MapKey);
        if (!EFI_ERROR(status)) return EFI_SUCCESS;
        if (status != EFI_INVALID_PARAMETER) return status;
        map->MapBytes = EFI_MAX_MEMORY_MAP_BYTES;
        status = bs->GetMemoryMap(&map->MapBytes, map->Descriptors, &map->MapKey,
                                  &map->DescriptorSize, &map->DescriptorVersion);
        if (EFI_ERROR(status) || map->DescriptorSize < sizeof(EFI_MEMORY_DESCRIPTOR) ||
            map->MapBytes > EFI_MAX_MEMORY_MAP_BYTES) return EFI_INVALID_PARAMETER;
    }
    return EFI_INVALID_PARAMETER;
}

EFI_STATUS efi_main(EFI_HANDLE image, EFI_SYSTEM_TABLE *system) {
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
