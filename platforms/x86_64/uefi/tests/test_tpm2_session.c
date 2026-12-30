#include "../src/tpm2_session.h"
#include <stdio.h>
#include <string.h>

static int hex_eq(const uint8_t *bytes, const char *hex, size_t length) {
    static const char digits[] = "0123456789abcdef";
    for (size_t i = 0; i < length; ++i)
        if (digits[bytes[i] >> 4] != hex[i * 2] || digits[bytes[i] & 15] != hex[i * 2 + 1]) return 0;
    return hex[length * 2] == '\\0';
}
int main(void) {
    uint8_t name[34], parameters[4] = {0,0,0,0}, response_parameters[2] = {0,0};
    uint8_t session_key[32], auth[16], nonce_newer[32], nonce_older[32], cp[32], rp[32], mac[32], copy[32];
    name[0] = 0; name[1] = 0x0b;
    for (size_t i = 0; i < 32; ++i) {
        name[i + 2] = (uint8_t)i;
        session_key[i] = (uint8_t)i;
        nonce_newer[i] = (uint8_t)(0x40 + i);
        nonce_older[i] = (uint8_t)(0x60 + i);
    }
    for (size_t i = 0; i < sizeof(auth); ++i) auth[i] = (uint8_t)(32 + i);
    if (!orbi_tpm2_cphash_sha256(0x134, name, sizeof(name), parameters, sizeof(parameters), cp) ||
        !hex_eq(cp, "4cbe1b8ca4ad0045dd876ef2828809a63b8b23af504d189f5c27bc136796b162", 32)) return 1;
    if (!orbi_tpm2_rphash_sha256(0, 0x134, response_parameters, sizeof(response_parameters), rp) ||
        !hex_eq(rp, "2f988b85899d9da6f2c1cd1ddc8414e3a21234e3bc567dad56ff31d1f6fca4f1", 32)) return 2;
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
    puts("TPM2 cpHash/rpHash/session HMAC vectors and rejection tests: PASS");
    return 0;
}
