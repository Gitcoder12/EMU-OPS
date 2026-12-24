use std::error::Error;
use std::fmt;

const RAM_SIZE: usize = 4096;
pub const ROM_START: usize = 0x200;
pub const MAX_ROM_SIZE: usize = RAM_SIZE - ROM_START;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RomLoadError {
    Empty,
    TooLarge { size: usize, max: usize },
}

impl fmt::Display for RomLoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "ROM is empty"),
            Self::TooLarge { size, max } => {
                write!(f, "ROM is {size} bytes; maximum supported size is {max} bytes")
            }
        }
    }
}

impl Error for RomLoadError {}

#[derive(Clone)]
pub struct Memory {
    pub ram: [u8; RAM_SIZE],
}

impl Memory {
    pub fn new() -> Self {
        let mut ram = [0; RAM_SIZE];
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
        ram[..fontset.len()].copy_from_slice(&fontset);
        Self { ram }
    }

    /// Load a ROM at the standard CHIP-8 program address (0x200).
    ///
    /// Validation happens before memory is modified, so failed loads are atomic.
    pub fn load_rom(&mut self, data: &[u8]) -> Result<(), RomLoadError> {
        if data.is_empty() {
            return Err(RomLoadError::Empty);
        }
        if data.len() > MAX_ROM_SIZE {
            return Err(RomLoadError::TooLarge {
                size: data.len(),
                max: MAX_ROM_SIZE,
            });
        }

        let end = ROM_START + data.len();
        self.ram[ROM_START..end].copy_from_slice(data);
        Ok(())
    }
}

impl Default for Memory {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_rom_at_program_start() {
        let mut memory = Memory::new();
        let rom = [0x60, 0x01, 0x12, 0x00];

        assert_eq!(memory.load_rom(&rom), Ok(()));
        assert_eq!(&memory.ram[ROM_START..ROM_START + rom.len()], &rom);
    }

    #[test]
    fn rejects_empty_rom_without_changing_memory() {
        let mut memory = Memory::new();
        let before = memory.ram;

        assert_eq!(memory.load_rom(&[]), Err(RomLoadError::Empty));
        assert_eq!(memory.ram, before);
    }

    #[test]
    fn rejects_oversized_rom_without_changing_memory() {
        let mut memory = Memory::new();
        let before = memory.ram;
        let rom = vec![0xAA; MAX_ROM_SIZE + 1];

        assert_eq!(
            memory.load_rom(&rom),
            Err(RomLoadError::TooLarge {
                size: MAX_ROM_SIZE + 1,
                max: MAX_ROM_SIZE,
            })
        );
        assert_eq!(memory.ram, before);
    }

    #[test]
    fn accepts_maximum_sized_rom() {
        let mut memory = Memory::new();
        let rom = vec![0x5A; MAX_ROM_SIZE];

        assert_eq!(memory.load_rom(&rom), Ok(()));
        assert_eq!(memory.ram[ROM_START], 0x5A);
        assert_eq!(memory.ram[RAM_SIZE - 1], 0x5A);
    }

    #[test]
    fn preserves_fontset_when_loading_rom() {
        let mut memory = Memory::new();
        let font_before = memory.ram[..80].to_vec();

        memory.load_rom(&[0x12, 0x00]).unwrap();

        assert_eq!(&memory.ram[..80], font_before.as_slice());
    }
}
