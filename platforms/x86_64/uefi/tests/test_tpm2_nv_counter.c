#include "../src/tpm2_nv_counter.h"
#include "../src/sha256.h"
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#define ST_NO_SESSIONS 0x8001U
#define ST_SESSIONS 0x8002U
#define RS_PW 0x40000009U
#define CC_NV_INCREMENT 0x134U
#define CC_NV_READ 0x14eU
#define CC_NV_READ_PUBLIC 0x169U
#define RC_RETRY 0x922U
#define RC_FAILURE 0x101U
#define NV_ATTRS (0x10U | 0x00040000U | 0x00000004U | 0x02000000U | 0x20000000U)

typedef enum {
    FAULT_NONE,
    FAULT_SUBMIT_PUBLIC,
    FAULT_SUBMIT_READ,
    FAULT_SUBMIT_INCREMENT,
    FAULT_PUBLIC_SHORT,
    FAULT_PUBLIC_OVERSIZE,
    FAULT_PUBLIC_HEADER_LENGTH,
    FAULT_PUBLIC_AREA_SHORT,
    FAULT_PUBLIC_AREA_OVERSIZE,
    FAULT_PUBLIC_TAG,
    FAULT_PUBLIC_INDEX,
    FAULT_PUBLIC_ALGORITHM,
    FAULT_PUBLIC_POLICY,
    FAULT_PUBLIC_DATA_SIZE,
    FAULT_PUBLIC_ATTRIBUTES,
    FAULT_PUBLIC_NAME_SIZE,
    FAULT_PUBLIC_NAME_ALGORITHM,
    FAULT_PUBLIC_NAME_DIGEST,
    FAULT_READ_SHORT,
    FAULT_READ_HEADER_LENGTH,
    FAULT_READ_TAG,
    FAULT_READ_PARAMETER_SIZE,
    FAULT_READ_DATA_SIZE,
    FAULT_READ_NONCE,
    FAULT_READ_ATTRIBUTES,
    FAULT_READ_HMAC,
    FAULT_READ_TPM_ERROR,
    FAULT_READBACK_FAIL,
    FAULT_INCREMENT_SHORT,
    FAULT_INCREMENT_HEADER_LENGTH,
    FAULT_INCREMENT_TAG,
    FAULT_INCREMENT_PARAMETER_SIZE,
    FAULT_INCREMENT_NONCE,
    FAULT_INCREMENT_ATTRIBUTES,
    FAULT_INCREMENT_HMAC,
    FAULT_INCREMENT_TPM_ERROR,
    FAULT_RETRY_ALWAYS,
    FAULT_RETRY_ONCE,
    FAULT_INCREMENT_APPLIED_BUT_RESPONSE_LOST
} FAULT;

typedef struct {
    uint64_t counter;
    uint8_t auth[32];
    uint32_t attributes;
    uint32_t index;
    unsigned increments;
    unsigned calls_public;
    unsigned calls_read;
    unsigned calls_increment;
    unsigned retries;
    FAULT fault;
} FAKE_TPM;

static uint16_t get16(const uint8_t *p) { return (uint16_t)(((uint16_t)p[0] << 8) | p[1]); }
static uint32_t get32(const uint8_t *p) {
    return ((uint32_t)p[0] << 24) | ((uint32_t)p[1] << 16) | ((uint32_t)p[2] << 8) | p[3];
}
static void put16(uint8_t *p, uint16_t v) { p[0]=(uint8_t)(v>>8); p[1]=(uint8_t)v; }
static void put32(uint8_t *p, uint32_t v) {
    p[0]=(uint8_t)(v>>24); p[1]=(uint8_t)(v>>16); p[2]=(uint8_t)(v>>8); p[3]=(uint8_t)v;
}
static void put64(uint8_t *p, uint64_t v) { for(size_t i=0;i<8;i++) p[7-i]=(uint8_t)(v>>(i*8)); }
static void put_le16(uint8_t *p,uint16_t v){p[0]=(uint8_t)v;p[1]=(uint8_t)(v>>8);}
static void put_le32(uint8_t *p,uint32_t v){for(size_t i=0;i<4;i++)p[i]=(uint8_t)(v>>(i*8));}
static void put_le64(uint8_t *p,uint64_t v){for(size_t i=0;i<8;i++)p[i]=(uint8_t)(v>>(i*8));}

