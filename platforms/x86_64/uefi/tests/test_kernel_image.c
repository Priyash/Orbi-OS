#include "../src/kernel_image.h"
#include <assert.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
typedef struct __attribute__((packed)){uint8_t ident[16];uint16_t type,machine;uint32_t version;uint64_t entry,phoff,shoff;uint32_t flags;uint16_t ehsize,phentsize,phnum,shentsize,shnum,shstrndx;} EH;
typedef struct __attribute__((packed)){uint32_t type,flags;uint64_t offset,vaddr,paddr,filesz,memsz,align;} PH;
static uint8_t image[512];
static size_t fixture(uint32_t f,uint64_t baddr,uint32_t atype,uint64_t aoff){
 EH h;PH a,b;memset(&h,0,sizeof(h));memcpy(h.ident,"\177ELF",4);h.ident[4]=2;h.ident[5]=1;h.ident[6]=1;
 h.type=2;h.machine=0x3e;h.version=1;h.entry=0x100000;h.phoff=sizeof(EH);h.ehsize=sizeof(EH);h.phentsize=sizeof(PH);h.phnum=2;
 memset(&a,0,sizeof(a));a.type=atype;a.flags=f;a.offset=aoff;a.vaddr=0x100000;a.paddr=0x100000;a.filesz=16;a.memsz=32;a.align=1;
 memset(&b,0,sizeof(b));b.type=1;b.flags=6;b.offset=sizeof(EH)+2*sizeof(PH)+16;b.vaddr=baddr;b.paddr=baddr;b.filesz=8;b.memsz=16;b.align=1;
 memcpy(image,&h,sizeof(h));memcpy(image+sizeof(h),&a,sizeof(a));memcpy(image+sizeof(h)+sizeof(a),&b,sizeof(b));
 memset(image+sizeof(h)+2*sizeof(PH),0,24);return sizeof(h)+2*sizeof(PH)+24;
}
int main(void){ORBI_ELF64_INFO info;size_t n;
 n=fixture(5,0x102000,1,sizeof(EH)+2*sizeof(PH));assert(orbi_elf64_validate(image,n,&info));assert(info.entry==0x100000&&info.segment_count==2);
 n=fixture(7,0x102000,1,sizeof(EH)+2*sizeof(PH));assert(!orbi_elf64_validate(image,n,&info));
 n=fixture(5,0x100000,1,sizeof(EH)+2*sizeof(PH));assert(!orbi_elf64_validate(image,n,&info));
 n=fixture(5,0x102000,2,sizeof(EH)+2*sizeof(PH));assert(!orbi_elf64_validate(image,n,&info));
 n=fixture(5,0x102000,1,sizeof(EH)+2*sizeof(PH));{PH bad;memcpy(&bad,image+sizeof(EH),sizeof(bad));bad.vaddr=0x200000;memcpy(image+sizeof(EH),&bad,sizeof(bad));assert(!orbi_elf64_validate(image,n,&info));}
 n=fixture(5,0x102000,1,0x10000);assert(!orbi_elf64_validate(image,n,&info));
 assert(!orbi_elf64_validate(image,4,&info));puts("Orbi ELF64 kernel image validator: PASS");return 0;}
