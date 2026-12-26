use chip8_core::{Cpu, Graphics, Memory};

fn run_opcode(
    cpu: &mut Cpu,
    memory: &mut Memory,
    graphics: &mut Graphics,
    keypad: &[bool; 16],
    opcode: u16,
) -> bool {
    let pc = cpu.pc as usize;
    memory.ram[pc] = (opcode >> 8) as u8;
    memory.ram[pc + 1] = (opcode & 0x00FF) as u8;
    cpu.fetch(&memory.ram);
    cpu.execute(&mut memory.ram, &mut graphics.display, keypad)
}

#[test]
fn fontset_is_loaded_at_memory_start() {
    let memory = Memory::default();
    assert_eq!(&memory.ram[0..5], &[0xF0, 0x90, 0x90, 0x90, 0xF0]);
    assert_eq!(&memory.ram[75..80], &[0xF0, 0x80, 0xF0, 0x80, 0x80]);
    assert_eq!(memory.ram[0x200], 0);
}

#[test]
fn cpu_default_and_serde_roundtrip() {
    let mut cpu = Cpu::default();
    assert_eq!(cpu.pc, 0x200);
    assert_eq!(cpu.sp, 0);
    assert_eq!(cpu.delay_timer, 0);
    assert_eq!(cpu.sound_timer, 0);

    cpu.v[0] = 0xAB;
    cpu.i = 0x345;
    cpu.delay_timer = 12;

    let json = serde_json::to_string(&cpu).expect("serialize Cpu");
    let restored: Cpu = serde_json::from_str(&json).expect("deserialize Cpu");
    assert_eq!(restored.pc, 0x200);
    assert_eq!(restored.v[0], 0xAB);
    assert_eq!(restored.i, 0x345);
    assert_eq!(restored.delay_timer, 12);
}

#[test]
fn load_rom_places_bytes_at_program_start() {
    let mut memory = Memory::new();
    let rom = [0x60, 0x2A, 0x61, 0x10];
    memory.load_rom(&rom);

    assert_eq!(&memory.ram[0x200..0x204], &rom);
}

#[test]
fn alu_and_immediate_opcodes() {
    let mut cpu = Cpu::new();
    let mut memory = Memory::new();
    let mut graphics = Graphics::new();
    let keypad = [false; 16];

    // 6005: V0 = 5, 6103: V1 = 3
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0x6005);
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0x6103);
    assert_eq!(cpu.v[0], 5);
    assert_eq!(cpu.v[1], 3);

    // 70FE: V0 = (5 + 0xFE) wrapping = 3
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0x70FE);
    assert_eq!(cpu.v[0], 3);

    // 8200: V2 = V0 (3)
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0x8200);
    assert_eq!(cpu.v[2], 3);

    // 8011 (OR), 8012 (AND), 8013 (XOR)
    cpu.v[0] = 0b1010;
    cpu.v[1] = 0b1100;
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0x8011);
    assert_eq!(cpu.v[0], 0b1110);
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0x8012);
    assert_eq!(cpu.v[0], 0b1100);
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0x8013);
    assert_eq!(cpu.v[0], 0b0000);

    // 8014: ADD with overflow sets VF = 1
    cpu.v[0] = 250;
    cpu.v[1] = 10;
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0x8014);
    assert_eq!(cpu.v[0], 4);
    assert_eq!(cpu.v[0xF], 1);

    // 8015: SUB without borrow sets VF = 1; with borrow sets VF = 0
    cpu.v[0] = 10;
    cpu.v[1] = 4;
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0x8015);
    assert_eq!(cpu.v[0], 6);
    assert_eq!(cpu.v[0xF], 1);

    cpu.v[0] = 2;
    cpu.v[1] = 5;
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0x8015);
    assert_eq!(cpu.v[0], 253);
    assert_eq!(cpu.v[0xF], 0);

    // 8006: SHR saves LSB in VF
    cpu.v[0] = 0b0000_0101;
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0x8006);
    assert_eq!(cpu.v[0], 0b0000_0010);
    assert_eq!(cpu.v[0xF], 1);

    // 8017: SUBN (V1 - V0)
    cpu.v[0] = 3;
    cpu.v[1] = 10;
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0x8017);
    assert_eq!(cpu.v[0], 7);
    assert_eq!(cpu.v[0xF], 1);

    // 800E: SHL saves MSB in VF
    cpu.v[0] = 0b1000_0001;
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0x800E);
    assert_eq!(cpu.v[0], 0b0000_0010);
    assert_eq!(cpu.v[0xF], 1);
}

#[test]
fn flow_control_subroutines_and_skips() {
    let mut cpu = Cpu::new();
    let mut memory = Memory::new();
    let mut graphics = Graphics::new();
    let keypad = [false; 16];

    // 1300: JP 0x300
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0x1300);
    assert_eq!(cpu.pc, 0x300);

    // 2400: CALL 0x400, then 00EE: RET -> returns to 0x302
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0x2400);
    assert_eq!(cpu.pc, 0x400);
    assert_eq!(cpu.sp, 1);
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0x00EE);
    assert_eq!(cpu.pc, 0x302);
    assert_eq!(cpu.sp, 0);

    // 3042: SE V0, 0x42 (skip when equal)
    cpu.v[0] = 0x42;
    let before = cpu.pc;
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0x3042);
    assert_eq!(cpu.pc, before + 4);

    // 4042: SNE V0, 0x42 (do not skip when equal)
    let before = cpu.pc;
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0x4042);
    assert_eq!(cpu.pc, before + 2);

    // 5010: SE V0, V1 and 9010: SNE V0, V1
    cpu.v[1] = 0x42;
    let before = cpu.pc;
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0x5010);
    assert_eq!(cpu.pc, before + 4);

    cpu.v[1] = 0x01;
    let before = cpu.pc;
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0x9010);
    assert_eq!(cpu.pc, before + 4);

    // B210: JP V0 + 0x210
    cpu.v[0] = 0x04;
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0xB210);
    assert_eq!(cpu.pc, 0x214);
}

