use crate::{KernelHandoff, MemoryKind, MemoryRegion, RuntimeError, MAX_X86_64_PHYSICAL_ADDRESS};

pub const PAGE_SIZE: u64 = 4096;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PageRange {
    pub base: u64,
    pub pages: u64,
}

impl PageRange {
    pub fn end_exclusive(self) -> Result<u64, RuntimeError> {
        if self.base == 0 || self.pages == 0 || self.base % PAGE_SIZE != 0 {
            return Err(RuntimeError::InvalidInput);
        }
        let bytes = self
            .pages
            .checked_mul(PAGE_SIZE)
            .ok_or(RuntimeError::InvalidInput)?;
        self.base
            .checked_add(bytes)
            .ok_or(RuntimeError::InvalidInput)
    }
}

/// Fixed-capacity physical page allocator. It owns only explicitly usable RAM;
/// firmware, MMIO, ACPI NVS and reserved ranges are never admitted.
pub struct PageAllocator<const N: usize, const A: usize = 1024> {
    free: [Option<PageRange>; N],
    len: usize,
    allocated: [Option<PageRange>; A],
    allocated_len: usize,
}

impl<const N: usize, const A: usize> PageAllocator<N, A> {
    pub const fn new() -> Self {
        Self {
            free: [None; N],
            len: 0,
            allocated: [None; A],
            allocated_len: 0,
        }
    }

    /// Builds the free-page set from a validated kernel handoff and excludes
    /// every page occupied by the kernel image before the allocator is exposed.
    pub fn from_kernel_handoff(
        regions: &[MemoryRegion],
        handoff: &KernelHandoff,
    ) -> Result<Self, RuntimeError> {
        handoff.validate(regions)?;
        // The UEFI map must classify the already-allocated kernel pages as
        // Loader memory. Only Conventional/Usable ranges enter the free set,
        // so reserving the kernel a second time would be both redundant and
        // incorrect (it is intentionally absent from that set).
        Self::from_memory_map(regions)
    }

    pub fn from_memory_map(regions: &[MemoryRegion]) -> Result<Self, RuntimeError> {
        let mut allocator = Self::new();
        let mut previous_end = 0u64;
        for region in regions {
            let end = region.end_exclusive()?;
            if region.base < previous_end || end - 1 > MAX_X86_64_PHYSICAL_ADDRESS {
                return Err(RuntimeError::InvalidInput);
            }
            previous_end = end;
            if region.kind != MemoryKind::Usable {
                continue;
            }
            let aligned_base = region
                .base
                .checked_add(PAGE_SIZE - 1)
                .ok_or(RuntimeError::InvalidInput)?
                & !(PAGE_SIZE - 1);
            let aligned_base = aligned_base.max(PAGE_SIZE);
            let aligned_end = end & !(PAGE_SIZE - 1);
            if aligned_base < aligned_end {
                allocator.insert_range(PageRange {
                    base: aligned_base,
                    pages: (aligned_end - aligned_base) / PAGE_SIZE,
                })?;
            }
        }
        Ok(allocator)
    }

    pub const fn free_range_count(&self) -> usize {
        self.len
    }

    pub fn free_pages(&self) -> u64 {
        self.free[..self.len]
            .iter()
            .flatten()
            .fold(0u64, |total, range| total.saturating_add(range.pages))
    }

    pub fn allocate_page(&mut self) -> Result<u64, RuntimeError> {
        self.allocate_pages(1)
    }

    /// Allocates a contiguous run of physical pages from the first fitting range.
    pub fn allocate_pages(&mut self, pages: u64) -> Result<u64, RuntimeError> {
        if pages == 0 {
            return Err(RuntimeError::InvalidInput);
        }
        if self.allocated_len == A {
            return Err(RuntimeError::CapacityExceeded);
        }
        let bytes = pages
            .checked_mul(PAGE_SIZE)
            .ok_or(RuntimeError::InvalidInput)?;
        for index in 0..self.len {
            let range = self.free[index].ok_or(RuntimeError::InvalidInput)?;
            if range.pages < pages {
                continue;
            }
            let allocated = range.base;
            let remaining_base = range
                .base
                .checked_add(bytes)
                .ok_or(RuntimeError::InvalidInput)?;
            if range.pages == pages {
                self.remove_range(index);
            } else {
                self.free[index] = Some(PageRange {
                    base: remaining_base,
                    pages: range.pages - pages,
                });
            }
            self.allocated[self.allocated_len] = Some(PageRange {
                base: allocated,
                pages,
            });
            self.allocated_len += 1;
            return Ok(allocated);
        }
        Err(RuntimeError::CapacityExceeded)
    }

