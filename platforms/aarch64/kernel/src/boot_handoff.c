#include "boot_handoff.h"

static int valid_range(uint64_t base, uint64_t size, uint64_t *end) {
    if (size == 0 || base >= ORBI_AARCH64_MAX_PHYS ||
        size > ORBI_AARCH64_MAX_PHYS - base) return 0;
    *end = base + size;
    return 1;
}

int orbi_aarch64_validate_handoff(const orbi_aarch64_handoff_v2 *h,
                                  size_t bytes, uint64_t current_sp) {
    static const uint8_t magic[8] = {'O','R','B','I','A','R','6','4'};
    uint64_t kernel_end, stack_end, dtb_end, map_end, handoff_end;
    if (!h || bytes != ORBI_AARCH64_HANDOFF_BYTES ||
        ((uintptr_t)h & 7U) != 0 ||
        h->version != ORBI_AARCH64_HANDOFF_VERSION ||
        h->size != ORBI_AARCH64_HANDOFF_BYTES ||
        h->machine != ORBI_AARCH64_MACHINE || h->flags != 0 || h->reserved != 0)
        return 0;
    for (size_t i = 0; i < sizeof(magic); ++i)
        if (h->magic[i] != magic[i]) return 0;
    if (h->kernel_size > ORBI_AARCH64_MAX_KERNEL ||
        !valid_range(h->kernel_base, h->kernel_size, &kernel_end) ||
        h->kernel_entry < h->kernel_base || h->kernel_entry >= kernel_end ||
        !valid_range(h->stack_base, h->stack_size, &stack_end) ||
        (h->stack_base & (ORBI_AARCH64_PAGE_BYTES - 1)) != 0 ||
        h->stack_size < ORBI_AARCH64_PAGE_BYTES ||
        (h->stack_size & (ORBI_AARCH64_PAGE_BYTES - 1)) != 0 ||
        current_sp < h->stack_base || current_sp > stack_end ||
        (current_sp & 15U) != 0)
        return 0;
    if (!valid_range((uint64_t)(uintptr_t)h, sizeof(*h), &handoff_end)) return 0;
    if ((h->dtb_address == 0) != (h->dtb_size == 0)) return 0;
    if (h->dtb_size != 0 &&
        ((h->dtb_address & 7U) != 0 || h->dtb_size < 40U ||
         !valid_range(h->dtb_address, h->dtb_size, &dtb_end))) return 0;
    if (h->memory_descriptor_size < 40U || h->memory_descriptor_size > 256U ||
        h->memory_descriptor_version != 1U ||
        h->memory_map_address == 0 || (h->memory_map_address & 7U) != 0 ||
        !valid_range(h->memory_map_address, h->memory_map_size, &map_end) ||
        h->memory_map_size % h->memory_descriptor_size != 0 ||
        h->memory_map_size / h->memory_descriptor_size > 4096U ||
        (h->memory_map_address < kernel_end && h->kernel_base < map_end) ||
        (h->memory_map_address < stack_end && h->stack_base < map_end) ||
        ((uint64_t)(uintptr_t)h < map_end && h->memory_map_address < handoff_end) ||
        (h->dtb_size && h->memory_map_address < dtb_end && h->dtb_address < map_end))
        return 0;
    if ((h->kernel_entry & 3U) != 0) return 0;
    if ((h->stack_base < kernel_end && h->kernel_base < stack_end) ||
        (h->dtb_size && h->dtb_address < kernel_end && h->kernel_base < dtb_end) ||
        (h->dtb_size && h->dtb_address < stack_end && h->stack_base < dtb_end))
        return 0;
    return 1;
}
