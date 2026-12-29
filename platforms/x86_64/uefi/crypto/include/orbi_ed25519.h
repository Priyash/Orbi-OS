#ifndef ORBI_ED25519_H
#define ORBI_ED25519_H
#include <stdint.h>
typedef struct { uint8_t bytes[32]; } ORBI_ED25519_PUBLIC_KEY;
typedef struct { uint8_t bytes[110]; } ORBI_ED25519_MESSAGE;
typedef struct { uint8_t bytes[64]; } ORBI_ED25519_SIGNATURE;
uint32_t orbi_ed25519_verify(ORBI_ED25519_PUBLIC_KEY public_key,
                             ORBI_ED25519_MESSAGE message,
                             ORBI_ED25519_SIGNATURE signature);
#endif
