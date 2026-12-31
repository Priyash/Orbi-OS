#ifndef ORBI_AARCH64_PSCI_H
#define ORBI_AARCH64_PSCI_H
#include <stdint.h>

#define ORBI_PSCI_VERSION_FID 0x84000000U
#define ORBI_PSCI_CPU_ON_64_FID 0xc4000003U
#define ORBI_PSCI_SYSTEM_OFF_FID 0x84000008U
#define ORBI_PSCI_SYSTEM_RESET_FID 0x84000009U
#define ORBI_PSCI_SUCCESS 0
#define ORBI_PSCI_NOT_SUPPORTED (-1)
#define ORBI_PSCI_INVALID_PARAMETERS (-2)
#define ORBI_PSCI_DENIED (-3)
#define ORBI_PSCI_ALREADY_ON (-4)
#define ORBI_PSCI_ON_PENDING (-5)
#define ORBI_PSCI_INTERNAL_FAILURE (-6)
#define ORBI_PSCI_NOT_PRESENT (-7)
#define ORBI_PSCI_DISABLED (-8)
#define ORBI_PSCI_INVALID_ADDRESS (-9)
#define ORBI_PSCI_MAX_ENTRY_ADDRESS (1ULL << 48)

typedef enum {
    ORBI_PSCI_CONDUIT_SMC = 1,
    ORBI_PSCI_CONDUIT_HVC = 2
} orbi_psci_conduit;

typedef int64_t (*orbi_psci_invoke_fn)(void *context, uint32_t function_id,
                                       uint64_t arg0, uint64_t arg1,
                                       uint64_t arg2);

typedef struct {
    orbi_psci_invoke_fn invoke;
    void *context;
    orbi_psci_conduit conduit;
} orbi_psci_client;

/* The invoke callback is the only firmware boundary; host tests use a fake
 * conduit and the AArch64 backend supplies the SMC/HVC instruction wrapper.
 */
int orbi_psci_client_init(orbi_psci_client *client, orbi_psci_conduit conduit,
                          orbi_psci_invoke_fn invoke, void *context);
int orbi_psci_get_version(const orbi_psci_client *client, uint16_t *major,
                          uint16_t *minor);
int orbi_psci_cpu_on(const orbi_psci_client *client, uint64_t target_mpidr,
                     uint64_t entry_address, uint64_t context_id);
int orbi_psci_system_off(const orbi_psci_client *client);
int orbi_psci_system_reset(const orbi_psci_client *client);
int64_t orbi_psci_native_invoke(void *context, uint32_t function_id,
                                uint64_t arg0, uint64_t arg1, uint64_t arg2);
#endif
