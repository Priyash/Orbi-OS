#include "tpm2_session.h"
#include "sha256.h"
#include "tpm2_crypto.h"

#define TPM_ST_NO_SESSIONS 0x8001U
#define TPM_RC_SUCCESS 0U
#define TPM_HT_HMAC_SESSION 0x02000000U

static uint16_t get_be16(const uint8_t *p) {
    return (uint16_t)(((uint16_t)p[0] << 8) | p[1]);
}
static uint32_t get_be32(const uint8_t *p) {
    return ((uint32_t)p[0] << 24) | ((uint32_t)p[1] << 16) |
           ((uint32_t)p[2] << 8) | p[3];
}
static void put_be32(uint8_t *p, uint32_t value) {
    p[0] = (uint8_t)(value >> 24);
    p[1] = (uint8_t)(value >> 16);
    p[2] = (uint8_t)(value >> 8);
    p[3] = (uint8_t)value;
}
static int all_zero(const uint8_t *p, size_t bytes) {
    uint8_t value = 0;
    for (size_t i = 0; i < bytes; ++i) value |= p[i];
    return value == 0;
}

int orbi_tpm2_cphash_sha256(uint32_t command_code, const uint8_t *name,
                            size_t name_bytes, const uint8_t *parameters,
                            size_t parameter_bytes, uint8_t digest[32]) {
    ORBI_SHA256_CTX ctx;
    uint8_t encoded[4];
    if (!name || name_bytes == 0 || name_bytes > ORBI_TPM2_SESSION_MAX_NAME_BYTES ||
        (!parameters && parameter_bytes) || parameter_bytes > ORBI_TPM2_SESSION_MAX_PARAMETERS ||
        !digest) return 0;
    put_be32(encoded, command_code);
    orbi_sha256_init(&ctx);
    orbi_sha256_update(&ctx, encoded, sizeof(encoded));
    orbi_sha256_update(&ctx, name, name_bytes);
    if (parameter_bytes) orbi_sha256_update(&ctx, parameters, parameter_bytes);
    orbi_sha256_final(&ctx, digest);
    orbi_tpm2_secure_zero(&ctx, sizeof(ctx));
    orbi_tpm2_secure_zero(encoded, sizeof(encoded));
    return 1;
}


int orbi_tpm2_cphash_sha256_two_names(uint32_t command_code,
                                      const uint8_t *name1, size_t name1_bytes,
                                      const uint8_t *name2, size_t name2_bytes,
                                      const uint8_t *parameters, size_t parameter_bytes,
                                      uint8_t digest[32]) {
    ORBI_SHA256_CTX ctx;
    uint8_t encoded[4];
    if (!name1 || !name2 || name1_bytes == 0 || name2_bytes == 0 ||
        name1_bytes > ORBI_TPM2_SESSION_MAX_NAME_BYTES ||
        name2_bytes > ORBI_TPM2_SESSION_MAX_NAME_BYTES ||
        (!parameters && parameter_bytes) ||
        parameter_bytes > ORBI_TPM2_SESSION_MAX_PARAMETERS || !digest) return 0;
    put_be32(encoded, command_code);
    orbi_sha256_init(&ctx);
    orbi_sha256_update(&ctx, encoded, sizeof(encoded));
    orbi_sha256_update(&ctx, name1, name1_bytes);
    orbi_sha256_update(&ctx, name2, name2_bytes);
    if (parameter_bytes) orbi_sha256_update(&ctx, parameters, parameter_bytes);
    orbi_sha256_final(&ctx, digest);
    orbi_tpm2_secure_zero(&ctx, sizeof(ctx));
    orbi_tpm2_secure_zero(encoded, sizeof(encoded));
    return 1;
}

int orbi_tpm2_rphash_sha256(uint32_t response_code, uint32_t command_code,
                            const uint8_t *parameters, size_t parameter_bytes,
                            uint8_t digest[32]) {
    ORBI_SHA256_CTX ctx;
    uint8_t encoded[8];
    if ((!parameters && parameter_bytes) || parameter_bytes > ORBI_TPM2_SESSION_MAX_PARAMETERS ||
        !digest) return 0;
    put_be32(encoded, response_code);
    put_be32(encoded + 4, command_code);
    orbi_sha256_init(&ctx);
    orbi_sha256_update(&ctx, encoded, sizeof(encoded));
    if (parameter_bytes) orbi_sha256_update(&ctx, parameters, parameter_bytes);
    orbi_sha256_final(&ctx, digest);
    orbi_tpm2_secure_zero(&ctx, sizeof(ctx));
    orbi_tpm2_secure_zero(encoded, sizeof(encoded));
    return 1;
}

