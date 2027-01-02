#include "../src/timer.h"
#include <assert.h>
#include <stdio.h>
#include <string.h>

typedef struct {
    uint64_t frequency;
    uint32_t tval;
    uint32_t control;
    unsigned writes;
} fake_timer;

static uint64_t read_frequency(void *context) {
    return ((fake_timer *)context)->frequency;
}
static void write_tval(void *context, uint32_t ticks) {
    fake_timer *fake = (fake_timer *)context;
    fake->tval = ticks;
    ++fake->writes;
}
static void write_control(void *context, uint32_t control) {
    fake_timer *fake = (fake_timer *)context;
    fake->control = control;
    ++fake->writes;
}

int main(void) {
    fake_timer fake = {100000000U, 0, 0, 0};
    orbi_aarch64_timer timer;
    orbi_aarch64_timer_ops ops = {read_frequency, write_tval, write_control, &fake};
    memset(&timer, 0xa5, sizeof(timer));
    assert(orbi_aarch64_timer_init(&timer, &ops));
    assert(orbi_aarch64_timer_frequency(&timer) == 100000000U);
    assert(fake.control == 0 && !timer.armed);
    assert(!orbi_aarch64_timer_arm(&timer, 0));
    assert(!orbi_aarch64_timer_arm(&timer, ORBI_AARCH64_TIMER_MAX_TICKS + 1U));
    assert(orbi_aarch64_timer_arm(&timer, 12345));
    assert(fake.tval == 12345 && fake.control == 1);
    assert(timer.armed && timer.armed_ticks == 12345);
    assert(orbi_aarch64_timer_stop(&timer));
    assert(fake.control == 0 && !timer.armed && timer.armed_ticks == 0);
    fake.frequency = 0;
    assert(!orbi_aarch64_timer_init(&timer, &ops));
    assert(orbi_aarch64_timer_frequency(&timer) == 0);
    assert(!orbi_aarch64_timer_stop(&timer));
    assert(!orbi_aarch64_timer_init(NULL, &ops));
    assert(!orbi_aarch64_timer_init(&timer, NULL));
    puts("AArch64 physical timer contract: PASS");
    return 0;
}
