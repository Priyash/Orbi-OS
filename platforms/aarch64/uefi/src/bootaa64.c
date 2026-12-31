/* Development-only AArch64 UEFI loader.
 * Unsigned development boot is explicit and is never a production policy.
 * Production boot remains fail-closed until signed manifest/trust-store,
 * rollback protection, TPM2 session authorization and hardware qualification
 * are implemented and independently reviewed.
 */
#include <stddef.h>
#include <stdint.h>
#include "../../kernel/src/kernel_image.h"
#include "../../kernel/src/boot_handoff.h"
#include "../../kernel/src/memory_map.h"
#include "../../../x86_64/uefi/src/kernel_manifest.h"
#include "../../../x86_64/uefi/src/kernel_trust_store.h"
#include "../../../x86_64/uefi/src/sha256.h"
#include "../../../x86_64/uefi/crypto/include/orbi_ed25519.h"

#define EFIAPI
#define EFI_ERROR(s) (((int64_t)(s)) < 0)
#define EFI_SUCCESS 0ULL
#define EFI_INVALID_PARAMETER (0x8000000000000002ULL)
#define EFI_UNSUPPORTED (0x8000000000000003ULL)
#define EFI_BUFFER_TOO_SMALL (0x8000000000000005ULL)
#define EFI_OUT_OF_RESOURCES (0x8000000000000009ULL)
#define EFI_SECURITY_VIOLATION (0x800000000000001aULL)
#define EFI_ALLOCATE_ANY_PAGES 0U
#define EFI_ALLOCATE_ADDRESS 2U
#define EFI_LOADER_CODE 1U
#define EFI_LOADER_DATA 2U
#define EFI_PAGE_BYTES 4096ULL
#define EFI_FILE_MODE_READ 1ULL
#define EFI_MAP_SLACK_DESCRIPTORS 16U
#define EFI_MAX_EXIT_ATTEMPTS 4U
#ifndef ORBI_AARCH64_DEV_UNSIGNED_BOOT
#define ORBI_AARCH64_DEV_UNSIGNED_BOOT 0
#endif
#ifndef ORBI_AARCH64_IDENTITY_MAP_HANDOFF
#define ORBI_AARCH64_IDENTITY_MAP_HANDOFF 0
#endif

typedef uint64_t EFI_STATUS;
typedef uint64_t EFI_UINTN;
typedef uint16_t EFI_CHAR16;
typedef void *EFI_HANDLE;
typedef uint64_t EFI_PHYSICAL_ADDRESS;

typedef struct { uint32_t Data1; uint16_t Data2, Data3; uint8_t Data4[8]; } EFI_GUID;
typedef struct { uint64_t Signature; uint32_t Revision, HeaderSize, CRC32, Reserved; } EFI_TABLE_HEADER;
typedef struct { uint32_t Type, Pad; uint64_t PhysicalStart, VirtualStart, NumberOfPages, Attribute; } EFI_MEMORY_DESCRIPTOR;

typedef struct EFI_FILE_PROTOCOL EFI_FILE_PROTOCOL;
struct EFI_FILE_PROTOCOL {
    uint64_t Revision;
    EFI_STATUS (EFIAPI *Open)(EFI_FILE_PROTOCOL *, EFI_FILE_PROTOCOL **, EFI_CHAR16 *, uint64_t, uint64_t);
    EFI_STATUS (EFIAPI *Close)(EFI_FILE_PROTOCOL *);
    void *Delete;
    EFI_STATUS (EFIAPI *Read)(EFI_FILE_PROTOCOL *, EFI_UINTN *, void *);
    void *Write, *GetPosition, *SetPosition;
    EFI_STATUS (EFIAPI *GetInfo)(EFI_FILE_PROTOCOL *, EFI_GUID *, EFI_UINTN *, void *);
    void *SetInfo, *Flush;
    void *OpenEx, *ReadEx, *WriteEx, *FlushEx;
};
typedef struct { uint64_t Revision; EFI_STATUS (EFIAPI *OpenVolume)(void *, EFI_FILE_PROTOCOL **); } EFI_SIMPLE_FILE_SYSTEM_PROTOCOL;
typedef struct {
    uint32_t Revision;
    EFI_HANDLE ParentHandle;
    void *SystemTable;
    EFI_HANDLE DeviceHandle;
    void *FilePath, *Reserved;
    uint32_t LoadOptionsSize;
    void *LoadOptions;
    void *ImageBase;
    uint64_t ImageSize;
    uint32_t ImageCodeType, ImageDataType;
    void *Unload;
} EFI_LOADED_IMAGE_PROTOCOL;

