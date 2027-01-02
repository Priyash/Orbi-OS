#include "../src/tpm2_session.h"
#include <stdio.h>
#include <string.h>

static int hex_eq(const uint8_t *bytes, const char *hex, size_t length) {
    static const char digits[] = "0123456789abcdef";
    for (size_t i = 0; i < length; ++i)
        if (digits[bytes[i] >> 4] != hex[i * 2] || digits[bytes[i] & 15] != hex[i * 2 + 1]) return 0;
    return hex[length * 2] == '\0';
}
int main(void) {
    uint8_t name[34], parameters[4] = {0,0,0,0}, response_parameters[2] = {0,0};
    uint8_t session_key[32], auth[16], nonce_newer[32], nonce_older[32], cp[32], rp[32], mac[32], copy[32];
    uint8_t salt[32], response[48] = {0}, parsed_nonce[32], verified_mac[32], response_hash[32];
    uint8_t auth_response[85] = {0}, auth_nonce[32], auth_mac[32], auth_attributes = 0;
    uint8_t command_auth[ORBI_TPM2_SESSION_COMMAND_AUTH_BYTES] = {0};
    const uint8_t *auth_parameters = NULL;
    size_t auth_parameter_bytes = 0;
    uint32_t session_handle = 0;
    name[0] = 0; name[1] = 0x0b;
    for (size_t i = 0; i < 32; ++i) {
        name[i + 2] = (uint8_t)i;
        session_key[i] = (uint8_t)i;
        salt[i] = (uint8_t)(i + 1);
        nonce_newer[i] = (uint8_t)(0x40 + i);
        nonce_older[i] = (uint8_t)(0x60 + i);
    }
    for (size_t i = 0; i < sizeof(auth); ++i) auth[i] = (uint8_t)(32 + i);
    if (!orbi_tpm2_cphash_sha256(0x134, name, sizeof(name), parameters, sizeof(parameters), cp) ||
        !hex_eq(cp, "4cbe1b8ca4ad0045dd876ef2828809a63b8b23af504d189f5c27bc136796b162", 32)) return 1;
    if (!orbi_tpm2_cphash_sha256_two_names(0x134, name, sizeof(name),
            name, sizeof(name), parameters, sizeof(parameters), cp) ||
        !hex_eq(cp, "37e52e2bc8fbeba332b4ed96042aa868a7218f8a42efa335dbb011a348267241", 32))
        return 37;
    if (!orbi_tpm2_session_build_command_auth_two_names(0x02000001U,
            name, sizeof(name), name, sizeof(name), 0x134, parameters, sizeof(parameters),
            session_key, auth, sizeof(auth), nonce_newer, nonce_older, 1, command_auth) ||
        !hex_eq(command_auth + 41,
            "e614de262c64c1f75415b3e37464bc427a62d6a17ec9d269d5342aa938220cd7", 32))
        return 38;
    if (orbi_tpm2_cphash_sha256_two_names(0x134, name, 0, name, sizeof(name),
            parameters, sizeof(parameters), cp)) return 39;
    if (!orbi_tpm2_rphash_sha256(0, 0x134, response_parameters, sizeof(response_parameters), rp) ||
        !hex_eq(rp, "2f988b85899d9da6f2c1cd1ddc8414e3a21234e3bc567dad56ff31d1f6fca4f1", 32)) return 2;
    if (!orbi_tpm2_session_build_command_auth(0x02000001U, name, sizeof(name),
            0x134, parameters, sizeof(parameters), session_key, auth, sizeof(auth),
            nonce_newer, nonce_older, 1, command_auth) ||
        command_auth[0] != 0x02 || command_auth[3] != 0x01 ||
        command_auth[5] != 32 || memcmp(command_auth + 6, nonce_newer, 32) ||
        command_auth[38] != 1 || command_auth[40] != 32 ||
        !hex_eq(command_auth + 41,
            "99bd4322f84967e376cbe89326c6f999ffcb727b63e4f6e5d0c31929e146a369", 32)) return 34;
    if (orbi_tpm2_session_build_command_auth(0x03000001U, name, sizeof(name),
            0x134, parameters, sizeof(parameters), session_key, auth, sizeof(auth),
            nonce_newer, nonce_older, 1, command_auth)) return 35;
    if (orbi_tpm2_session_build_command_auth(0x02000001U, name, sizeof(name),
            0x134, parameters, sizeof(parameters), session_key, auth, sizeof(auth),
            nonce_newer, nonce_older, 0x18, command_auth)) return 36;
    if (!orbi_tpm2_session_hmac_sha256(session_key, auth, sizeof(auth), cp,
                                       nonce_newer, nonce_older, 1, mac) ||
        !hex_eq(mac, "99bd4322f84967e376cbe89326c6f999ffcb727b63e4f6e5d0c31929e146a369", 32)) return 3;
    if (!orbi_tpm2_session_hmac_sha256(session_key, auth, sizeof(auth), rp,
                                       nonce_newer, nonce_older, 1, mac) ||
        !hex_eq(mac, "790ce4b36bec9b93d9356159aaf7b9268c3bb2d24477988e295c0ba49e784165", 32)) return 4;
    memcpy(copy, mac, sizeof(copy));
    if (!orbi_tpm2_session_hmac_equal(mac, copy)) return 5;
    copy[0] ^= 1;
    if (orbi_tpm2_session_hmac_equal(mac, copy)) return 6;
    if (orbi_tpm2_cphash_sha256(0x134, name, 0, parameters, sizeof(parameters), cp)) return 7;
    if (orbi_tpm2_rphash_sha256(0, 0x134, NULL, 1, rp)) return 8;
    if (orbi_tpm2_session_hmac_sha256(session_key, auth, 33, cp,
                                      nonce_newer, nonce_older, 1, mac)) return 9;
    if (orbi_tpm2_session_hmac_sha256(session_key, auth, sizeof(auth), cp,
                                      nonce_newer, nonce_older, 0x18, mac)) return 10;

    response[0] = 0x80; response[1] = 0x01;
    response[2] = 0; response[3] = 0; response[4] = 0; response[5] = 48;
    response[10] = 0x02; response[11] = 0x00; response[12] = 0x00; response[13] = 0x01;
    response[14] = 0; response[15] = 32;
    memcpy(response + 16, nonce_newer, 32);
    if (!orbi_tpm2_session_parse_start_response(response, sizeof(response),
                                                &session_handle, parsed_nonce) ||
        session_handle != 0x02000001U || memcmp(parsed_nonce, nonce_newer, 32)) return 11;
    if (orbi_tpm2_session_parse_start_response(response, sizeof(response)-1,
                                               &session_handle, parsed_nonce)) return 12;
    response[0] = 0x80; response[1] = 0x02;
    if (orbi_tpm2_session_parse_start_response(response, sizeof(response),
                                               &session_handle, parsed_nonce)) return 13;
    response[0] = 0x80; response[1] = 0x01;
    /* A StartAuthSession response must return an HMAC-session handle (0x02xxxxxx).
       Replace the complete handle so this test cannot depend on stale bytes. */
    response[10] = 0x03; response[11] = 0x00;
    response[12] = 0x00; response[13] = 0x01;
    if (orbi_tpm2_session_parse_start_response(response, sizeof(response),
                                               &session_handle, parsed_nonce)) return 14;
    response[13] = 0x02; response[15] = 31;
    if (orbi_tpm2_session_parse_start_response(response, sizeof(response),
                                               &session_handle, parsed_nonce)) return 15;
    response[15] = 32;
    memset(response + 16, 0, 32);
    if (orbi_tpm2_session_parse_start_response(response, sizeof(response),
                                               &session_handle, parsed_nonce)) return 31;
    memcpy(response + 16, nonce_newer, 32);
    /* Successful one-session response: 2-byte params followed by nonce, attrs and HMAC. */
    auth_response[0] = 0x80; auth_response[1] = 0x02;
    auth_response[5] = sizeof(auth_response);
    auth_response[9] = 0;
    auth_response[13] = 2;
    auth_response[14] = 0xaa; auth_response[15] = 0x55;
    auth_response[16] = 0; auth_response[17] = 32;
    memcpy(auth_response + 18, nonce_newer, 32);
    auth_response[50] = 1;
    auth_response[51] = 0; auth_response[52] = 32;
    memcpy(auth_response + 53, mac, 32);
    if (!orbi_tpm2_session_parse_response_auth(auth_response, sizeof(auth_response),
            &auth_parameters, &auth_parameter_bytes, auth_nonce, &auth_attributes, auth_mac) ||
        auth_parameters != auth_response + 14 || auth_parameter_bytes != 2 ||
        auth_parameters[0] != 0xaa || auth_attributes != 1 ||
        memcmp(auth_nonce, nonce_newer, 32)) return 22;
    if (!orbi_tpm2_rphash_sha256(0, 0x134, auth_parameters, auth_parameter_bytes, response_hash) ||
        !orbi_tpm2_session_hmac_sha256(session_key, auth, sizeof(auth), response_hash,
                                       auth_nonce, nonce_older, auth_attributes, verified_mac))
        return 27;
    memcpy(auth_response + 53, verified_mac, 32);
    if (!orbi_tpm2_session_parse_response_auth(auth_response, sizeof(auth_response),
            &auth_parameters, &auth_parameter_bytes, auth_nonce, &auth_attributes, auth_mac) ||
        !orbi_tpm2_session_verify_response(0, 0x134, auth_parameters, auth_parameter_bytes,
            session_key, auth, sizeof(auth), auth_nonce, nonce_older, auth_attributes, auth_mac))
        return 28;
    auth_response[14] ^= 1;
    if (!orbi_tpm2_session_parse_response_auth(auth_response, sizeof(auth_response),
            &auth_parameters, &auth_parameter_bytes, auth_nonce, &auth_attributes, auth_mac) ||
        orbi_tpm2_session_verify_response(0, 0x134, auth_parameters, auth_parameter_bytes,
            session_key, auth, sizeof(auth), auth_nonce, nonce_older, auth_attributes, auth_mac))
        return 29;
    auth_response[14] ^= 1;
    auth_response[53] ^= 1;
    if (orbi_tpm2_session_verify_response(0, 0x134, auth_response + 14, 2,
            session_key, auth, sizeof(auth), auth_nonce, nonce_older, auth_attributes,
            auth_response + 53)) return 30;
    auth_response[53] ^= 1;
    auth_response[50] = 0x08;
    if (orbi_tpm2_session_parse_response_auth(auth_response, sizeof(auth_response),
            &auth_parameters, &auth_parameter_bytes, auth_nonce, &auth_attributes, auth_mac)) return 23;
    auth_response[50] = 1;
    auth_response[52] = 31;
    if (orbi_tpm2_session_parse_response_auth(auth_response, sizeof(auth_response),
            &auth_parameters, &auth_parameter_bytes, auth_nonce, &auth_attributes, auth_mac)) return 24;
    auth_response[52] = 32;
    memset(auth_response + 18, 0, 32);
    if (orbi_tpm2_session_parse_response_auth(auth_response, sizeof(auth_response),
            &auth_parameters, &auth_parameter_bytes, auth_nonce, &auth_attributes, auth_mac)) return 32;
    memcpy(auth_response + 18, nonce_newer, 32);
    memset(auth_response + 53, 0, 32);
    if (orbi_tpm2_session_parse_response_auth(auth_response, sizeof(auth_response),
            &auth_parameters, &auth_parameter_bytes, auth_nonce, &auth_attributes, auth_mac)) return 33;
    memcpy(auth_response + 53, verified_mac, 32);
    auth_response[1] = 1;
    if (orbi_tpm2_session_parse_response_auth(auth_response, sizeof(auth_response),
            &auth_parameters, &auth_parameter_bytes, auth_nonce, &auth_attributes, auth_mac)) return 25;
    auth_response[1] = 2;
    if (orbi_tpm2_session_parse_response_auth(auth_response, sizeof(auth_response)-1,
            &auth_parameters, &auth_parameter_bytes, auth_nonce, &auth_attributes, auth_mac)) return 26;

    if (!orbi_tpm2_session_derive_key(salt, sizeof(salt), nonce_newer, nonce_older, copy) ||
        !hex_eq(copy, "c6637e5fed8c1b7e5921d2f7e71cb16c78ab570702302f78c80f8502c1c86245", 32)) return 16;
    if (orbi_tpm2_session_derive_key(NULL, sizeof(salt), nonce_newer, nonce_older, copy)) return 17;
    if (orbi_tpm2_session_derive_key(salt, 0, nonce_newer, nonce_older, copy)) return 18;
    if (orbi_tpm2_session_derive_key(salt, sizeof(salt), NULL, nonce_older, copy)) return 19;
    if (orbi_tpm2_session_derive_key(salt, sizeof(salt), nonce_newer, NULL, copy)) return 20;
    if (orbi_tpm2_session_derive_key(salt, 65, nonce_newer, nonce_older, copy)) return 21;
    puts("TPM2 session hashes, HMAC, StartAuthSession parsing, ATH derivation and rejection tests: PASS");
    return 0;
}
