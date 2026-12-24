use chip8_core::{Cpu, Graphics, Memory};
use minifb::{Key, Window, WindowOptions};
use std::error::Error;
use std::fs;
use std::io;
use std::time::{Duration, Instant};

const WINDOW_WIDTH: usize = 640;
const WINDOW_HEIGHT: usize = 320;
const INSTRUCTIONS_PER_FRAME: usize = 10;
const FRAME_DURATION: Duration = Duration::from_nanos(1_000_000_000 / 60);

fn main() {
    if let Err(error) = run() {
        eprintln!("emu-ops: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let rom_path = std::env::args_os()
        .nth(1)
        .map(std::path::PathBuf::from)
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "usage: emu-ops <path-to-chip8-rom>",
            )
        })?;

    let rom_data = fs::read(&rom_path).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("could not read ROM '{}': {error}", rom_path.display()),
        )
    })?;

    let mut cpu = Cpu::new();
    let mut memory = Memory::new();
    let mut graphics = Graphics::new();
    memory.load_rom(&rom_data).map_err(|error| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("invalid ROM '{}': {error}", rom_path.display()),
        )
    })?;

    let mut window = Window::new(
        "EMU-OPS - CHIP-8",
        WINDOW_WIDTH,
        WINDOW_HEIGHT,
        WindowOptions::default(),
    )?;
    window.limit_update_rate(Some(FRAME_DURATION));

    let key_map = [
        (Key::X, 0x0),
        (Key::Key1, 0x1),
        (Key::Key2, 0x2),
        (Key::Key3, 0x3),
        (Key::Q, 0x4),
        (Key::W, 0x5),
        (Key::E, 0x6),
        (Key::A, 0x7),
        (Key::S, 0x8),
        (Key::D, 0x9),
        (Key::Z, 0xA),
        (Key::C, 0xB),
        (Key::Key4, 0xC),
        (Key::R, 0xD),
        (Key::F, 0xE),
        (Key::V, 0xF),
    ];

    let mut keypad = [false; 16];
    let mut last_frame = Instant::now();

    while window.is_open() && !window.is_key_down(Key::Escape) {
        for (key, chip_key) in &key_map {
            keypad[*chip_key] = window.is_key_down(*key);
        }

        for _ in 0..INSTRUCTIONS_PER_FRAME {
            cpu.fetch(&memory.ram)?;
            if cpu.execute(&mut memory.ram, &mut graphics.display, &keypad)? {
                graphics.needs_render = true;
            }
        }

        // CHIP-8 delay and sound timers advance at 60 Hz, not once per opcode.
        cpu.tick();

        if graphics.needs_render {
            let mut buffer = vec![0; WINDOW_WIDTH * WINDOW_HEIGHT];
            for y in 0..32 {
                for x in 0..64 {
                    let color = if graphics.display[y][x] {
                        0xFFFFFF
                    } else {
                        0x000000
                    };
                    for sy in 0..10 {
                        for sx in 0..10 {
                            let index = ((y * 10 + sy) * WINDOW_WIDTH) + (x * 10 + sx);
                            buffer[index] = color;
                        }
                    }
                }
            }
            window.update_with_buffer(&buffer, WINDOW_WIDTH, WINDOW_HEIGHT)?;
            graphics.needs_render = false;
        }

        let elapsed = last_frame.elapsed();
        if elapsed < FRAME_DURATION {
            std::thread::sleep(FRAME_DURATION - elapsed);
        }
        last_frame = Instant::now();
    }

    Ok(())
}
