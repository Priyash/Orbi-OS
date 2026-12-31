# Common kernel architecture contracts

This directory contains architecture-neutral ABI definitions shared by the x86_64 and AArch64 kernel backends.

## ABI v1

- `arch.h` defines ELF machine identifiers, capability metadata, typed memory-region records and the backend operations table.
- The operations table covers monotonic counter access, deadline timers, interrupt-controller setup and IRQ lifecycle, CPU startup, per-CPU-local pointer access, context switching and cache maintenance.
- Capability validation rejects unknown feature/attribute bits, invalid address ceilings, unsupported page sizes, invalid limits and incomplete callback tables.
- Memory-region validation checks range overflow, physical-address ceilings, W^X, device execute denial and the MMIO device attribute.
- `cpu_local.h` defines a versioned per-CPU record with separate kernel, interrupt and scheduler stacks, current-thread identity, online generation and bounded interrupt/preemption depth. Stack ranges must be valid and disjoint.
- `vm_space.h/.c` manages bounded virtual-address reservations with guarded first-fit placement.
- `physical_pages.h/.c` provides a firmware-neutral first-fit physical page allocator. Usable ranges are rounded inward, reserved ranges outward, physical ceilings and alignment are enforced, and only exact allocations may be freed.
- `vm_mapping.h/.c` composes virtual reservations with backend-provided contiguous physical allocation and per-page mapping callbacks. Allocation is published only after every page maps; partial failures synchronously unmap prior pages, free the physical extent and release the reservation.
- `atomic.h` provides acquire/release 32-bit and 64-bit load/store, fetch-add, compare-exchange and a spinlock.

## VM mapping backend contract

The common adapter is architecture-neutral. Each architecture must supply callbacks for contiguous physical allocation, page mapping, synchronous TLB invalidation and exact physical release. A failed map must leave that VA unmapped; unmap and free callbacks must be infallible. If an architecture cannot guarantee those properties, it must not use this adapter.

All VM-space and physical allocator mutation must be externally serialized. The adapter does not activate page tables, implement remote TLB shootdowns itself, or establish SMP-safe concurrent mapping semantics. Host tests validate transaction and rollback behavior only; they do not prove hardware page-table behavior.

## Validation

Both platform kernel Makefiles run the shared ABI, per-CPU, virtual-space, transactional mapping, atomic and physical-page tests. Transaction tests inject physical allocation failure and a middle-page mapping failure, then assert rollback, absence of a published reservation and exact release behavior.
