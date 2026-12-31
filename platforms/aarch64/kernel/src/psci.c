#include "psci.h"

#define MPIDR_AFFINITY_MASK 0x000000ff00ffffffULL

static int client_valid(const orbi_psci_client *client) {
    return client && client->invoke &&
           (client->conduit == ORBI_PSCI_CONDUIT_SMC ||
            client->conduit == ORBI_PSCI_CONDUIT_HVC);
}

int orbi_psci_client_init(orbi_psci_client *client, orbi_psci_conduit conduit,
                          orbi_psci_invoke_fn invoke, void *context) {
    if (!client) return 0;
    client->invoke = 0;
    client->context = 0;
    client->conduit = 0;
    if (!invoke || (conduit != ORBI_PSCI_CONDUIT_SMC &&
                    conduit != ORBI_PSCI_CONDUIT_HVC)) return 0;
    client->invoke = invoke;
    client->context = context;
    client->conduit = conduit;
    return 1;
}

int orbi_psci_get_version(const orbi_psci_client *client, uint16_t *major,
                          uint16_t *minor) {
    int64_t result;
    if (!client_valid(client) || !major || !minor) return 0;
    result = client->invoke(client->context, ORBI_PSCI_VERSION_FID, 0, 0, 0);
    if (result < 0 || (uint32_t)result == 0xffffffffU) return 0;
    *major = (uint16_t)(((uint32_t)result >> 16) & 0xffffU);
    *minor = (uint16_t)((uint32_t)result & 0xffffU);
    return *major != 0;
}

int orbi_psci_cpu_on(const orbi_psci_client *client, uint64_t target_mpidr,
                     uint64_t entry_address, uint64_t context_id) {
    const uint64_t allowed_mpidr_bits = MPIDR_AFFINITY_MASK | (1ULL << 24);
    if (!client_valid(client) || (target_mpidr & ~allowed_mpidr_bits) != 0 ||
        (entry_address & 3U) != 0 || entry_address == 0 ||
        entry_address >= ORBI_PSCI_MAX_ENTRY_ADDRESS) return ORBI_PSCI_INVALID_PARAMETERS;
    return (int)client->invoke(client->context, ORBI_PSCI_CPU_ON_64_FID,
                               target_mpidr, entry_address, context_id);
}

int orbi_psci_system_off(const orbi_psci_client *client) {
    if (!client_valid(client)) return ORBI_PSCI_INVALID_PARAMETERS;
    return (int)client->invoke(client->context, ORBI_PSCI_SYSTEM_OFF_FID, 0, 0, 0);
}

int orbi_psci_system_reset(const orbi_psci_client *client) {
    if (!client_valid(client)) return ORBI_PSCI_INVALID_PARAMETERS;
    return (int)client->invoke(client->context, ORBI_PSCI_SYSTEM_RESET_FID, 0, 0, 0);
}

int64_t orbi_psci_native_invoke(void *context, uint32_t function_id,
                                uint64_t arg0, uint64_t arg1, uint64_t arg2) {
    const orbi_psci_conduit *conduit = (const orbi_psci_conduit *)context;
    if (!conduit) return ORBI_PSCI_INVALID_PARAMETERS;
#if defined(__aarch64__)
    register uint64_t x0 __asm__("x0") = function_id;
    register uint64_t x1 __asm__("x1") = arg0;
    register uint64_t x2 __asm__("x2") = arg1;
    register uint64_t x3 __asm__("x3") = arg2;
    if (*conduit == ORBI_PSCI_CONDUIT_SMC)
        __asm__ volatile("smc #0" : "+r"(x0) : "r"(x1), "r"(x2), "r"(x3) : "memory");
    else if (*conduit == ORBI_PSCI_CONDUIT_HVC)
        __asm__ volatile("hvc #0" : "+r"(x0) : "r"(x1), "r"(x2), "r"(x3) : "memory");
    else return ORBI_PSCI_INVALID_PARAMETERS;
    return (int64_t)x0;
#else
    (void)function_id; (void)arg0; (void)arg1; (void)arg2;
    return ORBI_PSCI_NOT_SUPPORTED;
#endif
}
