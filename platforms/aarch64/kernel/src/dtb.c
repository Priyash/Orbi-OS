#include "dtb.h"
#define FDT_MAGIC 0xd00dfeedU
#define FDT_HEADER_BYTES 40U
static uint32_t be32(const uint8_t *p) {
    return ((uint32_t)p[0]<<24)|((uint32_t)p[1]<<16)|((uint32_t)p[2]<<8)|p[3];
}
static uint64_t be64(const uint8_t *p) {
    return ((uint64_t)be32(p)<<32)|be32(p+4);
}
static int range_ok(uint32_t offset,uint32_t size,uint32_t total) {
    return offset<=total && size<=total-offset;
}
int orbi_aarch64_dtb_header_valid(const void *blob,size_t available,uint32_t *total_out) {
    const uint8_t *p=(const uint8_t *)blob;
    uint32_t total,struct_off,strings_off,reserve_off,version,last,size_strings,size_struct;
    uint32_t reserve_end;
    int terminated=0;
    if(!p||!total_out||available<FDT_HEADER_BYTES||be32(p)!=FDT_MAGIC) return 0;
    total=be32(p+4); struct_off=be32(p+8); strings_off=be32(p+12);
    reserve_off=be32(p+16); version=be32(p+20); last=be32(p+24);
    size_strings=be32(p+32); size_struct=be32(p+36);
    if(total<FDT_HEADER_BYTES||total>available||version!=17U||
       last<16U||last>version) return 0;
    if((struct_off&3U)||(reserve_off&7U)||struct_off<FDT_HEADER_BYTES||
       strings_off<FDT_HEADER_BYTES||reserve_off<FDT_HEADER_BYTES) return 0;
    if((size_struct&3U)||!range_ok(struct_off,size_struct,total)||
       !range_ok(strings_off,size_strings,total)||size_struct==0) return 0;
    reserve_end=reserve_off;
    while(range_ok(reserve_end,16U,total)) {
        uint64_t address=be64(p+reserve_end),size=be64(p+reserve_end+8);
        reserve_end+=16U;
        if(address==0&&size==0){terminated=1;break;}
        if(size==0||size>UINT64_MAX-address) return 0;
    }
    if(!terminated) return 0;
    if((struct_off<strings_off+size_strings && strings_off<struct_off+size_struct)||
       (reserve_off<struct_off+size_struct && struct_off<reserve_end)||
       (reserve_off<strings_off+size_strings && strings_off<reserve_end)) return 0;
    *total_out=total;
    return 1;
}
