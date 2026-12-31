#include "mmu.h"

#define DESC_VALID (1ULL << 0)
#define DESC_TABLE_OR_PAGE (1ULL << 1)
#define DESC_ADDR_MASK 0x0000fffffffff000ULL
#define DESC_ATTR_INDEX_SHIFT 2U
#define DESC_AP_USER (1ULL << 6)
#define DESC_AP_READ_ONLY (1ULL << 7)
#define DESC_SH_OUTER (2ULL << 8)
#define DESC_SH_INNER (3ULL << 8)
#define DESC_ACCESS_FLAG (1ULL << 10)
#define DESC_NOT_GLOBAL (1ULL << 11)
#define DESC_PXN (1ULL << 53)
#define DESC_UXN (1ULL << 54)

int orbi_aarch64_mmu_get_register_config_for_parange(
    uint8_t parange_encoding, orbi_aarch64_mmu_register_config *config) {
    const uint64_t t0sz = 16ULL;
    const uint64_t t1sz = 16ULL;
    const uint64_t irgn_wbwa = 1ULL;
    const uint64_t orgn_wbwa = 1ULL;
    const uint64_t shareability_inner = 3ULL;
    const uint64_t tg1_4kb = 2ULL;
    const uint64_t ips = parange_encoding > 5U ? 5ULL : parange_encoding;
    const uint64_t sctlr_enable_mask =
        (1ULL << 0)  | /* M: enable stage-1 translation */
        (1ULL << 2)  | /* C: enable data cache */
        (1ULL << 3)  | /* SA: EL1 stack alignment check */
        (1ULL << 4)  | /* SA0: EL0 stack alignment check */
        (1ULL << 12) | /* I: enable instruction cache */
        (1ULL << 19);  /* WXN: writable mappings are execute-never */

    if (!config || parange_encoding > 6U) return 0;
    config->mair_el1 = 0x00000000000000ffULL; /* Attr0 Normal WBWA, Attr1 Device-nGnRnE */
    config->tcr_el1 =
        t0sz |
        (irgn_wbwa << 8) |
        (orgn_wbwa << 10) |
        (shareability_inner << 12) |
        (t1sz << 16) |
        (1ULL << 23) | /* EPD1: disable upper TTBR1 region for this lower-half kernel */
        (irgn_wbwa << 24) |
        (orgn_wbwa << 26) |
        (shareability_inner << 28) |
        (tg1_4kb << 30) |
        (ips << 32);
    config->sctlr_el1_set_mask = sctlr_enable_mask;
    config->sctlr_el1_clear_mask = (1ULL << 24) | (1ULL << 25); /* E0E/EE: little-endian */
    return 1;
}

int orbi_aarch64_mmu_get_register_config(orbi_aarch64_mmu_register_config *config) {
    return orbi_aarch64_mmu_get_register_config_for_parange(5U, config);
}

uint64_t orbi_aarch64_mmu_physical_address_limit(uint8_t parange_encoding) {
    static const uint8_t physical_bits[7] = {32U, 36U, 40U, 42U, 44U, 48U, 48U};
    if (parange_encoding > 6U) return 0;
    return 1ULL << physical_bits[parange_encoding];
}

static int valid_context(const orbi_aarch64_mmu_context *context) {
    uint64_t bytes;
    if (!context || !context->storage || context->page_capacity == 0 ||
        context->page_used == 0 || context->page_used > context->page_capacity ||
        ((uintptr_t)context->storage & (ORBI_AARCH64_MMU_PAGE_BYTES - 1U)) != 0 ||
        context->physical_base == 0 ||
        (context->physical_base & (ORBI_AARCH64_MMU_PAGE_BYTES - 1U)) != 0 ||
        context->physical_base >= context->physical_limit ||
        context->physical_limit > ORBI_AARCH64_MMU_MAX_PHYS) return 0;
    bytes = (uint64_t)context->page_capacity * ORBI_AARCH64_MMU_PAGE_BYTES;
    return bytes <= context->physical_limit - context->physical_base;
}

static int valid_leaf_descriptor(uint64_t descriptor, uint64_t physical_limit) {
    const uint64_t allowed = DESC_ADDR_MASK | DESC_VALID | DESC_TABLE_OR_PAGE |
        (7ULL << DESC_ATTR_INDEX_SHIFT) | (3ULL << 6) | (3ULL << 8) |
        DESC_ACCESS_FLAG | DESC_NOT_GLOBAL | DESC_PXN | DESC_UXN;
    return (descriptor & (DESC_VALID | DESC_TABLE_OR_PAGE)) ==
               (DESC_VALID | DESC_TABLE_OR_PAGE) &&
           (descriptor & ~allowed) == 0 &&
           (descriptor & DESC_ADDR_MASK) < physical_limit;
}

