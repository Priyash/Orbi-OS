#ifndef ORBI_KERNEL_IMAGE_H
#define ORBI_KERNEL_IMAGE_H
#include <stdint.h>
#define ORBI_ELF64_MAX_SEGMENTS 16U
#define ORBI_ELF64_MAX_IMAGE_BYTES (512ULL * 1024ULL * 1024ULL)
typedef struct { uint64_t entry, minimum_address, maximum_address; uint16_t segment_count; } ORBI_ELF64_INFO;
/* Structural validation only; this function does not authenticate the image. */
int orbi_elf64_validate(const void *image, uint64_t image_size, ORBI_ELF64_INFO *info);
#endif