typedef struct {
    EFI_TABLE_HEADER Hdr;
    void *RaiseTPL, *RestoreTPL;
    EFI_STATUS (EFIAPI *AllocatePages)(uint32_t, uint32_t, EFI_UINTN, EFI_PHYSICAL_ADDRESS *);
    EFI_STATUS (EFIAPI *FreePages)(EFI_PHYSICAL_ADDRESS, EFI_UINTN);
    EFI_STATUS (EFIAPI *GetMemoryMap)(EFI_UINTN *, EFI_MEMORY_DESCRIPTOR *, EFI_UINTN *, EFI_UINTN *, uint32_t *);
    EFI_STATUS (EFIAPI *AllocatePool)(uint32_t, EFI_UINTN, void **);
    EFI_STATUS (EFIAPI *FreePool)(void *);
    void *CreateEvent, *SetTimer, *WaitForEvent, *SignalEvent, *CloseEvent, *CheckEvent;
    void *InstallProtocolInterface, *ReinstallProtocolInterface, *UninstallProtocolInterface;
    EFI_STATUS (EFIAPI *HandleProtocol)(EFI_HANDLE, EFI_GUID *, void **);
    void *Reserved, *RegisterProtocolNotify, *LocateHandle, *LocateDevicePath, *InstallConfigurationTable;
    void *LoadImage, *StartImage, *Exit, *UnloadImage;
    EFI_STATUS (EFIAPI *ExitBootServices)(EFI_HANDLE, EFI_UINTN);
    void *GetNextMonotonicCount, *Stall, *SetWatchdogTimer, *ConnectController, *DisconnectController;
    void *OpenProtocol, *CloseProtocol, *OpenProtocolInformation, *ProtocolsPerHandle, *LocateHandleBuffer;
    void *LocateProtocol, *InstallMultipleProtocolInterfaces, *UninstallMultipleProtocolInterfaces;
    void *CalculateCrc32, *CopyMem, *SetMem, *CreateEventEx;
} EFI_BOOT_SERVICES;

typedef struct { EFI_STATUS (EFIAPI *Reset)(void *, uint8_t); EFI_STATUS (EFIAPI *OutputString)(void *, EFI_CHAR16 *); } EFI_SIMPLE_TEXT_OUTPUT_PROTOCOL;

typedef struct {
    EFI_TABLE_HEADER Hdr;
    void *GetTime, *SetTime, *GetWakeupTime, *SetWakeupTime;
    void *SetVirtualAddressMap, *ConvertPointer;
    EFI_STATUS (EFIAPI *GetVariable)(EFI_CHAR16 *, EFI_GUID *, uint32_t *, EFI_UINTN *, void *);
} EFI_RUNTIME_SERVICES;

typedef struct {
    EFI_TABLE_HEADER Hdr;
    EFI_CHAR16 *FirmwareVendor;
    uint32_t FirmwareRevision;
    EFI_HANDLE ConsoleInHandle;
    void *ConIn;
    EFI_HANDLE ConsoleOutHandle;
    EFI_SIMPLE_TEXT_OUTPUT_PROTOCOL *ConOut;
    EFI_HANDLE StandardErrorHandle;
    void *StdErr;
    void *RuntimeServices;
    EFI_BOOT_SERVICES *BootServices;
    EFI_UINTN NumberOfTableEntries;
    void *ConfigurationTable;
} EFI_SYSTEM_TABLE;

typedef struct {
    uint64_t Size;
    uint64_t FileSize;
    uint64_t PhysicalSize;
    uint8_t CreateTime[16], LastAccessTime[16], ModificationTime[16];
    uint64_t Attribute;
    EFI_CHAR16 FileName[1];
} EFI_FILE_INFO;

_Static_assert(offsetof(EFI_FILE_INFO, FileSize) == 8U, "EFI_FILE_INFO FileSize offset");
_Static_assert(offsetof(EFI_FILE_INFO, PhysicalSize) == 16U, "EFI_FILE_INFO PhysicalSize offset");
_Static_assert(offsetof(EFI_FILE_INFO, CreateTime) == 24U, "EFI_FILE_INFO CreateTime offset");
_Static_assert(offsetof(EFI_FILE_INFO, Attribute) == 72U, "EFI_FILE_INFO Attribute offset");
_Static_assert(offsetof(EFI_FILE_INFO, FileName) == 80U, "EFI_FILE_INFO FileName offset");

static EFI_GUID loaded_image_guid = {0x5b1b31a1,0x9562,0x11d2,{0x8e,0x3f,0x00,0xa0,0xc9,0x69,0x72,0x3b}};
static EFI_GUID simple_fs_guid = {0x964e5b22,0x6459,0x11d2,{0x8e,0x39,0x00,0xa0,0xc9,0x69,0x72,0x3b}};
static EFI_CHAR16 validated_message[] = {'O','r','b','i',' ','A','A','r','c','h','6','4',' ','U','E','F','I',':',' ','E','L','F',' ','v','a','l','i','d','a','t','e','d',';',' ','t','r','a','n','s','f','e','r',' ','d','i','s','a','b','l','e','d',' ','p','e','n','d','i','n','g',' ','M','M','U',' ','h','a','n','d','o','f','f','.',0};
static EFI_CHAR16 invalid_message[] = {'O','r','b','i',' ','A','A','r','c','h','6','4',' ','U','E','F','I',':',' ','k','e','r','n','e','l',' ','E','L','F',' ','v','a','l','i','d','a','t','i','o','n',' ','f','a','i','l','e','d','.',0};
#if !ORBI_AARCH64_DEV_UNSIGNED_BOOT
static EFI_GUID global_variable_guid = {0x8be4df61,0x93ca,0x11d2,{0xaa,0x0d,0x00,0xe0,0x98,0x03,0x2b,0x8c}};
static EFI_GUID orbi_trust_variable_guid = {0x4f524249,0x4b59,0x5354,{0x9a,0xc1,0x2e,0x3d,0x4f,0x52,0x42,0x49}};
static EFI_CHAR16 secure_boot_name[] = {'S','e','c','u','r','e','B','o','o','t',0};
static EFI_CHAR16 setup_mode_name[] = {'S','e','t','u','p','M','o','d','e',0};
static EFI_CHAR16 audit_mode_name[] = {'A','u','d','i','t','M','o','d','e',0};
static EFI_CHAR16 trust_store_name[] = {'O','r','b','i','T','r','u','s','t','K','e','y','s',0};
static EFI_CHAR16 manifest_path[] = {'\\','E','F','I','\\','O','R','B','I','\\','K','E','R','N','E','L','.','M','A','N',0};
#endif
static EFI_GUID file_info_guid = {0x09576e92,0x6d3f,0x11d2,{0x8e,0x39,0x00,0xa0,0xc9,0x69,0x72,0x3b}};
static EFI_CHAR16 kernel_path[] = {'\\','E','F','I','\\','O','R','B','I','\\','K','E','R','N','E','L','.','E','L','F',0};

