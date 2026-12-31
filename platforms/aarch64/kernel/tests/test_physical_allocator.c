#include "../src/physical_allocator.h"
#include <assert.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#define DESC_BYTES 40U
#define PAGE 4096ULL
static uint8_t map[3U * DESC_BYTES];
static orbi_aarch64_physical_allocator allocator;

static void put32(size_t offset, uint32_t value) {
    for (size_t i = 0; i < 4; ++i) map[offset + i] = (uint8_t)(value >> (i * 8U));
}
static void put64(size_t offset, uint64_t value) {
    for (size_t i = 0; i < 8; ++i) map[offset + i] = (uint8_t)(value >> (i * 8U));
}
static void descriptor(size_t index, uint32_t type, uint64_t base, uint64_t pages) {
    size_t offset = index * DESC_BYTES;
    memset(map + offset, 0, DESC_BYTES);
    put32(offset, type);
    put64(offset + 8, base);
    put64(offset + 24, pages);
}
static void valid_map(void) {
    memset(map, 0, sizeof(map));
    descriptor(0, ORBI_AARCH64_EFI_CONVENTIONAL_MEMORY, 0x100000, 64);
    descriptor(1, ORBI_AARCH64_EFI_LOADER_CODE, 0x200000, 4);
    descriptor(2, ORBI_AARCH64_EFI_CONVENTIONAL_MEMORY, 0x300000, 32);
}

