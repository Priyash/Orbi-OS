#ifndef ORBI_AARCH64_HANDOFF_H
#define ORBI_AARCH64_HANDOFF_H
#include <stddef.h>
#include <stdint.h>

#define ORBI_AARCH64_HANDOFF_VERSION 2U
#define ORBI_AARCH64_HANDOFF_BYTES 104U
#define ORBI_AARCH64_MACHINE 0xaa64U
#define ORBI_AARCH64_MAX_PHYS (1ULL << 48)
#define ORBI_AARCH64_MAX_KERNEL (512ULL * 1024ULL * 1024ULL)
#define ORBI_AARCH64_PAGE_BYTES 4096ULL

typedef struct {
    uint8_t magic[8];
    uint16_t version;
    uint16_t size;
    uint32_t machine;
    uint32_t flags;
    uint32_t reserved;
    uint64_t kernel_base;
    uint64_t kernel_size;
    uint64_t kernel_entry;
    uint64_t stack_base;
    uint64_t stack_size;
    uint64_t dtb_address;
    uint64_t dtb_size;
    uint64_t memory_map_address;
    uint64_t memory_map_size;
    uint32_t memory_descriptor_size;
    uint32_t memory_descriptor_version;
} orbi_aarch64_handoff_v2;

_Static_assert(sizeof(orbi_aarch64_handoff_v2) == ORBI_AARCH64_HANDOFF_BYTES,
               "AArch64 handoff ABI v2 size");
_Static_assert(offsetof(orbi_aarch64_handoff_v2, kernel_base) == 24,
               "AArch64 handoff kernel offset");
_Static_assert(offsetof(orbi_aarch64_handoff_v2, memory_map_address) == 80,
               "AArch64 handoff memory-map offset");

int orbi_aarch64_validate_handoff(const orbi_aarch64_handoff_v2 *handoff,
                                  size_t bytes, uint64_t current_sp);
#endif