static EFI_BOOT_SERVICES *g_bs;
static EFI_SIMPLE_TEXT_OUTPUT_PROTOCOL *g_console;
static EFI_CHAR16 msg_loaded[] = {'O','r','b','i',':',' ','L','o','a','d','e','d','I','m','a','g','e',' ','O','K',0};
static EFI_CHAR16 msg_fs[] = {'O','r','b','i',':',' ','S','i','m','p','l','e','F','S',' ','O','K',0};
static EFI_CHAR16 msg_root[] = {'O','r','b','i',':',' ','r','o','o','t',' ','v','o','l','u','m','e',' ','O','K',0};
static EFI_CHAR16 msg_file[] = {'O','r','b','i',':',' ','k','e','r','n','e','l',' ','f','i','l','e',' ','o','p','e','n','e','d',0};
static EFI_CHAR16 msg_info_query_error[] = {'O','r','b','i',':',' ','G','e','t','I','n','f','o',' ','q','u','e','r','y',' ','f','a','i','l','e','d',0};
static EFI_CHAR16 msg_info_data_error[] = {'O','r','b','i',':',' ','G','e','t','I','n','f','o',' ','d','a','t','a',' ','f','a','i','l','e','d',0};
static EFI_CHAR16 msg_file_size_error[] = {'O','r','b','i',':',' ','f','i','l','e',' ','s','i','z','e',' ','i','n','v','a','l','i','d',0};
static EFI_CHAR16 msg_info[] = {'O','r','b','i',':',' ','k','e','r','n','e','l',' ','f','i','l','e',' ','i','n','f','o',' ','O','K',0};
static EFI_CHAR16 msg_read[] = {'O','r','b','i',':',' ','k','e','r','n','e','l',' ','f','i','l','e',' ','r','e','a','d',' ','O','K',0};
static EFI_CHAR16 msg_read_error[] = {'O','r','b','i',':',' ','k','e','r','n','e','l',' ','f','i','l','e',' ','r','e','a','d',' ','f','a','i','l','e','d',0};

static void console_write(EFI_CHAR16 *message) {
    if (g_console && g_console->OutputString) (void)g_console->OutputString(g_console, message);
}

static void *zero_alloc(EFI_UINTN bytes) {
    void *result = 0;
    if (!g_bs || !g_bs->AllocatePool || EFI_ERROR(g_bs->AllocatePool(EFI_LOADER_DATA, bytes, &result))) return 0;
    for (EFI_UINTN i = 0; i < bytes; ++i) ((uint8_t *)result)[i] = 0;
    return result;
}

