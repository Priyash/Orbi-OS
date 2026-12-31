# Milestone 5.3 — Kernel runtime, isolation and system-service foundation

**Status: IN PROGRESS.** This milestone follows the AArch64 platform port (5.2). It defines the next kernel-runtime layer; no production kernel runtime or complete OS is claimed.

## Authored foundation

- [x] Define shared architecture backend ABI v1 for x86_64, AArch64 and experimental RISC-V machine identifiers.
- [x] Define strict capability and memory-region validation, including physical bounds, W^X and device execute denial.
- [x] Define versioned per-CPU local state with isolated kernel/interrupt/scheduler stack ranges, online generation and bounded interrupt/preemption depths.
- [x] Implement a bounded common virtual-address reservation allocator with page alignment, first-fit placement, guard-page reservations, permission validation, exact-release semantics and overflow/overlap adversarial tests.
- [x] Revalidate caller-visible VM-space metadata before every reserve/allocate/release operation; reject corrupted region counts, invalid region state, unordered/overlapping reservations and malformed ranges before indexing the region array. Reserve the null page by requiring the managed virtual range to start above address zero.
- [x] Add architecture-neutral acquire/release 32-bit and 64-bit atomic operations, compare-exchange, fetch-add and a spinlock primitive with host tests in both platform targets.
- [x] Add CPU-local pointer set/get operations to the architecture backend contract.
- [x] Integrate common ABI and per-CPU contract tests into both x86_64 and AArch64 host-test targets.
- [ ] Implement and hardware-test x86_64 and AArch64 backend operations, including counter, timer, interrupt, CPU-local register, context switch and cache maintenance.
- [x] Implement a common virtual-address reservation API with bounded region bookkeeping, guarded first-fit placement, W^X/device permission checks, exact release and caller-serialized mutation; implement acquire/release 32/64-bit atomics, compare-exchange, fetch-add and spinlocks.
- [x] Implement a shared physical-page allocator over firmware-neutral usable/reserved ranges with inward usable-page rounding, outward reserved-page rounding, physical ceilings, aligned first-fit allocation, exact frees, coalescing and adversarial tests in both platform host-test targets.
- [x] Add checked AArch64 4KB page unmapping, preserve intermediate-table lifetime, and expose an explicit invalidation callback; provide an inner-shareable EL1 per-VA TLBI primitive and host tests for map/unmap/reuse and callback ordering. The common virtual-reservation API is not yet wired to this architecture backend.
- [ ] Reserve kernel, stack, handoff, DTB, memory-map and page-table memory before exposing pages to the allocator.
- [ ] Activate page tables only after proving code, active stacks, return path, vectors and handoff mappings remain valid at unchanged virtual addresses.
- [ ] Add guard pages, per-CPU interrupt stacks and stack-overflow negative tests.
- [ ] Implement exception/interrupt dispatch, IRQ masking/EOI, timer tick and fault containment.
- [ ] Implement preemptive scheduler, thread lifecycle, address spaces and audited context switching.
- [ ] Implement capability-based IPC, shared-memory mapping, wait/notification primitives and service restart policy.
- [ ] Add QEMU tests for timer delivery, exception dispatch, SMP startup, context switching and memory isolation.

## Validation boundary

The shared interfaces and host contract tests are not architecture backends. AArch64 page-table map/unmap and the per-VA TLBI primitive are implemented as a builder/backend foundation, but no production address space is activated and the common VM reservation API is not yet wired to it. The AArch64 MMU activation routine remains linked but uncalled; the UEFI-to-kernel transfer path remains compile-time disabled. No timer interrupt, GICv3, PSCI CPU start, scheduler, context switch or user address-space isolation is claimed as working until QEMU and target evidence exists.

The TPM2 protected-authorization workstream remains a separate cross-cutting production security gate. Production boot stays disabled until that gate and all platform-specific trust requirements pass.
