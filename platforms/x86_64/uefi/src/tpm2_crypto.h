#ifndef ORBI_TPM2_CRYPTO_H
#define ORBI_TPM2_CRYPTO_H
#include <stddef.h>
#include <stdint.h>
#define ORBI_TPM2_DIGEST_BYTES 32U
void orbi_tpm2_hmac_sha256(const uint8_t *key, size_t key_bytes,
                           const uint8_t *message, size_t message_bytes,
                           uint8_t digest[ORBI_TPM2_DIGEST_BYTES]);
/* TPM 2.0 KDFa: counter || label || NUL || contextU || contextV || bits. */
int orbi_tpm2_kdfa_sha256(const uint8_t *key, size_t key_bytes,
                          const char *label,
                          const uint8_t *context_u, size_t context_u_bytes,
                          const uint8_t *context_v, size_t context_v_bytes,
                          uint32_t output_bits, uint8_t *output, size_t output_capacity);
void orbi_tpm2_secure_zero(void *memory, size_t bytes);
#endif
