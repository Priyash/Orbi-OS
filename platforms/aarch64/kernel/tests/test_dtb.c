#include "../src/dtb.h"
#include <assert.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
static uint8_t blob[96] __attribute__((aligned(8)));
static void put32(uint8_t *p,uint32_t v){p[0]=(uint8_t)(v>>24);p[1]=(uint8_t)(v>>16);p[2]=(uint8_t)(v>>8);p[3]=(uint8_t)v;}
static void put64(uint8_t *p,uint64_t v){put32(p,(uint32_t)(v>>32));put32(p+4,(uint32_t)v);}
static void prepare(void){
    memset(blob,0,sizeof(blob));
    put32(blob,0xd00dfeed);put32(blob+4,80);put32(blob+8,56);
    put32(blob+12,72);put32(blob+16,40);put32(blob+20,17);
    put32(blob+24,16);put32(blob+32,8);put32(blob+36,16);
    put32(blob+56,1); /* root begin */ put32(blob+64,2); put32(blob+68,9);
    put64(blob+40,0);put64(blob+48,0);
}
static void prepare_property(void){
    prepare();
    put32(blob+4,96); put32(blob+12,84); put32(blob+32,12); put32(blob+36,28);
    put32(blob+64,3); put32(blob+68,0); put32(blob+72,0);
    put32(blob+76,2); put32(blob+80,9);
    memcpy(blob+84,"compatible",11);
}
int main(void){
    uint32_t total=0;
    prepare();assert(orbi_aarch64_dtb_header_valid(blob,80,&total)&&total==80);
    assert(orbi_aarch64_dtb_structure_valid(blob,80));
    prepare_property();assert(orbi_aarch64_dtb_structure_valid(blob,96));
    prepare_property();put32(blob+72,12);assert(!orbi_aarch64_dtb_structure_valid(blob,96));
    prepare_property();put32(blob+68,UINT32_MAX);assert(!orbi_aarch64_dtb_structure_valid(blob,96));
    prepare();put32(blob+68,7);assert(!orbi_aarch64_dtb_structure_valid(blob,80));
    prepare();put32(blob+64,2);put32(blob+68,2);assert(!orbi_aarch64_dtb_structure_valid(blob,80));
    prepare();put32(blob+64,9);assert(!orbi_aarch64_dtb_structure_valid(blob,80));
    assert(!orbi_aarch64_dtb_header_valid(blob,79,&total));
    assert(!orbi_aarch64_dtb_header_valid(NULL,80,&total));
    assert(!orbi_aarch64_dtb_header_valid(blob,80,NULL));
    prepare();blob[0]=0;assert(!orbi_aarch64_dtb_header_valid(blob,80,&total));
    prepare();put32(blob+4,UINT32_MAX);assert(!orbi_aarch64_dtb_header_valid(blob,80,&total));
    prepare();put32(blob+20,16);assert(!orbi_aarch64_dtb_header_valid(blob,80,&total));
    prepare();put32(blob+20,18);assert(!orbi_aarch64_dtb_header_valid(blob,80,&total));
    prepare();put32(blob+36,15);assert(!orbi_aarch64_dtb_header_valid(blob,80,&total));
    prepare();put32(blob+24,18);assert(!orbi_aarch64_dtb_header_valid(blob,80,&total));
    prepare();put32(blob+8,57);assert(!orbi_aarch64_dtb_header_valid(blob,80,&total));
    prepare();put32(blob+16,41);assert(!orbi_aarch64_dtb_header_valid(blob,80,&total));
    prepare();put32(blob+8,64);assert(!orbi_aarch64_dtb_header_valid(blob,80,&total));
    prepare();put32(blob+12,60);assert(!orbi_aarch64_dtb_header_valid(blob,80,&total));
    prepare();put32(blob+36,0);assert(!orbi_aarch64_dtb_header_valid(blob,80,&total));
    prepare();put64(blob+40,0x1000);put64(blob+48,0x2000);assert(!orbi_aarch64_dtb_header_valid(blob,80,&total));
    prepare();put64(blob+40,0x1000);put64(blob+48,UINT64_MAX);assert(!orbi_aarch64_dtb_header_valid(blob,80,&total));
    puts("AArch64 DTB header tests: PASS");
    return 0;
}