static EFI_STATUS read_uefi_file(EFI_HANDLE image, EFI_CHAR16 *path, uint64_t maximum, uint8_t **buffer, EFI_UINTN *length) {
    EFI_LOADED_IMAGE_PROTOCOL *loaded = 0;
    EFI_SIMPLE_FILE_SYSTEM_PROTOCOL *filesystem = 0;
    EFI_FILE_PROTOCOL *root = 0, *file = 0;
    EFI_FILE_INFO *info = 0;
    EFI_UINTN info_bytes = 0, read_bytes;
    EFI_STATUS status;

    status = g_bs->HandleProtocol(image, &loaded_image_guid, (void **)&loaded);
    if (EFI_ERROR(status) || !loaded || !loaded->DeviceHandle) return EFI_SECURITY_VIOLATION;
    console_write(msg_loaded);
    status = g_bs->HandleProtocol(loaded->DeviceHandle, &simple_fs_guid, (void **)&filesystem);
    if (EFI_ERROR(status) || !filesystem || !filesystem->OpenVolume) return EFI_SECURITY_VIOLATION;
    console_write(msg_fs);
    status = filesystem->OpenVolume(filesystem, &root);
    if (EFI_ERROR(status) || !root) return status;
    console_write(msg_root);
    status = root->Open(root, &file, path, EFI_FILE_MODE_READ, 0);
    if (EFI_ERROR(status) || !file) { root->Close(root); return EFI_SECURITY_VIOLATION; }
    console_write(msg_file);

    status = file->GetInfo(file, &file_info_guid, &info_bytes, 0);
    if (status != EFI_BUFFER_TOO_SMALL || info_bytes < 82 || info_bytes > 4096) {
        console_write(msg_info_query_error);
        file->Close(file); root->Close(root); return EFI_SECURITY_VIOLATION;
    }
    info = (EFI_FILE_INFO *)zero_alloc(info_bytes);
    if (!info) { file->Close(file); root->Close(root); return EFI_OUT_OF_RESOURCES; }
    status = file->GetInfo(file, &file_info_guid, &info_bytes, info);
    if (EFI_ERROR(status)) {
        console_write(msg_info_data_error);
        g_bs->FreePool(info); file->Close(file); root->Close(root); return EFI_SECURITY_VIOLATION;
    }
    if (info->FileSize == 0 || info->FileSize > maximum ||
        info->FileSize > (uint64_t)(EFI_UINTN)-1) {
        console_write(msg_file_size_error);
        g_bs->FreePool(info); file->Close(file); root->Close(root); return EFI_SECURITY_VIOLATION;
    }
    *length = (EFI_UINTN)info->FileSize;
    console_write(msg_info);
    g_bs->FreePool(info);
    *buffer = (uint8_t *)zero_alloc(*length);
    if (!*buffer) { file->Close(file); root->Close(root); return EFI_OUT_OF_RESOURCES; }
    read_bytes = *length;
    status = file->Read(file, &read_bytes, *buffer);
    file->Close(file);
    root->Close(root);
    if (EFI_ERROR(status) || read_bytes != *length) {
        console_write(msg_read_error);
        g_bs->FreePool(*buffer); *buffer = 0; return EFI_SECURITY_VIOLATION;
    }
    console_write(msg_read);
    return EFI_SUCCESS;
}

static EFI_STATUS read_kernel(EFI_HANDLE image, uint8_t **buffer, EFI_UINTN *length) {
    return read_uefi_file(image, kernel_path, ORBI_AARCH64_ELF_MAX_IMAGE_BYTES, buffer, length);
}
#if !ORBI_AARCH64_DEV_UNSIGNED_BOOT
static int read_uefi_flag(EFI_RUNTIME_SERVICES *runtime, EFI_CHAR16 *name, uint8_t *value) {
    EFI_UINTN size = 1; uint32_t attributes = 0;
    EFI_STATUS status = runtime->GetVariable(name, &global_variable_guid, &attributes, &size, value);
    return !EFI_ERROR(status) && size == 1;
}
static int load_authenticated_trust_store(EFI_SYSTEM_TABLE *system, ORBI_TRUST_STORE *store) {
    EFI_RUNTIME_SERVICES *runtime; uint8_t secure_boot=0, setup_mode=1, audit_mode=1;
    uint32_t attributes=0; EFI_UINTN size=0, allocated_size; EFI_STATUS status; uint8_t *bytes;
    if(!system||!system->RuntimeServices||!store)return 0;
    runtime=(EFI_RUNTIME_SERVICES *)system->RuntimeServices;
    if(!runtime->GetVariable||!read_uefi_flag(runtime,secure_boot_name,&secure_boot)||
       !read_uefi_flag(runtime,setup_mode_name,&setup_mode)||!read_uefi_flag(runtime,audit_mode_name,&audit_mode))return 0;
    status=runtime->GetVariable(trust_store_name,&orbi_trust_variable_guid,&attributes,&size,0);
    if(status!=EFI_BUFFER_TOO_SMALL||size<ORBI_TRUST_STORE_HEADER_BYTES||size>ORBI_TRUST_STORE_MAX_BYTES)return 0;
    allocated_size=size;bytes=(uint8_t *)zero_alloc(size);if(!bytes)return 0;
    status=runtime->GetVariable(trust_store_name,&orbi_trust_variable_guid,&attributes,&size,bytes);
    if(EFI_ERROR(status)||size!=allocated_size||
       !orbi_trust_store_policy_valid(secure_boot,setup_mode,audit_mode,attributes)||
       !orbi_trust_store_parse(bytes,(size_t)size,store)){(void)g_bs->FreePool(bytes);return 0;}
    (void)g_bs->FreePool(bytes);return 1;
}
static int authenticate_kernel_manifest(EFI_HANDLE image,const uint8_t *kernel,EFI_UINTN kernel_bytes,
                                        const orbi_aarch64_elf64_info *elf,ORBI_TRUST_STORE *store,
                                        uint64_t *rollback_index) {
    uint8_t *manifest_bytes=0,digest[32],public_key[32];EFI_UINTN manifest_size=0;
    ORBI_KERNEL_MANIFEST manifest;ORBI_ED25519_PUBLIC_KEY key;ORBI_ED25519_MESSAGE message;
    ORBI_ED25519_SIGNATURE signature;EFI_STATUS status;
    if(!kernel||!store||!rollback_index)return 0;
    status=read_uefi_file(image,manifest_path,ORBI_KERNEL_MANIFEST_BYTES,&manifest_bytes,&manifest_size);
    if(EFI_ERROR(status))return 0;
    int valid=orbi_kernel_manifest_parse_arch(manifest_bytes,(size_t)manifest_size,
                                               ORBI_KERNEL_ARCH_AARCH64,&manifest);
    (void)g_bs->FreePool(manifest_bytes);
    if(!valid||!elf||elf->entry<elf->minimum_address||
       manifest.image_size!=(uint64_t)kernel_bytes||
       manifest.entry_offset!=elf->entry-elf->minimum_address||
       !orbi_trust_store_lookup(store,manifest.key_id,public_key)||
       !orbi_kernel_manifest_canonical_message(&manifest,message.bytes))return 0;
    orbi_sha256(kernel,(size_t)kernel_bytes,digest);
    for(size_t i=0;i<sizeof(digest);i++)if(digest[i]!=manifest.image_sha256[i])return 0;
    for(size_t i=0;i<sizeof(public_key);i++)key.bytes[i]=public_key[i];
    for(size_t i=0;i<sizeof(signature.bytes);i++)signature.bytes[i]=manifest.signature[i];
    if(orbi_ed25519_verify(key,message,signature)!=1)return 0;
    *rollback_index=manifest.rollback_index;return 1;
}
#endif

