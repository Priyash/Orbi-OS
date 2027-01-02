#ifndef ORBI_AARCH64_TIMER_H
#define ORBI_AARCH64_TIMER_H
#include <stdint.h>

#define ORBI_AARCH64_TIMER_MAX_TICKS 0x7fffffffU

typedef struct {
    uint64_t (*read_frequency)(void *context);
    void (*write_tval)(void *context, uint32_t ticks);
    void (*write_control)(void *context, uint32_t control);
    void *context;
} orbi_aarch64_timer_ops;

typedef struct {
    orbi_aarch64_timer_ops ops;
    uint64_t frequency_hz;
    uint32_t armed_ticks;
    uint8_t initialized;
    uint8_t armed;
} orbi_aarch64_timer;

int orbi_aarch64_timer_init(orbi_aarch64_timer *timer,
                            const orbi_aarch64_timer_ops *ops);
int orbi_aarch64_timer_arm(orbi_aarch64_timer *timer, uint32_t ticks);
int orbi_aarch64_timer_stop(orbi_aarch64_timer *timer);
uint64_t orbi_aarch64_timer_frequency(const orbi_aarch64_timer *timer);

/* Native EL1 physical timer register accessors. */
uint64_t orbi_aarch64_timer_native_frequency(void *context);
void orbi_aarch64_timer_native_write_tval(void *context, uint32_t ticks);
void orbi_aarch64_timer_native_write_control(void *context, uint32_t control);
#endif
