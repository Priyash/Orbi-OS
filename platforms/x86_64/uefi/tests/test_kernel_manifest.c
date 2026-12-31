#include "kernel_manifest.h"
#include <assert.h>
#include <string.h>

static void put16(uint8_t *p,uint16_t v){p[0]=(uint8_t)v;p[1]=(uint8_t)(v>>8);}
static void put32(uint8_t *p,uint32_t v){for(unsigned i=0;i<4;i++)p[i]=(uint8_t)(v>>(8*i));}
static void put64(uint8_t *p,uint64_t v){for(unsigned i=0;i<8;i++)p[i]=(uint8_t)(v>>(8*i));}
static void fixture(uint8_t b[ORBI_KERNEL_MANIFEST_BYTES],uint32_t arch){
    memset(b,0,ORBI_KERNEL_MANIFEST_BYTES);
    memcpy(b,"ORBIKMF1",8);put16(b+8,1);put16(b+10,ORBI_KERNEL_MANIFEST_BYTES);
    put32(b+12,arch);put64(b+16,4096);
    put64(b+24,512);put64(b+32,9);
    memset(b+40,0x11,32);memset(b+72,0x22,32);memset(b+104,0x33,64);
}
int main(void){
    uint8_t bytes[ORBI_KERNEL_MANIFEST_BYTES],message[ORBI_KERNEL_MANIFEST_MESSAGE_BYTES];
    ORBI_KERNEL_MANIFEST m;
    fixture(bytes,ORBI_KERNEL_ARCH_X86_64);
    assert(orbi_kernel_manifest_parse(bytes,sizeof(bytes),&m));
    assert(orbi_kernel_manifest_parse_arch(bytes,sizeof(bytes),ORBI_KERNEL_ARCH_X86_64,&m));
    assert(!orbi_kernel_manifest_parse_arch(bytes,sizeof(bytes),ORBI_KERNEL_ARCH_AARCH64,&m));
    assert(m.version==1&&m.architecture==ORBI_KERNEL_ARCH_X86_64);
    assert(m.image_size==4096&&m.entry_offset==512&&m.rollback_index==9);
    assert(orbi_kernel_manifest_canonical_message(&m,message));
    assert(memcmp(message,"ORBI-KERNEL-V1",14)==0&&message[14]==0&&message[15]==0);
    assert(message[16]==1&&message[18]==0x64&&message[19]==0x86);
    assert(message[22]==0&&message[23]==0x10);
    assert(message[38]==9);
    assert(memcmp(message+46,m.key_id,32)==0);
    assert(memcmp(message+78,m.image_sha256,32)==0);

    fixture(bytes,ORBI_KERNEL_ARCH_AARCH64);
    assert(!orbi_kernel_manifest_parse(bytes,sizeof(bytes),&m));
    assert(orbi_kernel_manifest_parse_arch(bytes,sizeof(bytes),ORBI_KERNEL_ARCH_AARCH64,&m));
    assert(orbi_kernel_manifest_canonical_message(&m,message));
    assert(message[18]==0x64&&message[19]==0xaa);
    assert(!orbi_kernel_manifest_parse_arch(bytes,sizeof(bytes),0x01c0U,&m));
    put32(bytes+12,ORBI_KERNEL_ARCH_X86_64);
    assert(!orbi_kernel_manifest_parse_arch(bytes,sizeof(bytes),ORBI_KERNEL_ARCH_AARCH64,&m));

    fixture(bytes,ORBI_KERNEL_ARCH_X86_64);
    assert(!orbi_kernel_manifest_parse(bytes,sizeof(bytes)-1,&m));
    assert(!orbi_kernel_manifest_parse(bytes,sizeof(bytes)+1,&m));
    bytes[0]^=1;assert(!orbi_kernel_manifest_parse(bytes,sizeof(bytes),&m));bytes[0]^=1;
    put16(bytes+8,2);assert(!orbi_kernel_manifest_parse(bytes,sizeof(bytes),&m));put16(bytes+8,1);
    put16(bytes+10,167);assert(!orbi_kernel_manifest_parse(bytes,sizeof(bytes),&m));put16(bytes+10,168);
    put32(bytes+12,0x14c);assert(!orbi_kernel_manifest_parse(bytes,sizeof(bytes),&m));put32(bytes+12,0x8664);
    put64(bytes+16,0);assert(!orbi_kernel_manifest_parse(bytes,sizeof(bytes),&m));put64(bytes+16,4096);
    put64(bytes+16,ORBI_KERNEL_MAX_IMAGE_BYTES+1);assert(!orbi_kernel_manifest_parse(bytes,sizeof(bytes),&m));put64(bytes+16,4096);
    put64(bytes+24,4096);assert(!orbi_kernel_manifest_parse(bytes,sizeof(bytes),&m));put64(bytes+24,512);
    memset(bytes+40,0,32);assert(!orbi_kernel_manifest_parse(bytes,sizeof(bytes),&m));memset(bytes+40,0x11,32);
    memset(bytes+72,0,32);assert(!orbi_kernel_manifest_parse(bytes,sizeof(bytes),&m));memset(bytes+72,0x22,32);
    memset(bytes+104,0,64);assert(!orbi_kernel_manifest_parse(bytes,sizeof(bytes),&m));
    return 0;
}
