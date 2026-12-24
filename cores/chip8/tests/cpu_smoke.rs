use chip8_core::{Cpu, Memory};

fn run_one(cpu: &mut Cpu, memory: &mut Memory, display: &mut [[bool; 64]; 32]) {
    cpu.fetch(&memory.ram).unwrap();
    cpu.execute(&mut memory.ram, display, &[false; 16]).unwrap();
}

#[test]
fn executes_load_add_and_jump_instructions() {
    let mut cpu = Cpu::new(); let mut memory = Memory::new(); let mut display = [[false; 64]; 32];
    memory.load_rom(&[0x60, 0x05, 0x70, 0x03, 0x12, 0x00]).unwrap();
    run_one(&mut cpu, &mut memory, &mut display); assert_eq!(cpu.v[0], 5);
    run_one(&mut cpu, &mut memory, &mut display); assert_eq!(cpu.v[0], 8);
    run_one(&mut cpu, &mut memory, &mut display); assert_eq!(cpu.pc, 0x200);
}
#[test]
fn call_and_return_restore_program_counter() {
    let mut cpu = Cpu::new(); let mut memory = Memory::new(); let mut display = [[false; 64]; 32];
    memory.load_rom(&[0x22, 0x04, 0x12, 0x02, 0x00, 0xEE]).unwrap();
    run_one(&mut cpu, &mut memory, &mut display); assert_eq!(cpu.pc, 0x204); assert_eq!(cpu.sp, 1);
    run_one(&mut cpu, &mut memory, &mut display); assert_eq!(cpu.pc, 0x202); assert_eq!(cpu.sp, 0);
}
#[test]
fn clear_screen_clears_every_pixel_and_requests_render() {
    let mut cpu = Cpu::new(); let mut memory = Memory::new(); let mut display = [[true; 64]; 32];
    memory.load_rom(&[0x00, 0xE0]).unwrap(); cpu.fetch(&memory.ram).unwrap();
    assert!(cpu.execute(&mut memory.ram, &mut display, &[false; 16]).unwrap());
    assert!(display.iter().flatten().all(|pixel| !pixel));
}
#[test]
fn delay_and_sound_timers_decrement_once_per_tick() {
    let mut cpu = Cpu::new(); cpu.delay_timer = 2; cpu.sound_timer = 1;
    cpu.tick(); assert_eq!(cpu.delay_timer, 1); assert_eq!(cpu.sound_timer, 0);
    cpu.tick(); assert_eq!(cpu.delay_timer, 0); assert_eq!(cpu.sound_timer, 0);
}
#[test]
fn loading_rom_does_not_overwrite_chip8_fontset() {
    let mut memory = Memory::new(); let fontset = memory.ram[..80].to_vec();
    memory.load_rom(&[0x60, 0x01]).unwrap(); assert_eq!(&memory.ram[..80], fontset.as_slice());
}
#[test]
fn fetch_rejects_instruction_past_end_of_memory() {
    let mut cpu = Cpu::new(); cpu.pc = 0x0FFF;
    assert!(cpu.fetch(&[0; 4096]).is_err());
}
#[test]
fn return_without_call_reports_stack_underflow() {
    let mut cpu = Cpu::new(); let mut memory = Memory::new(); let mut display = [[false; 64]; 32];
    cpu.opcode = 0x00EE;
    assert!(cpu.execute(&mut memory.ram, &mut display, &[false; 16]).is_err());
}
#[test]
fn call_stack_overflow_is_reported_without_panicking() {
    let mut cpu = Cpu::new(); let mut memory = Memory::new(); let mut display = [[false; 64]; 32];
    cpu.sp = 16; cpu.opcode = 0x2200;
    assert!(cpu.execute(&mut memory.ram, &mut display, &[false; 16]).is_err());
}
#[test]
fn bcd_write_rejects_memory_overrun() {
    let mut cpu = Cpu::new(); let mut memory = Memory::new(); let mut display = [[false; 64]; 32];
    cpu.i = 4094; cpu.v[0] = 123; cpu.opcode = 0xF033;
    assert!(cpu.execute(&mut memory.ram, &mut display, &[false; 16]).is_err());
}
#[test]
fn invalid_key_index_is_reported() {
    let mut cpu = Cpu::new(); let mut memory = Memory::new(); let mut display = [[false; 64]; 32];
    cpu.v[0] = 255; cpu.opcode = 0xE09E;
    assert!(cpu.execute(&mut memory.ram, &mut display, &[false; 16]).is_err());
}
#[test]
fn unknown_opcode_is_reported() {
    let mut cpu = Cpu::new(); let mut memory = Memory::new(); let mut display = [[false; 64]; 32];
    cpu.opcode = 0x8128;
    assert!(cpu.execute(&mut memory.ram, &mut display, &[false; 16]).is_err());
}
