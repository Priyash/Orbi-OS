#include "memory_map.h"

#define ORBI_AARCH64_MAX_PHYS (1ULL << 48)
#define EFI_MEMORY_TYPE_MAX 15U
#define PAGE_BYTES 4096ULL

int orbi_aarch64_memory_map_capacity(size_t required_bytes, size_t descriptor_bytes,
                                      size_t slack_descriptors, size_t *capacity_bytes) {
    size_t required_descriptors, slack_bytes;
    if (!capacity_bytes || required_bytes == 0 ||
        descriptor_bytes < ORBI_AARCH64_UEFI_MEMORY_DESCRIPTOR_BYTES ||
        descriptor_bytes > ORBI_AARCH64_UEFI_MEMORY_DESCRIPTOR_MAX_BYTES ||
        (descriptor_bytes & 7U) != 0 ||
        slack_descriptors >= ORBI_AARCH64_UEFI_MEMORY_DESCRIPTOR_MAX_COUNT ||
        required_bytes % descriptor_bytes != 0) return 0;
    required_descriptors = required_bytes / descriptor_bytes;
    if (required_descriptors >
        ORBI_AARCH64_UEFI_MEMORY_DESCRIPTOR_MAX_COUNT - slack_descriptors ||
        slack_descriptors > SIZE_MAX / descriptor_bytes) return 0;
    slack_bytes = slack_descriptors * descriptor_bytes;
    if (required_bytes > SIZE_MAX - slack_bytes) return 0;
    *capacity_bytes = required_bytes + slack_bytes;
    return 1;
}

static uint32_t le32(const uint8_t *p) {
    return (uint32_t)p[0] | ((uint32_t)p[1] << 8) |
           ((uint32_t)p[2] << 16) | ((uint32_t)p[3] << 24);
}
static uint64_t le64(const uint8_t *p) {
    uint64_t value = 0;
    for (size_t i = 0; i < 8; ++i) value |= (uint64_t)p[i] << (i * 8U);
    return value;
}
static int range_end(uint64_t base, uint64_t size, uint64_t *end) {
    if (size == 0 || base >= ORBI_AARCH64_MAX_PHYS ||
        size > ORBI_AARCH64_MAX_PHYS - base) return 0;
    *end = base + size;
    return 1;
}
static int descriptor_range(const uint8_t *d, uint64_t *base, uint64_t *end) {
    uint64_t pages = le64(d + 24), bytes, start = le64(d + 8);
    if (le32(d) > EFI_MEMORY_TYPE_MAX || pages == 0 ||
        (start & (PAGE_BYTES - 1U)) != 0 ||
        pages > UINT64_MAX / PAGE_BYTES) return 0;
    bytes = pages * PAGE_BYTES;
    if (!range_end(start, bytes, end)) return 0;
    *base = start;
    return 1;
}
int orbi_aarch64_validate_memory_map_structure(const void *map, size_t map_bytes,
                                              size_t descriptor_bytes, uint32_t descriptor_version) {
    const uint8_t *bytes = (const uint8_t *)map;
    size_t count;
    if (!bytes || descriptor_version != ORBI_AARCH64_UEFI_MEMORY_DESCRIPTOR_VERSION ||
        descriptor_bytes < ORBI_AARCH64_UEFI_MEMORY_DESCRIPTOR_BYTES ||
        descriptor_bytes > ORBI_AARCH64_UEFI_MEMORY_DESCRIPTOR_MAX_BYTES ||
        (descriptor_bytes & 7U) != 0 || map_bytes == 0 ||
        map_bytes % descriptor_bytes != 0) return 0;
    count = map_bytes / descriptor_bytes;
    if (count == 0 || count > ORBI_AARCH64_UEFI_MEMORY_DESCRIPTOR_MAX_COUNT) return 0;
    for (size_t i = 0; i < count; ++i) {
        uint64_t a_base, a_end;
        const uint8_t *a = bytes + i * descriptor_bytes;
        if (!descriptor_range(a, &a_base, &a_end)) return 0;
        for (size_t j = i + 1; j < count; ++j) {
            uint64_t b_base, b_end;
            const uint8_t *b = bytes + j * descriptor_bytes;
            if (!descriptor_range(b, &b_base, &b_end)) return 0;
            if (a_base < b_end && b_base < a_end) return 0;
        }
    }
    return 1;
}

static int owned_by_type(const uint8_t *map, size_t count, size_t stride,
                         uint64_t base, uint64_t size, uint32_t required_type) {
    uint64_t end;
    if (!range_end(base, size, &end)) return 0;
    for (size_t i = 0; i < count; ++i) {
        const uint8_t *d = map + i * stride;
        uint64_t dbase, dend;
        if (!descriptor_range(d, &dbase, &dend)) return 0;
        if (le32(d) == required_type && base >= dbase && end <= dend) return 1;
    }
    return 0;
}
int orbi_aarch64_validate_memory_map(const void *map, size_t map_bytes,
                                     size_t descriptor_bytes, uint32_t descriptor_version,
                                     uint64_t kernel_base, uint64_t kernel_size,
                                     uint64_t stack_base, uint64_t stack_size,
                                     uint64_t dtb_base, uint64_t dtb_size) {
    const uint8_t *bytes = (const uint8_t *)map;
    size_t count;
    if (!orbi_aarch64_validate_memory_map_structure(map, map_bytes,
                                                    descriptor_bytes,
                                                    descriptor_version)) return 0;
    count = map_bytes / descriptor_bytes;
    if (!owned_by_type(bytes, count, descriptor_bytes, kernel_base, kernel_size,
                       ORBI_AARCH64_EFI_LOADER_CODE) ||
        !owned_by_type(bytes, count, descriptor_bytes, stack_base, stack_size,
                       ORBI_AARCH64_EFI_LOADER_DATA)) return 0;
    if ((dtb_base == 0) != (dtb_size == 0)) return 0;
    if (dtb_size && !owned_by_type(bytes, count, descriptor_bytes, dtb_base, dtb_size,
                                   ORBI_AARCH64_EFI_LOADER_DATA)) return 0;
    return 1;
}