int orbi_tpm2_session_parse_start_response(const uint8_t *response,
                                           size_t response_bytes,
                                           uint32_t *session_handle,
                                           uint8_t nonce_tpm[32]) {
    uint32_t handle;
    if (!response || !session_handle || !nonce_tpm || response_bytes != 48U ||
        get_be16(response) != TPM_ST_NO_SESSIONS ||
        get_be32(response + 2) != response_bytes ||
        get_be32(response + 6) != TPM_RC_SUCCESS) return 0;
    handle = get_be32(response + 10);
    if ((handle & 0xff000000U) != TPM_HT_HMAC_SESSION ||
        get_be16(response + 14) != ORBI_TPM2_SESSION_NONCE_BYTES ||
        all_zero(response + 16, ORBI_TPM2_SESSION_NONCE_BYTES)) return 0;
    *session_handle = handle;
    for (size_t i = 0; i < ORBI_TPM2_SESSION_NONCE_BYTES; ++i)
        nonce_tpm[i] = response[16 + i];
    return 1;
}

int orbi_tpm2_session_parse_response_auth(const uint8_t *response,
                                          size_t response_bytes,
                                          const uint8_t **parameters,
                                          size_t *parameter_bytes,
                                          uint8_t nonce_tpm[32],
                                          uint8_t *session_attributes,
                                          uint8_t response_hmac[32]) {
    size_t parameter_size, offset;
    if (!response || !parameters || !parameter_bytes || !nonce_tpm ||
        !session_attributes || !response_hmac || response_bytes < 83U ||
        response_bytes > ORBI_TPM2_SESSION_MAX_PARAMETERS + 83U ||
        get_be16(response) != 0x8002U ||
        get_be32(response + 2) != response_bytes ||
        get_be32(response + 6) != TPM_RC_SUCCESS) return 0;
    parameter_size = get_be32(response + 10);
    if (parameter_size > ORBI_TPM2_SESSION_MAX_PARAMETERS ||
        parameter_size > response_bytes - 14U) return 0;
    offset = 14U + parameter_size;
    if (response_bytes - offset != 69U ||
        get_be16(response + offset) != ORBI_TPM2_SESSION_NONCE_BYTES ||
        (response[offset + 34U] & 0x18U) != 0 ||
        get_be16(response + offset + 35U) != ORBI_TPM2_SESSION_DIGEST_BYTES ||
        all_zero(response + offset + 2U, ORBI_TPM2_SESSION_NONCE_BYTES) ||
        all_zero(response + offset + 37U, ORBI_TPM2_SESSION_DIGEST_BYTES))
        return 0;
    *parameters = response + 14U;
    *parameter_bytes = parameter_size;
    for (size_t i = 0; i < ORBI_TPM2_SESSION_NONCE_BYTES; ++i)
        nonce_tpm[i] = response[offset + 2U + i];
    *session_attributes = response[offset + 34U];
    for (size_t i = 0; i < ORBI_TPM2_SESSION_DIGEST_BYTES; ++i)
        response_hmac[i] = response[offset + 37U + i];
    return 1;
}

int orbi_tpm2_session_derive_key(const uint8_t *salt, size_t salt_bytes,
                                 const uint8_t nonce_tpm[32],
                                 const uint8_t nonce_caller[32],
                                 uint8_t session_key[32]) {
    int ok;
    if (!salt || salt_bytes == 0 || salt_bytes > ORBI_TPM2_SESSION_MAX_SALT_BYTES ||
        !nonce_tpm || !nonce_caller || !session_key) return 0;
    ok = orbi_tpm2_kdfa_sha256(salt, salt_bytes, "ATH",
                               nonce_tpm, ORBI_TPM2_SESSION_NONCE_BYTES,
                               nonce_caller, ORBI_TPM2_SESSION_NONCE_BYTES,
                               256U, session_key, 32U);
    if (!ok) orbi_tpm2_secure_zero(session_key, 32U);
    return ok;
}

