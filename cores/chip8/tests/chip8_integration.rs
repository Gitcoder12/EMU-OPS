use chip8_core::{Cpu, Graphics, Memory, BUILTIN_DEMO_ROM, MAX_ROM_SIZE, PROGRAM_START};
use std::io::ErrorKind;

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
    assert_eq!(memory.ram[PROGRAM_START], 0);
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
fn load_rom_places_bytes_at_program_start_and_validates_bounds() {
    let mut memory = Memory::new();
    let rom = [0x60, 0x2A, 0x61, 0x10];
    memory.load_rom(&rom).unwrap();
    assert_eq!(&memory.ram[0x200..0x204], &rom);

    let empty_err = memory.load_rom(&[]).unwrap_err();
    assert_eq!(empty_err.kind(), ErrorKind::InvalidInput);
    assert_eq!(&memory.ram[0x200..0x204], &rom);

    let oversized = vec![0xFF; MAX_ROM_SIZE + 1];
    let size_err = memory.load_rom(&oversized).unwrap_err();
    assert_eq!(size_err.kind(), ErrorKind::InvalidInput);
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
fn vf_as_destination_register_sets_flag_last_across_alu_opcodes() {
    let mut cpu = Cpu::new();
    let mut memory = Memory::new();
    let mut graphics = Graphics::new();
    let keypad = [false; 16];

    // 8F04: VF = VF + V0 (overflow -> VF = 1)
    cpu.v[0xF] = 250;
    cpu.v[0] = 20;
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0x8F04);
    assert_eq!(cpu.v[0xF], 1);

    // 8F05: VF = VF - V0 (no borrow -> VF = 1; borrow -> VF = 0)
    cpu.v[0xF] = 10;
    cpu.v[0] = 10;
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0x8F05);
    assert_eq!(cpu.v[0xF], 1);

    cpu.v[0xF] = 1;
    cpu.v[0] = 2;
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0x8F05);
    assert_eq!(cpu.v[0xF], 0);

    // 8F06: SHR VF (LSB = 1 must survive in VF)
    cpu.v[0xF] = 0b0000_0101;
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0x8F06);
    assert_eq!(cpu.v[0xF], 1);

    // 8F07: VF = V0 - VF (no borrow -> VF = 1)
    cpu.v[0] = 12;
    cpu.v[0xF] = 4;
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0x8F07);
    assert_eq!(cpu.v[0xF], 1);

    // 8F0E: SHL VF (MSB = 1 must survive in VF)
    cpu.v[0xF] = 0b1000_0001;
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0x8F0E);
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
fn stack_overflow_underflow_and_oob_accesses_never_panic() {
    let mut cpu = Cpu::new();
    let mut memory = Memory::new();
    let mut graphics = Graphics::new();
    let mut keypad = [false; 16];

    // RET on empty stack must not underflow
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0x00EE);
    assert_eq!(cpu.sp, 0);

    // 20 nested CALLs must saturate cleanly at stack capacity (16) without panicking
    for _ in 0..20 {
        cpu.pc = 0x200;
        run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0x2300);
    }
    assert_eq!(cpu.sp as usize, cpu.stack.len());

    // Keypad check with Vx >= 16 masks to low nibble (0x25 & 0x0F == 5)
    cpu.v[0] = 0x25;
    keypad[5] = true;
    cpu.pc = 0x200;
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0xE09E);
    assert_eq!(cpu.pc, 0x204);

    // OOB index register I for Dxyn, Fx33, Fx55, Fx65 must never panic
    cpu.i = 4094;
    cpu.v[0] = 123;
    cpu.pc = 0x200;
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0xD01F);
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0xF033);
    assert_eq!(memory.ram[4094], 1);
    assert_eq!(memory.ram[4095], 2);

    cpu.i = 4092;
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0xFF55);
    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0xFF65);

    // OOB PC fetch halts safely without panicking
    cpu.pc = 4095;
    cpu.fetch(&memory.ram);
    assert_eq!(cpu.opcode, 0x0000);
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
    memory.load_rom(&program).unwrap();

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

