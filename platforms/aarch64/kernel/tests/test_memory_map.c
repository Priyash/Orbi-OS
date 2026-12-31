#include "../src/memory_map.h"
#include <assert.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#define DESC 40U
static uint8_t map[DESC * 4U] __attribute__((aligned(8)));
static void put32(uint8_t *p, uint32_t v) {
    p[0]=(uint8_t)v; p[1]=(uint8_t)(v>>8); p[2]=(uint8_t)(v>>16); p[3]=(uint8_t)(v>>24);
}
static void put64(uint8_t *p, uint64_t v) {
    for (unsigned i=0;i<8;i++) p[i]=(uint8_t)(v>>(i*8U));
}
static void descriptor(size_t slot, uint32_t type, uint64_t base, uint64_t pages) {
    uint8_t *d=map+slot*DESC;
    memset(d,0,DESC); put32(d,type); put64(d+8,base); put64(d+24,pages);
}
static void valid_map(void) {
    memset(map,0,sizeof(map));
    descriptor(0,ORBI_AARCH64_EFI_LOADER_CODE,0x40080000,4);
    descriptor(1,ORBI_AARCH64_EFI_LOADER_DATA,0x40100000,2);
    descriptor(2,ORBI_AARCH64_EFI_LOADER_DATA,0x40200000,1);
}
int main(void) {
    valid_map();
    assert(orbi_aarch64_validate_memory_map(map,3U*DESC,DESC,1,
        0x40080000,0x4000,0x40100000,0x2000,0x40200000,0x1000));
    assert(orbi_aarch64_validate_memory_map(map,3U*DESC,DESC,1,
        0x40080000,0x4000,0x40100000,0x2000,0,0));
    assert(!orbi_aarch64_validate_memory_map(NULL,3U*DESC,DESC,1,
        0x40080000,0x4000,0x40100000,0x2000,0,0));
    assert(!orbi_aarch64_validate_memory_map(map,3U*DESC,DESC,2,
        0x40080000,0x4000,0x40100000,0x2000,0,0));
    assert(!orbi_aarch64_validate_memory_map(map,3U*DESC,DESC-1U,1,
        0x40080000,0x4000,0x40100000,0x2000,0,0));
    assert(!orbi_aarch64_validate_memory_map(map,3U*DESC-1U,DESC,1,
        0x40080000,0x4000,0x40100000,0x2000,0,0));
    assert(!orbi_aarch64_validate_memory_map(map,0,DESC,1,
        0x40080000,0x4000,0x40100000,0x2000,0,0));
    assert(!orbi_aarch64_validate_memory_map(map,3U*DESC,DESC,1,
        0x40080000,0x4000,0x40100000,0x2000,0x40200000,0));
    assert(!orbi_aarch64_validate_memory_map(map,3U*DESC,DESC,1,
        0x40080000,0x4000,0x40100000,0x2000,0,0x1000));
    assert(!orbi_aarch64_validate_memory_map(map,3U*DESC,DESC,1,
        0x40080000,0x4000,0x40100000,0x2000,0x40300000,0x1000));
    assert(!orbi_aarch64_validate_memory_map(map,3U*DESC,DESC,1,
        0x40080000,0x4000,0x40080000,0x1000,0,0));
    assert(!orbi_aarch64_validate_memory_map(map,3U*DESC,DESC,1,
        0x40080000,0x4000,0x40300000,0x1000,0,0));
    valid_map(); descriptor(1,ORBI_AARCH64_EFI_LOADER_CODE,0x40100000,2);
    assert(!orbi_aarch64_validate_memory_map(map,3U*DESC,DESC,1,
        0x40080000,0x4000,0x40100000,0x2000,0,0));
    valid_map(); put32(map,7U);
    assert(!orbi_aarch64_validate_memory_map(map,3U*DESC,DESC,1,
        0x40080000,0x4000,0x40100000,0x2000,0,0));
    valid_map(); put32(map,16U);
    assert(!orbi_aarch64_validate_memory_map(map,3U*DESC,DESC,1,
        0x40080000,0x4000,0x40100000,0x2000,0,0));
    valid_map(); put64(map+24,UINT64_MAX);
    assert(!orbi_aarch64_validate_memory_map(map,3U*DESC,DESC,1,
        0x40080000,0x4000,0x40100000,0x2000,0,0));
    valid_map(); put64(map+8,0x40100000);
    assert(!orbi_aarch64_validate_memory_map(map,3U*DESC,DESC,1,
        0x40080000,0x4000,0x40100000,0x2000,0,0));
    valid_map();
    assert(!orbi_aarch64_validate_memory_map(map,3U*DESC,DESC,1,
        0x40080000,0x5000,0x40100000,0x2000,0,0));
    {
        size_t capacity = 0;
        assert(orbi_aarch64_memory_map_capacity(100U * DESC, DESC, 16U, &capacity));
        assert(capacity == 116U * DESC);
        assert(!orbi_aarch64_memory_map_capacity(0, DESC, 16U, &capacity));
        assert(!orbi_aarch64_memory_map_capacity(3U * DESC + 1U, DESC, 16U, &capacity));
        assert(!orbi_aarch64_memory_map_capacity(4090U * DESC, DESC, 16U, &capacity));
        assert(!orbi_aarch64_memory_map_capacity(10U * DESC, DESC - 1U, 16U, &capacity));
        assert(!orbi_aarch64_memory_map_capacity(10U * DESC, 257U, 16U, &capacity));
        assert(!orbi_aarch64_memory_map_capacity(10U * DESC, DESC, 4096U, &capacity));
        assert(!orbi_aarch64_memory_map_capacity(SIZE_MAX - 7U, DESC, 16U, &capacity));
    }
    puts("AArch64 UEFI memory-map ownership and bounded sizing tests: PASS");
    return 0;
}
