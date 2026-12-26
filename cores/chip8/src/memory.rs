use std::io::{Error, ErrorKind};

pub const RAM_SIZE: usize = 4096;
pub const PROGRAM_START: usize = 0x200;
pub const MAX_ROM_SIZE: usize = RAM_SIZE - PROGRAM_START;

#[derive(Clone)]
pub struct Memory {
    pub ram: [u8; RAM_SIZE],
}

impl Memory {
    pub fn new() -> Self {
        let mut ram = [0; RAM_SIZE];
        let fontset: [u8; 80] = [
            0xF0, 0x90, 0x90, 0x90, 0xF0, // 0
            0x20, 0x60, 0x20, 0x20, 0x70, // 1
            0xF0, 0x10, 0xF0, 0x80, 0xF0, // 2
            0xF0, 0x10, 0xF0, 0x10, 0xF0, // 3
            0x90, 0x90, 0xF0, 0x10, 0x10, // 4
            0xF0, 0x80, 0xF0, 0x10, 0xF0, // 5
            0xF0, 0x80, 0xF0, 0x90, 0xF0, // 6
            0xF0, 0x10, 0x20, 0x40, 0x40, // 7
            0xF0, 0x90, 0xF0, 0x90, 0xF0, // 8
            0xF0, 0x90, 0xF0, 0x10, 0xF0, // 9
            0xF0, 0x90, 0xF0, 0x90, 0x90, // A
            0xE0, 0x90, 0xE0, 0x90, 0xE0, // B
            0xF0, 0x80, 0x80, 0x80, 0xF0, // C
            0xE0, 0x90, 0x90, 0x90, 0xE0, // D
            0xF0, 0x80, 0xF0, 0x80, 0xF0, // E
            0xF0, 0x80, 0xF0, 0x80, 0x80, // F
        ];
        ram[..fontset.len()].copy_from_slice(&fontset);
        Self { ram }
    }

    /// Load a CHIP-8 ROM at `0x200`, validating bounds without partial writes
    /// and zero-clearing program RAM (`0x200..4096`) before loading.
    pub fn load_rom(&mut self, data: &[u8]) -> Result<(), Error> {
        if data.is_empty() {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                "ROM is empty; expected at least 1 byte",
            ));
        }

        if data.len() > MAX_ROM_SIZE {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                format!(
                    "ROM is {} bytes; maximum CHIP-8 ROM size is {} bytes",
                    data.len(),
                    MAX_ROM_SIZE
                ),
            ));
        }

        self.ram[PROGRAM_START..].fill(0);
        self.ram[PROGRAM_START..PROGRAM_START + data.len()].copy_from_slice(data);
        Ok(())
    }

    /// Safely read a byte from RAM, returning `None` if `addr` is out of bounds.
    pub fn read_byte(&self, addr: u16) -> Option<u8> {
        self.ram.get(addr as usize).copied()
    }

    /// Safely write a byte to RAM, returning `false` if `addr` is out of bounds.
    pub fn write_byte(&mut self, addr: u16, value: u8) -> bool {
        if let Some(slot) = self.ram.get_mut(addr as usize) {
            *slot = value;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Memory, MAX_ROM_SIZE, PROGRAM_START, RAM_SIZE};
    use std::io::ErrorKind;

    #[test]
    fn loads_rom_at_program_start() {
        let mut memory = Memory::new();
        memory.load_rom(&[0x60, 0x01, 0x12, 0x00]).unwrap();

        assert_eq!(
            &memory.ram[PROGRAM_START..PROGRAM_START + 4],
            &[0x60, 0x01, 0x12, 0x00]
        );
    }

    #[test]
    fn rejects_empty_rom_without_modifying_ram() {
        let mut memory = Memory::new();
        memory.load_rom(&[0xAA, 0xBB]).unwrap();

        let err = memory.load_rom(&[]).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::InvalidInput);
        assert_eq!(&memory.ram[PROGRAM_START..PROGRAM_START + 2], &[0xAA, 0xBB]);
    }

    #[test]
    fn rejects_rom_larger_than_available_memory_without_partial_write() {
        let mut memory = Memory::new();
        memory.load_rom(&[0x12, 0x34]).unwrap();
        let oversized = vec![0xAA; MAX_ROM_SIZE + 1];

        let err = memory.load_rom(&oversized).unwrap_err();

        assert_eq!(err.kind(), ErrorKind::InvalidInput);
        assert_eq!(&memory.ram[PROGRAM_START..PROGRAM_START + 2], &[0x12, 0x34]);
        assert!(memory.ram[PROGRAM_START + 2..].iter().all(|&b| b == 0));
    }

    #[test]
    fn accepts_rom_that_exactly_fills_available_memory() {
        let mut memory = Memory::new();
        let rom = vec![0x5A; MAX_ROM_SIZE];

        memory.load_rom(&rom).unwrap();

        assert_eq!(memory.ram[PROGRAM_START], 0x5A);
        assert_eq!(memory.ram[RAM_SIZE - 1], 0x5A);
    }

    #[test]
    fn reloading_smaller_rom_clears_stale_program_bytes_and_preserves_fontset() {
        let mut memory = Memory::new();
        memory.load_rom(&[0xDE, 0xAD, 0xBE, 0xEF, 0x99]).unwrap();
        memory.load_rom(&[0x60, 0x01]).unwrap();

        assert_eq!(&memory.ram[PROGRAM_START..PROGRAM_START + 2], &[0x60, 0x01]);
        assert!(memory.ram[PROGRAM_START + 2..].iter().all(|&b| b == 0));
        // Fontset at 0x000..0x050 remains intact
        assert_eq!(&memory.ram[0..5], &[0xF0, 0x90, 0x90, 0x90, 0xF0]);
    }

    #[test]
    fn safe_read_and_write_byte_guard_bounds() {
        let mut memory = Memory::new();
        assert!(memory.write_byte(0x200, 0x42));
        assert_eq!(memory.read_byte(0x200), Some(0x42));

        assert!(!memory.write_byte(4096, 0xFF));
        assert_eq!(memory.read_byte(4096), None);
        assert_eq!(memory.read_byte(u16::MAX), None);
    }
}
