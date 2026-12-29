#include <assert.h>
#include <stdint.h>
#include <stddef.h>
#include <string.h>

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

extern int orbi_validate_handoff_memory_map(const orbi_handoff_v2 *, uint64_t);

static orbi_handoff_v2 handoff __attribute__((aligned(16)));
static efi_memory_descriptor descriptors[2] __attribute__((aligned(16)));
static uint8_t kernel_stack[16 * 4096] __attribute__((aligned(4096)));

static void prepare(void) {
    uintptr_t low, high, map_start, stack_start, handoff_start;
    memset(&handoff, 0, sizeof(handoff));
    memset(descriptors, 0, sizeof(descriptors));
    memcpy(handoff.magic, "ORBIHOF1", 8);
    handoff.version = 2;
    handoff.size = sizeof(handoff);
    handoff.architecture = 0x8664;
    handoff.map_key = 1;
    handoff.descriptor_version = 1;
    handoff.descriptor_size = sizeof(efi_memory_descriptor);
    handoff.kernel_base = 0x100000;
    handoff.kernel_size = 0x20000;
    handoff.kernel_entry = 0x101000;
    handoff.acpi_rsdp = 0x90000;
    handoff.region_count = 2;
    handoff.map_address = (uintptr_t)descriptors;
    handoff.map_bytes = sizeof(descriptors);
    handoff.stack_base = (uintptr_t)kernel_stack;
    handoff.stack_bytes = sizeof(kernel_stack);

    map_start = (uintptr_t)descriptors & ~(uintptr_t)4095;
    stack_start = (uintptr_t)kernel_stack & ~(uintptr_t)4095;
    handoff_start = (uintptr_t)&handoff & ~(uintptr_t)4095;
    low = map_start < stack_start ? map_start : stack_start;
    if (handoff_start < low) low = handoff_start;
    high = (uintptr_t)descriptors + sizeof(descriptors);
    if ((uintptr_t)kernel_stack + sizeof(kernel_stack) > high)
        high = (uintptr_t)kernel_stack + sizeof(kernel_stack);
    if ((uintptr_t)&handoff + sizeof(handoff) > high)
        high = (uintptr_t)&handoff + sizeof(handoff);
    high = (high + 4095) & ~(uintptr_t)4095;

    descriptors[0].type = 1; /* EFI_LOADER_CODE */
    descriptors[0].physical_start = 0x100000;
    descriptors[0].pages = 0x20;
    descriptors[1].type = 2; /* EFI_LOADER_DATA */
    descriptors[1].physical_start = low;
    descriptors[1].pages = (high - low) / 4096;
    assert(descriptors[1].pages != 0);
}

int main(void) {
    uint64_t rsp;
    prepare();
    rsp = handoff.stack_base + handoff.stack_bytes;
    assert((rsp & 15U) == 0);
    assert(orbi_validate_handoff_memory_map(&handoff, rsp) == 1);

    handoff.map_address = 0;
    assert(orbi_validate_handoff_memory_map(&handoff, rsp) == 0);
    prepare(); rsp = handoff.stack_base + handoff.stack_bytes;
    handoff.descriptor_size = 41;
    assert(orbi_validate_handoff_memory_map(&handoff, rsp) == 0);
    prepare(); rsp = handoff.stack_base + handoff.stack_bytes;
    handoff.map_bytes--;
    assert(orbi_validate_handoff_memory_map(&handoff, rsp) == 0);
    prepare(); rsp = handoff.stack_base + handoff.stack_bytes;
    handoff.region_count++;
    assert(orbi_validate_handoff_memory_map(&handoff, rsp) == 0);
    prepare(); rsp = handoff.stack_base + handoff.stack_bytes;
    handoff.stack_base += 4096;
    assert(orbi_validate_handoff_memory_map(&handoff, rsp) == 0);
    prepare(); rsp = handoff.stack_base + handoff.stack_bytes;
    handoff.kernel_entry = 0x120000;
    assert(orbi_validate_handoff_memory_map(&handoff, rsp) == 0);
    prepare(); rsp = handoff.stack_base + handoff.stack_bytes;
    descriptors[1].physical_start = 0x110000;
    descriptors[1].pages = 4;
    assert(orbi_validate_handoff_memory_map(&handoff, rsp) == 0);
    prepare(); rsp = handoff.stack_base + handoff.stack_bytes;
    descriptors[1].pages = UINT64_MAX;
    assert(orbi_validate_handoff_memory_map(&handoff, rsp) == 0);
    prepare(); rsp = handoff.stack_base + handoff.stack_bytes - 8;
    assert(orbi_validate_handoff_memory_map(&handoff, rsp) == 0);
    return 0;
}