static void zero_page(uint64_t *page) {
    for (size_t i = 0; i < ORBI_AARCH64_MMU_ENTRIES_PER_TABLE; ++i) page[i] = 0;
}

static uint64_t *page_pointer(const orbi_aarch64_mmu_context *context,
                              uint64_t physical_address) {
    uint64_t offset;
    if (!context || physical_address < context->physical_base) return 0;
    offset = physical_address - context->physical_base;
    if ((offset & (ORBI_AARCH64_MMU_PAGE_BYTES - 1U)) != 0 ||
        offset / ORBI_AARCH64_MMU_PAGE_BYTES >= context->page_used) return 0;
    return context->storage + (offset / sizeof(uint64_t));
}

static uint64_t *allocate_table(orbi_aarch64_mmu_context *context,
                                uint64_t *physical_address) {
    uint32_t index;
    uint64_t *page;
    if (!context || context->page_used >= context->page_capacity) return 0;
    index = context->page_used++;
    page = context->storage + (size_t)index * ORBI_AARCH64_MMU_ENTRIES_PER_TABLE;
    zero_page(page);
    *physical_address = context->physical_base +
                        (uint64_t)index * ORBI_AARCH64_MMU_PAGE_BYTES;
    return page;
}

int orbi_aarch64_mmu_init(orbi_aarch64_mmu_context *context,
                          void *storage, uint64_t physical_base,
                          uint32_t page_capacity) {
    uint64_t bytes;
    if (!context) return 0;
    context->storage = 0;
    context->physical_base = 0;
    context->physical_limit = 0;
    context->page_capacity = 0;
    context->page_used = 0;
    context->invalidate = 0;
    context->invalidate_context = 0;
    if (!storage || page_capacity == 0 ||
        ((uintptr_t)storage & (ORBI_AARCH64_MMU_PAGE_BYTES - 1U)) != 0 ||
        (physical_base & (ORBI_AARCH64_MMU_PAGE_BYTES - 1U)) != 0 ||
        physical_base == 0 || physical_base >= ORBI_AARCH64_MMU_MAX_PHYS) return 0;
    bytes = (uint64_t)page_capacity * ORBI_AARCH64_MMU_PAGE_BYTES;
    if (bytes > ORBI_AARCH64_MMU_MAX_PHYS - physical_base) return 0;
    context->storage = (uint64_t *)storage;
    context->physical_base = physical_base;
    context->physical_limit = ORBI_AARCH64_MMU_MAX_PHYS;
    context->page_capacity = page_capacity;
    context->page_used = 1;
    zero_page(context->storage);
    return 1;
}

int orbi_aarch64_mmu_init_for_parange(orbi_aarch64_mmu_context *context,
                                      void *storage, uint64_t physical_base,
                                      uint32_t page_capacity,
                                      uint8_t parange_encoding) {
    uint64_t limit = orbi_aarch64_mmu_physical_address_limit(parange_encoding);
    uint64_t bytes = (uint64_t)page_capacity * ORBI_AARCH64_MMU_PAGE_BYTES;
    if (!context) return 0;
    context->storage = 0;
    context->physical_base = 0;
    context->physical_limit = 0;
    context->page_capacity = 0;
    context->page_used = 0;
    context->invalidate = 0;
    context->invalidate_context = 0;
    if (limit == 0 || physical_base >= limit || bytes > limit - physical_base ||
        !orbi_aarch64_mmu_init(context, storage, physical_base, page_capacity))
        return 0;
    context->physical_limit = limit;
    return 1;
}

