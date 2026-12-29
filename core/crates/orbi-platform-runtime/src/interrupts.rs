//! x86_64 Interrupt Descriptor Table (IDT) construction contract.
//!
//! This validates gate descriptors and the IDTR byte encoding. Loading the IDT,
//! installing assembly stubs, switching stacks and configuring APIC/PIC hardware
//! remain platform-specific operations.

pub const IDT_ENTRIES: usize = 256;
pub const EXCEPTION_VECTOR_COUNT: usize = 32;
const INTERRUPT_GATE_ATTRIBUTES: u8 = 0x8e;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(C)]
pub struct IdtEntry {
    offset_low: u16,
    selector: u16,
    ist: u8,
    attributes: u8,
    offset_middle: u16,
    offset_high: u32,
    reserved: u32,
}

impl IdtEntry {
    const EMPTY: Self = Self {
        offset_low: 0,
        selector: 0,
        ist: 0,
        attributes: 0,
        offset_middle: 0,
        offset_high: 0,
        reserved: 0,
    };

    pub const fn is_present(&self) -> bool {
        self.attributes & 0x80 != 0
    }

    pub const fn ist_index(&self) -> u8 {
        self.ist & 0x07
    }

    pub const fn privilege_level(&self) -> u8 {
        (self.attributes >> 5) & 0x03
    }

    pub const fn handler_address(&self) -> u64 {
        (self.offset_low as u64)
            | ((self.offset_middle as u64) << 16)
            | ((self.offset_high as u64) << 32)
    }
}

pub struct InterruptDescriptorTable {
    entries: [IdtEntry; IDT_ENTRIES],
}

impl InterruptDescriptorTable {
    pub const fn new() -> Self {
        Self {
            entries: [IdtEntry::EMPTY; IDT_ENTRIES],
        }
    }

    /// Installs a present 64-bit interrupt gate. The code selector must be a
    /// ring-0 GDT selector; DPL is explicit for intentional software-call gates.
    pub fn set_handler(
        &mut self,
        vector: usize,
        handler: u64,
        code_selector: u16,
        dpl: u8,
        ist: u8,
    ) -> Result<(), &'static str> {
        if vector >= IDT_ENTRIES
            || !is_canonical(handler)
            || handler == 0
            || code_selector == 0
            || code_selector & 0x07 != 0
            || dpl > 3
            || ist > 7
        {
            return Err("invalid IDT gate");
        }
        self.entries[vector] = IdtEntry {
            offset_low: handler as u16,
            selector: code_selector,
            ist,
            attributes: INTERRUPT_GATE_ATTRIBUTES | (dpl << 5),
            offset_middle: (handler >> 16) as u16,
            offset_high: (handler >> 32) as u32,
            reserved: 0,
        };
        Ok(())
    }

    pub fn entry(&self, vector: usize) -> Option<&IdtEntry> {
        self.entries.get(vector)
    }

    /// Requires every architectural exception vector and dedicated IST stacks
    /// for double fault, NMI and machine check.
    pub fn validate_exception_table(&self) -> Result<(), &'static str> {
        for entry in self.entries.iter().take(EXCEPTION_VECTOR_COUNT) {
            if !entry.is_present() {
                return Err("exception vector is not installed");
            }
        }
        if self.entries[8].ist_index() != 1
            || self.entries[2].ist_index() != 2
            || self.entries[18].ist_index() != 3
        {
            return Err("critical exception IST assignment invalid");
        }
        Ok(())
    }

    /// Produces the exact 10-byte x86_64 IDTR operand without requiring unsafe
    /// pointer casts. The caller supplies the virtual address of the IDT array.
    pub fn encode_idtr(&self, table_virtual_address: u64) -> Result<[u8; 10], &'static str> {
        if !is_canonical(table_virtual_address) || table_virtual_address == 0 {
            return Err("invalid IDT virtual address");
        }
        let limit = (core::mem::size_of::<[IdtEntry; IDT_ENTRIES]>() - 1) as u16;
        let mut encoded = [0u8; 10];
        encoded[..2].copy_from_slice(&limit.to_le_bytes());
        encoded[2..].copy_from_slice(&table_virtual_address.to_le_bytes());
        Ok(encoded)
    }
}

impl Default for InterruptDescriptorTable {
    fn default() -> Self {
        Self::new()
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
    fn encodes_gate_address_selector_dpl_and_ist() {
        let mut idt = InterruptDescriptorTable::new();
        let handler = 0xffff_8000_1234_5678;
        idt.set_handler(14, handler, 0x08, 0, 4).unwrap();
        let gate = idt.entry(14).unwrap();
        assert!(gate.is_present());
        assert_eq!(gate.handler_address(), handler);
        assert_eq!(gate.ist_index(), 4);
        assert_eq!(gate.privilege_level(), 0);
    }

    #[test]
    fn rejects_noncanonical_handlers_bad_selectors_and_invalid_gate_fields() {
        let mut idt = InterruptDescriptorTable::new();
        assert!(idt
            .set_handler(256, 0xffff_8000_0000_1000, 0x08, 0, 0)
            .is_err());
        assert!(idt
            .set_handler(14, 0x0001_0000_0000_0000, 0x08, 0, 0)
            .is_err());
        assert!(idt.set_handler(14, 0xffff_8000_0000_1000, 0, 0, 0).is_err());
        assert!(idt
            .set_handler(14, 0xffff_8000_0000_1000, 0x0b, 0, 0)
            .is_err());
        assert!(idt
            .set_handler(14, 0xffff_8000_0000_1000, 0x0c, 0, 0)
            .is_err());
        assert!(idt
            .set_handler(14, 0xffff_8000_0000_1000, 0x08, 4, 0)
            .is_err());
        assert!(idt
            .set_handler(14, 0xffff_8000_0000_1000, 0x08, 0, 8)
            .is_err());
    }

    #[test]
    fn requires_all_exception_vectors_and_dedicated_ist_stacks() {
        let mut idt = InterruptDescriptorTable::new();
        assert_eq!(
            idt.validate_exception_table(),
            Err("exception vector is not installed")
        );
        for vector in 0..EXCEPTION_VECTOR_COUNT {
            let ist = match vector {
                8 => 1,
                2 => 2,
                18 => 3,
                _ => 0,
            };
            idt.set_handler(
                vector,
                0xffff_8000_0000_1000 + (vector as u64 * 16),
                0x08,
                0,
                ist,
            )
            .unwrap();
        }
        assert_eq!(idt.validate_exception_table(), Ok(()));
        idt.set_handler(8, 0xffff_8000_0000_2000, 0x08, 0, 0)
            .unwrap();
        assert_eq!(
            idt.validate_exception_table(),
            Err("critical exception IST assignment invalid")
        );
    }

    #[test]
    fn encodes_exact_ten_byte_idtr_operand() {
        let idt = InterruptDescriptorTable::new();
        let encoded = idt.encode_idtr(0xffff_8000_0000_4000).unwrap();
        assert_eq!(u16::from_le_bytes([encoded[0], encoded[1]]), 4095);
        assert_eq!(
            u64::from_le_bytes(encoded[2..10].try_into().unwrap()),
            0xffff_8000_0000_4000
        );
        assert!(idt.encode_idtr(0).is_err());
    }
}