    /// Permanently excludes a page-aligned interval from the free set.
    pub fn reserve(&mut self, base: u64, pages: u64) -> Result<(), RuntimeError> {
        let requested = PageRange { base, pages };
        let end = requested.end_exclusive()?;
        if end - 1 > MAX_X86_64_PHYSICAL_ADDRESS {
            return Err(RuntimeError::InvalidInput);
        }
        for index in 0..self.len {
            let range = self.free[index].ok_or(RuntimeError::InvalidInput)?;
            let range_end = range.end_exclusive()?;
            if base < range.base || end > range_end {
                continue;
            }
            let left_pages = (base - range.base) / PAGE_SIZE;
            let right_pages = (range_end - end) / PAGE_SIZE;
            match (left_pages, right_pages) {
                (0, 0) => self.remove_range(index),
                (0, right) => {
                    self.free[index] = Some(PageRange {
                        base: end,
                        pages: right,
                    });
                }
                (left, 0) => {
                    self.free[index] = Some(PageRange {
                        base: range.base,
                        pages: left,
                    });
                }
                (left, right) => {
                    if self.len == N {
                        return Err(RuntimeError::CapacityExceeded);
                    }
                    for move_index in (index + 1..=self.len).rev() {
                        self.free[move_index] = self.free[move_index - 1];
                    }
                    self.free[index] = Some(PageRange {
                        base: range.base,
                        pages: left,
                    });
                    self.free[index + 1] = Some(PageRange {
                        base: end,
                        pages: right,
                    });
                    self.len += 1;
                }
            }
            return Ok(());
        }
        Err(RuntimeError::InvalidInput)
    }

    /// Returns one page only if it belongs to a live allocation from this allocator.
    /// The allocation record is split when a page is released from its middle.
    pub fn release_page(&mut self, base: u64) -> Result<(), RuntimeError> {
        let page = PageRange { base, pages: 1 };
        let page_end = page.end_exclusive()?;
        let index = self.allocated[..self.allocated_len]
            .iter()
            .position(|entry| {
                entry.is_some_and(|range| {
                    range
                        .end_exclusive()
                        .is_ok_and(|end| range.base <= base && page_end <= end)
                })
            })
            .ok_or(RuntimeError::InvalidInput)?;
        let allocation = self.allocated[index].ok_or(RuntimeError::InvalidInput)?;
        let allocation_end = allocation.end_exclusive()?;
        let split_middle = base > allocation.base && page_end < allocation_end;
        if split_middle && self.allocated_len == A {
            return Err(RuntimeError::CapacityExceeded);
        }

        // Insert first so an exhausted free-range table cannot lose the allocation record.
        self.insert_range(page)?;
        if allocation.pages == 1 {
            self.remove_allocation(index);
        } else if base == allocation.base {
            self.allocated[index] = Some(PageRange {
                base: page_end,
                pages: allocation.pages - 1,
            });
        } else if page_end == allocation_end {
            self.allocated[index] = Some(PageRange {
                base: allocation.base,
                pages: allocation.pages - 1,
            });
        } else {
            let left_pages = (base - allocation.base) / PAGE_SIZE;
            let right_pages = (allocation_end - page_end) / PAGE_SIZE;
            self.allocated[index] = Some(PageRange {
                base: allocation.base,
                pages: left_pages,
            });
            for move_index in (index + 1..=self.allocated_len).rev() {
                self.allocated[move_index] = self.allocated[move_index - 1];
            }
            self.allocated[index + 1] = Some(PageRange {
                base: page_end,
                pages: right_pages,
            });
            self.allocated_len += 1;
        }
        Ok(())
    }

