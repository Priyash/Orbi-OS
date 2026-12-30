#include "kernel_image.h"
#include <stddef.h>
#include <stdint.h>

#define ELF_HEADER_BYTES 64U
#define ELF_PROGRAM_HEADER_BYTES 56U
#define ELF_SECTION_HEADER_BYTES 64U
#define ELF_ET_EXEC 2U
#define ELF_EM_AARCH64 183U
#define ELF_PT_LOAD 1U
#define ELF_PT_DYNAMIC 2U
#define ELF_PT_INTERP 3U
#define ELF_PF_X 1U
#define ELF_PF_W 2U
#define ELF_PF_R 4U
#define ELF_SHT_RELA 4U
#define ELF_SHT_DYNAMIC 6U
#define ELF_SHT_REL 9U

typedef struct {
    uint64_t start;
    uint64_t end;
} load_range;

static uint16_t read_le16(const uint8_t *p) {
    return (uint16_t)((uint16_t)p[0] | ((uint16_t)p[1] << 8));
}

static uint32_t read_le32(const uint8_t *p) {
    return (uint32_t)p[0] | ((uint32_t)p[1] << 8) |
           ((uint32_t)p[2] << 16) | ((uint32_t)p[3] << 24);
}

static uint64_t read_le64(const uint8_t *p) {
    uint64_t value = 0;
    for (size_t i = 0; i < 8; ++i) value |= (uint64_t)p[i] << (i * 8U);
    return value;
}

int orbi_aarch64_elf64_validate(const void *image, uint64_t image_bytes,
                                orbi_aarch64_elf64_info *info) {
    const uint8_t *bytes = (const uint8_t *)image;
    load_range ranges[ORBI_AARCH64_ELF_MAX_SEGMENTS];
    uint16_t segment_count = 0;
    uint16_t program_count, section_count;
    uint64_t entry, program_offset, section_offset;
    uint64_t minimum = UINT64_MAX, maximum = 0;
    unsigned entry_executable = 0;

    if (!bytes || !info || image_bytes < ELF_HEADER_BYTES ||
        image_bytes > ORBI_AARCH64_ELF_MAX_IMAGE_BYTES) return 0;
    if (bytes[0] != 0x7f || bytes[1] != 'E' || bytes[2] != 'L' ||
        bytes[3] != 'F' || bytes[4] != 2 || bytes[5] != 1 ||
        bytes[6] != 1 || read_le16(bytes + 16) != ELF_ET_EXEC ||
        read_le16(bytes + 18) != ELF_EM_AARCH64 ||
        read_le32(bytes + 20) != 1 ||
        read_le16(bytes + 52) != ELF_HEADER_BYTES ||
        read_le16(bytes + 54) != ELF_PROGRAM_HEADER_BYTES) return 0;

    entry = read_le64(bytes + 24);
    program_offset = read_le64(bytes + 32);
    section_offset = read_le64(bytes + 40);
    program_count = read_le16(bytes + 56);
    section_count = read_le16(bytes + 60);
    if (program_count == 0 || program_count > 64 ||
        program_offset < ELF_HEADER_BYTES || program_offset > image_bytes ||
        (uint64_t)program_count > (image_bytes - program_offset) /
                                      ELF_PROGRAM_HEADER_BYTES) return 0;

    if (section_count != 0) {
        if (read_le16(bytes + 58) != ELF_SECTION_HEADER_BYTES ||
            section_offset < ELF_HEADER_BYTES || section_offset > image_bytes ||
            section_count > 4096 ||
            (uint64_t)section_count > (image_bytes - section_offset) /
                                          ELF_SECTION_HEADER_BYTES) return 0;
        for (uint16_t i = 0; i < section_count; ++i) {
            const uint8_t *section = bytes + section_offset +
                                     (uint64_t)i * ELF_SECTION_HEADER_BYTES;
            uint32_t type = read_le32(section + 4);
            uint64_t offset = read_le64(section + 24);
            uint64_t size = read_le64(section + 32);
            if (type == ELF_SHT_RELA || type == ELF_SHT_DYNAMIC ||
                type == ELF_SHT_REL) return 0;
            if (type != 8U && (offset > image_bytes || size > image_bytes - offset))
                return 0;
        }
    } else if (section_offset != 0 || read_le16(bytes + 58) != 0) {
        return 0;
    }

    for (uint16_t i = 0; i < program_count; ++i) {
        const uint8_t *program = bytes + program_offset +
                                 (uint64_t)i * ELF_PROGRAM_HEADER_BYTES;
        uint32_t type = read_le32(program);
        uint32_t flags = read_le32(program + 4);
        uint64_t offset = read_le64(program + 8);
        uint64_t virtual_address = read_le64(program + 16);
        uint64_t physical_address = read_le64(program + 24);
        uint64_t file_bytes = read_le64(program + 32);
        uint64_t memory_bytes = read_le64(program + 40);
        uint64_t alignment = read_le64(program + 48);
        uint64_t end;

        if (type == ELF_PT_DYNAMIC || type == ELF_PT_INTERP) return 0;
        if (type != ELF_PT_LOAD) continue;
        if (segment_count == ORBI_AARCH64_ELF_MAX_SEGMENTS ||
            memory_bytes == 0 || file_bytes > memory_bytes ||
            offset > image_bytes || file_bytes > image_bytes - offset ||
            physical_address == 0 || (physical_address & 4095U) != 0 ||
            virtual_address != physical_address ||
            physical_address >= ORBI_AARCH64_ELF_MAX_PHYS ||
            memory_bytes > ORBI_AARCH64_ELF_MAX_PHYS - physical_address ||
            (flags & ELF_PF_R) == 0 ||
            (flags & (ELF_PF_W | ELF_PF_X)) == (ELF_PF_W | ELF_PF_X))
            return 0;
        if (alignment > 1 &&
            ((alignment & (alignment - 1U)) != 0 ||
             (virtual_address % alignment) != (offset % alignment))) return 0;
        end = physical_address + memory_bytes;
        ranges[segment_count].start = physical_address;
        ranges[segment_count].end = end;
        if (physical_address < minimum) minimum = physical_address;
        if (end > maximum) maximum = end;
        if ((flags & ELF_PF_X) != 0 &&
            entry >= physical_address && entry < end) ++entry_executable;
        ++segment_count;
    }

    if (segment_count == 0 || entry_executable != 1 || (entry & 3U) != 0)
        return 0;
    for (uint16_t i = 0; i < segment_count; ++i) {
        for (uint16_t j = (uint16_t)(i + 1); j < segment_count; ++j) {
            if (ranges[i].start < ranges[j].end &&
                ranges[j].start < ranges[i].end) return 0;
        }
    }
    info->entry = entry;
    info->minimum_address = minimum;
    info->maximum_address = maximum;
    info->segment_count = segment_count;
    return 1;
}

