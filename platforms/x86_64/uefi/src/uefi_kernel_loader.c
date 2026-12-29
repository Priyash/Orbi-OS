/* Hardened UEFI ELF loader. Unsigned loading is compiled only for QEMU CI.
 * Production boot remains disabled until Secure Boot + TPM provisioning and
 * hardware qualification are complete; the qualified path is compile-tested.
 */
#include <stdint.h>
#include <stddef.h>
#include "kernel_image.h"
#include "kernel_manifest.h"
#include "kernel_trust_store.h"
#include "tpm2_nv_counter.h"
#include "sha256.h"
#include "orbi_ed25519.h"

typedef uint64_t EFI_STATUS, UINTN, EFI_PHYSICAL_ADDRESS;
typedef void *EFI_HANDLE;
typedef uint16_t CHAR16;
typedef struct { uint32_t Data1; uint16_t Data2,Data3; uint8_t Data4[8]; } EFI_GUID;
typedef struct { uint64_t Signature; uint32_t Revision,HeaderSize,CRC32,Reserved; } EFI_TABLE_HEADER;
typedef struct { uint32_t Type,Pad; uint64_t PhysicalStart,VirtualStart,NumberOfPages,Attribute; } EFI_MEMORY_DESCRIPTOR;
typedef struct EFI_FILE EFI_FILE;
struct EFI_FILE {
 uint64_t Revision;
 EFI_STATUS (*Open)(EFI_FILE *,EFI_FILE **,CHAR16 *,uint64_t,uint64_t);
 EFI_STATUS (*Close)(EFI_FILE *);
 void *Delete;
 EFI_STATUS (*Read)(EFI_FILE *,UINTN *,void *);
 void *Write,*GetPosition,*SetPosition;
 EFI_STATUS (*GetInfo)(EFI_FILE *,EFI_GUID *,UINTN *,void *);
 void *SetInfo,*Flush;
};
typedef struct { uint64_t Revision; EFI_STATUS (*OpenVolume)(void *,EFI_FILE **); } EFI_SIMPLE_FS;
typedef struct {
 uint32_t Revision; EFI_HANDLE ParentHandle; void *SystemTable; EFI_HANDLE DeviceHandle;
 void *FilePath,*Reserved; uint32_t LoadOptionsSize; void *LoadOptions;
 void *ImageBase; uint64_t ImageSize; uint32_t ImageCodeType,ImageDataType; void *Unload;
} EFI_LOADED_IMAGE;
typedef struct EFI_TEXT_OUT EFI_TEXT_OUT;
struct EFI_TEXT_OUT { EFI_STATUS (*Reset)(EFI_TEXT_OUT *,uint8_t); EFI_STATUS (*OutputString)(EFI_TEXT_OUT *,CHAR16 *); void *rest[8]; };
typedef struct {
 EFI_TABLE_HEADER Hdr;
 void *RaiseTPL,*RestoreTPL;
 EFI_STATUS (*AllocatePages)(uint32_t,uint32_t,uint64_t,uint64_t *);
 EFI_STATUS (*FreePages)(uint64_t,uint64_t);
 EFI_STATUS (*GetMemoryMap)(UINTN *,EFI_MEMORY_DESCRIPTOR *,UINTN *,UINTN *,uint32_t *);
 EFI_STATUS (*AllocatePool)(uint32_t,UINTN,void **);
 EFI_STATUS (*FreePool)(void *);
 void *CreateEvent,*SetTimer,*WaitForEvent,*SignalEvent,*CloseEvent,*CheckEvent;
 void *InstallProtocolInterface,*ReinstallProtocolInterface,*UninstallProtocolInterface;
 EFI_STATUS (*HandleProtocol)(EFI_HANDLE,EFI_GUID *,void **);
 void *Reserved,*RegisterProtocolNotify,*LocateHandle,*LocateDevicePath,*InstallConfigurationTable;
 void *LoadImage,*StartImage,*Exit,*UnloadImage;
 EFI_STATUS (*ExitBootServices)(EFI_HANDLE,UINTN);
 void *GetNextMonotonicCount,*Stall,*SetWatchdogTimer,*ConnectController,*DisconnectController;
 void *OpenProtocol,*CloseProtocol,*OpenProtocolInformation,*ProtocolsPerHandle,*LocateHandleBuffer;
 EFI_STATUS (*LocateProtocol)(EFI_GUID *,void *,void **);
 void *InstallMultipleProtocolInterfaces,*UninstallMultipleProtocolInterfaces,*CalculateCrc32,*CopyMem,*SetMem,*CreateEventEx;
} EFI_BOOT_SERVICES;
typedef struct {
 EFI_TABLE_HEADER Hdr;
 void *GetTime,*SetTime,*GetWakeupTime,*SetWakeupTime,*SetVirtualAddressMap,*ConvertPointer;
 EFI_STATUS (*GetVariable)(CHAR16 *,EFI_GUID *,uint32_t *,UINTN *,void *);
} EFI_RUNTIME_SERVICES;
typedef struct EFI_TCG2_PROTOCOL EFI_TCG2_PROTOCOL;
struct EFI_TCG2_PROTOCOL {
 void *GetCapability,*GetEventLog,*HashLogExtendEvent;
 EFI_STATUS (*SubmitCommand)(EFI_TCG2_PROTOCOL *,uint32_t,uint8_t *,uint32_t,uint8_t *);
};
typedef struct {
 EFI_TABLE_HEADER Hdr; CHAR16 *FirmwareVendor; uint32_t FirmwareRevision;
 EFI_HANDLE ConsoleInHandle; void *ConIn; EFI_HANDLE ConsoleOutHandle; EFI_TEXT_OUT *ConOut;
 EFI_HANDLE StandardErrorHandle; void *StdErr; void *RuntimeServices; EFI_BOOT_SERVICES *BootServices;
 UINTN NumberOfTableEntries; void *ConfigurationTable;
} EFI_SYSTEM_TABLE;
typedef struct {
 uint8_t magic[8]; uint16_t version,size; uint32_t arch; uint64_t map_key;
 uint32_t descriptor_version,descriptor_size; uint64_t kernel_base,kernel_size,kernel_entry;
 uint8_t digest[32]; uint64_t framebuffer_base,framebuffer_size,acpi_rsdp; uint32_t region_count;
 uint64_t memory_map_address,memory_map_bytes,stack_base,stack_bytes;
} ORBI_HANDOFF;
typedef struct { uint8_t ident[16]; uint16_t type,machine; uint32_t version; uint64_t entry,phoff,shoff; uint32_t flags; uint16_t ehsize,phentsize,phnum,shentsize,shnum,shstrndx; } ELF_HDR;
typedef struct { uint32_t type,flags; uint64_t offset,vaddr,paddr,filesz,memsz,align; } ELF_PH;
typedef char ORBI_HANDOFF_SIZE_ASSERT[(sizeof(ORBI_HANDOFF)==152)?1:-1];
typedef char ORBI_HANDOFF_BASE_OFFSET_ASSERT[(__builtin_offsetof(ORBI_HANDOFF,kernel_base)==32)?1:-1];
typedef char ORBI_HANDOFF_MAP_OFFSET_ASSERT[(__builtin_offsetof(ORBI_HANDOFF,memory_map_address)==120)?1:-1];
typedef char ORBI_HANDOFF_STACK_OFFSET_ASSERT[(__builtin_offsetof(ORBI_HANDOFF,stack_base)==136)?1:-1];
#define EFI_SUCCESS 0ULL
#define EFIERR(x) (0x8000000000000000ULL|(x))
#define EFI_INVALID_PARAMETER EFIERR(2)
#define EFI_OUT_OF_RESOURCES EFIERR(9)
#define EFI_SECURITY_VIOLATION EFIERR(26)
#define EFI_BUFFER_TOO_SMALL EFIERR(5)

