#include "exceptions.h"
#include <stddef.h>

typedef struct {
    uint64_t vector;
    uint64_t esr;
    uint64_t elr;
    uint64_t far;
    uint64_t spsr;
    uint64_t x[31];
} orbi_aarch64_exception_record;

volatile orbi_aarch64_exception_record orbi_aarch64_last_exception;
extern const uint8_t orbi_aarch64_vectors[];

void orbi_aarch64_install_vectors(void) {
    uintptr_t address = (uintptr_t)orbi_aarch64_vectors;
    __asm__ volatile("msr vbar_el1, %0\n\tisb" :: "r"(address) : "memory");
}

__attribute__((noreturn))
void orbi_aarch64_exception_dispatch(uint64_t vector, const uint64_t *registers) {
    uint64_t esr, elr, far, spsr;
    if (!registers) for (;;) __asm__ volatile("wfe");
    __asm__ volatile("mrs %0, esr_el1" : "=r"(esr));
    __asm__ volatile("mrs %0, elr_el1" : "=r"(elr));
    __asm__ volatile("mrs %0, far_el1" : "=r"(far));
    __asm__ volatile("mrs %0, spsr_el1" : "=r"(spsr));
    orbi_aarch64_last_exception.vector = vector;
    orbi_aarch64_last_exception.esr = esr;
    orbi_aarch64_last_exception.elr = elr;
    orbi_aarch64_last_exception.far = far;
    orbi_aarch64_last_exception.spsr = spsr;
    for (size_t i = 0; i < 31; ++i)
        orbi_aarch64_last_exception.x[i] = registers[i];
    __asm__ volatile("dsb sy" ::: "memory");
    for (;;) __asm__ volatile("wfe");
}
