#include "../src/kernel_trust_store.h"
#include "../src/sha256.h"
#include <stdio.h>
#include <string.h>

static void put16(uint8_t *p,uint16_t v){p[0]=(uint8_t)v;p[1]=(uint8_t)(v>>8);}
static void put32(uint8_t *p,uint32_t v){for(size_t i=0;i<4;i++)p[i]=(uint8_t)(v>>(i*8));}
static void put64(uint8_t *p,uint64_t v){for(size_t i=0;i<8;i++)p[i]=(uint8_t)(v>>(i*8));}
static void make_header(uint8_t *b,size_t n,uint16_t keys,uint16_t revoked,uint64_t generation){
    memset(b,0,n);memcpy(b,"ORBITKS1",8);put16(b+8,1);put16(b+10,ORBI_TRUST_STORE_HEADER_BYTES);
    put32(b+12,(uint32_t)n);put64(b+16,generation);put16(b+24,keys);put16(b+26,revoked);
}
static void make_key(uint8_t *record,const uint8_t key[32]){
    orbi_sha256(key,32,record);memcpy(record+32,key,32);
}
static size_t make_store(uint8_t *b,const uint8_t key[32],const uint8_t *revoked){
    size_t n=ORBI_TRUST_STORE_HEADER_BYTES+ORBI_TRUST_STORE_KEY_BYTES+(revoked?32:0);
    make_header(b,n,1,revoked?1:0,7);make_key(b+32,key);if(revoked)memcpy(b+96,revoked,32);return n;
}
static int policy_tests(void){
    const uint32_t valid=0x27U;
    if(!orbi_trust_store_policy_valid(1,0,0,valid))return 1;
    if(orbi_trust_store_policy_valid(0,0,0,valid)||orbi_trust_store_policy_valid(1,1,0,valid)||
       orbi_trust_store_policy_valid(1,0,1,valid))return 2;
    for(uint32_t bit=1;bit;bit<<=1)
        if(orbi_trust_store_policy_valid(1,0,0,valid^bit))return 3;
    return 0;
}
static int parser_tests(void){
    uint8_t key[32],key2[32],key_id[32],revoked[32],b[ORBI_TRUST_STORE_MAX_BYTES],out_key[32];
    ORBI_TRUST_STORE out;uint8_t sentinel_bytes[sizeof(out)];size_t n;
    for(size_t i=0;i<32;i++){key[i]=(uint8_t)(i+1);key2[i]=(uint8_t)(0x80+i);revoked[i]=(uint8_t)(0xa0+i);}
    orbi_sha256(key,32,key_id);memset(&out,0x5a,sizeof(out));memcpy(sentinel_bytes,&out,sizeof(out));
    n=make_store(b,key,NULL);
    if(!orbi_trust_store_parse(b,n,&out)||out.key_count!=1||out.generation!=7)return 1;
    if(!orbi_trust_store_lookup(&out,key_id,out_key)||memcmp(out_key,key,32))return 2;
    if(orbi_trust_store_lookup(&out,revoked,out_key))return 3;
    memset(&out,0x5a,sizeof(out));memcpy(sentinel_bytes,&out,sizeof(out));
    if(orbi_trust_store_parse(NULL,n,&out)||orbi_trust_store_parse(b,n,NULL))return 4;
    for(size_t i=0;i<ORBI_TRUST_STORE_HEADER_BYTES;i++)
        if(orbi_trust_store_parse(b,i,&out))return 5;
    if(orbi_trust_store_parse(b,ORBI_TRUST_STORE_MAX_BYTES+1U,&out))return 6;
    if(orbi_trust_store_parse(b,n-1,&out)||orbi_trust_store_parse(b,n+1,&out))return 7;
    if(memcmp(&out,sentinel_bytes,sizeof(out))!=0)return 8;
    for(size_t i=0;i<8;i++){uint8_t v=b[i];b[i]^=0x80;if(orbi_trust_store_parse(b,n,&out))return 9;b[i]=v;}
    b[8]=2;if(orbi_trust_store_parse(b,n,&out))return 10;b[8]=1;
    b[10]=31;if(orbi_trust_store_parse(b,n,&out))return 11;put16(b+10,32);
    put64(b+16,0);if(orbi_trust_store_parse(b,n,&out))return 12;put64(b+16,7);
    put16(b+24,0);if(orbi_trust_store_parse(b,n,&out))return 13;put16(b+24,1);
    put16(b+24,ORBI_TRUST_STORE_MAX_KEYS+1);if(orbi_trust_store_parse(b,n,&out))return 14;put16(b+24,1);
    put16(b+26,ORBI_TRUST_STORE_MAX_REVOKED+1);if(orbi_trust_store_parse(b,n,&out))return 15;put16(b+26,0);
    b[28]=1;if(orbi_trust_store_parse(b,n,&out))return 16;b[28]=0;
    b[32]^=1;if(orbi_trust_store_parse(b,n,&out))return 17;b[32]^=1;
    memset(b+32,0,32);if(orbi_trust_store_parse(b,n,&out))return 18;make_key(b+32,key);
    memset(b+64,0,32);if(orbi_trust_store_parse(b,n,&out))return 19;make_key(b+32,key);
    put32(b+12,(uint32_t)n+1);if(orbi_trust_store_parse(b,n,&out))return 20;put32(b+12,(uint32_t)n);
    n=make_store(b,key,revoked);
    if(!orbi_trust_store_parse(b,n,&out))return 21;
    if(orbi_trust_store_lookup(&out,revoked,out_key))return 22;
    if(!orbi_trust_store_lookup(&out,key_id,out_key))return 23;
    n=make_store(b,key,key_id);if(orbi_trust_store_parse(b,n,&out))return 24;
    n=make_store(b,key,NULL);
    memcpy(b+32+ORBI_TRUST_STORE_KEY_BYTES,b+32,32);
    put16(b+26,1);put32(b+12,(uint32_t)n+32);
    if(orbi_trust_store_parse(b,n+32,&out))return 25;
    n=ORBI_TRUST_STORE_HEADER_BYTES+2*ORBI_TRUST_STORE_KEY_BYTES;
    make_header(b,n,2,0,8);make_key(b+32,key);make_key(b+96,key);
    if(orbi_trust_store_parse(b,n,&out))return 26;
    make_header(b,n,2,0,8);make_key(b+32,key);make_key(b+96,key2);
    if(!orbi_trust_store_parse(b,n,&out))return 27;
    n=ORBI_TRUST_STORE_HEADER_BYTES+ORBI_TRUST_STORE_KEY_BYTES+2*ORBI_TRUST_STORE_ID_BYTES;
    make_header(b,n,1,2,9);make_key(b+32,key);
    memset(b+96,0x33,32);memcpy(b+128,b+96,32);
    if(orbi_trust_store_parse(b,n,&out))return 30;
    if(orbi_trust_store_lookup(NULL,key_id,out_key)||orbi_trust_store_lookup(&out,NULL,out_key)||
       orbi_trust_store_lookup(&out,key_id,NULL))return 28;
    out.key_count=ORBI_TRUST_STORE_MAX_KEYS+1;
    if(orbi_trust_store_lookup(&out,key_id,out_key))return 29;
    return 0;
}
int main(void){
    int rc=policy_tests();if(rc){printf("trust variable policy failure %d\n",rc);return 20+rc;}
    rc=parser_tests();if(rc){printf("trust parser failure %d\n",rc);return 50+rc;}
    puts("UEFI trust store: exhaustive bounds, field mutation, key identity, duplicate and revocation tests PASS");
    return 0;
}