#[test]
fn keypad_skips_and_wait_for_key() {
    let mut cpu = Cpu::new();
    let mut memory = Memory::new();
    let mut graphics = Graphics::new();
    let mut keypad = [false; 16];

    cpu.v[0] = 5;
    keypad[5] = true;

    // E09E skips when key V0 is pressed
    let before = cpu.pc;
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0xE09E);
    assert_eq!(cpu.pc, before + 4);

    // E0A1 skips when key V0 is NOT pressed
    keypad[5] = false;
    let before = cpu.pc;
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0xE0A1);
    assert_eq!(cpu.pc, before + 4);

    // F10A blocks (repeats PC) until a key is pressed
    let wait_pc = cpu.pc;
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0xF10A);
    assert_eq!(cpu.pc, wait_pc);

    keypad[0xA] = true;
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0xF10A);
    assert_eq!(cpu.v[1], 0xA);
    assert_eq!(cpu.pc, wait_pc + 2);
}

#[test]
fn timers_bcd_and_memory_transfer_opcodes() {
    let mut cpu = Cpu::new();
    let mut memory = Memory::new();
    let mut graphics = Graphics::new();
    let keypad = [false; 16];

    // Timers: F015 (delay), F018 (sound), tick, F107 (read delay)
    cpu.v[0] = 3;
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0xF015);
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0xF018);
    cpu.tick();
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0xF107);
    assert_eq!(cpu.v[1], 2);
    assert_eq!(cpu.sound_timer, 2);

    // A300: I = 0x300, F01E: I += V0 (3)
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0xA300);
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0xF01E);
    assert_eq!(cpu.i, 0x303);

    // F033: BCD of 254 -> [2, 5, 4] at I..I+3
    cpu.v[0] = 254;
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0xF033);
    assert_eq!(&memory.ram[0x303..0x306], &[2, 5, 4]);

    // F255 (dump V0..=V2) and F265 (load V0..=V2)
    cpu.v[0] = 0x11;
    cpu.v[1] = 0x22;
    cpu.v[2] = 0x33;
    cpu.i = 0x320;
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0xF255);
    assert_eq!(&memory.ram[0x320..0x323], &[0x11, 0x22, 0x33]);

    cpu.v[0] = 0;
    cpu.v[1] = 0;
    cpu.v[2] = 0;
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0xF265);
    assert_eq!(&cpu.v[0..3], &[0x11, 0x22, 0x33]);
}

#[test]
fn synthetic_program_draws_font_digit_handles_collision_and_clears() {
    let mut cpu = Cpu::new();
    let mut memory = Memory::new();
    let mut graphics = Graphics::new();
    let keypad = [false; 16];

    // Synthetic CHIP-8 test program:
    // 0x200: 6000  LD V0, 0      (digit '0')
    // 0x202: 6102  LD V1, 2      (x = 2)
    // 0x204: 6203  LD V2, 3      (y = 3)
    // 0x206: F029  LD F, V0      (I = font address for '0' = 0)
    // 0x208: D125  DRW V1, V2, 5 (draw 4x5 sprite of '0')
    // 0x20A: D125  DRW V1, V2, 5 (redraw to trigger XOR collision)
    // 0x20C: 00E0  CLS           (clear display)
    let program: [u8; 14] = [
        0x60, 0x00, 0x61, 0x02, 0x62, 0x03, 0xF0, 0x29, 0xD1, 0x25, 0xD1, 0x25, 0x00, 0xE0,
    ];
    memory.load_rom(&program);

    // Step through setup + first draw (5 instructions)
    let mut rendered = false;
    for _ in 0..5 {
        cpu.fetch(&memory.ram);
        if cpu.execute(&mut memory.ram, &mut graphics.display, &keypad) {
            rendered = true;
        }
    }

    assert!(rendered);
    assert_eq!(cpu.i, 0);
    assert_eq!(cpu.v[0xF], 0);
    // Top row of '0' is 0xF0 => 4 lit pixels at (2..6, 3)
    assert!(graphics.display[3][2]);
    assert!(graphics.display[3][3]);
    assert!(graphics.display[3][4]);
    assert!(graphics.display[3][5]);
    assert!(!graphics.display[3][6]);
    // Second row of '0' is 0x90 => lit at x=2 and x=5, dark at x=3,4
    assert!(graphics.display[4][2]);
    assert!(!graphics.display[4][3]);
    assert!(!graphics.display[4][4]);
    assert!(graphics.display[4][5]);

    // Second DRW XORs the same pixels off and sets collision flag VF = 1
    cpu.fetch(&memory.ram);
    assert!(cpu.execute(&mut memory.ram, &mut graphics.display, &keypad));
    assert_eq!(cpu.v[0xF], 1);
    assert!(!graphics.display[3][2]);

    // Draw a single pixel manually then verify 00E0 clears display
    graphics.display[10][10] = true;
    cpu.fetch(&memory.ram);
    assert!(cpu.execute(&mut memory.ram, &mut graphics.display, &keypad));
    assert!(graphics
        .display
        .iter()
        .all(|row| row.iter().all(|&p| !p)));
}