int orbi_aarch64_elf64_load(const void *image, uint64_t image_bytes,
                            const orbi_aarch64_elf64_info *info,
                            const orbi_aarch64_elf64_load_ops *ops) {
    const uint8_t *bytes = (const uint8_t *)image;
    orbi_aarch64_elf64_info verified;
    uint64_t allocated_base[ORBI_AARCH64_ELF_MAX_SEGMENTS];
    uint64_t allocated_bytes[ORBI_AARCH64_ELF_MAX_SEGMENTS];
    uint16_t allocated_count = 0;
    uint16_t program_count;
    uint64_t program_offset;

    if (!info || !ops || !ops->allocate_at || !ops->release ||
        !ops->copy_to_physical || !ops->zero_physical ||
        !orbi_aarch64_elf64_validate(image, image_bytes, &verified) ||
        info->entry != verified.entry ||
        info->minimum_address != verified.minimum_address ||
        info->maximum_address != verified.maximum_address ||
        info->segment_count != verified.segment_count) return 0;

    program_count = read_le16(bytes + 56);
    program_offset = read_le64(bytes + 32);
    for (uint16_t i = 0; i < program_count; ++i) {
        const uint8_t *program = bytes + program_offset +
                                 (uint64_t)i * ELF_PROGRAM_HEADER_BYTES;
        uint64_t base, file_bytes, memory_bytes, allocation_bytes;
        uint64_t offset;
        if (read_le32(program) != ELF_PT_LOAD) continue;
        offset = read_le64(program + 8);
        base = read_le64(program + 24);
        file_bytes = read_le64(program + 32);
        memory_bytes = read_le64(program + 40);
        if (memory_bytes > UINT64_MAX - 4095U) goto rollback;
        allocation_bytes = (memory_bytes + 4095U) & ~4095ULL;
        if (allocation_bytes == 0 ||
            base >= ORBI_AARCH64_ELF_MAX_PHYS ||
            allocation_bytes > ORBI_AARCH64_ELF_MAX_PHYS - base)
            goto rollback;
        if (!ops->allocate_at(ops->context, base, allocation_bytes))
            goto rollback;
        allocated_base[allocated_count] = base;
        allocated_bytes[allocated_count] = allocation_bytes;
        ++allocated_count;
        if (file_bytes != 0)
            ops->copy_to_physical(ops->context, base, bytes + offset, file_bytes);
        if (memory_bytes > file_bytes)
            ops->zero_physical(ops->context, base + file_bytes,
                               memory_bytes - file_bytes);
    }
    if (allocated_count != verified.segment_count) goto rollback;
    return 1;

rollback:
    while (allocated_count != 0) {
        --allocated_count;
        ops->release(ops->context, allocated_base[allocated_count],
                     allocated_bytes[allocated_count]);
    }
    return 0;
}
