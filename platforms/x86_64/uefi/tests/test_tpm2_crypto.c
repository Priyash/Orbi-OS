#include "../src/tpm2_crypto.h"
#include <stdio.h>
#include <string.h>
static int hex_eq(const uint8_t *p,const char *hex,size_t n){
    static const char h[]="0123456789abcdef";
    for(size_t i=0;i<n;i++) if(h[p[i]>>4]!=hex[i*2]||h[p[i]&15]!=hex[i*2+1]) return 0;
    return hex[n*2]==0;
}
static void dump_hex(const uint8_t *p,size_t n){
    for(size_t i=0;i<n;i++) printf("%02x",p[i]);
    putchar('\n');
}
int main(void){
    uint8_t key[32],u[16],v[16],out[32],long_out[48],hkey[20];
    memset(hkey,0x0b,sizeof(hkey));
    orbi_tpm2_hmac_sha256(hkey,sizeof(hkey),(const uint8_t *)"Hi There",8,out);
    if(!hex_eq(out,"b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7",32)){fputs("HMAC RFC 4231 vector mismatch: ",stderr);dump_hex(out,32);return 1;}
    for(size_t i=0;i<32;i++) key[i]=(uint8_t)i;
    for(size_t i=0;i<16;i++){u[i]=(uint8_t)i;v[i]=(uint8_t)(i+16);}
    if(!orbi_tpm2_kdfa_sha256(key,sizeof(key),"ATH",u,sizeof(u),v,sizeof(v),256,out,sizeof(out))) return 2;
    if(!hex_eq(out,"77a1618c6f9605799ff20951f43679f598311544e3d4576cf2d7b6f013bca848",32)){fputs("KDFa 256-bit vector mismatch: ",stderr);dump_hex(out,32);return 3;}
    if(!orbi_tpm2_kdfa_sha256(key,sizeof(key),"ATH",u,sizeof(u),v,sizeof(v),384,long_out,sizeof(long_out))) return 4;
    /* KDFa binds the requested output bit length into every HMAC block. */
    fputs("KDFa 384 actual: ",stderr);dump_hex(long_out,48);
    if(!hex_eq(long_out,"01a00752311e38ce6c1a0a51201b3908398b71967aa5f56ab5cfabb66714beb83b750ebbc518c3a0051720ed1378449b",48)){fputs("KDFa 384-bit vector mismatch: ",stderr);dump_hex(long_out,48);return 5;}
    if(orbi_tpm2_kdfa_sha256(key,sizeof(key),"ATH",u,sizeof(u),v,sizeof(v),257,out,sizeof(out))) return 6;
    if(orbi_tpm2_kdfa_sha256(key,sizeof(key),"ATH",u,sizeof(u),v,sizeof(v),256,out,31)) return 7;
    if(orbi_tpm2_kdfa_sha256(NULL,0,"ATH",u,sizeof(u),v,sizeof(v),256,out,sizeof(out))) return 8;
    if(orbi_tpm2_kdfa_sha256(key,sizeof(key),"ATH",NULL,1,v,sizeof(v),256,out,sizeof(out))) return 9;
    orbi_tpm2_secure_zero(out,sizeof(out));
    for(size_t i=0;i<sizeof(out);i++) if(out[i]) return 10;
    puts("TPM2 HMAC/KDFa SHA-256 vectors: PASS");
    return 0;
}
