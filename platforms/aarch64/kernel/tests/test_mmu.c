#include "../src/mmu.h"
#include <assert.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

static uint64_t storage[64U * ORBI_AARCH64_MMU_ENTRIES_PER_TABLE]
    __attribute__((aligned(ORBI_AARCH64_MMU_PAGE_BYTES)));

int main(void) {
    orbi_aarch64_mmu_context context;
    {
        orbi_aarch64_mmu_register_config config;
        assert(orbi_aarch64_mmu_get_register_config(&config));
        assert(config.mair_el1 == 0x00000000000000ffULL);
        assert((config.tcr_el1 & 0x3fU) == 16U); /* T0SZ: 48-bit VA */
        assert(((config.tcr_el1 >> 8) & 3U) == 1U); /* IRGN0 WBWA */
        assert(((config.tcr_el1 >> 10) & 3U) == 1U); /* ORGN0 WBWA */
        assert(((config.tcr_el1 >> 12) & 3U) == 3U); /* SH0 inner-shareable */
        assert(((config.tcr_el1 >> 14) & 3U) == 0U); /* TG0 4KB */
        assert(((config.tcr_el1 >> 16) & 0x3fU) == 16U); /* T1SZ */
        assert(((config.tcr_el1 >> 23) & 1U) == 1U); /* EPD1 */
        assert(((config.tcr_el1 >> 30) & 3U) == 2U); /* TG1 4KB */
        assert(((config.tcr_el1 >> 32) & 7U) == 5U); /* IPS 48-bit PA */
        assert((config.sctlr_el1_set_mask & ((1ULL << 0) | (1ULL << 2) |
               (1ULL << 3) | (1ULL << 4) | (1ULL << 12) | (1ULL << 19))) ==
               ((1ULL << 0) | (1ULL << 2) | (1ULL << 3) |
                (1ULL << 4) | (1ULL << 12) | (1ULL << 19)));
        assert((config.sctlr_el1_set_mask & ((1ULL << 24) | (1ULL << 25))) == 0);
        assert(config.sctlr_el1_clear_mask == ((1ULL << 24) | (1ULL << 25)));
        assert(!orbi_aarch64_mmu_get_register_config(NULL));
        for (uint8_t parange = 0; parange <= 6; ++parange) {
            assert(orbi_aarch64_mmu_get_register_config_for_parange(parange, &config));
            assert(((config.tcr_el1 >> 32) & 7U) == (parange > 5 ? 5U : parange));
        }
        assert(!orbi_aarch64_mmu_get_register_config_for_parange(7, &config));
        assert(!orbi_aarch64_mmu_get_register_config_for_parange(2, NULL));
        {
            static const uint64_t limits[7] = {
                1ULL << 32, 1ULL << 36, 1ULL << 40, 1ULL << 42,
                1ULL << 44, 1ULL << 48, 1ULL << 48
            };
            for (uint8_t parange = 0; parange <= 6; ++parange)
                assert(orbi_aarch64_mmu_physical_address_limit(parange) == limits[parange]);
            assert(orbi_aarch64_mmu_physical_address_limit(7) == 0);
        }
    }
    {
        orbi_aarch64_mmu_context limited;
        uint64_t limited_storage[4U * ORBI_AARCH64_MMU_ENTRIES_PER_TABLE]
            __attribute__((aligned(ORBI_AARCH64_MMU_PAGE_BYTES)));
        assert(orbi_aarch64_mmu_init_for_parange(&limited, limited_storage,
                                                 0x100000, 4, 0));
        assert(!orbi_aarch64_mmu_init_for_parange(&limited, limited_storage,
                                                  0x100000000ULL, 4, 0));
        assert(!orbi_aarch64_mmu_init_for_parange(&limited, limited_storage,
                                                  0x100000, 4, 7));
    }
    uint64_t physical = 0, descriptor = 0;
    assert(orbi_aarch64_mmu_init(&context, storage, 0x100000, 64));
    assert(orbi_aarch64_mmu_root_physical(&context) == 0x100000);
    assert(orbi_aarch64_mmu_mair_value() == 0xff);
    assert(context.page_used == 1);

    assert(orbi_aarch64_mmu_map_page(&context, 0x40080000, 0x40080000,
                                     ORBI_MMU_READ | ORBI_MMU_EXECUTE));
    assert(orbi_aarch64_mmu_translate(&context, 0x40080088, &physical, &descriptor));
    assert(physical == 0x40080088);
    assert((descriptor & (1ULL << 53)) == 0); /* EL1 executable */
    assert((descriptor & (1ULL << 54)) != 0); /* EL0 execute-never */
    assert((descriptor & (1ULL << 7)) != 0);  /* read-only */
    assert(!orbi_aarch64_mmu_map_page(&context, 0x40080000, 0x40080000,
                                      ORBI_MMU_READ | ORBI_MMU_WRITE));

    assert(orbi_aarch64_mmu_map_page(&context, 0x41000000, 0x41000000,
                                     ORBI_MMU_READ | ORBI_MMU_WRITE));
    assert(orbi_aarch64_mmu_translate(&context, 0x41000fff, &physical, &descriptor));
    assert(physical == 0x41000fff);
    assert((descriptor & (1ULL << 7)) == 0);
    assert((descriptor & (1ULL << 53)) != 0);
    assert((descriptor & (1ULL << 54)) != 0);

    assert(orbi_aarch64_mmu_map_page(&context, 0x42000000, 0x42000000,
                                     ORBI_MMU_READ | ORBI_MMU_DEVICE));
    assert(orbi_aarch64_mmu_translate(&context, 0x42000000, &physical, &descriptor));
    assert(((descriptor >> 2) & 7U) == 1U);
    assert(((descriptor >> 8) & 3U) == 2U); /* outer-shareable device memory */

    assert(orbi_aarch64_mmu_map_page(&context, 0x43000000, 0x43000000,
                                     ORBI_MMU_READ | ORBI_MMU_WRITE | ORBI_MMU_USER));
    assert(orbi_aarch64_mmu_translate(&context, 0x43000000, &physical, &descriptor));
    assert((descriptor & (1ULL << 6)) != 0);
    assert((descriptor & (1ULL << 11)) != 0); /* user mappings are non-global */

    assert(!orbi_aarch64_mmu_map_page(&context, 0x44000000, 0x44000000,
                                      ORBI_MMU_WRITE));
    assert(!orbi_aarch64_mmu_map_page(&context, 0x44000000, 0x44000000,
                                      ORBI_MMU_READ | ORBI_MMU_WRITE | ORBI_MMU_EXECUTE));
    assert(!orbi_aarch64_mmu_map_page(&context, 0x44000000, 0x44000000,
                                      ORBI_MMU_READ | ORBI_MMU_EXECUTE | ORBI_MMU_DEVICE));
    assert(!orbi_aarch64_mmu_map_page(&context, 0x44000000, 0x44000000,
                                      ORBI_MMU_READ | ORBI_MMU_USER | ORBI_MMU_DEVICE));
    assert(!orbi_aarch64_mmu_map_page(&context, 0x44000001, 0x44000000,
                                      ORBI_MMU_READ));
    assert(!orbi_aarch64_mmu_map_page(&context, 0x44000000, 0x44000001,
                                      ORBI_MMU_READ));
    assert(!orbi_aarch64_mmu_map_page(&context, ORBI_AARCH64_MMU_MAX_PHYS, 0,
                                      ORBI_MMU_READ));
    assert(!orbi_aarch64_mmu_translate(&context, 0x45000000, &physical, &descriptor));
    {
        uint64_t last_page = ORBI_AARCH64_MMU_MAX_PHYS - ORBI_AARCH64_MMU_PAGE_BYTES;
        assert(orbi_aarch64_mmu_map_page(&context, last_page, last_page,
                                         ORBI_MMU_READ | ORBI_MMU_WRITE));
        assert(orbi_aarch64_mmu_translate(&context, last_page + 0xfffU,
                                          &physical, &descriptor));
        assert(physical == last_page + 0xfffU);
    }

    {
        orbi_aarch64_mmu_context small;
        uint64_t small_storage[3U * ORBI_AARCH64_MMU_ENTRIES_PER_TABLE]
            __attribute__((aligned(ORBI_AARCH64_MMU_PAGE_BYTES)));
        assert(orbi_aarch64_mmu_init(&small, small_storage, 0x200000, 3));
        assert(!orbi_aarch64_mmu_map_page(&small, 0x80000000, 0x80000000,
                                          ORBI_MMU_READ | ORBI_MMU_WRITE));
        assert(small.page_used == 1);
        assert(small_storage[0] == 0);
    }
    {
        orbi_aarch64_mmu_context malformed;
        uint64_t malformed_storage[8U * ORBI_AARCH64_MMU_ENTRIES_PER_TABLE]
            __attribute__((aligned(ORBI_AARCH64_MMU_PAGE_BYTES)));
        assert(orbi_aarch64_mmu_init(&malformed, malformed_storage, 0x500000, 8));
        malformed_storage[0] = 0x700000ULL | 1ULL; /* valid, but not a table descriptor */
        assert(!orbi_aarch64_mmu_map_page(&malformed, 0x80000000, 0x80000000,
                                          ORBI_MMU_READ));
        assert(malformed.page_used == 1);
        malformed_storage[0] = 0x700000ULL | 3ULL; /* table points outside allocated pool */
        assert(!orbi_aarch64_mmu_map_page(&malformed, 0x80000000, 0x80000000,
                                          ORBI_MMU_READ));
        assert(malformed.page_used == 1);
    }
    {
        orbi_aarch64_mmu_context invalid;
        assert(!orbi_aarch64_mmu_init(&invalid, storage + 1, 0x300000, 4));
        assert(!orbi_aarch64_mmu_init(&invalid, storage, 0x300001, 4));
        assert(!orbi_aarch64_mmu_init(&invalid, storage, ORBI_AARCH64_MMU_MAX_PHYS, 4));
        assert(!orbi_aarch64_mmu_init(&invalid, storage, 0x300000, 0));
    }
    {
        orbi_aarch64_mmu_context corrupted;
        assert(orbi_aarch64_mmu_init(&corrupted, storage, 0x600000, 8));
        corrupted.page_used = corrupted.page_capacity + 1U;
        assert(orbi_aarch64_mmu_root_physical(&corrupted) == 0);
        assert(!orbi_aarch64_mmu_map_page(&corrupted, 0x80000000, 0x80000000,
                                          ORBI_MMU_READ));
        assert(!orbi_aarch64_mmu_translate(&corrupted, 0x80000000, &physical, &descriptor));
        assert(orbi_aarch64_mmu_init(&corrupted, storage, 0x600000, 8));
        corrupted.physical_base++;
        assert(orbi_aarch64_mmu_root_physical(&corrupted) == 0);
        assert(!orbi_aarch64_mmu_map_page(&corrupted, 0x80000000, 0x80000000,
                                          ORBI_MMU_READ));
    }

    puts("AArch64 4KB page-table construction and adversarial tests: PASS");
    return 0;
}
