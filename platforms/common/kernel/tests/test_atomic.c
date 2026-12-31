#include "../atomic.h"
#include <assert.h>
#include <stdint.h>
#include <stdio.h>

int main(void) {
    orbi_atomic_u32 a32 = {0};
    orbi_atomic_u64 a64 = {0};
    orbi_spinlock lock;
    uint32_t expected32 = 0;
    uint64_t expected64 = 0;

    assert(orbi_atomic_u32_load_acquire(&a32) == 0);
    orbi_atomic_u32_store_release(&a32, 7);
    assert(orbi_atomic_u32_load_acquire(&a32) == 7);
    assert(orbi_atomic_u32_fetch_add(&a32, 5) == 7);
    assert(orbi_atomic_u32_load_acquire(&a32) == 12);
    assert(!orbi_atomic_u32_compare_exchange(&a32, &expected32, 99));
    assert(expected32 == 12);
    expected32 = 12;
    assert(orbi_atomic_u32_compare_exchange(&a32, &expected32, 99));
    assert(orbi_atomic_u32_load_acquire(&a32) == 99);

    assert(orbi_atomic_u64_load_acquire(&a64) == 0);
    orbi_atomic_u64_store_release(&a64, 0x100000001ULL);
    assert(orbi_atomic_u64_fetch_add(&a64, 9) == 0x100000001ULL);
    expected64 = 0x10000000aULL;
    assert(orbi_atomic_u64_compare_exchange(&a64, &expected64, 0x200000002ULL));
    assert(orbi_atomic_u64_load_acquire(&a64) == 0x200000002ULL);

    orbi_spinlock_init(&lock);
    assert(orbi_spinlock_try_lock(&lock));
    assert(!orbi_spinlock_try_lock(&lock));
    orbi_spinlock_unlock(&lock);
    assert(orbi_spinlock_try_lock(&lock));
    orbi_spinlock_unlock(&lock);

    puts("Common atomic and spinlock contract tests: PASS");
    return 0;
}
