use serde::{Deserialize, Serialize};

const DEFAULT_RNG_SEED: u64 = 0x9E37_79B9_7F4A_7C15;

fn default_rng_state() -> u64 {
    DEFAULT_RNG_SEED
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Cpu {
    pub pc: u16,
    pub sp: u8,
    pub i: u16,
    pub v: [u8; 16],
    pub stack: [u16; 16],
    pub delay_timer: u8,
    pub sound_timer: u8,
    pub opcode: u16,
    #[serde(default = "default_rng_state")]
    rng_state: u64,
}

impl Cpu {
    pub fn new() -> Self {
        Self::with_seed(DEFAULT_RNG_SEED)
    }

    pub fn with_seed(seed: u64) -> Self {
        Self {
            pc: 0x200,
            sp: 0,
            i: 0,
            v: [0; 16],
            stack: [0; 16],
            delay_timer: 0,
            sound_timer: 0,
            opcode: 0,
            rng_state: if seed == 0 { DEFAULT_RNG_SEED } else { seed },
        }
    }

    pub fn seed_rng(&mut self, seed: u64) {
        self.rng_state = if seed == 0 { DEFAULT_RNG_SEED } else { seed };
    }

    fn next_random_byte(&mut self) -> u8 {
        let mut x = if self.rng_state == 0 {
            DEFAULT_RNG_SEED
        } else {
            self.rng_state
        };
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng_state = x;
        (x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 56) as u8
    }

    /// Decrement active delay and sound timers once (called at 60 Hz).
    pub fn tick(&mut self) {
        if self.delay_timer > 0 {
            self.delay_timer -= 1;
        }
        if self.sound_timer > 0 {
            self.sound_timer -= 1;
        }
    }

    /// Fetch the next 16-bit big-endian opcode from RAM safely without panicking.
    pub fn fetch(&mut self, memory: &[u8; 4096]) {
        let pc = self.pc as usize;
        if pc + 1 >= memory.len() {
            self.opcode = 0x0000;
            return;
        }
        let high = u16::from(memory[pc]);
        let low = u16::from(memory[pc + 1]);
        self.opcode = (high << 8) | low;
        self.pc = self.pc.wrapping_add(2);
    }

    /// Execute the fetched opcode with bounds-checked memory, stack, display, and keypad access.
    pub fn execute(
        &mut self,
        memory: &mut [u8; 4096],
        display: &mut [[bool; 64]; 32],
        keypad: &[bool; 16],
    ) -> bool {
        let op = self.opcode;
        let x = ((op & 0x0F00) >> 8) as usize;
        let y = ((op & 0x00F0) >> 4) as usize;
        let n = (op & 0x000F) as u8;
        let kk = (op & 0x00FF) as u8;
        let nnn = op & 0x0FFF;
        let mut needs_render = false;

        match op & 0xF000 {
            0x0000 => match op {
                0x00E0 => {
                    for row in display.iter_mut() {
                        row.fill(false);
                    }
                    needs_render = true;
                }
                0x00EE if self.sp > 0 => {
                    self.sp -= 1;
                    self.pc = self.stack[self.sp as usize];
                }
                _ => {}
            },
            0x1000 => {
                self.pc = nnn;
            }
            0x2000 => {
                if (self.sp as usize) < self.stack.len() {
                    self.stack[self.sp as usize] = self.pc;
                    self.sp += 1;
                    self.pc = nnn;
                }
            }
            0x3000 => {
                if self.v[x] == kk {
                    self.pc = self.pc.wrapping_add(2);
                }
            }
            0x4000 => {
                if self.v[x] != kk {
                    self.pc = self.pc.wrapping_add(2);
                }
            }
            0x5000 => {
                if n == 0 && self.v[x] == self.v[y] {
                    self.pc = self.pc.wrapping_add(2);
                }
            }
            0x6000 => {
                self.v[x] = kk;
            }
            0x7000 => {
                self.v[x] = self.v[x].wrapping_add(kk);
            }
            0x8000 => match op & 0x000F {
                0x0000 => self.v[x] = self.v[y],
                0x0001 => self.v[x] |= self.v[y],
                0x0002 => self.v[x] &= self.v[y],
                0x0003 => self.v[x] ^= self.v[y],
                0x0004 => {
                    let (sum, carry) = self.v[x].overflowing_add(self.v[y]);
                    self.v[x] = sum;
                    self.v[0xF] = u8::from(carry);
                }
                0x0005 => {
                    let not_borrow = self.v[x] >= self.v[y];
                    self.v[x] = self.v[x].wrapping_sub(self.v[y]);
                    self.v[0xF] = u8::from(not_borrow);
                }
                0x0006 => {
                    let lsb = self.v[x] & 0x01;
                    self.v[x] >>= 1;
                    self.v[0xF] = lsb;
                }
                0x0007 => {
                    let not_borrow = self.v[y] >= self.v[x];
                    self.v[x] = self.v[y].wrapping_sub(self.v[x]);
                    self.v[0xF] = u8::from(not_borrow);
                }
                0x000E => {
                    let msb = (self.v[x] >> 7) & 0x01;
                    self.v[x] <<= 1;
                    self.v[0xF] = msb;
                }
                _ => {}
            },
            0x9000 => {
                if n == 0 && self.v[x] != self.v[y] {
                    self.pc = self.pc.wrapping_add(2);
                }
            }
            0xA000 => {
                self.i = nnn;
            }
            0xB000 => {
                self.pc = nnn.wrapping_add(u16::from(self.v[0])) & 0x0FFF;
            }
            0xC000 => {
                self.v[x] = self.next_random_byte() & kk;
            }
            0xD000 => {
                let x_pos = usize::from(self.v[x]) % 64;
                let y_pos = usize::from(self.v[y]) % 32;
                self.v[0xF] = 0;

                for row in 0..usize::from(n) {
                    let py = y_pos + row;
                    if py >= 32 {
                        break;
                    }
                    let Some(addr) = usize::from(self.i).checked_add(row) else {
                        break;
                    };
                    let Some(&sprite_byte) = memory.get(addr) else {
                        break;
                    };
                    for col in 0..8 {
                        let px = x_pos + col;
                        if px >= 64 {
                            break;
                        }
                        if (sprite_byte >> (7 - col)) & 1 == 1 {
                            if display[py][px] {
                                self.v[0xF] = 1;
                            }
                            display[py][px] ^= true;
                        }
                    }
                }
                needs_render = true;
            }
            0xE000 => {
                let key = usize::from(self.v[x] & 0x0F);
                match kk {
                    0x9E if keypad[key] => {
                        self.pc = self.pc.wrapping_add(2);
                    }
                    0xA1 if !keypad[key] => {
                        self.pc = self.pc.wrapping_add(2);
                    }
                    _ => {}
                }
            }
            0xF000 => match kk {
                0x07 => self.v[x] = self.delay_timer,
                0x0A => {
                    if let Some(key) = keypad.iter().position(|&pressed| pressed) {
                        self.v[x] = key as u8;
                    } else {
                        // No key pressed – repeat this instruction on the next cycle.
                        self.pc = self.pc.wrapping_sub(2);
                    }
                }
                0x15 => self.delay_timer = self.v[x],
                0x18 => self.sound_timer = self.v[x],
                0x1E => self.i = self.i.wrapping_add(u16::from(self.v[x])),
                0x29 => self.i = u16::from(self.v[x] & 0x0F) * 5,
                0x33 => {
                    let val = self.v[x];
                    let base = usize::from(self.i);
                    if let Some(slot) = memory.get_mut(base) {
                        *slot = val / 100;
                    }
                    if let Some(slot) = memory.get_mut(base + 1) {
                        *slot = (val / 10) % 10;
                    }
                    if let Some(slot) = memory.get_mut(base + 2) {
                        *slot = val % 10;
                    }
                }
                0x55 => {
                    let base = usize::from(self.i);
                    for (idx, &reg) in self.v.iter().take(x + 1).enumerate() {
                        if let Some(slot) = memory.get_mut(base + idx) {
                            *slot = reg;
                        } else {
                            break;
                        }
                    }
                }
                0x65 => {
                    let base = usize::from(self.i);
                    for (idx, reg) in self.v.iter_mut().take(x + 1).enumerate() {
                        if let Some(&byte) = memory.get(base + idx) {
                            *reg = byte;
                        } else {
                            break;
                        }
                    }
                }
                _ => {}
            },
            _ => {}
        }
        needs_render
    }
}

#[cfg(test)]
mod tests {
    use super::Cpu;

    #[test]
    fn timer_tick_decrements_each_active_timer_once() {
        let mut cpu = Cpu::new();
        cpu.delay_timer = 2;
        cpu.sound_timer = 1;

        cpu.tick();

        assert_eq!(cpu.delay_timer, 1);
        assert_eq!(cpu.sound_timer, 0);
    }

    #[test]
    fn timer_tick_does_not_underflow_zero_timers() {
        let mut cpu = Cpu::new();

        cpu.tick();

        assert_eq!(cpu.delay_timer, 0);
        assert_eq!(cpu.sound_timer, 0);
    }

    #[test]
    fn fetch_at_end_of_ram_halts_safely_without_panicking() {
        let mut cpu = Cpu::new();
        let ram = [0u8; 4096];

        cpu.pc = 4095;
        cpu.fetch(&ram);
        assert_eq!(cpu.opcode, 0x0000);
        assert_eq!(cpu.pc, 4095);

        cpu.pc = 4096;
        cpu.fetch(&ram);
        assert_eq!(cpu.opcode, 0x0000);
        assert_eq!(cpu.pc, 4096);
    }

    #[test]
    fn vf_destination_edge_cases_preserve_flag_values() {
        let mut ram = [0u8; 4096];
        let mut display = [[false; 64]; 32];
        let keypad = [false; 16];

        // 8F04: VF = VF + V0 -> carry flag must overwrite VF last
        let mut cpu = Cpu::new();
        cpu.v[0xF] = 200;
        cpu.v[0] = 100;
        cpu.opcode = 0x8F04;
        cpu.execute(&mut ram, &mut display, &keypad);
        assert_eq!(cpu.v[0xF], 1);

        // 8F05: VF = VF - V0 -> not-borrow flag must overwrite VF last
        cpu.v[0xF] = 10;
        cpu.v[0] = 3;
        cpu.opcode = 0x8F05;
        cpu.execute(&mut ram, &mut display, &keypad);
        assert_eq!(cpu.v[0xF], 1);

        cpu.v[0xF] = 2;
        cpu.v[0] = 9;
        cpu.opcode = 0x8F05;
        cpu.execute(&mut ram, &mut display, &keypad);
        assert_eq!(cpu.v[0xF], 0);

        // 8F06: SHR VF -> LSB must survive in VF
        cpu.v[0xF] = 0b0000_0011;
        cpu.opcode = 0x8F06;
        cpu.execute(&mut ram, &mut display, &keypad);
        assert_eq!(cpu.v[0xF], 1);

        // 8F07: VF = V0 - VF -> not-borrow flag must overwrite VF last
        cpu.v[0] = 5;
        cpu.v[0xF] = 10;
        cpu.opcode = 0x8F07;
        cpu.execute(&mut ram, &mut display, &keypad);
        assert_eq!(cpu.v[0xF], 0);

        // 8F0E: SHL VF -> MSB must survive in VF
        cpu.v[0xF] = 0b1000_0000;
        cpu.opcode = 0x8F0E;
        cpu.execute(&mut ram, &mut display, &keypad);
        assert_eq!(cpu.v[0xF], 1);
    }

    #[test]
    fn prng_is_deterministic_per_seed_and_non_constant() {
        let mut ram = [0u8; 4096];
        let mut display = [[false; 64]; 32];
        let keypad = [false; 16];

        let mut cpu_a = Cpu::with_seed(0x1234_5678_9ABC_DEF0);
        let mut cpu_b = Cpu::with_seed(0x1234_5678_9ABC_DEF0);

        let mut seq_a = Vec::new();
        let mut seq_b = Vec::new();
        for _ in 0..16 {
            cpu_a.opcode = 0xC0FF;
            cpu_a.execute(&mut ram, &mut display, &keypad);
            seq_a.push(cpu_a.v[0]);

            cpu_b.opcode = 0xC0FF;
            cpu_b.execute(&mut ram, &mut display, &keypad);
            seq_b.push(cpu_b.v[0]);
        }

        assert_eq!(seq_a, seq_b);
        assert!(seq_a.iter().any(|&v| v != seq_a[0]));
    }
}