static int config_test(void) {
    uint8_t bytes[ORBI_TPM_COUNTER_CONFIG_BYTES]={0}, auth[32], parsed[32];
    uint64_t baseline=0, parsed_baseline=0, target=0;
    memcpy(bytes,"ORBITPC1",8); put_le16(bytes+8,1);
    put_le16(bytes+10,ORBI_TPM_COUNTER_CONFIG_HEADER_BYTES);
    put_le32(bytes+12,ORBI_TPM_COUNTER_CONFIG_BYTES);
    put_le64(bytes+16,0x0102030405060708ULL);
    for(size_t i=0;i<32;i++) bytes[24+i]=auth[i]=(uint8_t)(0x80+i);
    if(!orbi_tpm2_counter_config_attributes_valid(ORBI_TPM_COUNTER_CONFIG_ATTRIBUTES)) return 1;
    for(uint32_t bit=1;bit;bit<<=1)
        if(orbi_tpm2_counter_config_attributes_valid(ORBI_TPM_COUNTER_CONFIG_ATTRIBUTES^bit)) return 2;
    if(!orbi_tpm2_counter_config_parse(bytes,sizeof(bytes),&parsed_baseline,parsed) ||
       parsed_baseline!=0x0102030405060708ULL || memcmp(auth,parsed,32)) return 3;
    if(orbi_tpm2_counter_config_parse(bytes,sizeof(bytes)-1,&baseline,parsed)) return 4;
    if(orbi_tpm2_counter_config_parse(bytes,sizeof(bytes)+1,&baseline,parsed)) return 5;
    if(orbi_tpm2_counter_config_parse(NULL,sizeof(bytes),&baseline,parsed)) return 6;
    if(orbi_tpm2_counter_config_parse(bytes,sizeof(bytes),NULL,parsed)) return 7;
    if(orbi_tpm2_counter_config_parse(bytes,sizeof(bytes),&baseline,NULL)) return 8;
    for(size_t i=0;i<16;i++) {
        uint8_t saved=bytes[i]; bytes[i]^=0x5a;
        if(orbi_tpm2_counter_config_parse(bytes,sizeof(bytes),&baseline,parsed)) return 9;
        bytes[i]=saved;
    }
    memset(bytes+16,0,8);
    if(orbi_tpm2_counter_config_parse(bytes,sizeof(bytes),&baseline,parsed)) return 10;
    put_le64(bytes+16,1); memset(bytes+24,0,32);
    if(orbi_tpm2_counter_config_parse(bytes,sizeof(bytes),&baseline,parsed)) return 11;
    if(!orbi_tpm2_counter_target(100,0,&target)||target!=100) return 12;
    if(!orbi_tpm2_counter_target(100,7,&target)||target!=107) return 13;
    if(!orbi_tpm2_counter_target(UINT64_MAX-1,1,&target)||target!=UINT64_MAX) return 14;
    if(orbi_tpm2_counter_target(UINT64_MAX,1,&target)||orbi_tpm2_counter_target(0,0,&target)||
       orbi_tpm2_counter_target(1,UINT64_MAX,&target)||orbi_tpm2_counter_target(1,1,NULL)) return 15;
    return 0;
}

static int command_auth_valid(const uint8_t *c,size_t n,const FAKE_TPM *t,size_t total) {
    if(n!=total || get16(c)!=ST_SESSIONS || get32(c+2)!=n ||
       get32(c+10)!=t->index || get32(c+14)!=t->index ||
       get32(c+18)!=41 || get32(c+22)!=RS_PW ||
       get16(c+26)!=0 || c[28]!=0 || get16(c+29)!=32) return 0;
    return memcmp(c+31,t->auth,32)==0;
}

