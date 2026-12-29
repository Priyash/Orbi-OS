#include "../src/tpm2_nv_counter.h"
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#define ST_NO_SESSIONS 0x8001U
#define ST_SESSIONS 0x8002U
#define RS_PW 0x40000009U
#define CC_NV_INCREMENT 0x134U
#define CC_NV_READ 0x14eU
#define CC_NV_READ_PUBLIC 0x169U
#define NV_ATTRS (0x10U | 0x00040000U | 0x00000004U | 0x02000000U | 0x20000000U)
#define NV_ORDERLY 0x04000000U
typedef struct {
    uint64_t counter;
    uint8_t auth[32];
    uint32_t attributes;
    uint32_t index;
    unsigned increments;
    int malformed_public;
    int fail;
    int retry_once;
    unsigned retries;
} FAKE_TPM;
static uint16_t get16(const uint8_t *p){return (uint16_t)(((uint16_t)p[0]<<8)|p[1]);}
static uint32_t get32(const uint8_t *p){return ((uint32_t)p[0]<<24)|((uint32_t)p[1]<<16)|((uint32_t)p[2]<<8)|p[3];}
static void put16(uint8_t *p,uint16_t v){p[0]=(uint8_t)(v>>8);p[1]=(uint8_t)v;}
static void put32(uint8_t *p,uint32_t v){p[0]=(uint8_t)(v>>24);p[1]=(uint8_t)(v>>16);p[2]=(uint8_t)(v>>8);p[3]=(uint8_t)v;}
static void put64(uint8_t *p,uint64_t v){for(size_t i=0;i<8;i++)p[7-i]=(uint8_t)(v>>(i*8));}
static int auth_ok(const uint8_t *c,size_t n,const FAKE_TPM *t){
    if(n<63||get32(c+18)!=41||get32(c+22)!=RS_PW||get16(c+26)!=0||c[28]!=0||get16(c+29)!=32)return 0;
    return memcmp(c+31,t->auth,32)==0;
}
static int submit(void *context,const uint8_t *c,size_t n,uint8_t *r,size_t cap,size_t *rn){
    FAKE_TPM *t=(FAKE_TPM *)context;uint32_t cc=get32(c+6);memset(r,0,cap);
    if(t->fail)return 0;
    if(t->retry_once&&t->retries==0){++t->retries;*rn=10;put16(r,ST_NO_SESSIONS);put32(r+2,10);put32(r+6,0x00000922U);return 1;}
    if(cc==CC_NV_READ_PUBLIC){
        if(n!=14||get16(c)!=ST_NO_SESSIONS||get32(c+2)!=14||get32(c+10)!=t->index)return 0;
        *rn=t->malformed_public?61:62;put16(r,ST_NO_SESSIONS);put32(r+2,(uint32_t)*rn);put32(r+6,0);
        put16(r+10,14);put32(r+12,t->index);put16(r+16,0x000b);put32(r+18,t->attributes);
        put16(r+22,0);put16(r+24,8);put16(r+26,34);put16(r+28,0x000b);return 1;
    }
    if(cc==CC_NV_READ){
        if(n!=67||get16(c)!=ST_SESSIONS||get32(c+2)!=67||get32(c+10)!=t->index||get32(c+14)!=t->index||
           !auth_ok(c,n,t)||get16(c+63)!=8||get16(c+65)!=0)return 0;
        *rn=29;put16(r,ST_SESSIONS);put32(r+2,29);put32(r+6,0);put32(r+10,10);
        put16(r+14,8);put64(r+16,t->counter);return 1;
    }
    if(cc==CC_NV_INCREMENT){
        if(n!=63||get16(c)!=ST_SESSIONS||get32(c+2)!=63||get32(c+10)!=t->index||get32(c+14)!=t->index||
           !auth_ok(c,n,t)||t->counter==UINT64_MAX)return 0;
        ++t->counter;++t->increments;*rn=19;put16(r,ST_SESSIONS);put32(r+2,19);put32(r+6,0);put32(r+10,0);return 1;
    }
    return 0;
}
int main(void){
    FAKE_TPM t={0};uint8_t auth[32];uint64_t result=0;
    t.index=ORBI_TPM2_NV_INDEX;t.attributes=NV_ATTRS;t.retry_once=1;
    for(size_t i=0;i<32;i++)auth[i]=t.auth[i]=(uint8_t)(i+1);
    if(!orbi_tpm2_nv_counter_advance(submit,&t,t.index,auth,1,&result)||result!=1||t.increments!=1||t.retries!=1)return 1;
    if(!orbi_tpm2_nv_counter_advance(submit,&t,t.index,auth,1,&result)||result!=1||t.increments!=1)return 2;
    if(!orbi_tpm2_nv_counter_advance(submit,&t,t.index,auth,2,&result)||result!=2||t.increments!=2)return 3;
    if(orbi_tpm2_nv_counter_advance(submit,&t,t.index,auth,1,&result))return 4;
    if(orbi_tpm2_nv_counter_advance(submit,&t,t.index,auth,4,&result))return 5;
    auth[0]^=0xff;if(orbi_tpm2_nv_counter_advance(submit,&t,t.index,auth,3,&result))return 6;auth[0]^=0xff;
    t.attributes=NV_ATTRS|0x00000002U;if(orbi_tpm2_nv_counter_advance(submit,&t,t.index,auth,3,&result))return 7;t.attributes=NV_ATTRS;
    t.attributes=NV_ATTRS|NV_ORDERLY;if(orbi_tpm2_nv_counter_advance(submit,&t,t.index,auth,3,&result))return 12;t.attributes=NV_ATTRS;
    t.malformed_public=1;if(orbi_tpm2_nv_counter_advance(submit,&t,t.index,auth,3,&result))return 8;t.malformed_public=0;
    if(orbi_tpm2_nv_counter_advance(submit,&t,t.index+1,auth,3,&result))return 9;
    memset(auth,0,sizeof(auth));if(orbi_tpm2_nv_counter_advance(submit,&t,t.index,auth,3,&result))return 10;
    for(size_t i=0;i<32;i++)auth[i]=t.auth[i]=(uint8_t)(i+1);
    t.counter=0x0102030405060708ULL;
    if(!orbi_tpm2_nv_counter_advance(submit,&t,t.index,auth,t.counter,&result)||result!=t.counter)return 13;
    uint64_t next_target=t.counter+1;
    if(!orbi_tpm2_nv_counter_advance(submit,&t,t.index,auth,next_target,&result)||result!=next_target)return 14;
    t.fail=1;if(orbi_tpm2_nv_counter_advance(submit,&t,t.index,auth,3,&result))return 11;
    puts("TPM2 NV counter command and rollback-policy tests: PASS");return 0;
}
