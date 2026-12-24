use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CpuError {
    ProgramCounterOutOfBounds { pc: u16 },
    StackOverflow,
    StackUnderflow,
    MemoryOutOfBounds { address: usize, length: usize },
    InvalidKeyIndex { index: usize },
    InvalidOpcode { opcode: u16 },
}
impl fmt::Display for CpuError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ProgramCounterOutOfBounds { pc } => write!(f, "program counter out of bounds: 0x{pc:04X}"),
            Self::StackOverflow => write!(f, "CHIP-8 call stack overflow"),
            Self::StackUnderflow => write!(f, "CHIP-8 call stack underflow"),
            Self::MemoryOutOfBounds { address, length } => write!(f, "memory access out of bounds: address=0x{address:04X}, length={length}"),
            Self::InvalidKeyIndex { index } => write!(f, "invalid CHIP-8 keypad index: {index}"),
            Self::InvalidOpcode { opcode } => write!(f, "unsupported CHIP-8 opcode: 0x{opcode:04X}"),
        }
    }
}
impl std::error::Error for CpuError {}

#[derive(Serialize, Deserialize, Clone)]
pub struct Cpu {
    pub pc: u16, pub sp: u8, pub i: u16, pub v: [u8; 16],
    pub stack: [u16; 16], pub delay_timer: u8, pub sound_timer: u8, pub opcode: u16,
}
impl Default for Cpu { fn default() -> Self { Self::new() } }
impl Cpu {
    pub fn new() -> Self {
        Self { pc: 0x200, sp: 0, i: 0, v: [0; 16], stack: [0; 16], delay_timer: 0, sound_timer: 0, opcode: 0 }
    }
    pub fn tick(&mut self) {
        self.delay_timer = self.delay_timer.saturating_sub(1);
        self.sound_timer = self.sound_timer.saturating_sub(1);
    }
    pub fn fetch(&mut self, memory: &[u8; 4096]) -> Result<(), CpuError> {
        let pc = self.pc as usize;
        if pc.checked_add(1).filter(|end| *end < memory.len()).is_none() {
            return Err(CpuError::ProgramCounterOutOfBounds { pc: self.pc });
        }
        self.opcode = u16::from_be_bytes([memory[pc], memory[pc + 1]]);
        self.pc = self.pc.checked_add(2).ok_or(CpuError::ProgramCounterOutOfBounds { pc: self.pc })?;
        Ok(())
    }
    fn memory_range(&self, length: usize) -> Result<std::ops::Range<usize>, CpuError> {
        let start = self.i as usize;
        let end = start.checked_add(length).filter(|end| *end <= 4096)
            .ok_or(CpuError::MemoryOutOfBounds { address: start, length })?;
        Ok(start..end)
    }
    pub fn execute(&mut self, memory: &mut [u8; 4096], display: &mut [[bool; 64]; 32], keypad: &[bool; 16]) -> Result<bool, CpuError> {
        let op = self.opcode;
        let x = ((op >> 8) & 0xF) as usize;
        let y = ((op >> 4) & 0xF) as usize;
        let n = (op & 0xF) as usize;
        let kk = (op & 0xFF) as u8;
        let nnn = op & 0x0FFF;
        let mut needs_render = false;
        match op & 0xF000 {
            0x0000 => match op {
                0x00E0 => { for row in display.iter_mut() { row.fill(false); } needs_render = true; }
                0x00EE => { if self.sp == 0 { return Err(CpuError::StackUnderflow); } self.sp -= 1; self.pc = self.stack[self.sp as usize]; }
                _ => return Err(CpuError::InvalidOpcode { opcode: op }),
            },
            0x1000 => self.pc = nnn,
            0x2000 => { if self.sp as usize >= self.stack.len() { return Err(CpuError::StackOverflow); } self.stack[self.sp as usize] = self.pc; self.sp += 1; self.pc = nnn; }
            0x3000 => if self.v[x] == kk { self.pc = self.pc.wrapping_add(2); },
            0x4000 => if self.v[x] != kk { self.pc = self.pc.wrapping_add(2); },
            0x5000 if n == 0 => if self.v[x] == self.v[y] { self.pc = self.pc.wrapping_add(2); },
            0x6000 => self.v[x] = kk,
            0x7000 => self.v[x] = self.v[x].wrapping_add(kk),
            0x8000 => match n {
                0x0 => self.v[x] = self.v[y],
                0x1 => self.v[x] |= self.v[y],
                0x2 => self.v[x] &= self.v[y],
                0x3 => self.v[x] ^= self.v[y],
                0x4 => { let (value, carry) = self.v[x].overflowing_add(self.v[y]); self.v[x] = value; self.v[0xF] = carry as u8; }
                0x5 => { let (value, borrow) = self.v[x].overflowing_sub(self.v[y]); self.v[x] = value; self.v[0xF] = (!borrow) as u8; }
                0x6 => { self.v[0xF] = self.v[x] & 1; self.v[x] >>= 1; }
                0x7 => { let (value, borrow) = self.v[y].overflowing_sub(self.v[x]); self.v[x] = value; self.v[0xF] = (!borrow) as u8; }
                0xE => { self.v[0xF] = (self.v[x] >> 7) & 1; self.v[x] <<= 1; }
                _ => return Err(CpuError::InvalidOpcode { opcode: op }),
            },
            0x9000 if n == 0 => if self.v[x] != self.v[y] { self.pc = self.pc.wrapping_add(2); },
            0xA000 => self.i = nnn,
            0xB000 => self.pc = nnn.wrapping_add(self.v[0] as u16),
            0xC000 => self.v[x] = rand::random::<u8>() & kk,
            0xD000 => {
                let range = self.memory_range(n)?;
                let x_pos = self.v[x] as usize % 64; let y_pos = self.v[y] as usize % 32;
                self.v[0xF] = 0;
                for (row, address) in range.enumerate() {
                    let sprite_byte = memory[address];
                    for col in 0..8 { if (sprite_byte >> (7 - col)) & 1 == 1 {
                        let px = (x_pos + col) % 64; let py = (y_pos + row) % 32;
                        if display[py][px] { self.v[0xF] = 1; }
                        display[py][px] = !display[py][px];
                    }}
                }
                needs_render = true;
            }
            0xE000 => {
                let key = self.v[x] as usize;
                if key >= keypad.len() { return Err(CpuError::InvalidKeyIndex { index: key }); }
                match kk {
                    0x9E => if keypad[key] { self.pc = self.pc.wrapping_add(2); },
                    0xA1 => if !keypad[key] { self.pc = self.pc.wrapping_add(2); },
                    _ => return Err(CpuError::InvalidOpcode { opcode: op }),
                }
            }
            0xF000 => match kk {
                0x07 => self.v[x] = self.delay_timer,
                0x0A => if let Some(key) = keypad.iter().position(|pressed| *pressed) { self.v[x] = key as u8; } else { self.pc = self.pc.wrapping_sub(2); },
                0x15 => self.delay_timer = self.v[x],
                0x18 => self.sound_timer = self.v[x],
                0x1E => self.i = self.i.wrapping_add(self.v[x] as u16),
                0x29 => self.i = (self.v[x] as u16 & 0xF) * 5,
                0x33 => { let r = self.memory_range(3)?; let value = self.v[x]; memory[r.start] = value / 100; memory[r.start + 1] = (value / 10) % 10; memory[r.start + 2] = value % 10; }
                0x55 => { let r = self.memory_range(x + 1)?; for (register, address) in (0..=x).zip(r) { memory[address] = self.v[register]; } }
                0x65 => { let r = self.memory_range(x + 1)?; for (register, address) in (0..=x).zip(r) { self.v[register] = memory[address]; } }
                _ => return Err(CpuError::InvalidOpcode { opcode: op }),
            },
            _ => return Err(CpuError::InvalidOpcode { opcode: op }),
        }
        Ok(needs_render)
    }
}
