#include "tpm2_crypto.h"
#include "sha256.h"

void orbi_tpm2_secure_zero(void *memory, size_t bytes) {
    volatile uint8_t *p = (volatile uint8_t *)memory;
    while (bytes--) *p++ = 0;
}
static void put_be32(uint8_t *p, uint32_t v) {
    p[0]=(uint8_t)(v>>24); p[1]=(uint8_t)(v>>16); p[2]=(uint8_t)(v>>8); p[3]=(uint8_t)v;
}
void orbi_tpm2_hmac_sha256(const uint8_t *key, size_t key_bytes,
                           const uint8_t *message, size_t message_bytes,
                           uint8_t digest[32]) {
    uint8_t normalized[64]={0}, inner_pad[64], outer_pad[64], inner[32];
    ORBI_SHA256_CTX ctx;
    if (!digest || (!key && key_bytes) || (!message && message_bytes)) return;
    if (key_bytes > 64) orbi_sha256(key,key_bytes,normalized);
    else for(size_t i=0;i<key_bytes;i++) normalized[i]=key[i];
    for(size_t i=0;i<64;i++){inner_pad[i]=(uint8_t)(normalized[i]^0x36);outer_pad[i]=(uint8_t)(normalized[i]^0x5c);}
    orbi_sha256_init(&ctx); orbi_sha256_update(&ctx,inner_pad,64);
    orbi_sha256_update(&ctx,message,message_bytes); orbi_sha256_final(&ctx,inner);
    orbi_sha256_init(&ctx); orbi_sha256_update(&ctx,outer_pad,64);
    orbi_sha256_update(&ctx,inner,32); orbi_sha256_final(&ctx,digest);
    orbi_tpm2_secure_zero(normalized,sizeof(normalized));
    orbi_tpm2_secure_zero(inner_pad,sizeof(inner_pad));
    orbi_tpm2_secure_zero(outer_pad,sizeof(outer_pad));
    orbi_tpm2_secure_zero(inner,sizeof(inner));
    orbi_tpm2_secure_zero(&ctx,sizeof(ctx));
}
int orbi_tpm2_kdfa_sha256(const uint8_t *key, size_t key_bytes,
                          const char *label,
                          const uint8_t *context_u, size_t context_u_bytes,
                          const uint8_t *context_v, size_t context_v_bytes,
                          uint32_t output_bits, uint8_t *output, size_t output_capacity) {
    size_t label_bytes=0, output_bytes, offset=0;
    uint32_t counter=1;
    uint8_t block[32], *input;
    size_t input_bytes;
    if(!key||!key_bytes||!label||(!context_u&&context_u_bytes)||
       (!context_v&&context_v_bytes)||!output||!output_bits) return 0;
    while(label[label_bytes]) { if(label_bytes>=32) return 0; ++label_bytes; }
    output_bytes=((size_t)output_bits+7U)/8U;
    if(output_bytes>output_capacity || context_u_bytes>SIZE_MAX-context_v_bytes ||
       context_u_bytes+context_v_bytes>SIZE_MAX-label_bytes-9U) return 0;
    input_bytes=4U+label_bytes+1U+context_u_bytes+context_v_bytes+4U;
    input=(uint8_t *)0;
    /* Fixed bounded transcript buffer: TPM KDF contexts are capped at 128 bytes. */
    if(input_bytes>256U) return 0;
    {
        uint8_t transcript[256];
        while(offset<output_bytes) {
            size_t pos=0, take;
            put_be32(transcript+pos,counter++); pos+=4;
            for(size_t i=0;i<label_bytes;i++) transcript[pos++]=(uint8_t)label[i];
            transcript[pos++]=0;
            for(size_t i=0;i<context_u_bytes;i++) transcript[pos++]=context_u[i];
            for(size_t i=0;i<context_v_bytes;i++) transcript[pos++]=context_v[i];
            put_be32(transcript+pos,output_bits); pos+=4;
            orbi_tpm2_hmac_sha256(key,key_bytes,transcript,pos,block);
            take=output_bytes-offset; if(take>sizeof(block)) take=sizeof(block);
            for(size_t i=0;i<take;i++) output[offset+i]=block[i];
            offset+=take;
            orbi_tpm2_secure_zero(transcript,sizeof(transcript));
            if(counter==0 && offset<output_bytes) { orbi_tpm2_secure_zero(block,sizeof(block)); return 0; }
        }
    }
    if(output_bits&7U) output[output_bytes-1]&=(uint8_t)(0xffU<<(8U-(output_bits&7U)));
    orbi_tpm2_secure_zero(block,sizeof(block));
    return 1;
}
