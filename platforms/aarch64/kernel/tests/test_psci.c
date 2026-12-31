#include "psci.h"
#include <assert.h>
#include <stdint.h>
#include <string.h>

typedef struct { uint32_t fid; uint64_t a0,a1,a2; int64_t result; unsigned calls; } fake;
static int64_t invoke(void *ctx,uint32_t fid,uint64_t a0,uint64_t a1,uint64_t a2){
    fake *f=(fake *)ctx;f->fid=fid;f->a0=a0;f->a1=a1;f->a2=a2;f->calls++;return f->result;
}
int main(void){
    orbi_psci_client client;fake f={0};uint16_t major=0,minor=0;
    assert(!orbi_psci_client_init(0,ORBI_PSCI_CONDUIT_SMC,invoke,&f));
    assert(!orbi_psci_client_init(&client,(orbi_psci_conduit)3,invoke,&f));
    assert(!orbi_psci_client_init(&client,ORBI_PSCI_CONDUIT_SMC,0,&f));
    assert(orbi_psci_client_init(&client,ORBI_PSCI_CONDUIT_SMC,invoke,&f));
    f.result=0x00010001;
    assert(orbi_psci_get_version(&client,&major,&minor));
    assert(major==1&&minor==1&&f.fid==ORBI_PSCI_VERSION_FID);
    f.result=ORBI_PSCI_SUCCESS;
    assert(orbi_psci_cpu_on(&client,0x0000000100020003ULL,0x80000,0x55)==0);
    assert(f.fid==ORBI_PSCI_CPU_ON_64_FID&&f.a0==0x0000000100020003ULL&&f.a1==0x80000&&f.a2==0x55);
    assert(orbi_psci_cpu_on(&client,0,0,0)==ORBI_PSCI_INVALID_PARAMETERS);
    assert(orbi_psci_cpu_on(&client,0,3,0)==ORBI_PSCI_INVALID_PARAMETERS);
    assert(orbi_psci_cpu_on(&client,0,ORBI_PSCI_MAX_ENTRY_ADDRESS,0)==ORBI_PSCI_INVALID_PARAMETERS);
    assert(orbi_psci_cpu_on(&client,1ULL<<40,0x80000,0)==ORBI_PSCI_INVALID_PARAMETERS);
    f.result=ORBI_PSCI_ALREADY_ON;
    assert(orbi_psci_cpu_on(&client,1,0x80000,0)==ORBI_PSCI_ALREADY_ON);
    f.result=ORBI_PSCI_SUCCESS;
    assert(orbi_psci_system_off(&client)==0&&f.fid==ORBI_PSCI_SYSTEM_OFF_FID);
    assert(orbi_psci_system_reset(&client)==0&&f.fid==ORBI_PSCI_SYSTEM_RESET_FID);
    f.result=-1;assert(!orbi_psci_get_version(&client,&major,&minor));
    assert(orbi_psci_native_invoke(0,ORBI_PSCI_VERSION_FID,0,0,0)==ORBI_PSCI_INVALID_PARAMETERS);
    return 0;
}
