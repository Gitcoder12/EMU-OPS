pub mod cpu;
pub mod graphics;
pub mod memory;

pub use cpu::Cpu;
pub use graphics::Graphics;
pub use memory::Memory;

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
