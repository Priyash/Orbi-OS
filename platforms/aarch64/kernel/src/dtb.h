#ifndef ORBI_AARCH64_DTB_H
#define ORBI_AARCH64_DTB_H
#include <stddef.h>
#include <stdint.h>
/* Validates the FDT v17 header and all top-level block bounds. */
int orbi_aarch64_dtb_header_valid(const void *blob, size_t available_bytes,
                                  uint32_t *total_bytes);
/* Validates the bounded FDT structure token stream and string references. */
int orbi_aarch64_dtb_structure_valid(const void *blob, size_t available_bytes);
#endif