int orbi_aarch64_mmu_init_from_allocator(
    orbi_aarch64_mmu_context *context,
    orbi_aarch64_physical_allocator *allocator,
    uint32_t page_capacity, uint8_t parange_encoding,
    orbi_aarch64_mmu_phys_to_virt_fn phys_to_virt, void *mapping_context,
    uint64_t *pool_physical_base) {
    uint64_t limit, bytes, physical_base = 0;
    void *storage;
    if (!context) return 0;
    context->storage = 0;
    context->physical_base = 0;
    context->physical_limit = 0;
    context->page_capacity = 0;
    context->page_used = 0;
    context->invalidate = 0;
    context->invalidate_context = 0;
    if (pool_physical_base) *pool_physical_base = 0;
    limit = orbi_aarch64_mmu_physical_address_limit(parange_encoding);
    if (!allocator || !phys_to_virt || !pool_physical_base ||
        page_capacity == 0 || limit == 0) return 0;
    bytes = (uint64_t)page_capacity * ORBI_AARCH64_MMU_PAGE_BYTES;
    if (!orbi_aarch64_physical_alloc_pages(allocator, page_capacity, 1,
                                           limit, &physical_base)) return 0;
    storage = phys_to_virt(mapping_context, physical_base, bytes);
    if (!storage || !orbi_aarch64_mmu_init_for_parange(
                        context, storage, physical_base, page_capacity,
                        parange_encoding)) {
        (void)orbi_aarch64_physical_free_pages(allocator, physical_base,
                                               page_capacity);
        context->storage = 0;
        context->physical_base = 0;
        context->physical_limit = 0;
        context->page_capacity = 0;
        context->page_used = 0;
        context->invalidate = 0;
        context->invalidate_context = 0;
        return 0;
    }
    *pool_physical_base = physical_base;
    return 1;
}

uint64_t orbi_aarch64_mmu_root_physical(const orbi_aarch64_mmu_context *context) {
    return valid_context(context) ? context->physical_base : 0;
}

uint64_t orbi_aarch64_mmu_mair_value(void) {
    /* AttrIndx 0 = Normal WB RA/WA (0xff); AttrIndx 1 = Device-nGnRnE (0x00). */
    return 0x00000000000000ffULL;
}

int orbi_aarch64_mmu_set_tlb_invalidator(orbi_aarch64_mmu_context *context,
                                         orbi_aarch64_mmu_tlb_invalidate_fn invalidate,
                                         void *invalidate_context) {
    if (!valid_context(context)) return 0;
    context->invalidate = invalidate;
    context->invalidate_context = invalidate_context;
    return 1;
}

int orbi_aarch64_mmu_map_page(orbi_aarch64_mmu_context *context,
                              uint64_t virtual_address,
                              uint64_t physical_address,
                              uint32_t permissions) {
    static const unsigned shifts[3] = {39U, 30U, 21U};
    uint64_t *created_parents[3];
    uint16_t created_indices[3];
    unsigned created = 0;
    uint32_t initial_used;
    uint64_t *table;

    if (!valid_context(context) ||
        virtual_address >= ORBI_AARCH64_MMU_MAX_PHYS ||
        physical_address >= context->physical_limit ||
        (virtual_address & (ORBI_AARCH64_MMU_PAGE_BYTES - 1U)) != 0 ||
        (physical_address & (ORBI_AARCH64_MMU_PAGE_BYTES - 1U)) != 0 ||
        (permissions & ORBI_MMU_READ) == 0 ||
        (permissions & ~(ORBI_MMU_READ | ORBI_MMU_WRITE | ORBI_MMU_EXECUTE |
                         ORBI_MMU_USER | ORBI_MMU_DEVICE)) != 0 ||
        (permissions & (ORBI_MMU_WRITE | ORBI_MMU_EXECUTE)) ==
            (ORBI_MMU_WRITE | ORBI_MMU_EXECUTE) ||
        ((permissions & ORBI_MMU_DEVICE) != 0 &&
         (permissions & (ORBI_MMU_EXECUTE | ORBI_MMU_USER)) != 0)) return 0;

    initial_used = context->page_used;
    table = context->storage;
    for (unsigned level = 0; level < 3; ++level) {
        uint16_t index = (uint16_t)((virtual_address >> shifts[level]) & 0x1ffU);
        uint64_t descriptor = table[index];
        if (descriptor == 0) {
            uint64_t child_physical;
            uint64_t *child = allocate_table(context, &child_physical);
            if (!child) goto rollback;
            created_parents[created] = table;
            created_indices[created] = index;
            ++created;
            table[index] = (child_physical & DESC_ADDR_MASK) |
                           DESC_VALID | DESC_TABLE_OR_PAGE;
            table = child;
        } else {
            if ((descriptor & (DESC_VALID | DESC_TABLE_OR_PAGE)) !=
                (DESC_VALID | DESC_TABLE_OR_PAGE) ||
                (descriptor & ~(DESC_ADDR_MASK | DESC_VALID | DESC_TABLE_OR_PAGE)) != 0)
                goto rollback;
            table = page_pointer(context, descriptor & DESC_ADDR_MASK);
            if (!table) goto rollback;
        }
    }

    {
        uint16_t index = (uint16_t)((virtual_address >> 12) & 0x1ffU);
        uint64_t descriptor;
        if (table[index] != 0) goto rollback;
        descriptor = (physical_address & DESC_ADDR_MASK) |
                     DESC_VALID | DESC_TABLE_OR_PAGE | DESC_ACCESS_FLAG;
        descriptor |= (uint64_t)((permissions & ORBI_MMU_DEVICE) ? 1U : 0U)
                      << DESC_ATTR_INDEX_SHIFT;
        if ((permissions & ORBI_MMU_USER) != 0)
            descriptor |= DESC_AP_USER | DESC_NOT_GLOBAL;
        if ((permissions & ORBI_MMU_WRITE) == 0) descriptor |= DESC_AP_READ_ONLY;
        descriptor |= (permissions & ORBI_MMU_DEVICE) ? DESC_SH_OUTER : DESC_SH_INNER;
        if ((permissions & ORBI_MMU_EXECUTE) == 0) {
            descriptor |= DESC_PXN | DESC_UXN;
        } else if ((permissions & ORBI_MMU_USER) != 0) {
            descriptor |= DESC_PXN;
        } else {
            descriptor |= DESC_UXN;
        }
        table[index] = descriptor;
    }
    if (context->invalidate) context->invalidate(context->invalidate_context, virtual_address);
    return 1;

rollback:
    for (unsigned i = 0; i < created; ++i) {
        created_parents[i][created_indices[i]] = 0;
    }
    context->page_used = initial_used;
    return 0;
}

