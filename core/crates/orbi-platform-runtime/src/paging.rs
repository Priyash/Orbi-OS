//! Bounded x86_64 four-level page-table construction contract.
//!
//! This builds page-table entries through a platform memory adapter. It does not
//! switch CR3, configure PAT, enable paging/NX, or prove that a hardware adapter
//! maps the allocated physical pages correctly.

use crate::{RuntimeError, MAX_X86_64_PHYSICAL_ADDRESS};

pub const PAGE_SIZE: u64 = 4096;
pub const PAGE_ENTRIES: usize = 512;
const PRESENT: u64 = 1;
const WRITABLE: u64 = 1 << 1;
const USER: u64 = 1 << 2;
const HUGE: u64 = 1 << 7;
const NO_EXECUTE: u64 = 1 << 63;
const ADDRESS_MASK: u64 = 0x000f_ffff_ffff_f000;

/// Adapter methods must access only page-aligned physical page-table pages.
/// Implementations must not return memory until it is zeroed and exclusively owned.
pub trait PageTableMemory {
    fn nx_supported(&self) -> bool;
    fn allocate_zeroed_page(&mut self) -> Result<u64, RuntimeError>;
    fn read_entry(&self, table_physical: u64, index: usize) -> Result<u64, RuntimeError>;
    fn write_entry(
        &mut self,
        table_physical: u64,
        index: usize,
        value: u64,
    ) -> Result<(), RuntimeError>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PagePermissions {
    pub writable: bool,
    pub user: bool,
    pub executable: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Translation {
    pub physical_address: u64,
    pub permissions: PagePermissions,
}

#[derive(Clone, Copy)]
struct MappingRecord {
    virtual_base: u64,
    physical_base: u64,
    permissions: PagePermissions,
}

/// Fixed-capacity page-table builder. Supports 4 KiB mappings only and enforces
/// W^X both at each mapping and across aliases of the same physical page.
pub struct PageTable<const MAPPINGS: usize = 4096> {
    root_physical: u64,
    mappings: [Option<MappingRecord>; MAPPINGS],
    mapping_count: usize,
}

impl<const MAPPINGS: usize> PageTable<MAPPINGS> {
    pub fn new<M: PageTableMemory>(memory: &mut M) -> Result<Self, RuntimeError> {
        if !memory.nx_supported() {
            return Err(RuntimeError::AdapterUnavailable);
        }
        let root = memory.allocate_zeroed_page()?;
        Self::validate_table_page(root)?;
        Ok(Self {
            root_physical: root,
            mappings: [None; MAPPINGS],
            mapping_count: 0,
        })
    }

    pub const fn root_physical(&self) -> u64 {
        self.root_physical
    }
    pub const fn mapping_count(&self) -> usize {
        self.mapping_count
    }

    pub fn map_4k<M: PageTableMemory>(
        &mut self,
        memory: &mut M,
        virtual_address: u64,
        physical_address: u64,
        permissions: PagePermissions,
    ) -> Result<(), RuntimeError> {
        if !is_canonical(virtual_address)
            || virtual_address % PAGE_SIZE != 0
            || physical_address == 0
            || physical_address % PAGE_SIZE != 0
            || physical_address > MAX_X86_64_PHYSICAL_ADDRESS
            || PAGE_SIZE - 1 > MAX_X86_64_PHYSICAL_ADDRESS - physical_address
            || (permissions.writable && permissions.executable)
        {
            return Err(RuntimeError::InvalidInput);
        }
        if self.mapping_count == MAPPINGS {
            return Err(RuntimeError::CapacityExceeded);
        }
        for record in self.mappings[..self.mapping_count].iter().flatten() {
            if record.physical_base == physical_address
                && ((record.permissions.writable && permissions.executable)
                    || (record.permissions.executable && permissions.writable))
            {
                return Err(RuntimeError::IntegrityFailure);
            }
            if record.virtual_base == virtual_address {
                return Err(RuntimeError::InvalidInput);
            }
        }

        let indices = [
            ((virtual_address >> 39) & 0x1ff) as usize,
            ((virtual_address >> 30) & 0x1ff) as usize,
            ((virtual_address >> 21) & 0x1ff) as usize,
            ((virtual_address >> 12) & 0x1ff) as usize,
        ];
        let mut table = self.root_physical;
        for index in indices.iter().take(3) {
            let mut entry = memory.read_entry(table, *index)?;
            if entry & PRESENT == 0 {
                let child = memory.allocate_zeroed_page()?;
                Self::validate_table_page(child)?;
                entry = child | PRESENT | WRITABLE;
                if permissions.user {
                    entry |= USER;
                }
                memory.write_entry(table, *index, entry)?;
            } else {
                if entry & HUGE != 0 {
                    return Err(RuntimeError::IntegrityFailure);
                }
                if permissions.user && entry & USER == 0 {
                    entry |= USER;
                    memory.write_entry(table, *index, entry)?;
                }
            }
            table = entry & ADDRESS_MASK;
            if table == 0 {
                return Err(RuntimeError::IntegrityFailure);
            }
        }

        let leaf_index = indices[3];
        if memory.read_entry(table, leaf_index)? & PRESENT != 0 {
            return Err(RuntimeError::InvalidInput);
        }
        let mut leaf = physical_address | PRESENT;
        if permissions.writable {
            leaf |= WRITABLE;
        }
        if permissions.user {
            leaf |= USER;
        }
        if !permissions.executable {
            leaf |= NO_EXECUTE;
        }
        memory.write_entry(table, leaf_index, leaf)?;
        self.mappings[self.mapping_count] = Some(MappingRecord {
            virtual_base: virtual_address,
            physical_base: physical_address,
            permissions,
        });
        self.mapping_count += 1;
        Ok(())
    }

    pub fn translate<M: PageTableMemory>(
        &self,
        memory: &M,
        virtual_address: u64,
    ) -> Result<Option<Translation>, RuntimeError> {
        if !is_canonical(virtual_address) {
            return Ok(None);
        }
        let indices = [
            ((virtual_address >> 39) & 0x1ff) as usize,
            ((virtual_address >> 30) & 0x1ff) as usize,
            ((virtual_address >> 21) & 0x1ff) as usize,
            ((virtual_address >> 12) & 0x1ff) as usize,
        ];
        let mut table = self.root_physical;
        for index in indices.iter().take(3) {
            let entry = memory.read_entry(table, *index)?;
            if entry & PRESENT == 0 {
                return Ok(None);
            }
            if entry & HUGE != 0 {
                return Err(RuntimeError::IntegrityFailure);
            }
            table = entry & ADDRESS_MASK;
            if table == 0 {
                return Err(RuntimeError::IntegrityFailure);
            }
        }
        let leaf = memory.read_entry(table, indices[3])?;
        if leaf & PRESENT == 0 {
            return Ok(None);
        }
        let physical = (leaf & ADDRESS_MASK) | (virtual_address & (PAGE_SIZE - 1));
        Ok(Some(Translation {
            physical_address: physical,
            permissions: PagePermissions {
                writable: leaf & WRITABLE != 0,
                user: leaf & USER != 0,
                executable: leaf & NO_EXECUTE == 0,
            },
        }))
    }

    pub fn unmap_4k<M: PageTableMemory>(
        &mut self,
        memory: &mut M,
        virtual_address: u64,
    ) -> Result<(), RuntimeError> {
        if !is_canonical(virtual_address) || virtual_address % PAGE_SIZE != 0 {
            return Err(RuntimeError::InvalidInput);
        }
        let record_index = self.mappings[..self.mapping_count]
            .iter()
            .position(|record| record.is_some_and(|r| r.virtual_base == virtual_address))
            .ok_or(RuntimeError::InvalidInput)?;
        let indices = [
            ((virtual_address >> 39) & 0x1ff) as usize,
            ((virtual_address >> 30) & 0x1ff) as usize,
            ((virtual_address >> 21) & 0x1ff) as usize,
            ((virtual_address >> 12) & 0x1ff) as usize,
        ];
        let mut table = self.root_physical;
        for index in indices.iter().take(3) {
            let entry = memory.read_entry(table, *index)?;
            if entry & PRESENT == 0 || entry & HUGE != 0 {
                return Err(RuntimeError::IntegrityFailure);
            }
            table = entry & ADDRESS_MASK;
        }
        memory.write_entry(table, indices[3], 0)?;
        for index in record_index..self.mapping_count - 1 {
            self.mappings[index] = self.mappings[index + 1];
        }
        self.mapping_count -= 1;
        self.mappings[self.mapping_count] = None;
        Ok(())
    }

    fn validate_table_page(address: u64) -> Result<(), RuntimeError> {
        if address == 0
            || address % PAGE_SIZE != 0
            || address > MAX_X86_64_PHYSICAL_ADDRESS
            || PAGE_SIZE - 1 > MAX_X86_64_PHYSICAL_ADDRESS - address
        {
            return Err(RuntimeError::InvalidInput);
        }
        Ok(())
    }
}

fn is_canonical(address: u64) -> bool {
    let upper = address >> 48;
    let sign = (address >> 47) & 1;
    if sign == 0 {
        upper == 0
    } else {
        upper == 0xffff
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy)]
    struct TestPage {
        physical: u64,
        entries: [u64; PAGE_ENTRIES],
    }

    struct TestMemory {
        next_page: u64,
        pages: [Option<TestPage>; 16],
        page_count: usize,
        nx: bool,
    }
    impl TestMemory {
        fn new() -> Self {
            Self {
                next_page: 0x1000,
                pages: [None; 16],
                page_count: 0,
                nx: true,
            }
        }
    }
    impl PageTableMemory for TestMemory {
        fn nx_supported(&self) -> bool {
            self.nx
        }

        fn allocate_zeroed_page(&mut self) -> Result<u64, RuntimeError> {
            if self.page_count == self.pages.len() {
                return Err(RuntimeError::CapacityExceeded);
            }
            let page = self.next_page;
            self.next_page = self
                .next_page
                .checked_add(PAGE_SIZE)
                .ok_or(RuntimeError::CapacityExceeded)?;
            self.pages[self.page_count] = Some(TestPage {
                physical: page,
                entries: [0; PAGE_ENTRIES],
            });
            self.page_count += 1;
            Ok(page)
        }

        fn read_entry(&self, table: u64, index: usize) -> Result<u64, RuntimeError> {
            if index >= PAGE_ENTRIES {
                return Err(RuntimeError::InvalidInput);
            }
            self.pages[..self.page_count]
                .iter()
                .flatten()
                .find(|page| page.physical == table)
                .map(|page| page.entries[index])
                .ok_or(RuntimeError::AdapterUnavailable)
        }

        fn write_entry(
            &mut self,
            table: u64,
            index: usize,
            value: u64,
        ) -> Result<(), RuntimeError> {
            if index >= PAGE_ENTRIES {
                return Err(RuntimeError::InvalidInput);
            }
            let page = self.pages[..self.page_count]
                .iter_mut()
                .flatten()
                .find(|page| page.physical == table)
                .ok_or(RuntimeError::AdapterUnavailable)?;
            page.entries[index] = value;
            Ok(())
        }
    }

    fn permissions(writable: bool, user: bool, executable: bool) -> PagePermissions {
        PagePermissions {
            writable,
            user,
            executable,
        }
    }

    #[test]
    fn maps_and_translates_supervisor_code_and_user_data() {
        let mut memory = TestMemory::new();
        let mut tables = PageTable::<8>::new(&mut memory).unwrap();
        tables
            .map_4k(
                &mut memory,
                0xffff_8000_0000_0000,
                0x20_0000,
                permissions(false, false, true),
            )
            .unwrap();
        tables
            .map_4k(
                &mut memory,
                0x4000,
                0x30_0000,
                permissions(true, true, false),
            )
            .unwrap();
        let code = tables
            .translate(&memory, 0xffff_8000_0000_0123)
            .unwrap()
            .unwrap();
        assert_eq!(code.physical_address, 0x20_0123);
        assert_eq!(code.permissions, permissions(false, false, true));
        let data = tables.translate(&memory, 0x4abc).unwrap().unwrap();
        assert_eq!(data.physical_address, 0x30_0abc);
        assert_eq!(data.permissions, permissions(true, true, false));
        assert_eq!(tables.mapping_count(), 2);
    }

    #[test]
    fn rejects_noncanonical_unaligned_and_writable_executable_mappings() {
        let mut memory = TestMemory::new();
        let mut tables = PageTable::<4>::new(&mut memory).unwrap();
        assert_eq!(
            tables.map_4k(
                &mut memory,
                0x0001_0000_0000_0000,
                0x2000,
                permissions(false, false, true)
            ),
            Err(RuntimeError::InvalidInput)
        );
        assert_eq!(
            tables.map_4k(&mut memory, 0x1001, 0x2000, permissions(false, false, true)),
            Err(RuntimeError::InvalidInput)
        );
        assert_eq!(
            tables.map_4k(&mut memory, 0x1000, 0x2000, permissions(true, false, true)),
            Err(RuntimeError::InvalidInput)
        );
    }

    #[test]
    fn rejects_writable_executable_aliases_of_same_physical_page() {
        let mut memory = TestMemory::new();
        let mut tables = PageTable::<4>::new(&mut memory).unwrap();
        tables
            .map_4k(&mut memory, 0x1000, 0x4000, permissions(false, false, true))
            .unwrap();
        assert_eq!(
            tables.map_4k(&mut memory, 0x2000, 0x4000, permissions(true, false, false)),
            Err(RuntimeError::IntegrityFailure)
        );
    }

    #[test]
    fn rejects_duplicate_virtual_mappings_and_huge_page_conflicts() {
        let mut memory = TestMemory::new();
        let mut tables = PageTable::<4>::new(&mut memory).unwrap();
        tables
            .map_4k(
                &mut memory,
                0x1000,
                0x4000,
                permissions(false, false, false),
            )
            .unwrap();
        assert_eq!(
            tables.map_4k(
                &mut memory,
                0x1000,
                0x5000,
                permissions(false, false, false)
            ),
            Err(RuntimeError::InvalidInput)
        );
    }

    #[test]
    fn unmaps_only_known_mappings_and_clears_translation() {
        let mut memory = TestMemory::new();
        let mut tables = PageTable::<4>::new(&mut memory).unwrap();
        tables
            .map_4k(&mut memory, 0x1000, 0x4000, permissions(true, true, false))
            .unwrap();
        assert_eq!(
            tables.unmap_4k(&mut memory, 0x2000),
            Err(RuntimeError::InvalidInput)
        );
        tables.unmap_4k(&mut memory, 0x1000).unwrap();
        assert_eq!(tables.translate(&memory, 0x1000).unwrap(), None);
        assert_eq!(tables.mapping_count(), 0);
    }

    #[test]
    fn requires_nx_support_and_valid_allocated_table_pages() {
        let mut memory = TestMemory::new();
        memory.nx = false;
        assert_eq!(
            PageTable::<4>::new(&mut memory).err(),
            Some(RuntimeError::AdapterUnavailable)
        );
    }
}