static int allocate_at(void *context, uint64_t base, uint64_t bytes) {
    EFI_PHYSICAL_ADDRESS address = base;
    EFI_UINTN pages;
    (void)context;
    if (bytes == 0 || (bytes & (EFI_PAGE_BYTES - 1U)) != 0) return 0;
    pages = (EFI_UINTN)(bytes / EFI_PAGE_BYTES);
    EFI_STATUS status = g_bs->AllocatePages(EFI_ALLOCATE_ADDRESS, EFI_LOADER_CODE, pages, &address);
    if (EFI_ERROR(status)) return 0;
    if (address != base) { (void)g_bs->FreePages(address, pages); return 0; }
    return 1;
}
static void release_at(void *context, uint64_t base, uint64_t bytes) {
    (void)context;
    if (bytes && (bytes & (EFI_PAGE_BYTES - 1U)) == 0)
        (void)g_bs->FreePages(base, (EFI_UINTN)(bytes / EFI_PAGE_BYTES));
}
static void copy_to_physical(void *context, uint64_t destination, const void *source, uint64_t bytes) {
    volatile uint8_t *dst = (volatile uint8_t *)(uintptr_t)destination;
    const uint8_t *src = (const uint8_t *)source;
    (void)context;
    for (uint64_t i = 0; i < bytes; ++i) dst[i] = src[i];
}
static void zero_physical(void *context, uint64_t destination, uint64_t bytes) {
    volatile uint8_t *dst = (volatile uint8_t *)(uintptr_t)destination;
    (void)context;
    for (uint64_t i = 0; i < bytes; ++i) dst[i] = 0;
}
static void synchronize_instruction_cache(uint64_t start, uint64_t bytes) {
    uint64_t ctr, data_line_bytes, instruction_line_bytes, address, end = start + bytes;
    __asm__ volatile("mrs %0, ctr_el0" : "=r"(ctr));
    data_line_bytes = 4ULL << ((ctr >> 16) & 0xfU);
    instruction_line_bytes = 4ULL << (ctr & 0xfU);
    for (address = start & ~(data_line_bytes - 1U); address < end; address += data_line_bytes)
        __asm__ volatile("dc cvau, %0" :: "r"(address) : "memory");
    __asm__ volatile("dsb ish" ::: "memory");
    for (address = start & ~(instruction_line_bytes - 1U); address < end; address += instruction_line_bytes)
        __asm__ volatile("ic ivau, %0" :: "r"(address) : "memory");
    __asm__ volatile("dsb ish; isb" ::: "memory");
}

static uint16_t read_le16(const uint8_t *p) {
    return (uint16_t)((uint16_t)p[0] | ((uint16_t)p[1] << 8));
}
static uint32_t read_le32(const uint8_t *p) {
    return (uint32_t)p[0] | ((uint32_t)p[1] << 8) |
           ((uint32_t)p[2] << 16) | ((uint32_t)p[3] << 24);
}
static uint64_t read_le64(const uint8_t *p) {
    uint64_t value = 0;
    for (unsigned i = 0; i < 8; ++i) value |= (uint64_t)p[i] << (i * 8U);
    return value;
}
static int validate_allocated_segments(const uint8_t *kernel, EFI_UINTN kernel_bytes,
                                       const orbi_aarch64_elf64_info *elf,
                                       const EFI_MEMORY_DESCRIPTOR *map,
                                       EFI_UINTN map_bytes, EFI_UINTN descriptor_bytes,
                                       uint32_t descriptor_version,
                                       uint64_t stack_base, uint64_t stack_size) {
    uint64_t phoff = read_le64(kernel + 32);
    uint16_t phnum = read_le16(kernel + 56);
    uint16_t validated = 0;
    if (phoff > kernel_bytes ||
        (uint64_t)phnum > ((uint64_t)kernel_bytes - phoff) / 56U) return 0;
    for (uint16_t i = 0; i < phnum; ++i) {
        const uint8_t *ph = kernel + phoff + (uint64_t)i * 56U;
        uint64_t base, memory_bytes, rounded_bytes;
        if (read_le32(ph) != 1U) continue;
        base = read_le64(ph + 24);
        memory_bytes = read_le64(ph + 40);
        if (memory_bytes > UINT64_MAX - (EFI_PAGE_BYTES - 1U)) return 0;
        rounded_bytes = (memory_bytes + EFI_PAGE_BYTES - 1U) & ~(EFI_PAGE_BYTES - 1U);
        if (!orbi_aarch64_validate_memory_map(map, map_bytes, descriptor_bytes,
                                              descriptor_version, base, rounded_bytes,
                                              stack_base, stack_size, 0, 0)) return 0;
        ++validated;
    }
    return validated == elf->segment_count;
}

