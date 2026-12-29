#include "../src/kernel_trust_store.h"
#include "../src/sha256.h"
#include <stdio.h>
#include <string.h>
static void put16(uint8_t *p, uint16_t v) { p[0]=(uint8_t)v; p[1]=(uint8_t)(v>>8); }
static void put32(uint8_t *p, uint32_t v) { for(size_t i=0;i<4;i++)p[i]=(uint8_t)(v>>(i*8)); }
static void put64(uint8_t *p, uint64_t v) { for(size_t i=0;i<8;i++)p[i]=(uint8_t)(v>>(i*8)); }
static size_t make_store(uint8_t *b, const uint8_t public_key[32], const uint8_t *revoked) {
    const size_t size=ORBI_TRUST_STORE_HEADER_BYTES+ORBI_TRUST_STORE_KEY_BYTES+(revoked?32:0);
    memset(b,0,size);memcpy(b,"ORBITKS1",8);put16(b+8,1);put16(b+10,ORBI_TRUST_STORE_HEADER_BYTES);
    put32(b+12,(uint32_t)size);put64(b+16,7);put16(b+24,1);put16(b+26,revoked?1:0);
    orbi_sha256(public_key,32,b+32);memcpy(b+64,public_key,32);
    if(revoked)memcpy(b+96,revoked,32);
    return size;
}
static int test_variable_policy(void) {
    const uint32_t valid = ORBI_EFI_VARIABLE_NON_VOLATILE |
        ORBI_EFI_VARIABLE_BOOTSERVICE_ACCESS | ORBI_EFI_VARIABLE_RUNTIME_ACCESS |
        ORBI_EFI_VARIABLE_TIME_BASED_AUTHENTICATED_WRITE_ACCESS;
    if (!orbi_trust_store_policy_valid(1, 0, 0, valid)) return 1;
    if (orbi_trust_store_policy_valid(0, 0, 0, valid)) return 2;
    if (orbi_trust_store_policy_valid(1, 1, 0, valid)) return 3;
    if (orbi_trust_store_policy_valid(1, 0, 1, valid)) return 4;
    if (orbi_trust_store_policy_valid(1, 0, 0, valid & ~ORBI_EFI_VARIABLE_TIME_BASED_AUTHENTICATED_WRITE_ACCESS)) return 5;
    if (orbi_trust_store_policy_valid(1, 0, 0, valid | ORBI_EFI_VARIABLE_AUTHENTICATED_WRITE_ACCESS)) return 6;
    if (orbi_trust_store_policy_valid(1, 0, 0, valid | ORBI_EFI_VARIABLE_ENHANCED_AUTHENTICATED_ACCESS)) return 7;
    if (orbi_trust_store_policy_valid(1, 0, 0, valid | 0x00000040U)) return 8;
    if (orbi_trust_store_policy_valid(1, 0, 0, valid | 0x00000008U)) return 9;
    return 0;
}
int main(void) {
    if (test_variable_policy() != 0) return 20;
    uint8_t public_key[32], key_id[32], revoked_id[32], bytes[ORBI_TRUST_STORE_MAX_BYTES], output[32];
    ORBI_TRUST_STORE store;size_t n;
    for(size_t i=0;i<32;i++)public_key[i]=(uint8_t)(i+1);
    orbi_sha256(public_key,32,key_id);memset(revoked_id,0xa5,sizeof(revoked_id));
    n=make_store(bytes,public_key,0);
    if(!orbi_trust_store_parse(bytes,n,&store))return 1;
    if(!orbi_trust_store_lookup(&store,key_id,output)||memcmp(output,public_key,32))return 2;
    if(orbi_trust_store_parse(bytes,n-1,&store))return 3;
    bytes[8]=2;if(orbi_trust_store_parse(bytes,n,&store))return 4;bytes[8]=1;
    bytes[28]=1;if(orbi_trust_store_parse(bytes,n,&store))return 5;bytes[28]=0;
    bytes[32]^=1;if(orbi_trust_store_parse(bytes,n,&store))return 6;bytes[32]^=1;
    bytes[64]=0;if(orbi_trust_store_parse(bytes,n,&store))return 7;bytes[64]=public_key[0];
    n=make_store(bytes,public_key,revoked_id);
    if(!orbi_trust_store_parse(bytes,n,&store))return 8;
    if(orbi_trust_store_lookup(&store,revoked_id,output))return 9;
    if(!orbi_trust_store_lookup(&store,key_id,output))return 10;
    n=make_store(bytes,public_key,key_id);
    if(orbi_trust_store_parse(bytes,n,&store))return 11;
    n=make_store(bytes,public_key,0);
    bytes[12]--;
    if(orbi_trust_store_parse(bytes,n,&store))return 12;
    puts("UEFI trust-store parser and revocation tests: PASS");return 0;
}
