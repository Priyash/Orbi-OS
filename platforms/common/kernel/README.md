# Common kernel architecture contracts

This directory contains architecture-neutral ABI definitions shared by the x86_64 and AArch64 kernel backends.

## ABI v1

- `arch.h` defines ELF machine identifiers, capability metadata, typed memory-region records and the backend operations table.
- The operations table covers monotonic counter access, deadline timers, interrupt-controller setup and IRQ lifecycle, CPU startup, per-CPU-local pointer access, context switching and cache maintenance.
- Capability validation rejects unknown feature/attribute bits, invalid address ceilings, unsupported page sizes, invalid limits and incomplete callback tables.
- Memory-region validation checks range overflow, physical-address ceilings, W^X, device execute denial and the MMIO device attribute.
- `cpu_local.h` defines a versioned per-CPU record with separate kernel, interrupt and scheduler stacks, current-thread identity, online generation and bounded interrupt/preemption depth. Stack ranges must be valid and disjoint.
- `vm_space.h/.c` manages bounded virtual-address reservations with guarded first-fit placement. It does not install PTEs; callers must serialize mutations.
- `physical_pages.h/.c` provides a firmware-neutral first-fit physical page allocator. Usable ranges are rounded inward, reserved ranges outward, physical ceilings and alignment are enforced, and only exact allocations may be freed.
- `vm_space.h/.c` provide a bounded virtual-address reservation planner with first-fit allocation, alignment, guard-page reservations, W^X/device permission checks and exact release. It does not allocate physical pages or install page-table entries.
- `atomic.h` provides acquire/release 32-bit and 64-bit load/store, fetch-add, compare-exchange and a spinlock. Architecture-specific pause/yield hints are selected at compile time.

The contract is intentionally separate from implementation. x86_64 and AArch64 backends must provide audited operations; a passing host contract test does not prove hardware behavior or a working context switch.

## Validation

Both platform kernel Makefiles compile and run the shared ABI, per-CPU, virtual-space, atomic and physical-page tests during `make host-test`. The tests exercise architecture identifiers, invalid capability tables, memory range overflow, W^X/device permissions, per-CPU stack overlap, VM metadata corruption/capacity exhaustion, guarded allocation, exact physical frees and reservation rounding.