int orbi_tpm2_session_hmac_sha256(const uint8_t session_key[32],
                                  const uint8_t *auth_value, size_t auth_bytes,
                                  const uint8_t parameter_hash[32],
                                  const uint8_t nonce_newer[32],
                                  const uint8_t nonce_older[32],
                                  uint8_t session_attributes,
                                  uint8_t hmac[32]) {
    uint8_t key[32 + ORBI_TPM2_SESSION_MAX_AUTH_BYTES];
    uint8_t transcript[32 + 32 + 32 + 1];
    size_t key_bytes;
    if (!session_key || (!auth_value && auth_bytes) || auth_bytes > ORBI_TPM2_SESSION_MAX_AUTH_BYTES ||
        !parameter_hash || !nonce_newer || !nonce_older || !hmac ||
        (session_attributes & 0x18U) != 0) return 0;
    for (size_t i = 0; i < 32; ++i) key[i] = session_key[i];
    for (size_t i = 0; i < auth_bytes; ++i) key[32 + i] = auth_value[i];
    key_bytes = 32 + auth_bytes;
    for (size_t i = 0; i < 32; ++i) {
        transcript[i] = parameter_hash[i];
        transcript[32 + i] = nonce_newer[i];
        transcript[64 + i] = nonce_older[i];
    }
    transcript[96] = session_attributes;
    orbi_tpm2_hmac_sha256(key, key_bytes, transcript, sizeof(transcript), hmac);
    orbi_tpm2_secure_zero(key, sizeof(key));
    orbi_tpm2_secure_zero(transcript, sizeof(transcript));
    return 1;
}

int orbi_tpm2_session_hmac_equal(const uint8_t a[32], const uint8_t b[32]) {
    uint8_t difference = 0;
    if (!a || !b) return 0;
    for (size_t i = 0; i < 32; ++i) difference |= (uint8_t)(a[i] ^ b[i]);
    return difference == 0;
}

int orbi_tpm2_session_verify_response(uint32_t response_code,
                                      uint32_t command_code,
                                      const uint8_t *parameters,
                                      size_t parameter_bytes,
                                      const uint8_t session_key[32],
                                      const uint8_t *auth_value,
                                      size_t auth_bytes,
                                      const uint8_t nonce_tpm[32],
                                      const uint8_t nonce_caller[32],
                                      uint8_t session_attributes,
                                      const uint8_t response_hmac[32]) {
    uint8_t parameter_hash[32] = {0};
    uint8_t expected_hmac[32] = {0};
    int valid = 0;
    if (!session_key || (!auth_value && auth_bytes) ||
        auth_bytes > ORBI_TPM2_SESSION_MAX_AUTH_BYTES || !nonce_tpm ||
        !nonce_caller || !response_hmac ||
        (session_attributes & 0x18U) != 0) goto cleanup;
    if (!orbi_tpm2_rphash_sha256(response_code, command_code, parameters,
                                 parameter_bytes, parameter_hash)) goto cleanup;
    if (!orbi_tpm2_session_hmac_sha256(session_key, auth_value, auth_bytes,
                                       parameter_hash, nonce_tpm, nonce_caller,
                                       session_attributes, expected_hmac)) goto cleanup;
    valid = orbi_tpm2_session_hmac_equal(expected_hmac, response_hmac);
cleanup:
    orbi_tpm2_secure_zero(parameter_hash, sizeof(parameter_hash));
    orbi_tpm2_secure_zero(expected_hmac, sizeof(expected_hmac));
    return valid;
}

