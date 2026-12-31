#ifndef ORBI_COMMON_KERNEL_ATOMIC_H
#define ORBI_COMMON_KERNEL_ATOMIC_H

#include <stdint.h>

typedef struct { uint32_t value; } orbi_atomic_u32;
typedef struct { uint64_t value; } orbi_atomic_u64;
typedef struct { uint32_t state; } orbi_spinlock;

static inline uint32_t orbi_atomic_u32_load_acquire(const orbi_atomic_u32 *v) {
    return __atomic_load_n(&v->value, __ATOMIC_ACQUIRE);
}
static inline void orbi_atomic_u32_store_release(orbi_atomic_u32 *v, uint32_t value) {
    __atomic_store_n(&v->value, value, __ATOMIC_RELEASE);
}
static inline uint32_t orbi_atomic_u32_fetch_add(orbi_atomic_u32 *v, uint32_t value) {
    return __atomic_fetch_add(&v->value, value, __ATOMIC_ACQ_REL);
}
static inline int orbi_atomic_u32_compare_exchange(orbi_atomic_u32 *v,
                                                    uint32_t *expected,
                                                    uint32_t desired) {
    return __atomic_compare_exchange_n(&v->value, expected, desired, 0,
                                       __ATOMIC_ACQ_REL, __ATOMIC_ACQUIRE);
}
static inline uint64_t orbi_atomic_u64_load_acquire(const orbi_atomic_u64 *v) {
    return __atomic_load_n(&v->value, __ATOMIC_ACQUIRE);
}
static inline void orbi_atomic_u64_store_release(orbi_atomic_u64 *v, uint64_t value) {
    __atomic_store_n(&v->value, value, __ATOMIC_RELEASE);
}
static inline uint64_t orbi_atomic_u64_fetch_add(orbi_atomic_u64 *v, uint64_t value) {
    return __atomic_fetch_add(&v->value, value, __ATOMIC_ACQ_REL);
}
static inline int orbi_atomic_u64_compare_exchange(orbi_atomic_u64 *v,
                                                    uint64_t *expected,
                                                    uint64_t desired) {
    return __atomic_compare_exchange_n(&v->value, expected, desired, 0,
                                       __ATOMIC_ACQ_REL, __ATOMIC_ACQUIRE);
}
static inline void orbi_spinlock_init(orbi_spinlock *lock) {
    __atomic_store_n(&lock->state, 0U, __ATOMIC_RELAXED);
}
static inline int orbi_spinlock_try_lock(orbi_spinlock *lock) {
    uint32_t expected = 0;
    return __atomic_compare_exchange_n(&lock->state, &expected, 1U, 0,
                                       __ATOMIC_ACQUIRE, __ATOMIC_RELAXED);
}
static inline void orbi_spinlock_lock(orbi_spinlock *lock) {
    while (!orbi_spinlock_try_lock(lock)) {
        while (__atomic_load_n(&lock->state, __ATOMIC_RELAXED) != 0U) {
#if defined(__aarch64__)
            __asm__ volatile("yield" ::: "memory");
#elif defined(__x86_64__)
            __asm__ volatile("pause" ::: "memory");
#else
            __asm__ volatile("" ::: "memory");
#endif
        }
    }
}
static inline void orbi_spinlock_unlock(orbi_spinlock *lock) {
    __atomic_store_n(&lock->state, 0U, __ATOMIC_RELEASE);
}

_Static_assert(sizeof(orbi_atomic_u32) == sizeof(uint32_t), "u32 atomic ABI");
_Static_assert(sizeof(orbi_atomic_u64) == sizeof(uint64_t), "u64 atomic ABI");
_Static_assert(sizeof(orbi_spinlock) == sizeof(uint32_t), "spinlock ABI");

#endif
