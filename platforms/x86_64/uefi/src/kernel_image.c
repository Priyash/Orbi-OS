#include "kernel_image.h"
#include <stddef.h>
extern void *memcpy(void *destination, const void *source, size_t length);
#define ELF_PT_LOAD 1U
#define ELF_PT_DYNAMIC 2U
#define ELF_PT_INTERP 3U
#define ELF_PF_X 1U
#define ELF_PF_W 2U
#define ELF_PF_R 4U
#define ORBI_PHYS_LIMIT (1ULL << 52)
typedef struct __attribute__((packed)) {
 uint8_t ident[16]; uint16_t type,machine; uint32_t version;
 uint64_t entry,phoff,shoff; uint32_t flags;
 uint16_t ehsize,phentsize,phnum,shentsize,shnum,shstrndx;
} ELF64_HEADER;
typedef struct __attribute__((packed)) {
 uint32_t type,flags; uint64_t offset,vaddr,paddr,filesz,memsz,align;
} ELF64_PROGRAM_HEADER;
typedef struct __attribute__((packed)) {
 uint32_t name,type; uint64_t flags,addr,offset,size; uint32_t link,info; uint64_t addralign,entsize;
} ELF64_SECTION_HEADER;
typedef struct { uint64_t start,end; } LOAD_RANGE;
int orbi_elf64_validate(const void *image,uint64_t image_size,ORBI_ELF64_INFO *info) {
 const uint8_t *bytes=(const uint8_t *)image; const ELF64_HEADER *h;
 LOAD_RANGE ranges[ORBI_ELF64_MAX_SEGMENTS]; uint16_t count=0,i,j; int entry_exec=0;
 uint64_t min=UINT64_MAX,max=0;
 if(!bytes||!info||image_size<sizeof(ELF64_HEADER)||image_size>ORBI_ELF64_MAX_IMAGE_BYTES)return 0;
 h=(const ELF64_HEADER *)bytes;
 if(h->ident[0]!=0x7f||h->ident[1]!='E'||h->ident[2]!='L'||h->ident[3]!='F'||
 h->ident[4]!=2||h->ident[5]!=1||h->ident[6]!=1||h->type!=2||h->machine!=0x3e||
 h->version!=1||h->ehsize!=sizeof(ELF64_HEADER)||h->phentsize!=sizeof(ELF64_PROGRAM_HEADER)||
 h->phnum==0||h->phnum>64)return 0;
 if(h->shnum!=0){
  if(h->shentsize!=sizeof(ELF64_SECTION_HEADER)||h->shoff<sizeof(ELF64_HEADER)||h->shoff>image_size||
     h->shnum>4096||(uint64_t)h->shnum>(image_size-h->shoff)/sizeof(ELF64_SECTION_HEADER))return 0;
  for(i=0;i<h->shnum;i++){
   ELF64_SECTION_HEADER sh;
   memcpy(&sh,bytes+h->shoff+(uint64_t)i*sizeof(sh),sizeof(sh));
   if(sh.type==4||sh.type==6||sh.type==9)return 0;
   if(sh.type!=8&&(sh.offset>image_size||sh.size>image_size-sh.offset))return 0;
  }
 }else if(h->shoff!=0)return 0;
 if(h->phoff<sizeof(ELF64_HEADER)||h->phoff>image_size||
 (uint64_t)h->phnum>(image_size-h->phoff)/sizeof(ELF64_PROGRAM_HEADER))return 0;
 for(i=0;i<h->phnum;i++){
  ELF64_PROGRAM_HEADER ph; uint64_t end;
  memcpy(&ph,bytes+h->phoff+(uint64_t)i*sizeof(ph),sizeof(ph));
  if(ph.type==ELF_PT_DYNAMIC||ph.type==ELF_PT_INTERP)return 0;
  if(ph.type!=ELF_PT_LOAD)continue;
  if(count==ORBI_ELF64_MAX_SEGMENTS||ph.memsz==0||ph.filesz>ph.memsz||
  ph.offset>image_size||ph.filesz>image_size-ph.offset||ph.paddr==0||(ph.paddr%4096)!=0||ph.vaddr!=ph.paddr||
  ph.paddr>=ORBI_PHYS_LIMIT||ph.memsz>ORBI_PHYS_LIMIT-ph.paddr||
  ph.vaddr>=ORBI_PHYS_LIMIT||ph.memsz>ORBI_PHYS_LIMIT-ph.vaddr||
  (ph.flags&(ELF_PF_W|ELF_PF_X))==(ELF_PF_W|ELF_PF_X)||(ph.flags&ELF_PF_R)==0)return 0;
  if(ph.align>1&&((ph.align&(ph.align-1))!=0||(ph.vaddr%ph.align)!=(ph.offset%ph.align)))return 0;
  end=ph.paddr+ph.memsz; ranges[count].start=ph.paddr; ranges[count].end=end;
  if(ph.paddr<min)min=ph.paddr;if(end>max)max=end;
  if((ph.flags&ELF_PF_X)&&h->entry>=ph.paddr&&h->entry<end)entry_exec++;
  count++;
 }
 if(count==0||entry_exec!=1)return 0;
 for(i=0;i<count;i++)for(j=(uint16_t)(i+1);j<count;j++)
  if(ranges[i].start<ranges[j].end&&ranges[j].start<ranges[i].end)return 0;
 info->entry=h->entry;info->minimum_address=min;info->maximum_address=max;info->segment_count=count;
 return 1;
}