int main(void) {
    orbi_aarch64_phys_reserved reserved[] = {
        {0x104800, 0x1000}, /* rounds outward to two pages */
        {0x304000, 0x1000}
    };
    uint64_t base = 0;

    valid_map();
    assert(orbi_aarch64_physical_allocator_init(&allocator, map, sizeof(map),
                                                DESC_BYTES,
                                                ORBI_AARCH64_UEFI_MEMORY_DESCRIPTOR_VERSION,
                                                reserved, 2));
    assert(orbi_aarch64_physical_available_pages(&allocator) == 93);

    assert(orbi_aarch64_physical_alloc_pages(&allocator, 2, 4, 0, &base));
    assert(base == 0x100000);
    assert(orbi_aarch64_physical_alloc_pages(&allocator, 1, 1, 0x104000, &base));
    assert(base == 0x102000);
    assert(orbi_aarch64_physical_alloc_pages(&allocator, 1, 1, 0x106000, &base));
    assert(base == 0x103000);
    assert(!orbi_aarch64_physical_alloc_pages(&allocator, 1, 1, 0x106000, &base));
    assert(orbi_aarch64_physical_alloc_pages(&allocator, 1, 1, 0, &base));
    assert(base == 0x106000);

    assert(!orbi_aarch64_physical_free_pages(&allocator, 0x100000, 1));
    assert(!orbi_aarch64_physical_free_pages(&allocator, 0x100001, 2));
    assert(!orbi_aarch64_physical_free_pages(&allocator, 0x500000, 1));
    assert(orbi_aarch64_physical_free_pages(&allocator, 0x100000, 2));
    assert(orbi_aarch64_physical_free_pages(&allocator, 0x102000, 1));
    assert(orbi_aarch64_physical_free_pages(&allocator, 0x103000, 1));
    assert(!orbi_aarch64_physical_free_pages(&allocator, 0x102000, 1)); /* double free */
    assert(orbi_aarch64_physical_free_pages(&allocator, 0x106000, 1));
    assert(orbi_aarch64_physical_available_pages(&allocator) == 93);

    /* Failed reinitialization must not leave stale free extents usable. */
    assert(!orbi_aarch64_physical_allocator_init(&allocator, map, sizeof(map),
                                                  DESC_BYTES + 1U,
                                                  ORBI_AARCH64_UEFI_MEMORY_DESCRIPTOR_VERSION,
                                                  reserved, 2));
    assert(orbi_aarch64_physical_available_pages(&allocator) == 0);
    assert(orbi_aarch64_physical_allocator_init(&allocator, map, sizeof(map),
                                                DESC_BYTES,
                                                ORBI_AARCH64_UEFI_MEMORY_DESCRIPTOR_VERSION,
                                                reserved, 2));
    assert(orbi_aarch64_physical_available_pages(&allocator) == 93);

    base = 0xdeadbeefULL;
    assert(!orbi_aarch64_physical_alloc_pages(&allocator, 0, 1, 0, &base));
    assert(base == 0);
    base = 0xdeadbeefULL;
    assert(!orbi_aarch64_physical_alloc_pages(&allocator, 1, 0, 0, &base));
    assert(base == 0);
    assert(!orbi_aarch64_physical_alloc_pages(&allocator, 1, 3, 0, &base));
    assert(!orbi_aarch64_physical_alloc_pages(&allocator, UINT64_MAX, 1, 0, &base));
    assert(!orbi_aarch64_physical_alloc_pages(&allocator, 1, 1,
                                              (1ULL << 48) + PAGE, &base));
    assert(!orbi_aarch64_physical_alloc_pages(&allocator, 1, 1, 0x100000, &base));

    {
        orbi_aarch64_phys_reserved overlap[] = {
            {0x100001, 0x3000}, {0x102000, 0x1000}
        };
        assert(!orbi_aarch64_physical_allocator_init(&allocator, map, sizeof(map),
                                                      DESC_BYTES,
                                                      ORBI_AARCH64_UEFI_MEMORY_DESCRIPTOR_VERSION,
                                                      overlap, 2));
    }
    {
        orbi_aarch64_phys_reserved outside[] = {{(1ULL << 48) - 8, 16}};
        assert(!orbi_aarch64_physical_allocator_init(&allocator, map, sizeof(map),
                                                      DESC_BYTES,
                                                      ORBI_AARCH64_UEFI_MEMORY_DESCRIPTOR_VERSION,
                                                      outside, 1));
    }
    {
        orbi_aarch64_phys_reserved too_many[ORBI_AARCH64_PHYS_ALLOCATOR_MAX_RESERVED + 1U];
        memset(too_many, 0, sizeof(too_many));
        assert(!orbi_aarch64_physical_allocator_init(&allocator, map, sizeof(map),
                                                      DESC_BYTES,
                                                      ORBI_AARCH64_UEFI_MEMORY_DESCRIPTOR_VERSION,
                                                      too_many,
                                                      ORBI_AARCH64_PHYS_ALLOCATOR_MAX_RESERVED + 1U));
    }
    {
        uint8_t no_conventional[DESC_BYTES];
        memset(no_conventional, 0, sizeof(no_conventional));
        /* EfiLoaderData is deliberately not allocatable. */
        no_conventional[0] = (uint8_t)ORBI_AARCH64_EFI_LOADER_DATA;
        no_conventional[8] = 0x00; no_conventional[9] = 0x00;
        no_conventional[10] = 0x10; /* 0x100000 */
        no_conventional[24] = 1;
        assert(!orbi_aarch64_physical_allocator_init(&allocator, no_conventional,
                                                      sizeof(no_conventional), DESC_BYTES,
                                                      ORBI_AARCH64_UEFI_MEMORY_DESCRIPTOR_VERSION,
                                                      0, 0));
    }
    {
        uint8_t malformed[3U * DESC_BYTES];
        memcpy(malformed, map, sizeof(malformed));
        /* Make conventional descriptor 2 overlap descriptor 0. */
        for (size_t i = 0; i < 8; ++i)
            malformed[2U * DESC_BYTES + 8U + i] = (uint8_t)(0x110000ULL >> (i * 8U));
        assert(!orbi_aarch64_physical_allocator_init(&allocator, malformed,
                                                      sizeof(malformed), DESC_BYTES,
                                                      ORBI_AARCH64_UEFI_MEMORY_DESCRIPTOR_VERSION,
                                                      0, 0));
        assert(!orbi_aarch64_physical_allocator_init(&allocator, map, sizeof(map),
                                                      DESC_BYTES + 1U,
                                                      ORBI_AARCH64_UEFI_MEMORY_DESCRIPTOR_VERSION,
                                                      0, 0));
        assert(!orbi_aarch64_physical_allocator_init(&allocator, map, sizeof(map),
                                                      DESC_BYTES,
                                                      ORBI_AARCH64_UEFI_MEMORY_DESCRIPTOR_VERSION + 1U,
                                                      0, 0));
    }

    puts("AArch64 conventional-memory page allocator and adversarial tests: PASS");
    return 0;
}