int orbi_tpm2_session_build_command_auth(uint32_t session_handle,
                                         const uint8_t *name, size_t name_bytes,
                                         uint32_t command_code,
                                         const uint8_t *parameters, size_t parameter_bytes,
                                         const uint8_t session_key[32],
                                         const uint8_t *auth_value, size_t auth_bytes,
                                         const uint8_t nonce_caller[32],
                                         const uint8_t nonce_tpm[32],
                                         uint8_t session_attributes,
                                         uint8_t auth_area[ORBI_TPM2_SESSION_COMMAND_AUTH_BYTES]) {
    uint8_t cp_hash[32] = {0};
    uint8_t command_hmac[32] = {0};
    int ok = 0;
    if ((session_handle & 0xff000000U) != TPM_HT_HMAC_SESSION ||
        !session_key || !nonce_caller || !nonce_tpm || !auth_area ||
        (session_attributes & 0x18U) != 0) return 0;
    if (!orbi_tpm2_cphash_sha256(command_code, name, name_bytes,
                                 parameters, parameter_bytes, cp_hash)) goto cleanup;
    if (!orbi_tpm2_session_hmac_sha256(session_key, auth_value, auth_bytes,
                                       cp_hash, nonce_caller, nonce_tpm,
                                       session_attributes, command_hmac)) goto cleanup;
    put_be32(auth_area, session_handle);
    auth_area[4] = 0;
    auth_area[5] = ORBI_TPM2_SESSION_NONCE_BYTES;
    for (size_t i = 0; i < ORBI_TPM2_SESSION_NONCE_BYTES; ++i)
        auth_area[6 + i] = nonce_caller[i];
    auth_area[38] = session_attributes;
    auth_area[39] = 0;
    auth_area[40] = ORBI_TPM2_SESSION_DIGEST_BYTES;
    for (size_t i = 0; i < ORBI_TPM2_SESSION_DIGEST_BYTES; ++i)
        auth_area[41 + i] = command_hmac[i];
    ok = 1;
cleanup:
    orbi_tpm2_secure_zero(cp_hash, sizeof(cp_hash));
    orbi_tpm2_secure_zero(command_hmac, sizeof(command_hmac));
    if (!ok) orbi_tpm2_secure_zero(auth_area, ORBI_TPM2_SESSION_COMMAND_AUTH_BYTES);
    return ok;
}

int orbi_tpm2_session_build_command_auth_two_names(
    uint32_t session_handle,
    const uint8_t *name1, size_t name1_bytes,
    const uint8_t *name2, size_t name2_bytes,
    uint32_t command_code, const uint8_t *parameters, size_t parameter_bytes,
    const uint8_t session_key[32], const uint8_t *auth_value, size_t auth_bytes,
    const uint8_t nonce_caller[32], const uint8_t nonce_tpm[32],
    uint8_t session_attributes,
    uint8_t auth_area[ORBI_TPM2_SESSION_COMMAND_AUTH_BYTES]) {
    uint8_t cp_hash[32] = {0};
    uint8_t command_hmac[32] = {0};
    int ok = 0;
    if ((session_handle & 0xff000000U) != TPM_HT_HMAC_SESSION ||
        !session_key || !nonce_caller || !nonce_tpm || !auth_area ||
        (session_attributes & 0x18U) != 0) return 0;
    if (!orbi_tpm2_cphash_sha256_two_names(command_code, name1, name1_bytes,
                                           name2, name2_bytes, parameters,
                                           parameter_bytes, cp_hash)) goto cleanup;
    if (!orbi_tpm2_session_hmac_sha256(session_key, auth_value, auth_bytes,
                                       cp_hash, nonce_caller, nonce_tpm,
                                       session_attributes, command_hmac)) goto cleanup;
    put_be32(auth_area, session_handle);
    auth_area[4] = 0;
    auth_area[5] = ORBI_TPM2_SESSION_NONCE_BYTES;
    for (size_t i = 0; i < ORBI_TPM2_SESSION_NONCE_BYTES; ++i)
        auth_area[6 + i] = nonce_caller[i];
    auth_area[38] = session_attributes;
    auth_area[39] = 0;
    auth_area[40] = ORBI_TPM2_SESSION_DIGEST_BYTES;
    for (size_t i = 0; i < ORBI_TPM2_SESSION_DIGEST_BYTES; ++i)
        auth_area[41 + i] = command_hmac[i];
    ok = 1;
cleanup:
    orbi_tpm2_secure_zero(cp_hash, sizeof(cp_hash));
    orbi_tpm2_secure_zero(command_hmac, sizeof(command_hmac));
    if (!ok) orbi_tpm2_secure_zero(auth_area, ORBI_TPM2_SESSION_COMMAND_AUTH_BYTES);
    return ok;
}
