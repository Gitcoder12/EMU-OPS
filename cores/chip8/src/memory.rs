use std::io::{Error, ErrorKind};

#[derive(Clone)]
pub struct Memory {
    pub ram: [u8; 4096],
}

impl Memory {
    pub fn new() -> Self {
        let mut ram = [0; 4096];
        let fontset: [u8; 80] = [
            0xF0, 0x90, 0x90, 0x90, 0xF0,
            0x20, 0x60, 0x20, 0x20, 0x70,
            0xF0, 0x10, 0xF0, 0x80, 0xF0,
            0xF0, 0x10, 0xF0, 0x10, 0xF0,
            0x90, 0x90, 0xF0, 0x10, 0x10,
            0xF0, 0x80, 0xF0, 0x10, 0xF0,
            0xF0, 0x80, 0xF0, 0x90, 0xF0,
            0xF0, 0x10, 0x20, 0x40, 0x40,
            0xF0, 0x90, 0xF0, 0x90, 0xF0,
            0xF0, 0x90, 0xF0, 0x10, 0xF0,
            0xF0, 0x90, 0xF0, 0x90, 0x90,
            0xE0, 0x90, 0xE0, 0x90, 0xE0,
            0xF0, 0x80, 0x80, 0x80, 0xF0,
            0xE0, 0x90, 0x90, 0x90, 0xE0,
            0xF0, 0x80, 0xF0, 0x80, 0xF0,
            0xF0, 0x80, 0xF0, 0x80, 0x80,
        ];
        for (i, &byte) in fontset.iter().enumerate() {
            ram[i] = byte;
        }
        Self { ram }
    }

    /// Load a CHIP-8 ROM at 0x200, rejecting data that exceeds available RAM.
    pub fn load_rom(&mut self, data: &[u8]) -> Result<(), Error> {
        let start = 0x200;
        let capacity = self.ram.len() - start;
        if data.len() > capacity {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                format!(
                    "ROM is {} bytes; maximum CHIP-8 ROM size is {} bytes",
                    data.len(),
                    capacity
                ),
            ));
        }

        self.ram[start..start + data.len()].copy_from_slice(data);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::Memory;
    use std::io::ErrorKind;

    #[test]
    fn loads_rom_at_program_start() {
        let mut memory = Memory::new();
        memory.load_rom(&[0x60, 0x01, 0x12, 0x00]).unwrap();

        assert_eq!(&memory.ram[0x200..0x204], &[0x60, 0x01, 0x12, 0x00]);
    }

    #[test]
    fn rejects_rom_larger_than_available_memory_without_partial_write() {
        let mut memory = Memory::new();
        let oversized = vec![0xAA; 4096 - 0x200 + 1];

        let error = memory.load_rom(&oversized).unwrap_err();

        assert_eq!(error.kind(), ErrorKind::InvalidInput);
        assert!(memory.ram[0x200..].iter().all(|byte| *byte == 0));
    }

    #[test]
    fn accepts_rom_that_exactly_fills_available_memory() {
        let mut memory = Memory::new();
        let max_size = 4096 - 0x200;
        let rom = vec![0x5A; max_size];

        memory.load_rom(&rom).unwrap();

        assert_eq!(memory.ram[0x200], 0x5A);
        assert_eq!(memory.ram[4095], 0x5A);
    }
}
