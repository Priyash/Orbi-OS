#include "../src/kernel_image.h"
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#define TEST_PHYS_BASE 0x40080000ULL
typedef struct { uint8_t memory[8192]; unsigned alloc_calls; unsigned release_calls; unsigned fail_on; } test_memory;
static int allocate_at(void *context, uint64_t base, uint64_t bytes) {
    test_memory *m = (test_memory *)context;
    ++m->alloc_calls;
    if (m->fail_on == m->alloc_calls || base < TEST_PHYS_BASE ||
        base - TEST_PHYS_BASE > sizeof(m->memory) ||
        bytes > sizeof(m->memory) - (size_t)(base - TEST_PHYS_BASE)) { fprintf(stderr, "AArch64 ELF test failed at case 0\n"); return 0; }
    { fprintf(stderr, "AArch64 ELF test failed at case 1\n"); return 1; }
}
static void release_at(void *context, uint64_t base, uint64_t bytes) {
    test_memory *m = (test_memory *)context;
    (void)base; (void)bytes; ++m->release_calls;
}
static void copy_to_physical(void *context, uint64_t destination, const void *source, uint64_t bytes) {
    test_memory *m = (test_memory *)context;
    memcpy(m->memory + (size_t)(destination - TEST_PHYS_BASE), source, (size_t)bytes);
}
static void zero_physical(void *context, uint64_t destination, uint64_t bytes) {
    test_memory *m = (test_memory *)context;
    memset(m->memory + (size_t)(destination - TEST_PHYS_BASE), 0, (size_t)bytes);
}
static uint8_t image[256];

static void put16(size_t offset, uint16_t value) {
    image[offset] = (uint8_t)value;
    image[offset + 1] = (uint8_t)(value >> 8);
}
static void put32(size_t offset, uint32_t value) {
    for (size_t i = 0; i < 4; ++i) image[offset + i] = (uint8_t)(value >> (8U * i));
}
static void put64(size_t offset, uint64_t value) {
    for (size_t i = 0; i < 8; ++i) image[offset + i] = (uint8_t)(value >> (8U * i));
}
static void valid_image(void) {
    memset(image, 0, sizeof(image));
    image[0] = 0x7f; image[1] = 'E'; image[2] = 'L'; image[3] = 'F';
    image[4] = 2; image[5] = 1; image[6] = 1;
    put16(16, 2); put16(18, 183); put32(20, 1);
    put64(24, 0x40080000ULL); put64(32, 64);
    put16(52, 64); put16(54, 56); put16(56, 1);
    put32(64, 1); put32(68, 5);
    put64(72, 120); put64(80, 0x40080000ULL);
    put64(88, 0x40080000ULL); put64(96, 4); put64(104, 8);
    put64(112, 4096);
    image[120] = 0xaa; image[121] = 0xbb; image[122] = 0xcc; image[123] = 0xdd;
}

static void two_segment_image(void) {
    valid_image();
    put16(56, 2);
    put64(72, 176);
    put32(120, 1); put32(124, 5); put64(128, 180);
    put64(136, 0x40081000ULL); put64(144, 0x40081000ULL);
    put64(152, 4); put64(160, 4); put64(168, 4096);
    image[176] = 0x11; image[177] = 0x22; image[178] = 0x33; image[179] = 0x44;
    image[180] = 0x55; image[181] = 0x66; image[182] = 0x77; image[183] = 0x88;
}