static EFI_STATUS capture_memory_map(EFI_MEMORY_DESCRIPTOR **map, EFI_UINTN *map_bytes,
                                     EFI_UINTN *map_capacity, EFI_UINTN *map_key,
                                     EFI_UINTN *descriptor_bytes,
                                     uint32_t *descriptor_version) {
    for (unsigned attempt = 0; attempt < 3U; ++attempt) {
        EFI_STATUS status;
        EFI_UINTN required_bytes = 0;
        EFI_UINTN query_key = 0;
        size_t capacity_bytes = 0;

        *map = 0;
        *map_bytes = 0;
        *map_capacity = 0;
        *descriptor_bytes = 0;
        *descriptor_version = 0;
        status = g_bs->GetMemoryMap(&required_bytes, 0, &query_key,
                                    descriptor_bytes, descriptor_version);
        if (status != EFI_BUFFER_TOO_SMALL ||
            *descriptor_bytes < sizeof(EFI_MEMORY_DESCRIPTOR) ||
            *descriptor_bytes > ORBI_AARCH64_UEFI_MEMORY_DESCRIPTOR_MAX_BYTES ||
            !orbi_aarch64_memory_map_capacity((size_t)required_bytes,
                                              (size_t)*descriptor_bytes,
                                              EFI_MAP_SLACK_DESCRIPTORS,
                                              &capacity_bytes))
            return EFI_SECURITY_VIOLATION;

        *map_capacity = (EFI_UINTN)capacity_bytes;
        *map = (EFI_MEMORY_DESCRIPTOR *)zero_alloc(*map_capacity);
        if (!*map) {
            *map_capacity = 0;
            return EFI_OUT_OF_RESOURCES;
        }
        *map_bytes = *map_capacity;
        status = g_bs->GetMemoryMap(map_bytes, *map, map_key,
                                    descriptor_bytes, descriptor_version);
        if (status == EFI_BUFFER_TOO_SMALL) {
            g_bs->FreePool(*map);
            *map = 0;
            *map_bytes = 0;
            *map_capacity = 0;
            continue;
        }
        if (EFI_ERROR(status) ||
            *descriptor_bytes < sizeof(EFI_MEMORY_DESCRIPTOR) ||
            *descriptor_bytes > ORBI_AARCH64_UEFI_MEMORY_DESCRIPTOR_MAX_BYTES ||
            *map_bytes == 0 || *map_bytes > *map_capacity ||
            *map_bytes % *descriptor_bytes != 0 ||
            *map_bytes / *descriptor_bytes >
                ORBI_AARCH64_UEFI_MEMORY_DESCRIPTOR_MAX_COUNT) {
            g_bs->FreePool(*map);
            *map = 0;
            *map_bytes = 0;
            *map_capacity = 0;
            return EFI_SECURITY_VIOLATION;
        }
        return EFI_SUCCESS;
    }
    return EFI_BUFFER_TOO_SMALL;
}


static void release_loaded_segments(const uint8_t *kernel, EFI_UINTN kernel_bytes) {
    uint64_t phoff;
    uint16_t phnum;
    if (!kernel || kernel_bytes < 64U) return;
    phoff = read_le64(kernel + 32);
    phnum = read_le16(kernel + 56);
    if (phoff > kernel_bytes ||
        (uint64_t)phnum > ((uint64_t)kernel_bytes - phoff) / 56U) return;
    for (uint16_t i = 0; i < phnum; ++i) {
        const uint8_t *ph = kernel + phoff + (uint64_t)i * 56U;
        uint64_t base, memory_bytes, allocation_bytes;
        if (read_le32(ph) != 1U) continue;
        base = read_le64(ph + 24);
        memory_bytes = read_le64(ph + 40);
        if (memory_bytes == 0 || memory_bytes > UINT64_MAX - (EFI_PAGE_BYTES - 1U))
            continue;
        allocation_bytes = (memory_bytes + EFI_PAGE_BYTES - 1U) &
                           ~(EFI_PAGE_BYTES - 1U);
        release_at(0, base, allocation_bytes);
    }
}

static void cleanup_pre_exit(uint8_t *kernel, EFI_UINTN kernel_bytes,
                             int segments_loaded, EFI_PHYSICAL_ADDRESS stack_base,
                             EFI_UINTN stack_pages, orbi_aarch64_handoff_v2 *handoff,
                             EFI_MEMORY_DESCRIPTOR *memory_map) {
    if (memory_map) (void)g_bs->FreePool(memory_map);
    if (handoff) (void)g_bs->FreePool(handoff);
    if (stack_base) (void)g_bs->FreePages(stack_base, stack_pages);
    if (segments_loaded) release_loaded_segments(kernel, kernel_bytes);
    if (kernel) (void)g_bs->FreePool(kernel);
}

