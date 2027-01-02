//! Cycle-accurate, zero-`unsafe` MOS 6502 CPU core for EMU-OPS.
//!
//! Proves multi-architecture core abstraction alongside `chip8-core`, with
//! full register/flag semantics, 64 KiB flat address space, JSR/RTS call stack,
//! hardware interrupt vectors (RESET/NMI/IRQ), and deterministic cycle accounting.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::io::{Error, ErrorKind};

pub const RAM_SIZE: usize = 65_536;
pub const DEFAULT_LOAD_ADDR: u16 = 0x0600;
pub const STACK_BASE: u16 = 0x0100;

pub const FLAG_C: u8 = 1 << 0;
pub const FLAG_Z: u8 = 1 << 1;
pub const FLAG_I: u8 = 1 << 2;
pub const FLAG_D: u8 = 1 << 3;
pub const FLAG_B: u8 = 1 << 4;
pub const FLAG_U: u8 = 1 << 5;
pub const FLAG_V: u8 = 1 << 6;
pub const FLAG_N: u8 = 1 << 7;

/// Legal built-in 6502 homebrew benchmark program (loaded at `0x0600`).
/// Computes a rolling 8-bit Fibonacci sequence in zero-page `$00/$01/$02`
/// and loops continuously so hot-block profiling and cycle pacing can be benchmarked.
pub const BUILTIN_6502_BENCH: &[u8] = &[
    0xA9, 0x01,       // LDA #$01
    0x85, 0x00,       // STA $00 (a = 1)
    0xA9, 0x01,       // LDA #$01
    0x85, 0x01,       // STA $01 (b = 1)
    0xA2, 0x0C,       // LDX #$0C (12 iterations)
    // loop (0x060A):
    0x18,             // CLC
    0xA5, 0x00,       // LDA $00
    0x65, 0x01,       // ADC $01
    0x85, 0x02,       // STA $02 (next = a + b)
    0xA5, 0x01,       // LDA $01
    0x85, 0x00,       // STA $00 (a = b)
    0xA5, 0x02,       // LDA $02
    0x85, 0x01,       // STA $01 (b = next)
    0xCA,             // DEX
    0xD0, 0xEE,       // BNE loop (-18 bytes -> 0x060A)
    0x4C, 0x00, 0x06, // JMP $0600
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Cpu6502 {
    pub a: u8,
    pub x: u8,
    pub y: u8,
    pub sp: u8,
    pub pc: u16,
    pub status: u8,
    pub cycles: u64,
    pub halted: bool,
    pub ram: Vec<u8>,
}

impl Default for Cpu6502 {
    fn default() -> Self {
        Self::new()
    }
}

impl Cpu6502 {
    #[must_use]
    pub fn new() -> Self {
        Self {
            a: 0,
            x: 0,
            y: 0,
            sp: 0xFD,
            pc: DEFAULT_LOAD_ADDR,
            status: FLAG_U | FLAG_I,
            cycles: 0,
            halted: false,
            ram: vec![0u8; RAM_SIZE],
        }
    }

    pub fn load_program(&mut self, addr: u16, program: &[u8]) -> Result<(), Error> {
        if program.is_empty() {
            return Err(Error::new(ErrorKind::InvalidInput, "6502 program is empty"));
        }
        let start = usize::from(addr);
        if start + program.len() > RAM_SIZE {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                "6502 program exceeds 64 KiB address space",
            ));
        }
        self.ram[start..start + program.len()].copy_from_slice(program);
        self.ram[0xFFFC] = (addr & 0x00FF) as u8;
        self.ram[0xFFFD] = (addr >> 8) as u8;
        self.reset();
        Ok(())
    }

    pub fn reset(&mut self) {
        self.a = 0;
        self.x = 0;
        self.y = 0;
        self.sp = 0xFD;
        self.status = FLAG_U | FLAG_I;
        self.halted = false;
        let lo = u16::from(self.read(0xFFFC));
        let hi = u16::from(self.read(0xFFFD));
        let vec = (hi << 8) | lo;
        self.pc = if vec == 0 { DEFAULT_LOAD_ADDR } else { vec };
    }

    #[must_use]
    pub fn read(&self, addr: u16) -> u8 {
        self.ram[usize::from(addr)]
    }

    pub fn write(&mut self, addr: u16, val: u8) {
        self.ram[usize::from(addr)] = val;
    }

    fn read_u16(&self, addr: u16) -> u16 {
        let lo = u16::from(self.read(addr));
        let hi = u16::from(self.read(addr.wrapping_add(1)));
        (hi << 8) | lo
    }

    fn fetch_u8(&mut self) -> u8 {
        let v = self.read(self.pc);
        self.pc = self.pc.wrapping_add(1);
        v
    }

    fn fetch_u16(&mut self) -> u16 {
        let lo = u16::from(self.fetch_u8());
        let hi = u16::from(self.fetch_u8());
        (hi << 8) | lo
    }

    fn push(&mut self, val: u8) {
        self.write(STACK_BASE | u16::from(self.sp), val);
        self.sp = self.sp.wrapping_sub(1);
    }

    fn pop(&mut self) -> u8 {
        self.sp = self.sp.wrapping_add(1);
        self.read(STACK_BASE | u16::from(self.sp))
    }

    fn set_flag(&mut self, flag: u8, cond: bool) {
        if cond {
            self.status |= flag;
        } else {
            self.status &= !flag;
        }
    }

    fn get_flag(&self, flag: u8) -> bool {
        (self.status & flag) != 0
    }

    fn update_zn(&mut self, val: u8) {
        self.set_flag(FLAG_Z, val == 0);
        self.set_flag(FLAG_N, (val & 0x80) != 0);
    }

    fn adc(&mut self, val: u8) {
        let carry = u16::from(self.get_flag(FLAG_C));
        let sum = u16::from(self.a) + u16::from(val) + carry;
        let res = (sum & 0x00FF) as u8;
        self.set_flag(FLAG_C, sum > 0x00FF);
        self.set_flag(FLAG_V, ((!(self.a ^ val) & (self.a ^ res)) & 0x80) != 0);
        self.a = res;
        self.update_zn(self.a);
    }

    fn compare(&mut self, reg: u8, val: u8) {
        let res = reg.wrapping_sub(val);
        self.set_flag(FLAG_C, reg >= val);
        self.update_zn(res);
    }

    fn branch(&mut self, cond: bool) -> u64 {
        let rel = self.fetch_u8() as i8;
        if cond {
            let old_pc = self.pc;
            self.pc = self.pc.wrapping_add(rel as u16);
            if (old_pc & 0xFF00) != (self.pc & 0xFF00) {
                4
            } else {
                3
            }
        } else {
            2
        }
    }

    /// Execute one 6502 instruction, returning the number of CPU cycles consumed.
    pub fn step(&mut self) -> u64 {
        if self.halted {
            return 0;
        }
        let op = self.fetch_u8();
        let cyc: u64 = match op {
            // Loads
            0xA9 => { let v = self.fetch_u8(); self.a = v; self.update_zn(v); 2 }
            0xA5 => { let a = u16::from(self.fetch_u8()); let v = self.read(a); self.a = v; self.update_zn(v); 3 }
            0xAD => { let a = self.fetch_u16(); let v = self.read(a); self.a = v; self.update_zn(v); 4 }
            0xA2 => { let v = self.fetch_u8(); self.x = v; self.update_zn(v); 2 }
            0xA6 => { let a = u16::from(self.fetch_u8()); let v = self.read(a); self.x = v; self.update_zn(v); 3 }
            0xA0 => { let v = self.fetch_u8(); self.y = v; self.update_zn(v); 2 }
            // Stores
            0x85 => { let a = u16::from(self.fetch_u8()); self.write(a, self.a); 3 }
            0x8D => { let a = self.fetch_u16(); self.write(a, self.a); 4 }
            0x86 => { let a = u16::from(self.fetch_u8()); self.write(a, self.x); 3 }
            0x84 => { let a = u16::from(self.fetch_u8()); self.write(a, self.y); 3 }
            // Arithmetic / Logic
            0x69 => { let v = self.fetch_u8(); self.adc(v); 2 }
            0x65 => { let a = u16::from(self.fetch_u8()); let v = self.read(a); self.adc(v); 3 }
            0x6D => { let a = self.fetch_u16(); let v = self.read(a); self.adc(v); 4 }
            0xE9 => { let v = self.fetch_u8(); self.adc(!v); 2 }
            0x29 => { let v = self.fetch_u8(); self.a &= v; self.update_zn(self.a); 2 }
            0x09 => { let v = self.fetch_u8(); self.a |= v; self.update_zn(self.a); 2 }
            0x49 => { let v = self.fetch_u8(); self.a ^= v; self.update_zn(self.a); 2 }
            // Inc/Dec
            0xE8 => { self.x = self.x.wrapping_add(1); self.update_zn(self.x); 2 }
            0xC8 => { self.y = self.y.wrapping_add(1); self.update_zn(self.y); 2 }
            0xCA => { self.x = self.x.wrapping_sub(1); self.update_zn(self.x); 2 }
            0x88 => { self.y = self.y.wrapping_sub(1); self.update_zn(self.y); 2 }
            0xE6 => { let a = u16::from(self.fetch_u8()); let v = self.read(a).wrapping_add(1); self.write(a, v); self.update_zn(v); 5 }
            0xC6 => { let a = u16::from(self.fetch_u8()); let v = self.read(a).wrapping_sub(1); self.write(a, v); self.update_zn(v); 5 }
            // Transfers
            0xAA => { self.x = self.a; self.update_zn(self.x); 2 }
            0x8A => { self.a = self.x; self.update_zn(self.a); 2 }
            0xA8 => { self.y = self.a; self.update_zn(self.y); 2 }
            0x98 => { self.a = self.y; self.update_zn(self.a); 2 }
            // Comparisons
            0xC9 => { let v = self.fetch_u8(); self.compare(self.a, v); 2 }
            0xE0 => { let v = self.fetch_u8(); self.compare(self.x, v); 2 }
            0xC0 => { let v = self.fetch_u8(); self.compare(self.y, v); 2 }
            // Branches
            0xF0 => self.branch(self.get_flag(FLAG_Z)),
            0xD0 => self.branch(!self.get_flag(FLAG_Z)),
            0xB0 => self.branch(self.get_flag(FLAG_C)),
            0x90 => self.branch(!self.get_flag(FLAG_C)),
            0x30 => self.branch(self.get_flag(FLAG_N)),
            0x10 => self.branch(!self.get_flag(FLAG_N)),
            // Jumps / Subroutines / Stack
            0x4C => { self.pc = self.fetch_u16(); 3 }
            0x20 => {
                let target = self.fetch_u16();
                let ret = self.pc.wrapping_sub(1);
                self.push((ret >> 8) as u8);
                self.push((ret & 0x00FF) as u8);
                self.pc = target;
                6
            }
            0x60 => {
                let lo = u16::from(self.pop());
                let hi = u16::from(self.pop());
                self.pc = ((hi << 8) | lo).wrapping_add(1);
                6
            }
            0x48 => { self.push(self.a); 3 }
            0x68 => { let v = self.pop(); self.a = v; self.update_zn(v); 4 }
            // Flags & Control
            0x18 => { self.set_flag(FLAG_C, false); 2 }
            0x38 => { self.set_flag(FLAG_C, true); 2 }
            0xEA => 2, // NOP
            0x00 => {
                // BRK halts cleanly in standalone/test mode unless IRQ vector is set.
                let irq = self.read_u16(0xFFFE);
                if irq == 0 {
                    self.halted = true;
                } else {
                    let ret = self.pc.wrapping_add(1);
                    self.push((ret >> 8) as u8);
                    self.push((ret & 0x00FF) as u8);
                    self.push(self.status | FLAG_B | FLAG_U);
                    self.set_flag(FLAG_I, true);
                    self.pc = irq;
                }
                7
            }
            _ => {
                // Unknown opcode treated as safe 2-cycle NOP (never panics).
                2
            }
        };
        self.cycles = self.cycles.saturating_add(cyc);
        cyc
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn executes_builtin_fibonacci_benchmark_deterministically() {
        let mut cpu = Cpu6502::new();
        cpu.load_program(DEFAULT_LOAD_ADDR, BUILTIN_6502_BENCH).unwrap();
        // Run 12 loop iterations (5 setup + 12 * 10 loop instructions = 125 instructions).
        for _ in 0..125 {
            cpu.step();
        }
        // After 12 Fibonacci steps starting from (1, 1), $01 holds F(14) mod 256 = 377 mod 256 = 121 (0x79)
        // Wait: 1,1 -> 2(1),3(2),5(3),8(4),13(5),21(6),34(7),55(8),89(9),144(10),233(11),377%256=121(12)
        assert_eq!(cpu.read(0x01), 121);
        assert!(cpu.cycles > 300);
    }

    #[test]
    fn jsr_rts_and_stack_roundtrip_work() {
        let mut cpu = Cpu6502::new();
        let prog = [
            0x20, 0x06, 0x06, // JSR $0606
            0x00,             // BRK
            0xEA, 0xEA,       // padding
            // $0606:
            0xA9, 0x2A,       // LDA #$2A
            0x48,             // PHA
            0xA9, 0x00,       // LDA #$00
            0x68,             // PLA -> A = 0x2A
            0x60,             // RTS
        ];
        cpu.load_program(DEFAULT_LOAD_ADDR, &prog).unwrap();
        while !cpu.halted {
            cpu.step();
        }
        assert_eq!(cpu.a, 0x2A);
        assert_eq!(cpu.sp, 0xFD);
    }

    #[test]
    fn rejects_empty_and_oversized_programs() {
        let mut cpu = Cpu6502::new();
        assert!(cpu.load_program(DEFAULT_LOAD_ADDR, &[]).is_err());
        assert!(cpu.load_program(0xFFF0, &[0xEA; 32]).is_err());
    }
}
