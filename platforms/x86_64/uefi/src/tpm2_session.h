#ifndef ORBI_TPM2_SESSION_H
#define ORBI_TPM2_SESSION_H
#include <stddef.h>
#include <stdint.h>

#define ORBI_TPM2_SESSION_NONCE_BYTES 32U
#define ORBI_TPM2_SESSION_DIGEST_BYTES 32U
#define ORBI_TPM2_SESSION_MAX_NAME_BYTES 68U
#define ORBI_TPM2_SESSION_MAX_PARAMETERS 1024U
#define ORBI_TPM2_SESSION_MAX_AUTH_BYTES 32U
#define ORBI_TPM2_SESSION_MAX_SALT_BYTES 64U
#define ORBI_TPM2_SESSION_COMMAND_AUTH_BYTES 73U

/* TPM 2.0 cpHash/rpHash for SHA-256 sessions. Names are the complete TPM2B_NAME
 * payload (without its two-byte size prefix); parameters likewise exclude
 * enclosing TPM2B size fields and contain the exact marshalled command/response
 * parameter area specified by the command definition.
 */
/* NV commands have two authorization handles. TPM cpHash includes the
 * Name of every command handle in wire order, including repeated Names. */
int orbi_tpm2_cphash_sha256_two_names(uint32_t command_code,
                                      const uint8_t *name1, size_t name1_bytes,
                                      const uint8_t *name2, size_t name2_bytes,
                                      const uint8_t *parameters, size_t parameter_bytes,
                                      uint8_t digest[32]);
int orbi_tpm2_session_build_command_auth_two_names(
    uint32_t session_handle,
    const uint8_t *name1, size_t name1_bytes,
    const uint8_t *name2, size_t name2_bytes,
    uint32_t command_code, const uint8_t *parameters, size_t parameter_bytes,
    const uint8_t session_key[32], const uint8_t *auth_value, size_t auth_bytes,
    const uint8_t nonce_caller[32], const uint8_t nonce_tpm[32],
    uint8_t session_attributes,
    uint8_t auth_area[ORBI_TPM2_SESSION_COMMAND_AUTH_BYTES]);

int orbi_tpm2_cphash_sha256(uint32_t command_code, const uint8_t *name,
                            size_t name_bytes, const uint8_t *parameters,
                            size_t parameter_bytes, uint8_t digest[32]);
int orbi_tpm2_rphash_sha256(uint32_t response_code, uint32_t command_code,
                            const uint8_t *parameters, size_t parameter_bytes,
                            uint8_t digest[32]);

/* Parse a successful, no-session StartAuthSession response. This implementation
 * deliberately requires a full SHA-256 nonce and a TPM HMAC-session handle.
 */
int orbi_tpm2_session_parse_start_response(const uint8_t *response,
                                           size_t response_bytes,
                                           uint32_t *session_handle,
                                           uint8_t nonce_tpm[32]);

/* Parse the single-session authorization area of a successful TPM response.
 * Parameter bytes are borrowed from response; all other outputs are copied.
 */
int orbi_tpm2_session_parse_response_auth(const uint8_t *response,
                                          size_t response_bytes,
                                          const uint8_t **parameters,
                                          size_t *parameter_bytes,
                                          uint8_t nonce_tpm[32],
                                          uint8_t *session_attributes,
                                          uint8_t response_hmac[32]);

/* Derive sessionKey = KDFa(salt, "ATH", nonceTPM, nonceCaller, 256). The salt
 * must come from a provisioned TPM-protected salt/bind secret, not an ordinary
 * readable firmware variable.
 */
int orbi_tpm2_session_derive_key(const uint8_t *salt, size_t salt_bytes,
                                 const uint8_t nonce_tpm[32],
                                 const uint8_t nonce_caller[32],
                                 uint8_t session_key[32]);

/* HMAC key is session_key || auth_value. For command authorization, nonce_newer
 * is nonceCaller and nonce_older is the current nonceTPM. For response
 * authorization, nonce_newer is the returned nonceTPM and nonce_older is the
 * command's nonceCaller. The caller supplies the correct cpHash or rpHash.
 */
int orbi_tpm2_session_hmac_sha256(const uint8_t session_key[32],
                                  const uint8_t *auth_value, size_t auth_bytes,
                                  const uint8_t parameter_hash[32],
                                  const uint8_t nonce_newer[32],
                                  const uint8_t nonce_older[32],
                                  uint8_t session_attributes,
                                  uint8_t hmac[32]);
int orbi_tpm2_session_hmac_equal(const uint8_t a[32], const uint8_t b[32]);

/* Marshal a TPM2B_NONCE + attributes + TPM2B_HMAC command authorization
 * area for one HMAC session. auth_area is exactly 73 bytes. */
int orbi_tpm2_session_build_command_auth(uint32_t session_handle,
                                         const uint8_t *name, size_t name_bytes,
                                         uint32_t command_code,
                                         const uint8_t *parameters, size_t parameter_bytes,
                                         const uint8_t session_key[32],
                                         const uint8_t *auth_value, size_t auth_bytes,
                                         const uint8_t nonce_caller[32],
                                         const uint8_t nonce_tpm[32],
                                         uint8_t session_attributes,
                                         uint8_t auth_area[ORBI_TPM2_SESSION_COMMAND_AUTH_BYTES]);

/* Verify the response HMAC over rpHash and the TPM-defined nonce order before
 * response parameters are trusted. Returns false on any malformed input or
 * authentication mismatch. */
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
                                      const uint8_t response_hmac[32]);
#endif