#define EFI_LOADER_CODE 1U
#define EFI_LOADER_DATA 2U
#define ALLOCATE_ANY_PAGES 0U
#define ALLOCATE_ADDRESS 2U
#define PAGE_SIZE 4096ULL
#define MAX_KERNEL_BYTES (512ULL*1024ULL*1024ULL)
#define MAX_MAP_BYTES (1024ULL*1024ULL)
#define EFI_ERROR(s) (((s)&(1ULL<<63))!=0)
#define PT_LOAD 1U
#ifndef ORBI_DEV_UNSIGNED_BOOT
#define ORBI_DEV_UNSIGNED_BOOT 0
#endif
#ifndef ORBI_PRODUCTION_BOOT_QUALIFIED
#define ORBI_PRODUCTION_BOOT_QUALIFIED 0
#endif

static EFI_GUID loaded_image_guid={0x5b1b31a1,0x9562,0x11d2,{0x8e,0x3f,0x00,0xa0,0xc9,0x69,0x72,0x3b}};
static EFI_GUID simple_fs_guid={0x964e5b22,0x6459,0x11d2,{0x8e,0x39,0x00,0xa0,0xc9,0x69,0x72,0x3b}};
static EFI_GUID file_info_guid={0x09576e92,0x6d3f,0x11d2,{0x8e,0x39,0x00,0xa0,0xc9,0x69,0x72,0x3b}};
#if !ORBI_DEV_UNSIGNED_BOOT
static EFI_GUID global_variable_guid={0x8be4df61,0x93ca,0x11d2,{0xaa,0x0d,0x00,0xe0,0x98,0x03,0x2b,0x8c}};
static EFI_GUID orbi_trust_variable_guid={0x4f524249,0x4b59,0x5354,{0x9a,0xc1,0x2e,0x3d,0x4f,0x52,0x42,0x49}};
static CHAR16 secure_boot_name[]={'S','e','c','u','r','e','B','o','o','t',0};
static CHAR16 setup_mode_name[]={'S','e','t','u','p','M','o','d','e',0};
static CHAR16 audit_mode_name[]={'A','u','d','i','t','M','o','d','e',0};
static CHAR16 trust_store_name[]={'O','r','b','i','T','r','u','s','t','K','e','y','s',0};
#if ORBI_PRODUCTION_BOOT_QUALIFIED
static EFI_GUID tcg2_protocol_guid={0x607f766c,0x7455,0x42be,{0x93,0x0b,0xe4,0xd7,0x6d,0xb2,0x72,0x0f}};
static CHAR16 tpm_counter_config_name[]={'O','r','b','i','T','p','m','C','o','u','n','t','e','r','A','u','t','h',0};
#endif
#endif
static CHAR16 kernel_name[]={'K','E','R','N','E','L','.','E','L','F',0};
static CHAR16 manifest_name[]={'K','E','R','N','E','L','.','M','A','N',0};
static CHAR16 banner[]={'O','r','b','i',' ','U','E','F','I',' ','l','o','a','d','e','r',' ','v','1','\r','\n',0};
#if !ORBI_DEV_UNSIGNED_BOOT
static CHAR16 blocked[]={'P','r','o','d','u','c','t','i','o','n',' ','b','o','o','t',' ','b','l','o','c','k','e','d',':',' ','t','r','u','s','t',' ','r','o','o','t',' ','u','n','a','v','a','i','l','a','b','l','e','\r','\n',0};
#endif
static void serial_out(uint16_t port,uint8_t value){__asm__ volatile("outb %0,%1"::"a"(value),"Nd"(port));}
static uint8_t serial_in(uint16_t port){uint8_t value;__asm__ volatile("inb %1,%0":"=a"(value):"Nd"(port));return value;}
static void serial_marker(void){
 static const char marker[]="ORBI_UEFI_LOADER_ENTRY_V1\r\n";
 uint32_t i,j;
 serial_out(0x3f9,0);serial_out(0x3fb,0x80);serial_out(0x3f8,1);serial_out(0x3f9,0);
 serial_out(0x3fb,3);serial_out(0x3fa,0xc7);serial_out(0x3fc,0x0b);
 for(i=0;i<sizeof(marker)-1;i++){
  for(j=0;j<100000;j++)if(serial_in(0x3fd)&0x20)break;
  if(j==100000)break;
  serial_out(0x3f8,(uint8_t)marker[i]);
 }
}
static void *zero_alloc(EFI_BOOT_SERVICES *bs,UINTN n) { void *p=0; if(n==0||EFI_ERROR(bs->AllocatePool(EFI_LOADER_DATA,n,&p))||!p)return 0; __builtin_memset(p,0,(size_t)n); return p; }
#if !ORBI_DEV_UNSIGNED_BOOT
static int read_global_flag(EFI_RUNTIME_SERVICES *runtime,CHAR16 *name,uint8_t *value){
 UINTN size=1;uint32_t attributes=0;
 EFI_STATUS st=runtime->GetVariable(name,&global_variable_guid,&attributes,&size,value);
 return !EFI_ERROR(st)&&size==1;
}
static int load_authenticated_trust_store(EFI_SYSTEM_TABLE *system,EFI_BOOT_SERVICES *bs,ORBI_TRUST_STORE *store){
 EFI_RUNTIME_SERVICES *runtime;uint32_t attributes=0;UINTN size=0,allocated_size=0;EFI_STATUS st;uint8_t *bytes;
 uint8_t secure_boot=0,setup_mode=1,audit_mode=1;
 if(!system||!bs||!store||!system->RuntimeServices)return 0;
 runtime=(EFI_RUNTIME_SERVICES *)system->RuntimeServices;
 if(!runtime->GetVariable)return 0;
 if(!read_global_flag(runtime,secure_boot_name,&secure_boot)||!read_global_flag(runtime,setup_mode_name,&setup_mode)||
    !read_global_flag(runtime,audit_mode_name,&audit_mode))return 0;
 st=runtime->GetVariable(trust_store_name,&orbi_trust_variable_guid,&attributes,&size,0);
 if(st!=EFI_BUFFER_TOO_SMALL||size<ORBI_TRUST_STORE_HEADER_BYTES||size>ORBI_TRUST_STORE_MAX_BYTES)return 0;
 allocated_size=size;
 bytes=(uint8_t *)zero_alloc(bs,size);if(!bytes)return 0;
 st=runtime->GetVariable(trust_store_name,&orbi_trust_variable_guid,&attributes,&size,bytes);
 if(EFI_ERROR(st)||size!=allocated_size||!orbi_trust_store_policy_valid(secure_boot,setup_mode,audit_mode,attributes)||
    !orbi_trust_store_parse(bytes,(size_t)size,store)){
  bs->FreePool(bytes);return 0;
 }
 bs->FreePool(bytes);return 1;
}
#endif
#if !ORBI_DEV_UNSIGNED_BOOT && ORBI_PRODUCTION_BOOT_QUALIFIED
typedef struct { EFI_TCG2_PROTOCOL *protocol; } ORBI_TCG2_CONTEXT;
static void secure_zero(void *buffer,size_t bytes){volatile uint8_t *p=(volatile uint8_t *)buffer;while(bytes--)*p++=0;}
static uint32_t tpm_response_u32(const uint8_t *p){
 return ((uint32_t)p[0]<<24)|((uint32_t)p[1]<<16)|((uint32_t)p[2]<<8)|p[3];
}
static int load_tpm_counter_config(EFI_SYSTEM_TABLE *system,uint64_t *baseline,uint8_t auth[ORBI_TPM2_NV_AUTH_BYTES]){
 EFI_RUNTIME_SERVICES *runtime;uint32_t attributes=0;UINTN size=ORBI_TPM_COUNTER_CONFIG_BYTES;
 uint8_t bytes[ORBI_TPM_COUNTER_CONFIG_BYTES]={0};
 if(!system||!system->RuntimeServices||!baseline||!auth)return 0;
 runtime=(EFI_RUNTIME_SERVICES *)system->RuntimeServices;if(!runtime->GetVariable)return 0;
 EFI_STATUS st=runtime->GetVariable(tpm_counter_config_name,&orbi_trust_variable_guid,&attributes,&size,bytes);
 if(EFI_ERROR(st)||size!=ORBI_TPM_COUNTER_CONFIG_BYTES||
    !orbi_tpm2_counter_config_attributes_valid(attributes)){secure_zero(bytes,sizeof(bytes));return 0;}
 int valid=orbi_tpm2_counter_config_parse(bytes,(size_t)size,baseline,auth);
 secure_zero(bytes,sizeof(bytes));return valid;
}
static int submit_tpm_command(void *context,const uint8_t *command,size_t command_bytes,
                              uint8_t *response,size_t response_capacity,size_t *response_bytes){
 ORBI_TCG2_CONTEXT *ctx=(ORBI_TCG2_CONTEXT *)context;EFI_STATUS st;size_t actual;
 if(!ctx||!ctx->protocol||!ctx->protocol->SubmitCommand||!command||!response||
    !response_bytes||command_bytes>UINT32_MAX||response_capacity>UINT32_MAX||response_capacity<10)return 0;
 st=ctx->protocol->SubmitCommand(ctx->protocol,(uint32_t)command_bytes,(uint8_t *)command,
                                 (uint32_t)response_capacity,response);
 if(EFI_ERROR(st))return 0;
 actual=(size_t)tpm_response_u32(response+2);
 if(actual<10||actual>response_capacity)return 0;
 *response_bytes=actual;return 1;
}
static int advance_rollback_counter(EFI_BOOT_SERVICES *bs,EFI_SYSTEM_TABLE *system,uint64_t release_index){
 EFI_TCG2_PROTOCOL *protocol=0;uint8_t auth[ORBI_TPM2_NV_AUTH_BYTES]={0};
 uint64_t baseline=0,target=0,verified=0;EFI_STATUS st;ORBI_TCG2_CONTEXT context;int valid;
 if(!bs||!bs->LocateProtocol)return 0;
 if(!load_tpm_counter_config(system,&baseline,auth)){secure_zero(auth,sizeof(auth));return 0;}
 if(release_index>UINT64_MAX-baseline){secure_zero(auth,sizeof(auth));return 0;}
 target=baseline+release_index;
 st=bs->LocateProtocol(&tcg2_protocol_guid,0,(void **)&protocol);
 if(EFI_ERROR(st)||!protocol||!protocol->SubmitCommand){secure_zero(auth,sizeof(auth));return 0;}
 context.protocol=protocol;
 valid=orbi_tpm2_nv_counter_advance(submit_tpm_command,&context,ORBI_TPM2_NV_INDEX,auth,target,&verified);
 secure_zero(auth,sizeof(auth));
 return valid&&verified==target;
}
#endif
static EFI_STATUS read_file(EFI_BOOT_SERVICES *bs,EFI_HANDLE image,CHAR16 *name,uint8_t **bytes,UINTN *length,UINTN maximum){
 EFI_LOADED_IMAGE *loaded=0; EFI_SIMPLE_FS *fs=0; EFI_FILE *root=0,*file=0; void *info=0; UINTN info_size=0,read_size; EFI_STATUS st;
 typedef struct { uint64_t size,file_size,physical_size; uint8_t rest[56]; } FILE_INFO_MIN;
 st=bs->HandleProtocol(image,&loaded_image_guid,(void **)&loaded); if(EFI_ERROR(st)||!loaded)return EFI_SECURITY_VIOLATION;
 st=bs->HandleProtocol(loaded->DeviceHandle,&simple_fs_guid,(void **)&fs); if(EFI_ERROR(st)||!fs||!fs->OpenVolume)return EFI_SECURITY_VIOLATION;
 st=fs->OpenVolume(fs,&root); if(EFI_ERROR(st)||!root)return st;
 st=root->Open(root,&file,name,1,0); if(EFI_ERROR(st)||!file){root->Close(root);return EFI_SECURITY_VIOLATION;}
 st=file->GetInfo(file,&file_info_guid,&info_size,0);
 if(st!=EFI_BUFFER_TOO_SMALL||info_size<sizeof(FILE_INFO_MIN)||info_size>4096){file->Close(file);root->Close(root);return EFI_SECURITY_VIOLATION;}
 info=zero_alloc(bs,info_size); if(!info){file->Close(file);root->Close(root);return EFI_OUT_OF_RESOURCES;}
 st=file->GetInfo(file,&file_info_guid,&info_size,info);
 if(EFI_ERROR(st)){bs->FreePool(info);file->Close(file);root->Close(root);return st;}
 uint64_t file_size=((FILE_INFO_MIN *)info)->file_size; bs->FreePool(info);
 if(file_size==0||file_size>maximum||file_size>(uint64_t)(UINTN)-1){file->Close(file);root->Close(root);return EFI_SECURITY_VIOLATION;}
 *bytes=(uint8_t *)zero_alloc(bs,(UINTN)file_size); if(!*bytes){file->Close(file);root->Close(root);return EFI_OUT_OF_RESOURCES;}
 read_size=(UINTN)file_size; st=file->Read(file,&read_size,*bytes);
 file->Close(file);root->Close(root);
 if(EFI_ERROR(st)||read_size!=(UINTN)file_size){bs->FreePool(*bytes);*bytes=0;return EFI_SECURITY_VIOLATION;}
 *length=read_size;return EFI_SUCCESS;
}
static EFI_STATUS read_kernel(EFI_BOOT_SERVICES *bs,EFI_HANDLE image,uint8_t **bytes,UINTN *length){
 return read_file(bs,image,kernel_name,bytes,length,MAX_KERNEL_BYTES);
}
static EFI_STATUS read_manifest(EFI_BOOT_SERVICES *bs,EFI_HANDLE image,uint8_t **bytes,UINTN *length){
 return read_file(bs,image,manifest_name,bytes,length,ORBI_KERNEL_MANIFEST_BYTES);
}
#if ORBI_DEV_UNSIGNED_BOOT
static int verify_development_signature(const ORBI_KERNEL_MANIFEST *manifest){
 static const uint8_t dev_key_id[32]={79,82,66,73,45,68,69,86,45,77,65,78,73,70,69,83,84,45,75,69,89,45,73,68,45,48,48,48,48,48,48,48};
 static const uint8_t dev_public_key[32]={215,90,152,1,130,177,10,183,213,75,254,211,201,100,7,58,14,225,114,243,218,166,35,37,175,2,26,104,247,7,81,26};
 ORBI_ED25519_PUBLIC_KEY key; ORBI_ED25519_MESSAGE message; ORBI_ED25519_SIGNATURE signature;
 for(size_t i=0;i<32;i++)if(manifest->key_id[i]!=dev_key_id[i])return 0;
 if(!orbi_kernel_manifest_canonical_message(manifest,message.bytes))return 0;
 for(size_t i=0;i<32;i++)key.bytes[i]=dev_public_key[i];
 for(size_t i=0;i<64;i++)signature.bytes[i]=manifest->signature[i];
 return orbi_ed25519_verify(key,message,signature)==1;
}
#else
static int verify_platform_signature(const ORBI_KERNEL_MANIFEST *manifest,const ORBI_TRUST_STORE *trust_store){
 uint8_t public_key[32];ORBI_ED25519_PUBLIC_KEY key;ORBI_ED25519_MESSAGE message;ORBI_ED25519_SIGNATURE signature;
 if(!trust_store||!orbi_trust_store_lookup(trust_store,manifest->key_id,public_key))return 0;
 if(!orbi_kernel_manifest_canonical_message(manifest,message.bytes))return 0;
 for(size_t i=0;i<32;i++)key.bytes[i]=public_key[i];
 for(size_t i=0;i<64;i++)signature.bytes[i]=manifest->signature[i];
 return orbi_ed25519_verify(key,message,signature)==1;
}
#endif
static int validate_manifest(const uint8_t *manifest_bytes,UINTN manifest_size,const uint8_t *kernel,UINTN kernel_size,const ORBI_ELF64_INFO *elf,const ORBI_TRUST_STORE *trust_store,uint64_t *rollback_index_out){
 ORBI_KERNEL_MANIFEST m;uint8_t digest[32];uint64_t entry_offset;
 if(!orbi_kernel_manifest_parse(manifest_bytes,(size_t)manifest_size,&m))return 0;
 if(m.image_size!=(uint64_t)kernel_size||elf->entry<elf->minimum_address)return 0;
 entry_offset=elf->entry-elf->minimum_address;
 if(m.entry_offset!=entry_offset)return 0;
 orbi_sha256(kernel,(size_t)kernel_size,digest);
 for(size_t i=0;i<sizeof(digest);i++)if(digest[i]!=m.image_sha256[i])return 0;
#if ORBI_DEV_UNSIGNED_BOOT
 (void)trust_store;
 if(!verify_development_signature(&m))return 0;
#else
 if(!verify_platform_signature(&m,trust_store))return 0;
#endif
 if(rollback_index_out)*rollback_index_out=m.rollback_index;
 return 1;
}
static EFI_STATUS load_segments(EFI_BOOT_SERVICES *bs,const uint8_t *blob,UINTN size,ORBI_ELF64_INFO *parsed){
 const ELF_HDR *h=(const ELF_HDR *)blob; uint16_t i;
 if(!orbi_elf64_validate(blob,size,parsed))return EFI_SECURITY_VIOLATION;
 for(i=0;i<h->phnum;i++){
  ELF_PH ph; uint64_t pages,base; EFI_STATUS st;
  __builtin_memcpy(&ph,blob+h->phoff+(uint64_t)i*sizeof(ph),sizeof(ph));
  if(ph.type!=PT_LOAD)continue;
  pages=(ph.memsz+PAGE_SIZE-1)/PAGE_SIZE; if(pages==0||pages>MAX_KERNEL_BYTES/PAGE_SIZE)return EFI_SECURITY_VIOLATION;
  base=ph.paddr; st=bs->AllocatePages(ALLOCATE_ADDRESS,EFI_LOADER_CODE,pages,&base);
  if(EFI_ERROR(st)||base!=ph.paddr)return EFI_OUT_OF_RESOURCES;
  __builtin_memcpy((void *)(uintptr_t)base,blob+ph.offset,(size_t)ph.filesz);
  if(ph.memsz>ph.filesz)__builtin_memset((void *)(uintptr_t)(base+ph.filesz),0,(size_t)(ph.memsz-ph.filesz));
 }
 return EFI_SUCCESS;
}
static EFI_STATUS capture_map(EFI_BOOT_SERVICES *bs,EFI_MEMORY_DESCRIPTOR **descs,UINTN *bytes,UINTN *key,UINTN *ds,uint32_t *dv){
 EFI_STATUS st; *bytes=MAX_MAP_BYTES; *descs=(EFI_MEMORY_DESCRIPTOR *)zero_alloc(bs,*bytes); if(!*descs)return EFI_OUT_OF_RESOURCES;
 st=bs->GetMemoryMap(bytes,*descs,key,ds,dv); if(EFI_ERROR(st)||*ds<sizeof(EFI_MEMORY_DESCRIPTOR)||*bytes==0||*bytes%*ds||*bytes/ *ds>256)return EFI_SECURITY_VIOLATION;
 return EFI_SUCCESS;
}
static int map_owns_range(EFI_MEMORY_DESCRIPTOR *map,UINTN bytes,UINTN stride,
                          uint64_t start,uint64_t length,uint32_t expected_type){
 UINTN n,j; uint64_t end;
 if(!map||stride<sizeof(EFI_MEMORY_DESCRIPTOR)||bytes%stride||length==0||start>UINT64_MAX-length)return 0;
 end=start+length;n=bytes/stride;
 for(j=0;j<n;j++){
  EFI_MEMORY_DESCRIPTOR d; __builtin_memcpy(&d,(uint8_t *)map+j*stride,sizeof(d));
  if(d.NumberOfPages==0||d.NumberOfPages>UINT64_MAX/PAGE_SIZE)continue;
  uint64_t span=d.NumberOfPages*PAGE_SIZE;
  if(d.PhysicalStart>UINT64_MAX-span)continue;
  if(d.Type==expected_type&&d.PhysicalStart<=start&&end<=d.PhysicalStart+span)return 1;
 }
 return 0;
}
static int validate_memory_map(EFI_MEMORY_DESCRIPTOR *map,UINTN bytes,UINTN stride){
 UINTN count,j; uint64_t previous_end=0;
 if(!map||stride<sizeof(EFI_MEMORY_DESCRIPTOR)||bytes==0||bytes%stride)return 0;
 count=bytes/stride;if(count==0||count>256)return 0;
 for(j=0;j<count;j++){
  EFI_MEMORY_DESCRIPTOR d;uint64_t span,end;
  __builtin_memcpy(&d,(uint8_t *)map+j*stride,sizeof(d));
  if(d.NumberOfPages==0||d.NumberOfPages>UINT64_MAX/PAGE_SIZE)return 0;
  span=d.NumberOfPages*PAGE_SIZE;
  if(d.PhysicalStart>=(1ULL<<52)||span>(1ULL<<52)-d.PhysicalStart)return 0;
  end=d.PhysicalStart+span;if(j&&d.PhysicalStart<previous_end)return 0;previous_end=end;
 }
 return 1;
}
static int validate_loader_allocations(const uint8_t *blob,UINTN blob_size,ORBI_HANDOFF *handoff,ORBI_ELF64_INFO *elf,
 EFI_MEMORY_DESCRIPTOR *map,UINTN bytes,UINTN stride,uint64_t stack_base){
 const ELF_HDR *h=(const ELF_HDR *)blob; uint16_t i;
 for(i=0;i<h->phnum;i++){
  ELF_PH ph; uint64_t pages,span;
  __builtin_memcpy(&ph,blob+h->phoff+(uint64_t)i*sizeof(ph),sizeof(ph));if(ph.type!=PT_LOAD)continue;
  pages=(ph.memsz+PAGE_SIZE-1)/PAGE_SIZE;if(pages==0||pages>UINT64_MAX/PAGE_SIZE)return 0;span=pages*PAGE_SIZE;
  if(!map_owns_range(map,bytes,stride,ph.paddr,span,EFI_LOADER_CODE))return 0;
 }
 if(!validate_memory_map(map,bytes,stride)||
    !map_owns_range(map,bytes,stride,(uint64_t)(uintptr_t)map,bytes,EFI_LOADER_DATA)||
    !map_owns_range(map,bytes,stride,(uint64_t)(uintptr_t)blob,blob_size,EFI_LOADER_DATA)||
    !map_owns_range(map,bytes,stride,(uint64_t)(uintptr_t)handoff,sizeof(*handoff),EFI_LOADER_DATA)||
    !map_owns_range(map,bytes,stride,stack_base,16*PAGE_SIZE,EFI_LOADER_DATA))return 0;
 if(stack_base<elf->maximum_address&&elf->minimum_address<stack_base+16*PAGE_SIZE)return 0;
 return 1;
}
EFI_STATUS efi_main(EFI_HANDLE image,EFI_SYSTEM_TABLE *system){
 EFI_BOOT_SERVICES *bs; uint8_t *blob=0,*manifest_bytes=0; UINTN blob_size=0,manifest_size=0; ORBI_ELF64_INFO elf; EFI_STATUS st; const ORBI_TRUST_STORE *trust_ptr=0; uint64_t rollback_index=0;
#if !ORBI_DEV_UNSIGNED_BOOT
 ORBI_TRUST_STORE trust_store;
#endif
 EFI_PHYSICAL_ADDRESS stack=0; uint64_t stack_top; ORBI_HANDOFF *handoff;
 EFI_MEMORY_DESCRIPTOR *map=0; UINTN map_bytes=0,map_key=0,ds=0; uint32_t dv=0; UINTN i; int exited=0;
 if(!system||!system->BootServices)return EFI_INVALID_PARAMETER;bs=system->BootServices;
 if(system->ConOut&&system->ConOut->OutputString)system->ConOut->OutputString(system->ConOut,banner);
 serial_marker();
#if !ORBI_DEV_UNSIGNED_BOOT
 if(!load_authenticated_trust_store(system,bs,&trust_store))return EFI_SECURITY_VIOLATION;
 trust_ptr=&trust_store;
#endif
 st=read_kernel(bs,image,&blob,&blob_size);if(EFI_ERROR(st))return st;
 st=read_manifest(bs,image,&manifest_bytes,&manifest_size);if(EFI_ERROR(st)){bs->FreePool(blob);return st;}
 if(!orbi_elf64_validate(blob,blob_size,&elf)){bs->FreePool(manifest_bytes);bs->FreePool(blob);return EFI_SECURITY_VIOLATION;}
 if(!validate_manifest(manifest_bytes,manifest_size,blob,blob_size,&elf,trust_ptr,&rollback_index)){bs->FreePool(manifest_bytes);bs->FreePool(blob);return EFI_SECURITY_VIOLATION;}
 bs->FreePool(manifest_bytes);
#if !ORBI_DEV_UNSIGNED_BOOT
#if ORBI_PRODUCTION_BOOT_QUALIFIED
 if(!advance_rollback_counter(bs,system,rollback_index)){
  bs->FreePool(blob);
  if(system->ConOut&&system->ConOut->OutputString)system->ConOut->OutputString(system->ConOut,blocked);
  return EFI_SECURITY_VIOLATION;
 }
#else
 /* Keep the production image fail-closed until Secure Boot + TPM hardware
  * qualification and release provisioning are complete. */
 bs->FreePool(blob);
 if(system->ConOut&&system->ConOut->OutputString)system->ConOut->OutputString(system->ConOut,blocked);
 return EFI_SECURITY_VIOLATION;
#endif
#endif
 st=load_segments(bs,blob,blob_size,&elf);if(EFI_ERROR(st)){bs->FreePool(blob);return st;}
 st=bs->AllocatePages(ALLOCATE_ANY_PAGES,EFI_LOADER_DATA,16,&stack);if(EFI_ERROR(st))return st;
 stack_top=(stack+16*PAGE_SIZE)&~15ULL;handoff=(ORBI_HANDOFF *)zero_alloc(bs,sizeof(*handoff));if(!handoff)return EFI_OUT_OF_RESOURCES;
 __builtin_memcpy(handoff->magic,"ORBIHOF1",8);handoff->version=2;handoff->size=sizeof(*handoff);handoff->arch=0x8664;
 orbi_sha256(blob,(size_t)blob_size,handoff->digest);
 handoff->kernel_base=elf.minimum_address;handoff->kernel_size=elf.maximum_address-elf.minimum_address;handoff->kernel_entry=elf.entry;
 st=capture_map(bs,&map,&map_bytes,&map_key,&ds,&dv);if(EFI_ERROR(st))return st;
 handoff->map_key=map_key;handoff->descriptor_version=dv;handoff->descriptor_size=(uint32_t)ds;handoff->region_count=(uint32_t)(map_bytes/ds);
 handoff->memory_map_address=(uint64_t)(uintptr_t)map;handoff->memory_map_bytes=map_bytes;
  handoff->stack_base=stack;handoff->stack_bytes=16*PAGE_SIZE;
 if(dv!=1||ds>UINT32_MAX||handoff->region_count==0||handoff->region_count>256||
    !validate_loader_allocations(blob,blob_size,handoff,&elf,map,map_bytes,ds,stack))return EFI_SECURITY_VIOLATION;
 for(i=0;i<4;i++){
  st=bs->ExitBootServices(image,map_key);if(!EFI_ERROR(st)){exited=1;break;}if(st!=EFI_INVALID_PARAMETER)return st;
  map_bytes=MAX_MAP_BYTES;st=bs->GetMemoryMap(&map_bytes,map,&map_key,&ds,&dv);
  if(EFI_ERROR(st)||ds<sizeof(EFI_MEMORY_DESCRIPTOR)||map_bytes==0||map_bytes%ds||map_bytes/ds>256||ds>UINT32_MAX)return EFI_SECURITY_VIOLATION;
  handoff->map_key=map_key;handoff->descriptor_version=dv;handoff->descriptor_size=(uint32_t)ds;handoff->region_count=(uint32_t)(map_bytes/ds);
  handoff->memory_map_address=(uint64_t)(uintptr_t)map;handoff->memory_map_bytes=map_bytes;
  handoff->stack_base=stack;handoff->stack_bytes=16*PAGE_SIZE;
  if(dv!=1||handoff->region_count==0||handoff->region_count>256||
     !validate_loader_allocations(blob,blob_size,handoff,&elf,map,map_bytes,ds,stack))return EFI_SECURITY_VIOLATION;
 }
 if(!exited)return EFI_INVALID_PARAMETER;
 __asm__ volatile("cli; cld; mov %0, %%rsp; mov %1, %%rdi; mov $152, %%rsi; jmp *%2"::"r"(stack_top),"r"(handoff),"r"(elf.entry):"memory","rdi","rsi");
 __builtin_unreachable();
}
void *memcpy(void *dst,const void *src,size_t n){uint8_t *d=(uint8_t *)dst;const uint8_t *s=(const uint8_t *)src;size_t i;for(i=0;i<n;i++)d[i]=s[i];return dst;}
void *memset(void *dst,int value,size_t n){uint8_t *d=(uint8_t *)dst;size_t i;for(i=0;i<n;i++)d[i]=(uint8_t)value;return dst;}