int orbi_aarch64_mmu_unmap_page(orbi_aarch64_mmu_context *context,
                                uint64_t virtual_address) {
    static const unsigned shifts[3] = {39U, 30U, 21U};
    uint64_t *table;
    if (!valid_context(context) || virtual_address >= ORBI_AARCH64_MMU_MAX_PHYS ||
        (virtual_address & (ORBI_AARCH64_MMU_PAGE_BYTES - 1U)) != 0) return 0;
    table = context->storage;
    for (unsigned level = 0; level < 3; ++level) {
        uint16_t index = (uint16_t)((virtual_address >> shifts[level]) & 0x1ffU);
        uint64_t descriptor = table[index];
        if ((descriptor & (DESC_VALID | DESC_TABLE_OR_PAGE)) !=
            (DESC_VALID | DESC_TABLE_OR_PAGE) ||
            (descriptor & ~(DESC_ADDR_MASK | DESC_VALID | DESC_TABLE_OR_PAGE)) != 0)
            return 0;
        table = page_pointer(context, descriptor & DESC_ADDR_MASK);
        if (!table) return 0;
    }
    {
        uint16_t index = (uint16_t)((virtual_address >> 12) & 0x1ffU);
        uint64_t descriptor = table[index];
        if (!valid_leaf_descriptor(descriptor, context->physical_limit)) return 0;
        table[index] = 0;
    }
    if (context->invalidate) context->invalidate(context->invalidate_context, virtual_address);
    return 1;
}

int orbi_aarch64_mmu_translate(const orbi_aarch64_mmu_context *context,
                               uint64_t virtual_address,
                               uint64_t *physical_address,
                               uint64_t *leaf_descriptor) {
    static const unsigned shifts[4] = {39U, 30U, 21U, 12U};
    const uint64_t *table;
    if (!valid_context(context) || !physical_address ||
        virtual_address >= ORBI_AARCH64_MMU_MAX_PHYS) return 0;
    table = context->storage;
    for (unsigned level = 0; level < 4; ++level) {
        uint16_t index = (uint16_t)((virtual_address >> shifts[level]) & 0x1ffU);
        uint64_t descriptor = table[index];
        if ((descriptor & DESC_VALID) == 0) return 0;
        if (level == 3) {
            if (!valid_leaf_descriptor(descriptor, context->physical_limit)) return 0;
            *physical_address = (descriptor & DESC_ADDR_MASK) |
                                (virtual_address & (ORBI_AARCH64_MMU_PAGE_BYTES - 1U));
            if (leaf_descriptor) *leaf_descriptor = descriptor;
            return 1;
        }
        if ((descriptor & DESC_TABLE_OR_PAGE) == 0) return 0;
        table = page_pointer(context, descriptor & DESC_ADDR_MASK);
        if (!table) return 0;
    }
    return 0;
}
