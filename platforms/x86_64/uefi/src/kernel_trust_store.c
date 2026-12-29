#include "kernel_trust_store.h"
#include "sha256.h"
static uint16_t read_u16(const uint8_t *p) { return (uint16_t)p[0] | ((uint16_t)p[1] << 8); }
static uint32_t read_u32(const uint8_t *p) { return (uint32_t)p[0] | ((uint32_t)p[1] << 8) | ((uint32_t)p[2] << 16) | ((uint32_t)p[3] << 24); }
static uint64_t read_u64(const uint8_t *p) {
    uint64_t value = 0;
    for (size_t i = 0; i < 8; ++i) value |= (uint64_t)p[i] << (i * 8);
    return value;
}
static int is_zero(const uint8_t *p, size_t n) {
    uint8_t v = 0;
    for (size_t i = 0; i < n; ++i) v |= p[i];
    return v == 0;
}
int orbi_trust_store_policy_valid(uint8_t secure_boot, uint8_t setup_mode, uint8_t audit_mode, uint32_t attributes) {
    const uint32_t required = ORBI_EFI_VARIABLE_NON_VOLATILE |
        ORBI_EFI_VARIABLE_BOOTSERVICE_ACCESS | ORBI_EFI_VARIABLE_RUNTIME_ACCESS |
        ORBI_EFI_VARIABLE_TIME_BASED_AUTHENTICATED_WRITE_ACCESS;
    const uint32_t forbidden = ORBI_EFI_VARIABLE_AUTHENTICATED_WRITE_ACCESS |
        ORBI_EFI_VARIABLE_ENHANCED_AUTHENTICATED_ACCESS;
    return secure_boot == 1 && setup_mode == 0 && audit_mode == 0 &&
        (attributes & required) == required && (attributes & forbidden) == 0;
}
static int equal32(const uint8_t a[32], const uint8_t b[32]) {
    uint8_t diff = 0;
    for (size_t i = 0; i < 32; ++i) diff |= (uint8_t)(a[i] ^ b[i]);
    return diff == 0;
}
int orbi_trust_store_parse(const uint8_t *bytes, size_t length, ORBI_TRUST_STORE *out) {
    ORBI_TRUST_STORE parsed = {0};
    uint8_t digest[32];
    uint16_t keys, revoked;
    uint32_t declared;
    size_t expected;
    static const uint8_t magic[8] = {'O','R','B','I','T','K','S','1'};
    if (!bytes || !out || length < ORBI_TRUST_STORE_HEADER_BYTES || length > ORBI_TRUST_STORE_MAX_BYTES) return 0;
    for (size_t i = 0; i < 8; ++i) if (bytes[i] != magic[i]) return 0;
    if (read_u16(bytes + 8) != 1 || read_u16(bytes + 10) != ORBI_TRUST_STORE_HEADER_BYTES) return 0;
    declared = read_u32(bytes + 12);
    parsed.generation = read_u64(bytes + 16);
    keys = read_u16(bytes + 24);
    revoked = read_u16(bytes + 26);
    if (read_u32(bytes + 28) != 0 || parsed.generation == 0 || keys == 0 ||
        keys > ORBI_TRUST_STORE_MAX_KEYS || revoked > ORBI_TRUST_STORE_MAX_REVOKED) return 0;
    expected = ORBI_TRUST_STORE_HEADER_BYTES + (size_t)keys * ORBI_TRUST_STORE_KEY_BYTES +
               (size_t)revoked * ORBI_TRUST_STORE_ID_BYTES;
    if (declared != length || expected != length) return 0;
    parsed.key_count = keys;
    parsed.revoked_count = revoked;
    for (size_t i = 0; i < keys; ++i) {
        const uint8_t *record = bytes + ORBI_TRUST_STORE_HEADER_BYTES + i * ORBI_TRUST_STORE_KEY_BYTES;
        ORBI_TRUST_KEY *key = &parsed.keys[i];
        for (size_t j = 0; j < 32; ++j) {
            key->key_id[j] = record[j];
            key->public_key[j] = record[32 + j];
        }
        if (is_zero(key->key_id, 32) || is_zero(key->public_key, 32)) return 0;
        orbi_sha256(key->public_key, 32, digest);
        if (!equal32(key->key_id, digest)) return 0;
        for (size_t j = 0; j < i; ++j) if (equal32(key->key_id, parsed.keys[j].key_id)) return 0;
    }
    const uint8_t *revoked_bytes = bytes + ORBI_TRUST_STORE_HEADER_BYTES + (size_t)keys * ORBI_TRUST_STORE_KEY_BYTES;
    for (size_t i = 0; i < revoked; ++i) {
        const uint8_t *id = revoked_bytes + i * 32;
        if (is_zero(id, 32)) return 0;
        for (size_t j = 0; j < 32; ++j) parsed.revoked[i][j] = id[j];
        for (size_t j = 0; j < i; ++j) if (equal32(id, parsed.revoked[j])) return 0;
        for (size_t j = 0; j < keys; ++j) if (equal32(id, parsed.keys[j].key_id)) return 0;
    }
    *out = parsed;
    return 1;
}
int orbi_trust_store_lookup(const ORBI_TRUST_STORE *store, const uint8_t key_id[32], uint8_t public_key[32]) {
    size_t matches = 0, selected = 0;
    if (!store || !key_id || !public_key || is_zero(key_id, 32) ||
        store->key_count == 0 || store->key_count > ORBI_TRUST_STORE_MAX_KEYS ||
        store->revoked_count > ORBI_TRUST_STORE_MAX_REVOKED) return 0;
    for (size_t i = 0; i < store->revoked_count; ++i) if (equal32(store->revoked[i], key_id)) return 0;
    for (size_t i = 0; i < store->key_count; ++i) {
        if (equal32(store->keys[i].key_id, key_id)) { ++matches; selected = i; }
    }
    if (matches != 1) return 0;
    for (size_t i = 0; i < 32; ++i) public_key[i] = store->keys[selected].public_key[i];
    return 1;
}
