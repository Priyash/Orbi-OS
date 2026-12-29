#ifndef ORBI_TPM2_NV_COUNTER_H
#define ORBI_TPM2_NV_COUNTER_H
#include <stddef.h>
#include <stdint.h>
#define ORBI_TPM2_NV_INDEX 0x0180B100U
#define ORBI_TPM2_NV_AUTH_BYTES 32U
typedef int (*ORBI_TPM2_SUBMIT)(void *context, const uint8_t *command, size_t command_bytes,
                                uint8_t *response, size_t response_capacity, size_t *response_bytes);
/* Advances only by one release epoch. Equal epochs are idempotent; rollback and
 * skipped epochs are rejected. Returns the verified post-operation counter. */
int orbi_tpm2_nv_counter_advance(ORBI_TPM2_SUBMIT submit, void *context, uint32_t nv_index,
                                 const uint8_t auth_value[ORBI_TPM2_NV_AUTH_BYTES],
                                 uint64_t requested_epoch, uint64_t *verified_epoch);
#endif
