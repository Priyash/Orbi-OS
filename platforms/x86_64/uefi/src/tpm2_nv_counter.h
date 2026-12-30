#ifndef ORBI_TPM2_NV_COUNTER_H
#define ORBI_TPM2_NV_COUNTER_H
#include <stddef.h>
#include <stdint.h>
#define ORBI_TPM2_NV_INDEX 0x0180B100U
#define ORBI_TPM2_NV_AUTH_BYTES 32U
#define ORBI_TPM_COUNTER_CONFIG_BYTES 56U
#define ORBI_TPM_COUNTER_CONFIG_HEADER_BYTES 24U
#define ORBI_TPM_COUNTER_CONFIG_ATTRIBUTES 0x00000023U
typedef int (*ORBI_TPM2_SUBMIT)(void *context, const uint8_t *command, size_t command_bytes,
                                uint8_t *response, size_t response_capacity, size_t *response_bytes);
int orbi_tpm2_counter_config_attributes_valid(uint32_t attributes);
int orbi_tpm2_counter_target(uint64_t baseline, uint64_t release_index, uint64_t *target);
int orbi_tpm2_counter_config_parse(const uint8_t *bytes, size_t length, uint64_t *baseline,
                                   uint8_t auth_value[ORBI_TPM2_NV_AUTH_BYTES]);
/* Advances an absolute TPM counter target by at most one. Equal targets are
 * idempotent; rollback and skipped targets are rejected. */

int orbi_tpm2_nv_counter_advance(ORBI_TPM2_SUBMIT submit, void *context, uint32_t nv_index,
                                 const uint8_t auth_value[ORBI_TPM2_NV_AUTH_BYTES],
                                 uint64_t requested_epoch, uint64_t *verified_epoch);
#endif
