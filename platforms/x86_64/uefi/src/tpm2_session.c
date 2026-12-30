#include "tpm2_session.h"
#include "sha256.h"
#include "tpm2_crypto.h"

static void put_be32(uint8_t *p, uint32_t value) {
    p[0] = (uint8_t)(value >> 24);
    p[1] = (uint8_t)(value >> 16);
    p[2] = (uint8_t)(value >> 8);
    p[3] = (uint8_t)value;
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