static int submit(void *context,const uint8_t *c,size_t n,uint8_t *r,size_t cap,size_t *rn) {
    FAKE_TPM *t=(FAKE_TPM *)context;
    uint32_t cc;
    if(!t||!c||!r||!rn||cap<10||n<10) return 0;
    cc=get32(c+6); memset(r,0,cap); *rn=0;
    if(t->fault==FAULT_RETRY_ALWAYS || (t->fault==FAULT_RETRY_ONCE && t->retries==0)) {
        ++t->retries; *rn=10; put16(r,ST_NO_SESSIONS); put32(r+2,10); put32(r+6,RC_RETRY); return 1;
    }
    if(cc==CC_NV_READ_PUBLIC) {
        uint16_t public_bytes=14;
        ++t->calls_public;
        if(t->fault==FAULT_SUBMIT_PUBLIC) return 0;
        if(n!=14||get16(c)!=ST_NO_SESSIONS||get32(c+2)!=14||get32(c+10)!=t->index) return 0;
        *rn=62; put16(r,ST_NO_SESSIONS); put32(r+2,62); put32(r+6,0);
        put16(r+10,public_bytes); put32(r+12,t->index); put16(r+16,0x000b);
        put32(r+18,t->attributes); put16(r+22,0); put16(r+24,8);
        put16(r+26,34); put16(r+28,0x000b); orbi_sha256(r+12,14,r+30);
        switch(t->fault) {
            case FAULT_PUBLIC_SHORT: *rn=9; put32(r+2,9); break;
            case FAULT_PUBLIC_OVERSIZE: *rn=cap+1; put32(r+2,(uint32_t)*rn); break;
            case FAULT_PUBLIC_HEADER_LENGTH: put32(r+2,61); break;
            case FAULT_PUBLIC_AREA_SHORT: put16(r+10,13); break;
            case FAULT_PUBLIC_AREA_OVERSIZE: put16(r+10,0xffff); break;
            case FAULT_PUBLIC_TAG: put16(r,ST_SESSIONS); break;
            case FAULT_PUBLIC_INDEX: put32(r+12,t->index+1); orbi_sha256(r+12,14,r+30); break;
            case FAULT_PUBLIC_ALGORITHM: put16(r+16,0x000c); orbi_sha256(r+12,14,r+30); break;
            case FAULT_PUBLIC_POLICY: put16(r+22,1); r[24]=0xaa; public_bytes=15; *rn=63; put32(r+2,63); put16(r+10,15); put16(r+25,8); put16(r+27,34); put16(r+29,0x000b); orbi_sha256(r+12,15,r+31); break;
            case FAULT_PUBLIC_DATA_SIZE: put16(r+24,7); orbi_sha256(r+12,14,r+30); break;
            case FAULT_PUBLIC_ATTRIBUTES: put32(r+18,t->attributes|0x2); orbi_sha256(r+12,14,r+30); break;
            case FAULT_PUBLIC_NAME_SIZE: put16(r+26,33); break;
            case FAULT_PUBLIC_NAME_ALGORITHM: put16(r+28,0x000c); break;
            case FAULT_PUBLIC_NAME_DIGEST: r[30]^=0x80; break;
            default: break;
        }
        return 1;
    }
    if(cc==CC_NV_READ) {
        ++t->calls_read;
        if(t->fault==FAULT_SUBMIT_READ || (t->fault==FAULT_READBACK_FAIL && t->calls_read>1)) return 0;
        if(!command_auth_valid(c,n,t,67)||get16(c+63)!=8||get16(c+65)!=0) return 0;
        *rn=29; put16(r,ST_SESSIONS); put32(r+2,29); put32(r+6,0);
        put32(r+10,10); put16(r+14,8); put64(r+16,t->counter);
        switch(t->fault) {
            case FAULT_READ_SHORT: *rn=28; put32(r+2,28); break;
            case FAULT_READ_HEADER_LENGTH: put32(r+2,28); break;
            case FAULT_READ_TAG: put16(r,ST_NO_SESSIONS); break;
            case FAULT_READ_PARAMETER_SIZE: put32(r+10,9); break;
            case FAULT_READ_DATA_SIZE: put16(r+14,7); break;
            case FAULT_READ_NONCE: put16(r+24,1); break;
            case FAULT_READ_ATTRIBUTES: r[26]=1; break;
            case FAULT_READ_HMAC: put16(r+27,1); break;
            case FAULT_READ_TPM_ERROR: put32(r+6,RC_FAILURE); break;
            default: break;
        }
        return 1;
    }
    if(cc==CC_NV_INCREMENT) {
        ++t->calls_increment;
        if(t->fault==FAULT_SUBMIT_INCREMENT) return 0;
        if(!command_auth_valid(c,n,t,63)) return 0;
        if(t->fault==FAULT_INCREMENT_TPM_ERROR) { *rn=10; put16(r,ST_NO_SESSIONS); put32(r+2,10); put32(r+6,RC_FAILURE); return 1; }
        ++t->counter; ++t->increments;
        if(t->fault==FAULT_INCREMENT_APPLIED_BUT_RESPONSE_LOST) return 0;
        *rn=19; put16(r,ST_SESSIONS); put32(r+2,19); put32(r+6,0);
        put32(r+10,0); put16(r+14,0); r[16]=0; put16(r+17,0);
        switch(t->fault) {
            case FAULT_INCREMENT_SHORT: *rn=18; put32(r+2,18); break;
            case FAULT_INCREMENT_HEADER_LENGTH: put32(r+2,18); break;
            case FAULT_INCREMENT_TAG: put16(r,ST_NO_SESSIONS); break;
            case FAULT_INCREMENT_PARAMETER_SIZE: put32(r+10,1); break;
            case FAULT_INCREMENT_NONCE: put16(r+14,1); break;
            case FAULT_INCREMENT_ATTRIBUTES: r[16]=1; break;
            case FAULT_INCREMENT_HMAC: put16(r+17,1); break;
            case FAULT_INCREMENT_TPM_ERROR: put32(r+6,RC_FAILURE); break;
            default: break;
        }
        return 1;
    }
    return 0;
}