    pub const fn allocated_range_count(&self) -> usize {
        self.allocated_len
    }

    fn remove_allocation(&mut self, index: usize) {
        for move_index in index..self.allocated_len - 1 {
            self.allocated[move_index] = self.allocated[move_index + 1];
        }
        self.allocated_len -= 1;
        self.allocated[self.allocated_len] = None;
    }

    fn insert_range(&mut self, mut range: PageRange) -> Result<(), RuntimeError> {
        let range_end = range.end_exclusive()?;
        if range_end - 1 > MAX_X86_64_PHYSICAL_ADDRESS {
            return Err(RuntimeError::InvalidInput);
        }
        let mut index = 0;
        while index < self.len
            && self.free[index].ok_or(RuntimeError::InvalidInput)?.base < range.base
        {
            index += 1;
        }
        if index < self.len {
            let next = self.free[index].ok_or(RuntimeError::InvalidInput)?;
            if range_end > next.base {
                return Err(RuntimeError::InvalidInput);
            }
        }
        if index > 0 {
            let previous = self.free[index - 1].ok_or(RuntimeError::InvalidInput)?;
            let previous_end = previous.end_exclusive()?;
            if previous_end > range.base {
                return Err(RuntimeError::InvalidInput);
            }
            if previous_end == range.base {
                let merged_pages = previous
                    .pages
                    .checked_add(range.pages)
                    .ok_or(RuntimeError::InvalidInput)?;
                self.free[index - 1] = Some(PageRange {
                    base: previous.base,
                    pages: merged_pages,
                });
                if index < self.len {
                    let next = self.free[index].ok_or(RuntimeError::InvalidInput)?;
                    let merged_end = self.free[index - 1]
                        .ok_or(RuntimeError::InvalidInput)?
                        .end_exclusive()?;
                    if merged_end == next.base {
                        let total = merged_pages
                            .checked_add(next.pages)
                            .ok_or(RuntimeError::InvalidInput)?;
                        self.free[index - 1] = Some(PageRange {
                            base: previous.base,
                            pages: total,
                        });
                        self.remove_range(index);
                    }
                }
                return Ok(());
            }
        }
        if index < self.len {
            let next = self.free[index].ok_or(RuntimeError::InvalidInput)?;
            if range_end > next.base {
                return Err(RuntimeError::InvalidInput);
            }
            if range_end == next.base {
                range.pages = range
                    .pages
                    .checked_add(next.pages)
                    .ok_or(RuntimeError::InvalidInput)?;
                self.remove_range(index);
            }
        }
        if self.len == N {
            return Err(RuntimeError::CapacityExceeded);
        }
        for move_index in (index..self.len).rev() {
            self.free[move_index + 1] = self.free[move_index];
        }
        self.free[index] = Some(range);
        self.len += 1;
        Ok(())
    }

    fn remove_range(&mut self, index: usize) {
        for move_index in index..self.len - 1 {
            self.free[move_index] = self.free[move_index + 1];
        }
        self.len -= 1;
        self.free[self.len] = None;
    }
}