int main(void) {
    orbi_aarch64_elf64_info info;
    valid_image();
    if (!orbi_aarch64_elf64_validate(image, sizeof(image), &info) ||
        info.entry != 0x40080000ULL || info.minimum_address != 0x40080000ULL ||
        info.maximum_address != 0x40080008ULL || info.segment_count != 1) { fprintf(stderr, "AArch64 ELF test failed at case 1\n"); return 1; }

    image[18] = 0x3e;
    if (orbi_aarch64_elf64_validate(image, sizeof(image), &info)) { fprintf(stderr, "AArch64 ELF test failed at case 2\n"); return 2; }
    valid_image(); image[5] = 2;
    if (orbi_aarch64_elf64_validate(image, sizeof(image), &info)) { fprintf(stderr, "AArch64 ELF test failed at case 3\n"); return 3; }
    valid_image(); put16(16, 3);
    if (orbi_aarch64_elf64_validate(image, sizeof(image), &info)) { fprintf(stderr, "AArch64 ELF test failed at case 4\n"); return 4; }
    valid_image(); put64(104, 3);
    if (orbi_aarch64_elf64_validate(image, sizeof(image), &info)) { fprintf(stderr, "AArch64 ELF test failed at case 5\n"); return 5; }
    valid_image(); put32(68, 7);
    if (orbi_aarch64_elf64_validate(image, sizeof(image), &info)) { fprintf(stderr, "AArch64 ELF test failed at case 6\n"); return 6; }
    valid_image(); put64(96, 9);
    if (orbi_aarch64_elf64_validate(image, sizeof(image), &info)) { fprintf(stderr, "AArch64 ELF test failed at case 7\n"); return 7; }
    valid_image(); put64(72, 253); put64(96, 4);
    if (orbi_aarch64_elf64_validate(image, sizeof(image), &info)) { fprintf(stderr, "AArch64 ELF test failed at case 8\n"); return 8; }
    valid_image(); put64(112, 3);
    if (orbi_aarch64_elf64_validate(image, sizeof(image), &info)) { fprintf(stderr, "AArch64 ELF test failed at case 9\n"); return 9; }
    valid_image(); put64(24, 0x40081000ULL);
    if (orbi_aarch64_elf64_validate(image, sizeof(image), &info)) { fprintf(stderr, "AArch64 ELF test failed at case 10\n"); return 10; }
    valid_image(); put64(88, 0x00010000ULL);
    if (orbi_aarch64_elf64_validate(image, sizeof(image), &info)) { fprintf(stderr, "AArch64 ELF test failed at case 11\n"); return 11; }
    valid_image(); put16(56, 65);
    if (orbi_aarch64_elf64_validate(image, sizeof(image), &info)) { fprintf(stderr, "AArch64 ELF test failed at case 12\n"); return 12; }
    valid_image(); put64(32, 240);
    if (orbi_aarch64_elf64_validate(image, sizeof(image), &info)) { fprintf(stderr, "AArch64 ELF test failed at case 13\n"); return 13; }
    valid_image(); put16(56, 2); put64(104, 0x2000); put64(72, 176);
    put32(120, 1); put32(124, 5); put64(128, 180);
    put64(136, 0x40081000ULL); put64(144, 0x40081000ULL);
    put64(152, 4); put64(160, 4); put64(168, 4096);
    if (orbi_aarch64_elf64_validate(image, sizeof(image), &info)) { fprintf(stderr, "AArch64 ELF test failed at case 14\n"); return 14; }
    valid_image(); put16(60, 1); put16(58, 64); put64(40, 128); put32(132, 4);
    if (orbi_aarch64_elf64_validate(image, sizeof(image), &info)) { fprintf(stderr, "AArch64 ELF test failed at case 15\n"); return 15; }
    valid_image(); put32(64, 2);
    if (orbi_aarch64_elf64_validate(image, sizeof(image), &info)) { fprintf(stderr, "AArch64 ELF test failed at case 16\n"); return 16; }
    valid_image(); put32(64, 3);
    if (orbi_aarch64_elf64_validate(image, sizeof(image), &info)) { fprintf(stderr, "AArch64 ELF test failed at case 17\n"); return 17; }
    if (orbi_aarch64_elf64_validate(NULL, sizeof(image), &info)) { fprintf(stderr, "AArch64 ELF test failed at case 18\n"); return 18; }
    if (orbi_aarch64_elf64_validate(image, 63, &info)) { fprintf(stderr, "AArch64 ELF test failed at case 19\n"); return 19; }
    if (orbi_aarch64_elf64_validate(image, ORBI_AARCH64_ELF_MAX_IMAGE_BYTES + 1, &info)) { fprintf(stderr, "AArch64 ELF test failed at case 20\n"); return 20; }

    {
        test_memory memory = {{0}, 0, 0, 0};
        orbi_aarch64_elf64_load_ops ops = {
            &memory, allocate_at, release_at, copy_to_physical, zero_physical
        };
        valid_image();
        if (!orbi_aarch64_elf64_validate(image, sizeof(image), &info) ||
            !orbi_aarch64_elf64_load(image, sizeof(image), &info, &ops)) { fprintf(stderr, "AArch64 ELF test failed at case 21\n"); return 21; }
        if (memory.alloc_calls != 1 || memory.release_calls != 0 ||
            memory.memory[0] != 0xaa || memory.memory[1] != 0xbb ||
            memory.memory[2] != 0xcc || memory.memory[3] != 0xdd ||
            memory.memory[4] != 0 || memory.memory[7] != 0) { fprintf(stderr, "AArch64 ELF test failed at case 22\n"); return 22; }
    }
    {
        test_memory memory = {{0}, 0, 0, 1};
        orbi_aarch64_elf64_load_ops ops = {
            &memory, allocate_at, release_at, copy_to_physical, zero_physical
        };
        valid_image();
        if (!orbi_aarch64_elf64_validate(image, sizeof(image), &info) ||
            orbi_aarch64_elf64_load(image, sizeof(image), &info, &ops) ||
            memory.alloc_calls != 1 || memory.release_calls != 0) { fprintf(stderr, "AArch64 ELF test failed at case 23\n"); return 23; }
    }
    {
        test_memory memory = {{0}, 0, 0, 2};
        orbi_aarch64_elf64_load_ops ops = {
            &memory, allocate_at, release_at, copy_to_physical, zero_physical
        };
        two_segment_image();
        if (!orbi_aarch64_elf64_validate(image, sizeof(image), &info) ||
            orbi_aarch64_elf64_load(image, sizeof(image), &info, &ops) ||
            memory.alloc_calls != 2 || memory.release_calls != 1) { fprintf(stderr, "AArch64 ELF test failed at case 24\n"); return 24; }
    }
    {
        test_memory memory = {{0}, 0, 0, 0};
        orbi_aarch64_elf64_load_ops ops = {
            &memory, allocate_at, release_at, copy_to_physical, zero_physical
        };
        two_segment_image();
        if (!orbi_aarch64_elf64_validate(image, sizeof(image), &info) ||
            !orbi_aarch64_elf64_load(image, sizeof(image), &info, &ops) ||
            memory.alloc_calls != 2 || memory.release_calls != 0 ||
            memory.memory[0] != 0x11 || memory.memory[4096] != 0x55) { fprintf(stderr, "AArch64 ELF test failed at case 25\n"); return 25; }
    }

    puts("AArch64 ELF64 validation, PT_LOAD loading, rollback and adversarial tests: PASS");
    { fprintf(stderr, "AArch64 ELF test failed at case 0\n"); return 0; }
}
