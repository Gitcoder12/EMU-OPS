pub mod cpu;
pub mod demo_rom;
pub mod graphics;
pub mod memory;

pub use cpu::Cpu;
pub use demo_rom::BUILTIN_DEMO_ROM;
pub use graphics::Graphics;
pub use memory::{Memory, MAX_ROM_SIZE, PROGRAM_START, RAM_SIZE};

impl Default for Cpu {
    fn default() -> Self {
        Self::new()
    }
}

impl Default for Memory {
    fn default() -> Self {
        Self::new()
    }
}