impl<const N: usize, const A: usize> Default for PageAllocator<N, A> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_aligned_usable_ram_enters_the_allocator() {
        let regions = [
            MemoryRegion {
                base: 0x1003,
                length: 0x8ffd,
                kind: MemoryKind::Usable,
            },
            MemoryRegion {
                base: 0xa000,
                length: 0x2000,
                kind: MemoryKind::Mmio,
            },
        ];
        let allocator = PageAllocator::<4>::from_memory_map(&regions).unwrap();
        assert_eq!(allocator.free_pages(), 8);
        assert_eq!(allocator.free_range_count(), 1);
    }

    #[test]
    fn allocation_and_release_coalesce_adjacent_pages() {
        let regions = [MemoryRegion {
            base: 0x1000,
            length: 0x5000,
            kind: MemoryKind::Usable,
        }];
        let mut allocator = PageAllocator::<4>::from_memory_map(&regions).unwrap();
        let first = allocator.allocate_page().unwrap();
        assert_eq!(first, 0x1000);
        assert_eq!(allocator.free_pages(), 4);
        allocator.release_page(first).unwrap();
        assert_eq!(allocator.free_pages(), 5);
        assert_eq!(allocator.free_range_count(), 1);
    }

    #[test]
    fn reserve_splits_a_range_without_releasing_reserved_pages() {
        let regions = [MemoryRegion {
            base: 0x1000,
            length: 0x5000,
            kind: MemoryKind::Usable,
        }];
        let mut allocator = PageAllocator::<4>::from_memory_map(&regions).unwrap();
        allocator.reserve(0x3000, 1).unwrap();
        assert_eq!(allocator.free_pages(), 4);
        assert_eq!(allocator.allocate_page().unwrap(), 0x1000);
        assert_eq!(allocator.allocate_page().unwrap(), 0x2000);
        assert_eq!(allocator.allocate_page().unwrap(), 0x4000);
        assert_eq!(allocator.allocate_page().unwrap(), 0x5000);
    }

    #[test]
    fn contiguous_allocation_returns_exact_page_run() {
        let regions = [MemoryRegion {
            base: 0x1000,
            length: 0x8000,
            kind: MemoryKind::Usable,
        }];
        let mut allocator = PageAllocator::<4>::from_memory_map(&regions).unwrap();
        assert_eq!(allocator.allocate_pages(3), Ok(0x1000));
        assert_eq!(allocator.free_pages(), 5);
        assert_eq!(
            allocator.allocate_pages(6),
            Err(RuntimeError::CapacityExceeded)
        );
        assert_eq!(allocator.allocate_pages(0), Err(RuntimeError::InvalidInput));
    }

    #[test]
    fn allocator_rejects_unaligned_overlapping_and_double_released_pages() {
        let regions = [MemoryRegion {
            base: 0x1000,
            length: 0x3000,
            kind: MemoryKind::Usable,
        }];
        let mut allocator = PageAllocator::<4>::from_memory_map(&regions).unwrap();
        assert_eq!(
            allocator.reserve(0x1800, 1),
            Err(RuntimeError::InvalidInput)
        );
        assert_eq!(
            allocator.release_page(0x2000),
            Err(RuntimeError::InvalidInput)
        );
        let page = allocator.allocate_page().unwrap();
        allocator.release_page(page).unwrap();
        assert_eq!(
            allocator.release_page(page),
            Err(RuntimeError::InvalidInput)
        );
    }
    #[test]
    fn rejected_overlapping_release_does_not_mutate_free_ranges() {
        let regions = [
            MemoryRegion {
                base: 0x1000,
                length: 0x1000,
                kind: MemoryKind::Usable,
            },
            MemoryRegion {
                base: 0x3000,
                length: 0x1000,
                kind: MemoryKind::Usable,
            },
        ];
        let mut allocator = PageAllocator::<4>::from_memory_map(&regions).unwrap();
        let before_pages = allocator.free_pages();
        let before_ranges = allocator.free_range_count();
        assert_eq!(
            allocator.insert_range(PageRange {
                base: 0x2000,
                pages: 2,
            }),
            Err(RuntimeError::InvalidInput)
        );
        assert_eq!(allocator.free_pages(), before_pages);
        assert_eq!(allocator.free_range_count(), before_ranges);
        assert_eq!(allocator.allocate_page(), Ok(0x1000));
        assert_eq!(allocator.allocate_page(), Ok(0x3000));
    }

    #[test]
    fn release_rejects_unallocated_and_reserved_physical_pages() {
        let regions = [MemoryRegion {
            base: 0x1000,
            length: 0x5000,
            kind: MemoryKind::Usable,
        }];
        let mut allocator = PageAllocator::<4>::from_memory_map(&regions).unwrap();
        allocator.reserve(0x3000, 1).unwrap();
        assert_eq!(
            allocator.release_page(0x9000),
            Err(RuntimeError::InvalidInput)
        );
        assert_eq!(
            allocator.release_page(0x3000),
            Err(RuntimeError::InvalidInput)
        );
        assert_eq!(allocator.free_pages(), 4);
    }

    #[test]
    fn release_splits_a_multi_page_allocation_and_only_releases_allocated_pages() {
        let regions = [MemoryRegion {
            base: 0x1000,
            length: 0x8000,
            kind: MemoryKind::Usable,
        }];
        let mut allocator = PageAllocator::<8>::from_memory_map(&regions).unwrap();
        let base = allocator.allocate_pages(4).unwrap();
        assert_eq!(base, 0x1000);
        assert_eq!(allocator.allocated_range_count(), 1);
        allocator.release_page(base + PAGE_SIZE * 2).unwrap();
        assert_eq!(allocator.allocated_range_count(), 2);
        assert_eq!(allocator.free_pages(), 5);
        assert_eq!(
            allocator.release_page(base + PAGE_SIZE * 2),
            Err(RuntimeError::InvalidInput)
        );
        allocator.release_page(base).unwrap();
        allocator.release_page(base + PAGE_SIZE).unwrap();
        allocator.release_page(base + PAGE_SIZE * 3).unwrap();
        assert_eq!(allocator.allocated_range_count(), 0);
        assert_eq!(allocator.free_pages(), 8);
        assert_eq!(allocator.free_range_count(), 1);
    }
    #[test]
    fn allocator_excludes_kernel_image_pages_from_usable_ram() {
        let regions = [
            MemoryRegion {
                base: 0x1000,
                length: 0x3000,
                kind: MemoryKind::Loader,
            },
            MemoryRegion {
                base: 0x4000,
                length: 0x6000,
                kind: MemoryKind::Usable,
            },
            MemoryRegion {
                base: 0xa000,
                length: 0x1000,
                kind: MemoryKind::Mmio,
            },
        ];
        let handoff = KernelHandoff {
            magic: crate::KERNEL_HANDOFF_MAGIC,
            version: crate::KERNEL_HANDOFF_VERSION,
            structure_size: core::mem::size_of::<KernelHandoff>() as u16,
            architecture: 0x8664,
            memory_map_key: 1,
            descriptor_version: crate::UEFI_MEMORY_DESCRIPTOR_VERSION,
            descriptor_size: 48,
            kernel_base: 0x2000,
            kernel_size: 0x1000,
            kernel_entry: 0x2100,
            kernel_sha256: [0x5a; 32],
            framebuffer_base: 0xa000,
            framebuffer_size: 0x1000,
            acpi_rsdp: 0,
            memory_region_count: 3,
            memory_map_address: 0x1100,
            memory_map_bytes: 144,
            stack_base: 0x3000,
            stack_bytes: 0x1000,
        };
        let mut allocator = PageAllocator::<8>::from_kernel_handoff(&regions, &handoff).unwrap();
        assert_eq!(allocator.free_pages(), 6);
        assert_eq!(allocator.allocate_page(), Ok(0x4000));
        assert_eq!(allocator.allocate_page(), Ok(0x5000));
        assert_eq!(allocator.allocate_page(), Ok(0x6000));
    }

    #[test]
    fn allocator_rejects_invalid_handoff_before_exposing_memory() {
        let regions = [MemoryRegion {
            base: 0x1000,
            length: 0x8000,
            kind: MemoryKind::Usable,
        }];
        let mut handoff = KernelHandoff {
            magic: crate::KERNEL_HANDOFF_MAGIC,
            version: crate::KERNEL_HANDOFF_VERSION,
            structure_size: core::mem::size_of::<KernelHandoff>() as u16,
            architecture: 0x8664,
            memory_map_key: 1,
            descriptor_version: crate::UEFI_MEMORY_DESCRIPTOR_VERSION,
            descriptor_size: 48,
            kernel_base: 0x2000,
            kernel_size: 0x1000,
            kernel_entry: 0x2100,
            kernel_sha256: [0x5a; 32],
            framebuffer_base: 0,
            framebuffer_size: 0,
            acpi_rsdp: 0,
            memory_region_count: 1,
            memory_map_address: 0x4000,
            memory_map_bytes: 48,
            stack_base: 0x5000,
            stack_bytes: 0x1000,
        };
        handoff.memory_map_key = 0;
        assert_eq!(
            PageAllocator::<8>::from_kernel_handoff(&regions, &handoff).err(),
            Some(RuntimeError::InvalidInput)
        );
    }
}
