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
#define ORBI_EFI_VARIABLE_NON_VOLATILE 0x00000001U
#define ORBI_EFI_VARIABLE_BOOTSERVICE_ACCESS 0x00000002U
#define ORBI_EFI_VARIABLE_RUNTIME_ACCESS 0x00000004U
#define ORBI_EFI_VARIABLE_AUTHENTICATED_WRITE_ACCESS 0x00000010U
#define ORBI_EFI_VARIABLE_TIME_BASED_AUTHENTICATED_WRITE_ACCESS 0x00000020U
#define ORBI_EFI_VARIABLE_ENHANCED_AUTHENTICATED_ACCESS 0x00000080U
int orbi_trust_store_policy_valid(uint8_t secure_boot, uint8_t setup_mode, uint8_t audit_mode, uint32_t attributes);
int orbi_trust_store_parse(const uint8_t *bytes, size_t length, ORBI_TRUST_STORE *out);
int orbi_trust_store_lookup(const ORBI_TRUST_STORE *store, const uint8_t key_id[32], uint8_t public_key[32]);
#endif
