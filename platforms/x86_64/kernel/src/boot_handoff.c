#include <stdint.h>
#include <stddef.h>

#define ORBI_HANDOFF_V2_SIZE 152U
#define ORBI_MAX_REGIONS 256U
#define ORBI_PAGE_SIZE 4096ULL
#define ORBI_MAX_PHYS (1ULL << 52)
#define ORBI_MAX_KERNEL (512ULL * 1024ULL * 1024ULL)
#define EFI_LOADER_CODE 1U
#define EFI_LOADER_DATA 2U

typedef struct {
    uint8_t magic[8];
    uint16_t version, size;
    uint32_t architecture;
    uint64_t map_key;
    uint32_t descriptor_version, descriptor_size;
    uint64_t kernel_base, kernel_size, kernel_entry;
    uint8_t digest[32];
    uint64_t framebuffer_base, framebuffer_size, acpi_rsdp;
    uint32_t region_count;
    uint64_t map_address, map_bytes, stack_base, stack_bytes;
} orbi_handoff_v2;

typedef struct {
    uint32_t type, pad;
    uint64_t physical_start, virtual_start, pages, attribute;
} efi_memory_descriptor;

_Static_assert(sizeof(efi_memory_descriptor) == 40, "UEFI descriptor ABI");
_Static_assert(sizeof(orbi_handoff_v2) == ORBI_HANDOFF_V2_SIZE, "handoff ABI v2 size");
_Static_assert(offsetof(orbi_handoff_v2, map_address) == 120, "map pointer ABI offset");
_Static_assert(offsetof(orbi_handoff_v2, stack_base) == 136, "stack ABI offset");

static int range_end(uint64_t base, uint64_t length, uint64_t *end) {
    if (length == 0 || base >= ORBI_MAX_PHYS || length > ORBI_MAX_PHYS - base) return 0;
    *end = base + length;
    return 1;
}

static int descriptor_contains(const efi_memory_descriptor *d, uint32_t type,
                               uint64_t base, uint64_t length) {
    uint64_t span, end, descriptor_end;
    if (d->type != type || d->pages == 0 || d->pages > UINT64_MAX / ORBI_PAGE_SIZE) return 0;
    span = d->pages * ORBI_PAGE_SIZE;
    if (!range_end(d->physical_start, span, &descriptor_end) ||
        !range_end(base, length, &end)) return 0;
    return d->physical_start <= base && end <= descriptor_end;
}

/* Called before the kernel trusts any firmware-provided memory-map or stack pointer.
 * The loader must identity-map loader-owned buffers until this validation completes.
 */
int orbi_validate_handoff_memory_map(const orbi_handoff_v2 *h, uint64_t current_rsp) {
    const uint8_t *raw;
    uint64_t previous_end = 0, map_end, stack_end, kernel_end;
    uint32_t i;
    int map_owned = 0, handoff_owned = 0, stack_owned = 0, entry_executable = 0;

    if (!h || ((uintptr_t)h & 7U) != 0 || ((uintptr_t)h >= ORBI_MAX_PHYS) ||
        h->version != 2 || h->size != ORBI_HANDOFF_V2_SIZE ||
        h->architecture != 0x8664 || h->map_key == 0 ||
        h->descriptor_version != 1 || h->descriptor_size < sizeof(efi_memory_descriptor) ||
        h->descriptor_size > 4096 || (h->descriptor_size & 7U) != 0 || h->region_count == 0 ||
        h->region_count > ORBI_MAX_REGIONS || h->kernel_base == 0 ||
        h->kernel_size == 0 || h->kernel_size > ORBI_MAX_KERNEL ||
        !range_end(h->kernel_base, h->kernel_size, &kernel_end) ||
        h->kernel_entry < h->kernel_base || h->kernel_entry >= kernel_end ||
        h->map_address == 0 || (h->map_address & 7U) != 0 ||
        h->map_bytes == 0 || h->map_bytes > 1024ULL * 1024ULL ||
        h->map_bytes % h->descriptor_size != 0 ||
        h->map_bytes / h->descriptor_size != h->region_count ||
        !range_end(h->map_address, h->map_bytes, &map_end) ||
        h->stack_base == 0 || (h->stack_base & (ORBI_PAGE_SIZE - 1)) != 0 ||
        h->stack_bytes < ORBI_PAGE_SIZE || h->stack_bytes > 1024ULL * 1024ULL ||
        h->stack_bytes % ORBI_PAGE_SIZE != 0 ||
        !range_end(h->stack_base, h->stack_bytes, &stack_end) ||
        current_rsp < h->stack_base || current_rsp > stack_end ||
        (current_rsp & 15U) != 0 || h->acpi_rsdp >= ORBI_MAX_PHYS ||
        ((h->framebuffer_base == 0) != (h->framebuffer_size == 0))) return 0;

    if (h->framebuffer_size != 0) {
        uint64_t fb_end;
        if (!range_end(h->framebuffer_base, h->framebuffer_size, &fb_end) ||
            (h->framebuffer_base < kernel_end && h->kernel_base < fb_end)) return 0;
    }

    raw = (const uint8_t *)(uintptr_t)h->map_address;
    for (i = 0; i < h->region_count; ++i) {
        efi_memory_descriptor d;
        uint64_t span, end;
        const uint8_t *src = raw + (uint64_t)i * h->descriptor_size;
        /* Copy the known UEFI v1 prefix; firmware may append descriptor fields. */
        const uint64_t *src64 = (const uint64_t *)(const void *)src;
        d.type = (uint32_t)src64[0];
        d.pad = (uint32_t)(src64[0] >> 32);
        d.physical_start = src64[1];
        d.virtual_start = src64[2];
        d.pages = src64[3];
        d.attribute = src64[4];
        if (d.pages == 0 || d.pages > UINT64_MAX / ORBI_PAGE_SIZE) return 0;
        span = d.pages * ORBI_PAGE_SIZE;
        if (!range_end(d.physical_start, span, &end) ||
            (i != 0 && d.physical_start < previous_end)) return 0;
        previous_end = end;
        if (descriptor_contains(&d, EFI_LOADER_DATA, h->map_address, h->map_bytes)) map_owned = 1;
        if (descriptor_contains(&d, EFI_LOADER_DATA, (uint64_t)(uintptr_t)h, sizeof(*h))) handoff_owned = 1;
        if (descriptor_contains(&d, EFI_LOADER_DATA, h->stack_base, h->stack_bytes)) stack_owned = 1;
        if (descriptor_contains(&d, EFI_LOADER_CODE, h->kernel_entry, 1)) entry_executable = 1;
    }
    (void)map_end;
    if (!map_owned || !handoff_owned || !stack_owned || !entry_executable) return 0;
    if (h->stack_base < kernel_end && h->kernel_base < stack_end) return 0;
    return 1;
}
