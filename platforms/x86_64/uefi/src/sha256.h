#ifndef ORBI_SHA256_H
#define ORBI_SHA256_H
#include <stddef.h>
#include <stdint.h>
typedef struct { uint32_t state[8]; uint64_t bit_count; uint8_t block[64]; size_t used; } ORBI_SHA256_CTX;
void orbi_sha256_init(ORBI_SHA256_CTX *ctx);
void orbi_sha256_update(ORBI_SHA256_CTX *ctx, const void *data, size_t length);
void orbi_sha256_final(ORBI_SHA256_CTX *ctx, uint8_t digest[32]);
void orbi_sha256(const void *data, size_t length, uint8_t digest[32]);
#endif
