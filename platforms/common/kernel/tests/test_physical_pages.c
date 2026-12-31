#include "../physical_pages.h"
#include <assert.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

int main(void) {
    orbi_phys_allocator allocator;
    const orbi_phys_range usable[] = {{0x100000, 64U * 4096U}, {0x300000, 32U * 4096U}};
    const orbi_phys_range reserved[] = {{0x104800, 0x1000}, {0x304000, 0x1000}};
    uint64_t base = 0;
    assert(orbi_phys_allocator_init(&allocator, usable, 2, reserved, 2, 1ULL << 48));
    assert(orbi_phys_available_pages(&allocator) == 93);
    {
        size_t saved = allocator.free_count;
        allocator.free_count = ORBI_PHYS_MAX_EXTENTS + 1U;
        assert(orbi_phys_available_pages(&allocator) == 0);
        allocator.free_count = saved;
    }
    assert(orbi_phys_alloc_pages(&allocator, 2, 4, 0, &base) && base == 0x100000);
    {
        size_t saved_count = allocator.allocation_count;
        uint64_t saved_base = allocator.allocations[0].base;
        allocator.allocations[0].base = 0x102000; /* overlaps a free extent */
        assert(orbi_phys_available_pages(&allocator) == 0);
        allocator.allocations[0].base = saved_base;
        allocator.allocation_count = ORBI_PHYS_MAX_ALLOCS + 1U;
        base = 0xdeadbeefULL;
        assert(!orbi_phys_alloc_pages(&allocator, 1, 1, 0, &base));
        assert(base == 0);
        allocator.allocation_count = saved_count;
    }
    assert(orbi_phys_alloc_pages(&allocator, 1, 1, 0x104000, &base) && base == 0x102000);
    assert(orbi_phys_alloc_pages(&allocator, 1, 1, 0x106000, &base) && base == 0x103000);
    assert(!orbi_phys_alloc_pages(&allocator, 1, 1, 0x106000, &base) && base == 0);
    assert(orbi_phys_alloc_pages(&allocator, 1, 1, 0, &base) && base == 0x106000);
    assert(!orbi_phys_free_pages(&allocator, 0x100000, 1));
    assert(!orbi_phys_free_pages(&allocator, 0x100001, 2));
    assert(orbi_phys_free_pages(&allocator, 0x100000, 2));
    assert(orbi_phys_free_pages(&allocator, 0x102000, 1));
    assert(orbi_phys_free_pages(&allocator, 0x103000, 1));
    assert(!orbi_phys_free_pages(&allocator, 0x102000, 1));
    assert(orbi_phys_free_pages(&allocator, 0x106000, 1));
    assert(orbi_phys_available_pages(&allocator) == 93);
    {
        const orbi_phys_range overlap[] = {{0x100000, 0x4000}, {0x102000, 0x4000}};
        assert(!orbi_phys_allocator_init(&allocator, overlap, 2, 0, 0, 1ULL << 48));
        assert(orbi_phys_available_pages(&allocator) == 0);
    }
    {
        const orbi_phys_range overlap_reserved[] = {{0x100001, 0x3000}, {0x102000, 0x1000}};
        assert(!orbi_phys_allocator_init(&allocator, usable, 2, overlap_reserved, 2, 1ULL << 48));
    }
    {
        orbi_phys_range too_many[ORBI_PHYS_MAX_RESERVED + 1U];
        memset(too_many, 0, sizeof(too_many));
        assert(!orbi_phys_allocator_init(&allocator, usable, 2, too_many,
                                         ORBI_PHYS_MAX_RESERVED + 1U, 1ULL << 48));
    }
    assert(!orbi_phys_allocator_init(&allocator, usable, 2, 0, 0, 0));
    assert(!orbi_phys_alloc_pages(&allocator, 1, 0, 0, &base));
    puts("Common physical page allocator and adversarial tests: PASS");
    return 0;
}
