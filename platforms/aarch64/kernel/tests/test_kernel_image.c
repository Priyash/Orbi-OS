#include "../src/kernel_image.h"
#include <stdint.h>
#include <stdio.h>
#include <string.h>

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

int main(void) {
    orbi_aarch64_elf64_info info;
    valid_image();
    if (!orbi_aarch64_elf64_validate(image, sizeof(image), &info) ||
        info.entry != 0x40080000ULL || info.minimum_address != 0x40080000ULL ||
        info.maximum_address != 0x40080008ULL || info.segment_count != 1) return 1;

    image[18] = 0x3e;
    if (orbi_aarch64_elf64_validate(image, sizeof(image), &info)) return 2;
    valid_image(); image[5] = 2;
    if (orbi_aarch64_elf64_validate(image, sizeof(image), &info)) return 3;
    valid_image(); put16(16, 3);
    if (orbi_aarch64_elf64_validate(image, sizeof(image), &info)) return 4;
    valid_image(); put64(104, 3);
    if (orbi_aarch64_elf64_validate(image, sizeof(image), &info)) return 5;
    valid_image(); put32(68, 7);
    if (orbi_aarch64_elf64_validate(image, sizeof(image), &info)) return 6;
    valid_image(); put64(96, 9);
    if (orbi_aarch64_elf64_validate(image, sizeof(image), &info)) return 7;
    valid_image(); put64(72, 253); put64(96, 4);
    if (orbi_aarch64_elf64_validate(image, sizeof(image), &info)) return 8;
    valid_image(); put64(112, 3);
    if (orbi_aarch64_elf64_validate(image, sizeof(image), &info)) return 9;
    valid_image(); put64(24, 0x40081000ULL);
    if (orbi_aarch64_elf64_validate(image, sizeof(image), &info)) return 10;
    valid_image(); put64(88, 0x00010000ULL);
    if (orbi_aarch64_elf64_validate(image, sizeof(image), &info)) return 11;
    valid_image(); put16(56, 2);
    if (orbi_aarch64_elf64_validate(image, sizeof(image), &info)) return 12;
    valid_image(); put64(32, 240);
    if (orbi_aarch64_elf64_validate(image, sizeof(image), &info)) return 13;
    valid_image(); put16(56, 2); put64(104, 0x2000); put64(72, 176);
    put32(120, 1); put32(124, 5); put64(128, 180);
    put64(136, 0x40081000ULL); put64(144, 0x40081000ULL);
    put64(152, 4); put64(160, 4); put64(168, 4096);
    if (orbi_aarch64_elf64_validate(image, sizeof(image), &info)) return 14;
    valid_image(); put16(60, 1); put16(58, 64); put64(40, 128); put32(132, 4);
    if (orbi_aarch64_elf64_validate(image, sizeof(image), &info)) return 15;
    valid_image(); put32(64, 2);
    if (orbi_aarch64_elf64_validate(image, sizeof(image), &info)) return 16;
    valid_image(); put32(64, 3);
    if (orbi_aarch64_elf64_validate(image, sizeof(image), &info)) return 17;
    if (orbi_aarch64_elf64_validate(NULL, sizeof(image), &info)) return 18;
    if (orbi_aarch64_elf64_validate(image, 63, &info)) return 19;
    if (orbi_aarch64_elf64_validate(image, ORBI_AARCH64_ELF_MAX_IMAGE_BYTES + 1, &info)) return 20;

    puts("AArch64 ELF64 image validation and adversarial rejection tests: PASS");
    return 0;
}
