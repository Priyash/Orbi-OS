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

static size_t align4(size_t value) { return (value + 3U) & ~(size_t)3U; }
static int has_nul(const uint8_t *p,size_t bytes) {
    for(size_t i=0;i<bytes;i++) if(p[i]==0U) return 1;
    return 0;
}
int orbi_aarch64_dtb_structure_valid(const void *blob,size_t available) {
    const uint8_t *p=(const uint8_t *)blob;
    uint32_t total,struct_off,strings_off,strings_size,struct_size;
    size_t pos=0;
    unsigned depth=0,roots=0;
    int ended=0;
    if(!orbi_aarch64_dtb_header_valid(blob,available,&total)) return 0;
    struct_off=be32(p+8); strings_off=be32(p+12);
    strings_size=be32(p+32); struct_size=be32(p+36);
    while(pos<=struct_size && (size_t)(struct_size-pos)>=4U) {
        uint32_t token=be32(p+struct_off+pos);
        pos+=4U;
        if(token==1U) { /* FDT_BEGIN_NODE */
            size_t start=pos;
            if(depth==0U && ++roots!=1U) return 0;
            while(pos<struct_size && p[struct_off+pos]!=0U) ++pos;
            if(pos==struct_size) return 0;
            ++pos;
            if(pos>SIZE_MAX-3U) return 0;
            pos=align4(pos);
            if(pos>struct_size || pos<start) return 0;
            ++depth;
        } else if(token==2U) { /* FDT_END_NODE */
            if(depth==0U) return 0;
            --depth;
        } else if(token==3U) { /* FDT_PROP */
            uint32_t length,nameoff;
            size_t padded;
            if(depth==0U || pos>struct_size || (size_t)(struct_size-pos)<8U) return 0;
            length=be32(p+struct_off+pos);
            nameoff=be32(p+struct_off+pos+4U);
            pos+=8U;
            if(nameoff>=strings_size || !has_nul(p+strings_off+nameoff,strings_size-nameoff)) return 0;
            padded=align4((size_t)length);
            if(padded<(size_t)length || padded>struct_size-pos) return 0;
            pos+=padded;
        } else if(token==4U) { /* FDT_NOP */
            continue;
        } else if(token==9U) { /* FDT_END */
            if(depth!=0U || roots!=1U) return 0;
            ended=1;
            break;
        } else return 0;
    }
    if(!ended) return 0;
    /* FDT_END must be the final structure token; only zero alignment bytes may follow. */
    while(pos<struct_size) if(p[struct_off+pos++]!=0U) return 0;
    return 1;
}
