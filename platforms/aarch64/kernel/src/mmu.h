#ifndef ORBI_AARCH64_MMU_H
#define ORBI_AARCH64_MMU_H
#include <stddef.h>
#include <stdint.h>
#include "physical_allocator.h"

#define ORBI_AARCH64_MMU_PAGE_BYTES 4096U
#define ORBI_AARCH64_MMU_ENTRIES_PER_TABLE 512U
#define ORBI_AARCH64_MMU_MAX_PHYS (1ULL << 48)

#define ORBI_MMU_READ       (1U << 0)
#define ORBI_MMU_WRITE      (1U << 1)
#define ORBI_MMU_EXECUTE    (1U << 2)
#define ORBI_MMU_USER       (1U << 3)
#define ORBI_MMU_DEVICE     (1U << 4)

typedef struct {
    uint64_t mair_el1;
    uint64_t tcr_el1;
    uint64_t sctlr_el1_set_mask;
    uint64_t sctlr_el1_clear_mask;
} orbi_aarch64_mmu_register_config;

/* Return a lower-48-bit VA, 4KB-granule EL1 policy with IPS selected from
 * the CPU PARange. The page-table implementation caps physical addresses at
 * 48 bits even when the CPU supports a wider range. This does not activate MMU.
 */
int orbi_aarch64_mmu_get_register_config(orbi_aarch64_mmu_register_config *config);
/* parange_encoding is ID_AA64MMFR0_EL1.PARange (0..6). The current page
 * table format supports at most 48-bit PA, so encodings above 5 use 48 bits.
 */
int orbi_aarch64_mmu_get_register_config_for_parange(
    uint8_t parange_encoding, orbi_aarch64_mmu_register_config *config);
uint64_t orbi_aarch64_mmu_get_hardware_parange(void);
uint64_t orbi_aarch64_mmu_physical_address_limit(uint8_t parange_encoding);

/* Architecture-only activation primitive. Caller must prove that the new
 * tables map this routine, the active stack, return address and live data at
 * unchanged virtual addresses. It must not be called by the current UEFI
 * handoff until the translation regime contract is qualified.
 */
int orbi_aarch64_mmu_activate_el1(uint64_t root_table_physical,
                                 uint64_t mair_el1, uint64_t tcr_el1,
                                 uint64_t sctlr_set_mask,
                                 uint64_t sctlr_clear_mask);


/* Hardware callback for an active inner-shareable EL1 translation regime. */
void orbi_aarch64_mmu_tlbi_callback(void *context, uint64_t virtual_address);

typedef void (*orbi_aarch64_mmu_tlb_invalidate_fn)(void *context, uint64_t virtual_address);

typedef struct {
    uint64_t *storage;
    uint64_t physical_base;
    uint64_t physical_limit;
    uint32_t page_capacity;
    uint32_t page_used;
    orbi_aarch64_mmu_tlb_invalidate_fn invalidate;
    void *invalidate_context;
} orbi_aarch64_mmu_context;

/* Storage must be page-aligned and physically contiguous. The first page is
 * the translation-table root. The caller owns the backing pages for the
 * lifetime of the address space.
 */
int orbi_aarch64_mmu_init(orbi_aarch64_mmu_context *context,
                          void *storage, uint64_t physical_base,
                          uint32_t page_capacity);
int orbi_aarch64_mmu_init_for_parange(orbi_aarch64_mmu_context *context,
                                      void *storage, uint64_t physical_base,
                                      uint32_t page_capacity,
                                      uint8_t parange_encoding);

typedef void *(*orbi_aarch64_mmu_phys_to_virt_fn)(void *context,
                                                  uint64_t physical_base,
                                                  uint64_t bytes);
/* Allocate a contiguous page-table pool from conventional memory, obtain a
 * writable virtual mapping through phys_to_virt, then initialize the builder.
 * The callback must not assume identity mapping unless the caller has proven
 * it. On any failure the physical allocation is returned to the allocator.
 */
int orbi_aarch64_mmu_init_from_allocator(
    orbi_aarch64_mmu_context *context,
    orbi_aarch64_physical_allocator *allocator,
    uint32_t page_capacity, uint8_t parange_encoding,
    orbi_aarch64_mmu_phys_to_virt_fn phys_to_virt, void *mapping_context,
    uint64_t *pool_physical_base);
uint64_t orbi_aarch64_mmu_root_physical(const orbi_aarch64_mmu_context *context);
uint64_t orbi_aarch64_mmu_mair_value(void);
/* Install only after this address space is active. The callback must perform
 * the required inner-shareable TLBI sequence for the supplied 4KB VA. */
int orbi_aarch64_mmu_set_tlb_invalidator(orbi_aarch64_mmu_context *context,
                                         orbi_aarch64_mmu_tlb_invalidate_fn invalidate,
                                         void *invalidate_context);

/* Maps one 4KB page in the lower 48-bit VA region. Physical mappings are
 * additionally bounded by the PARange captured at initialization. Writable+
 * executable, non-readable, misaligned, duplicate and out-of-range mappings are rejected.
 * Intermediate table allocations are rolled back if this mapping fails.
 */
int orbi_aarch64_mmu_map_page(orbi_aarch64_mmu_context *context,
                              uint64_t virtual_address,
                              uint64_t physical_address,
                              uint32_t permissions);

/* Returns the translated physical address including the page offset and,
 * optionally, the raw leaf descriptor for permission/attribute inspection.
 */
/* Clear one leaf mapping. Intermediate tables are intentionally retained so
 * their storage is never recycled while another CPU may hold a walk reference.
 * If an invalidator is installed, it runs after the descriptor is cleared. */
int orbi_aarch64_mmu_unmap_page(orbi_aarch64_mmu_context *context,
                                uint64_t virtual_address);

int orbi_aarch64_mmu_translate(const orbi_aarch64_mmu_context *context,
                               uint64_t virtual_address,
                               uint64_t *physical_address,
                               uint64_t *leaf_descriptor);

#endif
