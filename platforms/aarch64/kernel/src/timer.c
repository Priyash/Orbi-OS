#include "timer.h"

int orbi_aarch64_timer_init(orbi_aarch64_timer *timer,
                            const orbi_aarch64_timer_ops *ops) {
    uint64_t frequency;
    if (!timer) return 0;
    timer->initialized = 0;
    timer->armed = 0;
    timer->armed_ticks = 0;
    timer->frequency_hz = 0;
    if (!ops || !ops->read_frequency || !ops->write_tval ||
        !ops->write_control) return 0;
    frequency = ops->read_frequency(ops->context);
    if (frequency == 0) return 0;
    timer->ops = *ops;
    timer->frequency_hz = frequency;
    timer->initialized = 1;
    timer->ops.write_control(timer->ops.context, 0);
    return 1;
}

int orbi_aarch64_timer_arm(orbi_aarch64_timer *timer, uint32_t ticks) {
    if (!timer || !timer->initialized || ticks == 0 ||
        ticks > ORBI_AARCH64_TIMER_MAX_TICKS) return 0;
    timer->ops.write_control(timer->ops.context, 0);
    timer->ops.write_tval(timer->ops.context, ticks);
    timer->ops.write_control(timer->ops.context, 1);
    timer->armed_ticks = ticks;
    timer->armed = 1;
    return 1;
}

int orbi_aarch64_timer_stop(orbi_aarch64_timer *timer) {
    if (!timer || !timer->initialized) return 0;
    timer->ops.write_control(timer->ops.context, 0);
    timer->armed_ticks = 0;
    timer->armed = 0;
    return 1;
}

uint64_t orbi_aarch64_timer_frequency(const orbi_aarch64_timer *timer) {
    return timer && timer->initialized ? timer->frequency_hz : 0;
}

uint64_t orbi_aarch64_timer_native_frequency(void *context) {
    uint64_t value;
    (void)context;
#if defined(__aarch64__)
    __asm__ volatile("mrs %0, cntfrq_el0" : "=r"(value));
    return value;
#else
    return 0;
#endif
}

void orbi_aarch64_timer_native_write_tval(void *context, uint32_t ticks) {
    (void)context;
#if defined(__aarch64__)
    __asm__ volatile("msr cntp_tval_el0, %0\n\tisb" :: "r"((uint64_t)ticks) : "memory");
#else
    (void)ticks;
#endif
}

void orbi_aarch64_timer_native_write_control(void *context, uint32_t control) {
    (void)context;
#if defined(__aarch64__)
    __asm__ volatile("msr cntp_ctl_el0, %0\n\tisb" :: "r"((uint64_t)(control & 1U)) : "memory");
#else
    (void)control;
#endif
}