static void init_tpm(FAKE_TPM *t,uint64_t counter,FAULT fault) {
    memset(t,0,sizeof(*t)); t->counter=counter; t->index=ORBI_TPM2_NV_INDEX;
    t->attributes=NV_ATTRS; t->fault=fault;
    for(size_t i=0;i<32;i++) t->auth[i]=(uint8_t)(i+1);
}

static int expect_failure(FAULT fault,uint64_t initial,uint64_t target) {
    FAKE_TPM t; uint64_t result=0xfeedfaceULL;
    init_tpm(&t,initial,fault);
    if(orbi_tpm2_nv_counter_advance(submit,&t,t.index,t.auth,target,&result)) return 0;
    if(result!=0xfeedfaceULL) return 0;
    return 1;
}

static int protocol_test(void) {
    FAKE_TPM t; uint64_t result=0; uint8_t zero[32]={0};
    init_tpm(&t,10,FAULT_NONE);
    if(!orbi_tpm2_nv_counter_advance(submit,&t,t.index,t.auth,10,&result)||result!=10||t.increments) return 1;
    if(!orbi_tpm2_nv_counter_advance(submit,&t,t.index,t.auth,11,&result)||result!=11||t.increments!=1) return 2;
    if(!orbi_tpm2_nv_counter_advance(submit,&t,t.index,t.auth,11,&result)||t.increments!=1) return 3;
    if(orbi_tpm2_nv_counter_advance(submit,&t,t.index,t.auth,10,&result)) return 4;
    if(orbi_tpm2_nv_counter_advance(submit,&t,t.index,t.auth,13,&result)) return 5;
    if(orbi_tpm2_nv_counter_advance(submit,&t,t.index+1,t.auth,12,&result)) return 6;
    if(orbi_tpm2_nv_counter_advance(submit,&t,t.index,zero,12,&result)) return 7;
    if(orbi_tpm2_nv_counter_advance(NULL,&t,t.index,t.auth,12,&result)) return 8;
    if(orbi_tpm2_nv_counter_advance(submit,&t,t.index,t.auth,12,NULL)) return 9;
    init_tpm(&t,UINT64_MAX,FAULT_NONE);
    if(!orbi_tpm2_nv_counter_advance(submit,&t,t.index,t.auth,UINT64_MAX,&result)) return 10;
    if(orbi_tpm2_nv_counter_advance(submit,&t,t.index,t.auth,0,&result)) return 11;
    init_tpm(&t,UINT64_MAX-1,FAULT_NONE);
    if(!orbi_tpm2_nv_counter_advance(submit,&t,t.index,t.auth,UINT64_MAX,&result)||result!=UINT64_MAX) return 12;
    if(t.increments!=1) return 13;
    for(uint32_t bit=1;bit;bit<<=1) {
        if((NV_ATTRS&bit)!=0) {
            init_tpm(&t,20,FAULT_NONE); t.attributes=NV_ATTRS&~bit;
            if(orbi_tpm2_nv_counter_advance(submit,&t,t.index,t.auth,21,&result)) return 15;
        } else if(bit!=0) {
            init_tpm(&t,20,FAULT_NONE); t.attributes=NV_ATTRS|bit;
            if(orbi_tpm2_nv_counter_advance(submit,&t,t.index,t.auth,21,&result)) return 16;
        }
    }
    init_tpm(&t,0,FAULT_NONE);
    if(!orbi_tpm2_nv_counter_advance(submit,&t,t.index,t.auth,0,&result)||t.increments) return 14;
    return 0;
}

