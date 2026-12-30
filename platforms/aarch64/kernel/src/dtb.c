#include "dtb.h"
#define FDT_MAGIC 0xd00dfeedU
#define FDT_HEADER_BYTES 40U
static uint32_t be32(const uint8_t *p) {
    return ((uint32_t)p[0]<<24)|((uint32_t)p[1]<<16)|((uint32_t)p[2]<<8)|p[3];
}
static int range_ok(uint32_t offset,uint32_t size,uint32_t total) {
    return offset<=total && size<=total-offset;
}
int orbi_aarch64_dtb_header_valid(const void *blob,size_t available,uint32_t *total_out) {
    const uint8_t *p=(const uint8_t *)blob;
    uint32_t total,struct_off,strings_off,reserve_off,version,last,size_strings,size_struct;
    if(!p||!total_out||available<FDT_HEADER_BYTES||be32(p)!=FDT_MAGIC) return 0;
    total=be32(p+4); struct_off=be32(p+8); strings_off=be32(p+12);
    reserve_off=be32(p+16); version=be32(p+20); last=be32(p+24);
    size_strings=be32(p+32); size_struct=be32(p+36);
    if(total<FDT_HEADER_BYTES||total>available||version<16U||version>17U||
       last<16U||last>version) return 0;
    if((struct_off&3U)||(reserve_off&7U)||struct_off<FDT_HEADER_BYTES||
       strings_off<FDT_HEADER_BYTES||reserve_off<FDT_HEADER_BYTES) return 0;
    if(!range_ok(struct_off,size_struct,total)||
       !range_ok(strings_off,size_strings,total)||
       !range_ok(reserve_off,16U,total)) return 0;
    if(size_struct==0||size_strings==0) return 0;
    if((struct_off<strings_off+size_strings && strings_off<struct_off+size_struct)||
       (reserve_off<struct_off+size_struct && struct_off<reserve_off+16U)||
       (reserve_off<strings_off+size_strings && strings_off<reserve_off+16U)) return 0;
    *total_out=total;
    return 1;
}
