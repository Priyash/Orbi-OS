#ifndef ORBI_KERNEL_TRUST_STORE_H
#define ORBI_KERNEL_TRUST_STORE_H
#include <stddef.h>
#include <stdint.h>
#define ORBI_TRUST_STORE_HEADER_BYTES 32U
#define ORBI_TRUST_STORE_KEY_BYTES 64U
#define ORBI_TRUST_STORE_ID_BYTES 32U
#define ORBI_TRUST_STORE_MAX_KEYS 16U
#define ORBI_TRUST_STORE_MAX_REVOKED 32U
#define ORBI_TRUST_STORE_MAX_BYTES (ORBI_TRUST_STORE_HEADER_BYTES + ORBI_TRUST_STORE_MAX_KEYS * ORBI_TRUST_STORE_KEY_BYTES + ORBI_TRUST_STORE_MAX_REVOKED * ORBI_TRUST_STORE_ID_BYTES)
typedef struct {
    uint8_t key_id[32];
    uint8_t public_key[32];
} ORBI_TRUST_KEY;
typedef struct {
    uint64_t generation;
    uint16_t key_count;
    uint16_t revoked_count;
    ORBI_TRUST_KEY keys[ORBI_TRUST_STORE_MAX_KEYS];
    uint8_t revoked[ORBI_TRUST_STORE_MAX_REVOKED][32];
} ORBI_TRUST_STORE;
int orbi_trust_store_parse(const uint8_t *bytes, size_t length, ORBI_TRUST_STORE *out);
int orbi_trust_store_lookup(const ORBI_TRUST_STORE *store, const uint8_t key_id[32], uint8_t public_key[32]);
#endif