static int fault_matrix_test(void) {
    const FAULT faults[]={
        FAULT_SUBMIT_PUBLIC,FAULT_PUBLIC_SHORT,FAULT_PUBLIC_OVERSIZE,FAULT_PUBLIC_HEADER_LENGTH,FAULT_PUBLIC_AREA_SHORT,FAULT_PUBLIC_AREA_OVERSIZE,FAULT_PUBLIC_TAG,FAULT_PUBLIC_INDEX,
        FAULT_PUBLIC_ALGORITHM,FAULT_PUBLIC_POLICY,FAULT_PUBLIC_DATA_SIZE,FAULT_PUBLIC_ATTRIBUTES,
        FAULT_PUBLIC_NAME_SIZE,FAULT_PUBLIC_NAME_ALGORITHM,FAULT_PUBLIC_NAME_DIGEST,
        FAULT_SUBMIT_READ,FAULT_READ_SHORT,FAULT_READ_HEADER_LENGTH,FAULT_READ_TAG,FAULT_READ_PARAMETER_SIZE,
        FAULT_READ_DATA_SIZE,FAULT_READ_NONCE,FAULT_READ_ATTRIBUTES,FAULT_READ_HMAC,FAULT_READ_TPM_ERROR,
        FAULT_SUBMIT_INCREMENT,FAULT_INCREMENT_SHORT,FAULT_INCREMENT_HEADER_LENGTH,FAULT_INCREMENT_TAG,FAULT_INCREMENT_PARAMETER_SIZE,
        FAULT_INCREMENT_NONCE,FAULT_INCREMENT_ATTRIBUTES,FAULT_INCREMENT_HMAC,FAULT_INCREMENT_TPM_ERROR
    };
    for(size_t i=0;i<sizeof(faults)/sizeof(faults[0]);i++)
        if(!expect_failure(faults[i],20,21)) return (int)i+1;
    FAKE_TPM t; uint64_t result=0;
    init_tpm(&t,20,FAULT_RETRY_ONCE);
    if(!orbi_tpm2_nv_counter_advance(submit,&t,t.index,t.auth,21,&result)||t.retries!=1||t.increments!=1) return 39;
    init_tpm(&t,20,FAULT_RETRY_ALWAYS);
    if(orbi_tpm2_nv_counter_advance(submit,&t,t.index,t.auth,21,&result)||t.retries!=3) return 40;
    init_tpm(&t,20,FAULT_READBACK_FAIL);
    if(orbi_tpm2_nv_counter_advance(submit,&t,t.index,t.auth,21,&result)||t.counter!=21) return 43;
    t.fault=FAULT_NONE;
    if(!orbi_tpm2_nv_counter_advance(submit,&t,t.index,t.auth,21,&result)||result!=21||t.increments!=1) return 44;
    init_tpm(&t,20,FAULT_INCREMENT_APPLIED_BUT_RESPONSE_LOST);
    if(orbi_tpm2_nv_counter_advance(submit,&t,t.index,t.auth,21,&result)||t.counter!=21) return 41;
    t.fault=FAULT_NONE;
    if(!orbi_tpm2_nv_counter_advance(submit,&t,t.index,t.auth,21,&result)||result!=21||t.increments!=1) return 42;
    return 0;
}

int main(void) {
    int rc=config_test(); if(rc){printf("TPM config test failed: %d\n",rc);return 10+rc;}
    rc=protocol_test(); if(rc){printf("TPM protocol test failed: %d\n",rc);return 40+rc;}
    rc=fault_matrix_test(); if(rc){printf("TPM fault matrix failed: %d\n",rc);return 80+rc;}
    puts("TPM2 NV counter: configuration, wire format, fault matrix, retry, rollback and power-loss tests PASS");
    return 0;
}
