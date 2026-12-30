#include "tpm2_nv_counter.h"
#include "sha256.h"

#define TPM_ST_NO_SESSIONS 0x8001U
#define TPM_ST_SESSIONS 0x8002U
#define TPM_RS_PW 0x40000009U
#define TPM_ALG_SHA256 0x000bU
#define TPM_CC_NV_INCREMENT 0x00000134U
#define TPM_CC_NV_READ 0x0000014eU
#define TPM_CC_NV_READ_PUBLIC 0x00000169U
#define TPM_RC_RETRY 0x00000922U
#define TPM_NV_TYPE_MASK 0x000000f0U
#define TPM_NV_COUNTER 0x00000010U
#define TPM_NV_AUTHWRITE 0x00000004U
#define TPM_NV_AUTHREAD 0x00040000U
#define TPM_NV_NO_DA 0x02000000U
#define TPM_NV_WRITTEN 0x20000000U
#define TPM_RESPONSE_BYTES 128U

static uint16_t be16(const uint8_t *p) { return (uint16_t)(((uint16_t)p[0] << 8) | p[1]); }
static uint32_t be32(const uint8_t *p) {
    return ((uint32_t)p[0] << 24) | ((uint32_t)p[1] << 16) | ((uint32_t)p[2] << 8) | p[3];
}
static uint64_t be64(const uint8_t *p) {
    uint64_t value = 0;
    for (size_t i = 0; i < 8; ++i) value = (value << 8) | p[i];
    return value;
}
static void put16(uint8_t *p, uint16_t v) { p[0] = (uint8_t)(v >> 8); p[1] = (uint8_t)v; }
static void put32(uint8_t *p, uint32_t v) {
    p[0] = (uint8_t)(v >> 24); p[1] = (uint8_t)(v >> 16); p[2] = (uint8_t)(v >> 8); p[3] = (uint8_t)v;
}
static int equal32(const uint8_t a[32], const uint8_t b[32]) {
    uint8_t diff = 0;
    for (size_t i = 0; i < 32; ++i) diff |= (uint8_t)(a[i] ^ b[i]);
    return diff == 0;
}
static void secure_zero(uint8_t *p, size_t n) {
    volatile uint8_t *v = (volatile uint8_t *)p;
    while (n--) *v++ = 0;
}
static int all_zero(const uint8_t *p, size_t n) {
    uint8_t value = 0;
    for (size_t i = 0; i < n; ++i) value |= p[i];
    return value == 0;
}
static uint16_t le16(const uint8_t *p) { return (uint16_t)(p[0] | ((uint16_t)p[1] << 8)); }
static uint32_t le32(const uint8_t *p) {
    return (uint32_t)p[0] | ((uint32_t)p[1] << 8) | ((uint32_t)p[2] << 16) | ((uint32_t)p[3] << 24);
}
static uint64_t le64(const uint8_t *p) {
    uint64_t value = 0;
    for (size_t i = 0; i < 8; ++i) value |= (uint64_t)p[i] << (i * 8);
    return value;
}
int orbi_tpm2_counter_target(uint64_t baseline, uint64_t release_index, uint64_t *target) {
    if (!target || baseline == 0 || release_index > UINT64_MAX - baseline) return 0;
    *target = baseline + release_index;
    return 1;
}
int orbi_tpm2_counter_config_attributes_valid(uint32_t attributes) {
    return attributes == ORBI_TPM_COUNTER_CONFIG_ATTRIBUTES;
}
int orbi_tpm2_counter_config_parse(const uint8_t *bytes, size_t length, uint64_t *baseline,
                                   uint8_t auth_value[ORBI_TPM2_NV_AUTH_BYTES]) {
    static const uint8_t magic[8] = {'O','R','B','I','T','P','C','1'};
    uint64_t parsed_baseline;
    if (!bytes || !baseline || !auth_value || length != ORBI_TPM_COUNTER_CONFIG_BYTES) return 0;
    for (size_t i = 0; i < 8; ++i) if (bytes[i] != magic[i]) return 0;
    if (le16(bytes + 8) != 1 || le16(bytes + 10) != ORBI_TPM_COUNTER_CONFIG_HEADER_BYTES ||
        le32(bytes + 12) != ORBI_TPM_COUNTER_CONFIG_BYTES) return 0;
    parsed_baseline = le64(bytes + 16);
    if (parsed_baseline == 0 || all_zero(bytes + 24, ORBI_TPM2_NV_AUTH_BYTES)) return 0;
    for (size_t i = 0; i < ORBI_TPM2_NV_AUTH_BYTES; ++i) auth_value[i] = bytes[24 + i];
    *baseline = parsed_baseline;
    return 1;
}
static int submit_checked(ORBI_TPM2_SUBMIT submit, void *context, const uint8_t *command,
                          size_t command_bytes, uint8_t response[TPM_RESPONSE_BYTES],
                          size_t *response_bytes, uint16_t expected_tag) {
    if (!submit || !response_bytes) return 0;
    for (unsigned attempt = 0; attempt < 3; ++attempt) {
        for (size_t i = 0; i < TPM_RESPONSE_BYTES; ++i) response[i] = 0;
        *response_bytes = 0;
        if (!submit(context, command, command_bytes, response, TPM_RESPONSE_BYTES, response_bytes)) return 0;
        if (*response_bytes < 10 || *response_bytes > TPM_RESPONSE_BYTES ||
            be32(response + 2) != *response_bytes) return 0;
        if (be32(response + 6) == TPM_RC_RETRY) continue;
        if (be32(response + 6) != 0 || be16(response) != expected_tag) return 0;
        return 1;
    }
    return 0;
}
static int read_public(ORBI_TPM2_SUBMIT submit, void *context, uint32_t index) {
    uint8_t command[14] = {0}, response[TPM_RESPONSE_BYTES];
    size_t response_bytes = 0;
    uint16_t public_bytes, policy_bytes, name_bytes;
    uint8_t expected_name[32];
    uint32_t read_index, attributes;
    uint16_t name_alg, data_bytes;
    size_t offset;
    const uint32_t required = TPM_NV_COUNTER | TPM_NV_AUTHREAD | TPM_NV_AUTHWRITE | TPM_NV_NO_DA | TPM_NV_WRITTEN;
    const uint32_t allowed = required;
    put16(command, TPM_ST_NO_SESSIONS);
    put32(command + 2, sizeof(command));
    put32(command + 6, TPM_CC_NV_READ_PUBLIC);
    put32(command + 10, index);
    if (!submit_checked(submit, context, command, sizeof(command), response, &response_bytes, TPM_ST_NO_SESSIONS)) return 0;
    if (response_bytes < 62) return 0;
    public_bytes = be16(response + 10);
    if (public_bytes < 14 || 12U + public_bytes + 2U > response_bytes) return 0;
    offset = 12;
    read_index = be32(response + offset); offset += 4;
    name_alg = be16(response + offset); offset += 2;
    attributes = be32(response + offset); offset += 4;
    policy_bytes = be16(response + offset); offset += 2;
    if (policy_bytes > public_bytes - 14U) return 0;
    offset += policy_bytes;
    if (offset + 2U != 12U + public_bytes) return 0;
    data_bytes = be16(response + offset); offset += 2;
    if (read_index != index || name_alg != TPM_ALG_SHA256 || policy_bytes != 0 || data_bytes != 8) return 0;
    if ((attributes & required) != required || (attributes & TPM_NV_TYPE_MASK) != TPM_NV_COUNTER ||
        (attributes & ~allowed) != 0) return 0;
    name_bytes = be16(response + offset);
    if (name_bytes != 34 || offset + 2U + name_bytes != response_bytes ||
        be16(response + offset + 2U) != TPM_ALG_SHA256) return 0;
    orbi_sha256(response + 12, public_bytes, expected_name);
    return equal32(expected_name, response + offset + 4U);
}
static int auth_area_valid(const uint8_t *command, size_t command_bytes, size_t auth_offset,
                           uint32_t index, const uint8_t auth_value[ORBI_TPM2_NV_AUTH_BYTES]) {
    if (command_bytes < auth_offset + 41U || be32(command + 10) != index ||
        be32(command + 14) != index || be32(command + 18) != 41U ||
        be32(command + 22) != TPM_RS_PW || be16(command + 26) != 0 ||
        command[28] != 0 || be16(command + 29) != ORBI_TPM2_NV_AUTH_BYTES) return 0;
    for (size_t i = 0; i < ORBI_TPM2_NV_AUTH_BYTES; ++i)
        if (command[31 + i] != auth_value[i]) return 0;
    return 1;
}
static int nv_read(ORBI_TPM2_SUBMIT submit, void *context, uint32_t index,
                   const uint8_t auth_value[ORBI_TPM2_NV_AUTH_BYTES], uint64_t *value) {
    uint8_t command[67] = {0}, response[TPM_RESPONSE_BYTES];
    size_t response_bytes = 0;
    put16(command, TPM_ST_SESSIONS); put32(command + 2, sizeof(command));
    put32(command + 6, TPM_CC_NV_READ); put32(command + 10, index); put32(command + 14, index);
    put32(command + 18, 41); put32(command + 22, TPM_RS_PW); put16(command + 26, 0);
    command[28] = 0; put16(command + 29, ORBI_TPM2_NV_AUTH_BYTES);
    for (size_t i = 0; i < ORBI_TPM2_NV_AUTH_BYTES; ++i) command[31 + i] = auth_value[i];
    put16(command + 63, 8); put16(command + 65, 0);
    int command_ok = auth_area_valid(command, sizeof(command), 22, index, auth_value) &&
        submit_checked(submit, context, command, sizeof(command), response, &response_bytes, TPM_ST_SESSIONS);
    secure_zero(command, sizeof(command));
    if (!command_ok) return 0;
    if (response_bytes != 29 || be32(response + 10) != 10 || be16(response + 14) != 8 ||
        be16(response + 24) != 0 || response[26] != 0 || be16(response + 27) != 0) return 0;
    *value = be64(response + 16);
    return 1;
}
static int nv_increment(ORBI_TPM2_SUBMIT submit, void *context, uint32_t index,
                        const uint8_t auth_value[ORBI_TPM2_NV_AUTH_BYTES]) {
    uint8_t command[63] = {0}, response[TPM_RESPONSE_BYTES];
    size_t response_bytes = 0;
    put16(command, TPM_ST_SESSIONS); put32(command + 2, sizeof(command));
    put32(command + 6, TPM_CC_NV_INCREMENT); put32(command + 10, index); put32(command + 14, index);
    put32(command + 18, 41); put32(command + 22, TPM_RS_PW); put16(command + 26, 0);
    command[28] = 0; put16(command + 29, ORBI_TPM2_NV_AUTH_BYTES);
    for (size_t i = 0; i < ORBI_TPM2_NV_AUTH_BYTES; ++i) command[31 + i] = auth_value[i];
    int command_ok = auth_area_valid(command, sizeof(command), 22, index, auth_value) &&
        submit_checked(submit, context, command, sizeof(command), response, &response_bytes, TPM_ST_SESSIONS);
    secure_zero(command, sizeof(command));
    if (!command_ok) return 0;
    return response_bytes == 19 && be32(response + 10) == 0 &&
        be16(response + 14) == 0 && response[16] == 0 && be16(response + 17) == 0;
}
int orbi_tpm2_nv_counter_advance(ORBI_TPM2_SUBMIT submit, void *context, uint32_t nv_index,
                                 const uint8_t auth_value[ORBI_TPM2_NV_AUTH_BYTES],
                                 uint64_t requested_epoch, uint64_t *verified_epoch) {
    uint64_t current = 0, after = 0;
    if (!submit || !auth_value || !verified_epoch || nv_index != ORBI_TPM2_NV_INDEX ||
        all_zero(auth_value, ORBI_TPM2_NV_AUTH_BYTES)) return 0;
    if (!read_public(submit, context, nv_index) || !nv_read(submit, context, nv_index, auth_value, &current)) return 0;
    if (requested_epoch < current) return 0;
    if (requested_epoch == current) { *verified_epoch = current; return 1; }
    if (current == UINT64_MAX || requested_epoch != current + 1U) return 0;
    if (!nv_increment(submit, context, nv_index, auth_value) ||
        !nv_read(submit, context, nv_index, auth_value, &after) || after != requested_epoch) return 0;
    *verified_epoch = after;
    return 1;
}