#[test]
fn draw_wraps_initial_coordinates_and_clips_at_screen_edges() {
    let mut cpu = Cpu::new();
    let mut memory = Memory::new();
    let mut graphics = Graphics::new();
    let keypad = [false; 16];

    // Place a solid 8x2 sprite at 0x300
    memory.ram[0x300] = 0xFF;
    memory.ram[0x301] = 0xFF;
    cpu.i = 0x300;
    // Initial coords (62 + 64 = 126 -> wraps to 62, 31 + 32 = 63 -> wraps to 31)
    cpu.v[0] = 126;
    cpu.v[1] = 63;

    run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0xD012);

    // Pixels at (62, 31) and (63, 31) are lit; pixels past right/bottom edges clip instead of wrapping
    assert!(graphics.display[31][62]);
    assert!(graphics.display[31][63]);
    assert!(!graphics.display[31][0]);
    assert!(!graphics.display[0][62]);
}

#[test]
fn cxkk_produces_varied_masked_random_bytes() {
    let mut cpu = Cpu::with_seed(0xCAFE_BABE_1234_5678);
    let mut memory = Memory::new();
    let mut graphics = Graphics::new();
    let keypad = [false; 16];

    let mut outputs = Vec::new();
    for _ in 0..32 {
        cpu.pc = 0x200;
        run_opcode(&mut cpu, &mut memory, &mut graphics, &keypad, 0xC00F);
        assert!(cpu.v[0] <= 0x0F);
        outputs.push(cpu.v[0]);
    }
    assert!(outputs.iter().any(|&v| v != outputs[0]));
}

#[test]
fn builtin_demo_rom_runs_smoothly_for_600_frames_with_input_and_bounces() {
    let mut cpu = Cpu::new();
    let mut memory = Memory::new();
    let mut graphics = Graphics::new();
    let mut keypad = [false; 16];

    memory.load_rom(BUILTIN_DEMO_ROM).unwrap();

    let mut render_frames = 0usize;
    let mut saw_dx_negative = false;
    let mut saw_dy_negative = false;
    let mut max_lit_pixels = 0usize;
    let mut paddle_moved_left = false;
    let mut paddle_moved_right = false;

    // Simulate 10 seconds of 60 FPS gameplay at 10 instructions/frame (600 Hz CPU, 60 Hz timers)
    for frame in 0..600 {
        // Exercise interactive paddle input: left (key 7) on frames 60..90, right (key 9) on frames 120..180
        keypad[0x7] = (60..90).contains(&frame);
        keypad[0x9] = (120..180).contains(&frame);

        let mut frame_rendered = false;
        for _ in 0..10 {
            cpu.fetch(&memory.ram);
            if cpu.execute(&mut memory.ram, &mut graphics.display, &keypad) {
                frame_rendered = true;
            }
        }
        cpu.tick();

        if frame_rendered {
            render_frames += 1;
        }
        if cpu.v[2] == 0xFF {
            saw_dx_negative = true;
        }
        if cpu.v[3] == 0xFF {
            saw_dy_negative = true;
        }
        if cpu.v[4] < 28 {
            paddle_moved_left = true;
        }
        if cpu.v[4] > 28 {
            paddle_moved_right = true;
        }

        // Ball & paddle coordinates always remain cleanly inside bounds
        assert!(cpu.v[0] <= 61, "ball X out of bounds: {}", cpu.v[0]);
        assert!(cpu.v[1] <= 28, "ball Y out of bounds: {}", cpu.v[1]);
        assert!(cpu.v[4] <= 56, "paddle X out of bounds: {}", cpu.v[4]);
        assert!(
            (0x200..=0x268).contains(&cpu.pc),
            "unexpected PC: 0x{:03X}",
            cpu.pc
        );

        let lit: usize = graphics
            .display
            .iter()
            .flat_map(|row| row.iter())
            .filter(|&&p| p)
            .count();
        max_lit_pixels = max_lit_pixels.max(lit);
        // 3x3 diamond (5 px) + 8x1 paddle (8 px) => never more than 13 lit pixels (zero trails!)
        assert!(lit <= 13, "stale pixel trail detected: {lit} pixels lit");
    }

    assert!(render_frames >= 100, "expected smooth animation frames, got {render_frames}");
    assert!(saw_dx_negative, "expected ball to bounce off right wall");
    assert!(saw_dy_negative, "expected ball to bounce off bottom wall");
    assert!(paddle_moved_left, "expected key 0x7 to move paddle left");
    assert!(paddle_moved_right, "expected key 0x9 to move paddle right");
    assert!(max_lit_pixels >= 12, "expected both ball and paddle to render");
}