EFI_STATUS EFIAPI efi_main(EFI_HANDLE image, EFI_SYSTEM_TABLE *system) {
    uint8_t *kernel = 0;
#if !ORBI_AARCH64_DEV_UNSIGNED_BOOT
    ORBI_TRUST_STORE trust_store;
    uint64_t rollback_index = 0;
#endif
    EFI_UINTN kernel_bytes = 0;
    orbi_aarch64_elf64_info elf;
    orbi_aarch64_elf64_load_ops load_ops = {0, allocate_at, release_at, copy_to_physical, zero_physical};
    EFI_PHYSICAL_ADDRESS stack_base = 0;
    EFI_MEMORY_DESCRIPTOR *memory_map = 0;
    EFI_UINTN map_bytes = 0, map_capacity = 0, map_key = 0, descriptor_bytes = 0;
    uint32_t descriptor_version = 0;
    orbi_aarch64_handoff_v2 *handoff;
    uint64_t stack_top;
    EFI_STATUS status;
    int exited = 0;
    int segments_loaded = 0;

    if (!system || !system->BootServices) return EFI_INVALID_PARAMETER;
    g_bs = system->BootServices;
    g_console = system->ConOut;
    if (!g_bs->HandleProtocol || !g_bs->AllocatePool || !g_bs->FreePool ||
        !g_bs->AllocatePages || !g_bs->FreePages || !g_bs->GetMemoryMap ||
        !g_bs->ExitBootServices) return EFI_UNSUPPORTED;

    status = read_kernel(image, &kernel, &kernel_bytes);
    if (EFI_ERROR(status)) { console_write(msg_read_error); return status; }
    if (!orbi_aarch64_elf64_validate(kernel, kernel_bytes, &elf)) {
        if (system->ConOut && system->ConOut->OutputString) system->ConOut->OutputString(system->ConOut, invalid_message);
        g_bs->FreePool(kernel); return EFI_SECURITY_VIOLATION;
    }
#if !ORBI_AARCH64_DEV_UNSIGNED_BOOT
    /* Authenticate manifest, trust policy and image digest before any PT_LOAD
       allocation. Rollback/TPM and MMU handoff gates still block transfer. */
    if (!load_authenticated_trust_store(system, &trust_store) ||
        !authenticate_kernel_manifest(image, kernel, kernel_bytes, &elf, &trust_store, &rollback_index)) {
        g_bs->FreePool(kernel);
        return EFI_SECURITY_VIOLATION;
    }
    g_bs->FreePool(kernel);
    return EFI_SECURITY_VIOLATION;
#endif
    if (system->ConOut && system->ConOut->OutputString) system->ConOut->OutputString(system->ConOut, validated_message);
#if !ORBI_AARCH64_IDENTITY_MAP_HANDOFF
    /* PE/COFF discovery, file I/O and ELF validation are implemented. Do not
       transfer control until the ARM64 UEFI translation regime has a proven,
       architecture-correct handoff contract. */
    g_bs->FreePool(kernel);
    return EFI_UNSUPPORTED;
#endif
    if (!orbi_aarch64_elf64_load(kernel, kernel_bytes, &elf, &load_ops)) {
        g_bs->FreePool(kernel); return EFI_OUT_OF_RESOURCES;
    }
    segments_loaded = 1;
    /* The validator rejects dynamic/interpreter images. Synchronize executable
       PT_LOAD ranges after copying before any instruction fetch from them. */
    {
        const uint8_t *bytes = kernel;
        uint64_t phoff = 0;
        uint16_t phnum = (uint16_t)(bytes[56] | ((uint16_t)bytes[57] << 8));
        for (unsigned i = 0; i < 8; ++i) phoff |= (uint64_t)bytes[32 + i] << (i * 8U);
        for (uint16_t i = 0; i < phnum; ++i) {
            const uint8_t *ph = bytes + phoff + (uint64_t)i * 56U;
            uint32_t type = (uint32_t)ph[0] | ((uint32_t)ph[1] << 8) |
                            ((uint32_t)ph[2] << 16) | ((uint32_t)ph[3] << 24);
            uint32_t flags = (uint32_t)ph[4] | ((uint32_t)ph[5] << 8) |
                             ((uint32_t)ph[6] << 16) | ((uint32_t)ph[7] << 24);
            uint64_t address = 0, size = 0;
            for (unsigned j = 0; j < 8; ++j) {
                address |= (uint64_t)ph[24 + j] << (j * 8U);
                size |= (uint64_t)ph[40 + j] << (j * 8U);
            }
            if (type == 1U && (flags & 1U) && size) synchronize_instruction_cache(address, size);
        }
    }
    /* Keep the validated ELF buffer alive through the final memory-map
       capture. Freeing it here would change the map and invalidate its key. */
    status = g_bs->AllocatePages(EFI_ALLOCATE_ANY_PAGES, EFI_LOADER_DATA, 16, &stack_base);
    if (EFI_ERROR(status)) {
        cleanup_pre_exit(kernel, kernel_bytes, segments_loaded, 0, 16, 0, 0);
        return status;
    }
    handoff = (orbi_aarch64_handoff_v2 *)zero_alloc(sizeof(*handoff));
    if (!handoff) {
        cleanup_pre_exit(kernel, kernel_bytes, segments_loaded, stack_base, 16, 0, 0);
        return EFI_OUT_OF_RESOURCES;
    }
    handoff->magic[0]='O'; handoff->magic[1]='R'; handoff->magic[2]='B'; handoff->magic[3]='I';
    handoff->magic[4]='A'; handoff->magic[5]='R'; handoff->magic[6]='6'; handoff->magic[7]='4';
    handoff->version = ORBI_AARCH64_HANDOFF_VERSION;
    handoff->size = ORBI_AARCH64_HANDOFF_BYTES;
    handoff->machine = ORBI_AARCH64_MACHINE;
    handoff->kernel_base = elf.minimum_address;
    handoff->kernel_size = elf.maximum_address - elf.minimum_address;
    if (handoff->kernel_size > ORBI_AARCH64_MAX_KERNEL ||
        (stack_base < elf.maximum_address && elf.minimum_address < stack_base + 16U * EFI_PAGE_BYTES))
        { cleanup_pre_exit(kernel, kernel_bytes, segments_loaded, stack_base, 16, handoff, 0); return EFI_SECURITY_VIOLATION; }
    handoff->kernel_entry = elf.entry;
    handoff->stack_base = stack_base;
    handoff->stack_size = 16U * EFI_PAGE_BYTES;
    stack_top = (stack_base + handoff->stack_size) & ~15ULL;

    status = capture_memory_map(&memory_map, &map_bytes, &map_capacity, &map_key,
                                &descriptor_bytes, &descriptor_version);
    if (EFI_ERROR(status)) {
        cleanup_pre_exit(kernel, kernel_bytes, segments_loaded, stack_base, 16, handoff, memory_map);
        return status;
    }
    if (!validate_allocated_segments(kernel, kernel_bytes, &elf, memory_map,
                                     map_bytes, descriptor_bytes, descriptor_version,
                                     stack_base, handoff->stack_size)) {
        cleanup_pre_exit(kernel, kernel_bytes, segments_loaded, stack_base, 16, handoff, memory_map);
        return EFI_SECURITY_VIOLATION;
    }
    for (unsigned attempt = 0; attempt < EFI_MAX_EXIT_ATTEMPTS; ++attempt) {
        handoff->memory_map_address = (uint64_t)(uintptr_t)memory_map;
        handoff->memory_map_size = map_bytes;
        handoff->memory_descriptor_size = (uint32_t)descriptor_bytes;
        handoff->memory_descriptor_version = descriptor_version;
        status = g_bs->ExitBootServices(image, map_key);
        if (!EFI_ERROR(status)) { exited = 1; break; }
        if (status != EFI_INVALID_PARAMETER) {
            cleanup_pre_exit(kernel, kernel_bytes, segments_loaded, stack_base, 16, handoff, memory_map);
            return status;
        }
        map_bytes = map_capacity;
        status = g_bs->GetMemoryMap(&map_bytes, memory_map, &map_key,
                                    &descriptor_bytes, &descriptor_version);
        if (status == EFI_BUFFER_TOO_SMALL) {
            g_bs->FreePool(memory_map);
            memory_map = 0;
            status = capture_memory_map(&memory_map, &map_bytes, &map_capacity,
                                        &map_key, &descriptor_bytes, &descriptor_version);
        }
        if (EFI_ERROR(status) || descriptor_bytes < sizeof(EFI_MEMORY_DESCRIPTOR) ||
            descriptor_bytes > 256 || map_bytes == 0 || map_bytes > map_capacity ||
            map_bytes % descriptor_bytes != 0 ||
            map_bytes / descriptor_bytes > ORBI_AARCH64_UEFI_MEMORY_DESCRIPTOR_MAX_COUNT)
            { cleanup_pre_exit(kernel, kernel_bytes, segments_loaded, stack_base, 16, handoff, memory_map); return EFI_SECURITY_VIOLATION; }
        if (!validate_allocated_segments(kernel, kernel_bytes, &elf, memory_map,
                                         map_bytes, descriptor_bytes, descriptor_version,
                                         stack_base, handoff->stack_size))
            { cleanup_pre_exit(kernel, kernel_bytes, segments_loaded, stack_base, 16, handoff, memory_map); return EFI_SECURITY_VIOLATION; }
    }
    if (!exited) {
        cleanup_pre_exit(kernel, kernel_bytes, segments_loaded, stack_base, 16, handoff, memory_map);
        return EFI_INVALID_PARAMETER;
    }

    __asm__ volatile(
        "mov sp, %0\n"
        "mov x0, %1\n"
        "mov x1, %2\n"
        "br %3\n"
        :: "r"(stack_top), "r"(handoff), "r"((uint64_t)ORBI_AARCH64_HANDOFF_BYTES),
           "r"(elf.entry) : "memory", "x0", "x1");
    __builtin_unreachable();
}

/* Freestanding compiler support required by aggregate copies in C code. */
void *memcpy(void *destination, const void *source, size_t bytes) {
    uint8_t *dst = (uint8_t *)destination;
    const uint8_t *src = (const uint8_t *)source;
    for (size_t i = 0; i < bytes; ++i) dst[i] = src[i];
    return destination;
}

void *memset(void *destination, int value, size_t bytes) {
    uint8_t *dst = (uint8_t *)destination;
    for (size_t i = 0; i < bytes; ++i) dst[i] = (uint8_t)value;
    return destination;
}
