#ifndef ORBI_AARCH64_MMU_H
#define ORBI_AARCH64_MMU_H
#include <stddef.h>
#include <stdint.h>

#define ORBI_AARCH64_MMU_PAGE_BYTES 4096U
#define ORBI_AARCH64_MMU_ENTRIES_PER_TABLE 512U
#define ORBI_AARCH64_MMU_MAX_PHYS (1ULL << 48)

#define ORBI_MMU_READ       (1U << 0)
#define ORBI_MMU_WRITE      (1U << 1)
#define ORBI_MMU_EXECUTE    (1U << 2)
#define ORBI_MMU_USER       (1U << 3)
#define ORBI_MMU_DEVICE     (1U << 4)

typedef struct {
    uint64_t *storage;
    uint64_t physical_base;
    uint32_t page_capacity;
    uint32_t page_used;
} orbi_aarch64_mmu_context;

/* Storage must be page-aligned and physically contiguous. The first page is
 * the translation-table root. The caller owns the backing pages for the
 * lifetime of the address space.
 */
int orbi_aarch64_mmu_init(orbi_aarch64_mmu_context *context,
                          void *storage, uint64_t physical_base,
                          uint32_t page_capacity);
uint64_t orbi_aarch64_mmu_root_physical(const orbi_aarch64_mmu_context *context);
uint64_t orbi_aarch64_mmu_mair_value(void);

/* Maps one 4KB page in the lower 48-bit VA region. Writable+executable,
 * non-readable, misaligned, duplicate and out-of-range mappings are rejected.
 * Intermediate table allocations are rolled back if this mapping fails.
 */
int orbi_aarch64_mmu_map_page(orbi_aarch64_mmu_context *context,
                              uint64_t virtual_address,
                              uint64_t physical_address,
                              uint32_t permissions);

/* Returns the translated physical address including the page offset and,
 * optionally, the raw leaf descriptor for permission/attribute inspection.
 */
int orbi_aarch64_mmu_translate(const orbi_aarch64_mmu_context *context,
                               uint64_t virtual_address,
                               uint64_t *physical_address,
                               uint64_t *leaf_descriptor);

#endif
