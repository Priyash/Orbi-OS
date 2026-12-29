//! x86_64 GDT and TSS descriptor encoding contracts.
//!
//! The platform entry path must load the encoded GDTR, perform the far control
//! transfer and load TR. This module creates and validates the data only.

use crate::RuntimeError;

pub const TSS_BYTES: usize = 104;
pub const GDT_ENTRIES: usize = 7;
pub const KERNEL_CODE_SELECTOR: u16 = 0x08;
pub const KERNEL_DATA_SELECTOR: u16 = 0x10;
pub const USER_DATA_SELECTOR: u16 = 0x18;
pub const USER_CODE_SELECTOR: u16 = 0x20;
pub const TSS_SELECTOR: u16 = 0x28;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TaskStateSegment {
    bytes: [u8; TSS_BYTES],
}

impl TaskStateSegment {
    pub const fn new() -> Self {
        let mut bytes = [0u8; TSS_BYTES];
        bytes[102] = TSS_BYTES as u8;
        Self { bytes }
    }

    pub fn set_rsp(&mut self, ring: usize, stack: u64) -> Result<(), RuntimeError> {
        if ring >= 3 || !is_canonical(stack) || stack == 0 || stack % 16 != 0 {
            return Err(RuntimeError::InvalidInput);
        }
        let offset = 4 + ring * 8;
        self.bytes[offset..offset + 8].copy_from_slice(&stack.to_le_bytes());
        Ok(())
    }

    pub fn set_ist(&mut self, index: usize, stack: u64) -> Result<(), RuntimeError> {
        if index >= 7 || !is_canonical(stack) || stack == 0 || stack % 16 != 0 {
            return Err(RuntimeError::InvalidInput);
        }
        let offset = 36 + index * 8;
        self.bytes[offset..offset + 8].copy_from_slice(&stack.to_le_bytes());
        Ok(())
    }

    pub fn rsp(&self, ring: usize) -> Option<u64> {
        if ring >= 3 {
            return None;
        }
        let offset = 4 + ring * 8;
        Some(u64::from_le_bytes(
            self.bytes[offset..offset + 8].try_into().ok()?,
        ))
    }

    pub fn ist(&self, index: usize) -> Option<u64> {
        if index >= 7 {
            return None;
        }
        let offset = 36 + index * 8;
        Some(u64::from_le_bytes(
            self.bytes[offset..offset + 8].try_into().ok()?,
        ))
    }

    pub const fn io_map_base(&self) -> u16 {
        u16::from_le_bytes([self.bytes[102], self.bytes[103]])
    }

    pub const fn as_bytes(&self) -> &[u8; TSS_BYTES] {
        &self.bytes
    }
}

impl Default for TaskStateSegment {
    fn default() -> Self {
        Self::new()
    }
}

pub struct GlobalDescriptorTable {
    entries: [u64; GDT_ENTRIES],
}

impl GlobalDescriptorTable {
    pub fn new(tss_base: u64) -> Result<Self, RuntimeError> {
        if !is_canonical(tss_base) || tss_base == 0 {
            return Err(RuntimeError::InvalidInput);
        }
        let limit = (TSS_BYTES - 1) as u64;
        let low = (limit & 0xffff)
            | ((tss_base & 0x00ff_ffff) << 16)
            | (0x89u64 << 40)
            | (((limit >> 16) & 0x0f) << 48)
            | (((tss_base >> 24) & 0xff) << 56);
        let high = tss_base >> 32;
        Ok(Self {
            entries: [
                0,
                0x00af_9a00_0000_ffff,
                0x00cf_9200_0000_ffff,
                0x00cf_f200_0000_ffff,
                0x00af_fa00_0000_ffff,
                low,
                high,
            ],
        })
    }

    pub const fn entries(&self) -> &[u64; GDT_ENTRIES] {
        &self.entries
    }

    pub fn encode_gdtr(&self, table_virtual_address: u64) -> Result<[u8; 10], RuntimeError> {
        if !is_canonical(table_virtual_address) || table_virtual_address == 0 {
            return Err(RuntimeError::InvalidInput);
        }
        let limit = (core::mem::size_of::<[u64; GDT_ENTRIES]>() - 1) as u16;
        let mut encoded = [0u8; 10];
        encoded[..2].copy_from_slice(&limit.to_le_bytes());
        encoded[2..].copy_from_slice(&table_virtual_address.to_le_bytes());
        Ok(encoded)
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

    #[test]
    fn tss_stacks_are_aligned_canonical_and_encoded_at_architectural_offsets() {
        let mut tss = TaskStateSegment::new();
        tss.set_rsp(0, 0xffff_8000_0000_1000).unwrap();
        tss.set_ist(0, 0xffff_8000_0000_2000).unwrap();
        assert_eq!(tss.rsp(0), Some(0xffff_8000_0000_1000));
        assert_eq!(tss.ist(0), Some(0xffff_8000_0000_2000));
        assert_eq!(tss.io_map_base(), TSS_BYTES as u16);
        assert!(tss.set_rsp(0, 0xffff_8000_0000_1001).is_err());
        assert!(tss.set_ist(7, 0xffff_8000_0000_2000).is_err());
    }

    #[test]
    fn gdt_contains_ring_descriptors_and_64_bit_tss_descriptor() {
        let gdt = GlobalDescriptorTable::new(0xffff_8000_0010_0000).unwrap();
        assert_eq!(gdt.entries()[0], 0);
        assert_eq!(gdt.entries()[1], 0x00af_9a00_0000_ffff);
        assert_eq!(gdt.entries()[2], 0x00cf_9200_0000_ffff);
        assert_eq!((gdt.entries()[5] >> 40) & 0x0f, 0x09);
        assert_eq!(gdt.entries()[6], 0xffff_8000);
        let gdtr = gdt.encode_gdtr(0xffff_8000_0020_0000).unwrap();
        assert_eq!(u16::from_le_bytes([gdtr[0], gdtr[1]]), 55);
    }

    #[test]
    fn gdt_rejects_noncanonical_tss_and_gdtr_addresses() {
        assert!(GlobalDescriptorTable::new(0x0001_0000_0000_0000).is_err());
        let gdt = GlobalDescriptorTable::new(0xffff_8000_0010_0000).unwrap();
        assert!(gdt.encode_gdtr(0).is_err());
    }
}
