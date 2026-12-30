#include "../src/sha256.h"
#include <stdio.h>
#include <string.h>
static int eqhex(const uint8_t d[32],const char *s){static const char h[]="0123456789abcdef";char out[65];for(int i=0;i<32;i++){out[i*2]=h[d[i]>>4];out[i*2+1]=h[d[i]&15];}out[64]=0;return strcmp(out,s)==0;}
int main(void){uint8_t d[32];ORBI_SHA256_CTX c;orbi_sha256("",0,d);if(!eqhex(d,"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"))return 1;orbi_sha256("abc",3,d);if(!eqhex(d,"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"))return 2;orbi_sha256_init(&c);orbi_sha256_update(&c,"a",1);orbi_sha256_update(&c,"bc",2);orbi_sha256_final(&c,d);if(!eqhex(d,"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"))return 3;puts("SHA-256 vectors: PASS");return 0;}
