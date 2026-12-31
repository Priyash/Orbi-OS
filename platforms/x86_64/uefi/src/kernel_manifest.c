#include "kernel_manifest.h"

static uint16_t read_u16(const uint8_t *p) {
    return (uint16_t)p[0] | ((uint16_t)p[1] << 8);
}
static uint32_t read_u32(const uint8_t *p) {
    return (uint32_t)p[0] | ((uint32_t)p[1] << 8) |
           ((uint32_t)p[2] << 16) | ((uint32_t)p[3] << 24);
}
static uint64_t read_u64(const uint8_t *p) {
    return (uint64_t)read_u32(p) | ((uint64_t)read_u32(p + 4) << 32);
}
static void write_u16(uint8_t *p, uint16_t v) {
    p[0]=(uint8_t)v; p[1]=(uint8_t)(v >> 8);
}
static void write_u32(uint8_t *p, uint32_t v) {
    p[0]=(uint8_t)v; p[1]=(uint8_t)(v >> 8);
    p[2]=(uint8_t)(v >> 16); p[3]=(uint8_t)(v >> 24);
}
static void write_u64(uint8_t *p, uint64_t v) {
    write_u32(p,(uint32_t)v); write_u32(p+4,(uint32_t)(v >> 32));
}
static int nonzero(const uint8_t *p, size_t n) {
    size_t i; uint8_t acc=0;
    for(i=0;i<n;i++)acc|=p[i];
    return acc!=0;
}
static void copy_bytes(uint8_t *dst,const uint8_t *src,size_t n) {
    size_t i; for(i=0;i<n;i++)dst[i]=src[i];
}
static int supported_architecture(uint32_t architecture) {
    return architecture == ORBI_KERNEL_ARCH_X86_64 ||
           architecture == ORBI_KERNEL_ARCH_AARCH64;
}

int orbi_kernel_manifest_parse_arch(const uint8_t *b,size_t n,
                                    uint32_t expected_architecture,
                                    ORBI_KERNEL_MANIFEST *out) {
    static const uint8_t magic[8]={'O','R','B','I','K','M','F','1'};
    ORBI_KERNEL_MANIFEST parsed;
    if(!b||!out||!supported_architecture(expected_architecture)||
       n!=ORBI_KERNEL_MANIFEST_BYTES)return 0;
    for(size_t i=0;i<8;i++)if(b[i]!=magic[i])return 0;
    parsed.version=read_u16(b+8);
    if(parsed.version!=ORBI_KERNEL_MANIFEST_VERSION||
       read_u16(b+10)!=ORBI_KERNEL_MANIFEST_BYTES)return 0;
    parsed.architecture=read_u32(b+12);
    parsed.image_size=read_u64(b+16);
    parsed.entry_offset=read_u64(b+24);
    parsed.rollback_index=read_u64(b+32);
    copy_bytes(parsed.key_id,b+40,32);
    copy_bytes(parsed.image_sha256,b+72,32);
    copy_bytes(parsed.signature,b+104,64);
    if(parsed.architecture!=expected_architecture||
       parsed.image_size==0||parsed.image_size>ORBI_KERNEL_MAX_IMAGE_BYTES||
       parsed.entry_offset>=parsed.image_size||
       !nonzero(parsed.key_id,sizeof(parsed.key_id))||
       !nonzero(parsed.image_sha256,sizeof(parsed.image_sha256))||
       !nonzero(parsed.signature,sizeof(parsed.signature)))return 0;
    *out=parsed;
    return 1;
}

int orbi_kernel_manifest_parse(const uint8_t *b,size_t n,ORBI_KERNEL_MANIFEST *out) {
    return orbi_kernel_manifest_parse_arch(b,n,ORBI_KERNEL_ARCH_X86_64,out);
}

int orbi_kernel_manifest_canonical_message(const ORBI_KERNEL_MANIFEST *m,
                                            uint8_t out[ORBI_KERNEL_MANIFEST_MESSAGE_BYTES]) {
    static const uint8_t domain[16]={'O','R','B','I','-','K','E','R','N','E','L','-','V','1',0,0};
    if(!m||!out||m->version!=ORBI_KERNEL_MANIFEST_VERSION||
       !supported_architecture(m->architecture)||m->image_size==0||
       m->image_size>ORBI_KERNEL_MAX_IMAGE_BYTES||m->entry_offset>=m->image_size||
       !nonzero(m->key_id,32)||!nonzero(m->image_sha256,32))return 0;
    copy_bytes(out,domain,16);
    write_u16(out+16,m->version);
    write_u32(out+18,m->architecture);
    write_u64(out+22,m->image_size);
    write_u64(out+30,m->entry_offset);
    write_u64(out+38,m->rollback_index);
    copy_bytes(out+46,m->key_id,32);
    copy_bytes(out+78,m->image_sha256,32);
    return 1;
}
