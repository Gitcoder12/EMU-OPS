use chip8_core::{Cpu, Graphics, Memory, BUILTIN_DEMO_ROM};
use emu_ops::features::{
    AnomalyDetector, HealthDashboard, HealthTelemetry, PerfBudgetMonitor, PerformanceBudget,
    RollingSaveStates, SaveState, SaveStateConfig, TelemetrySample,
};
use emu_ops::supervisor::{
    EmulatorCore, ExternalEmulatorKind, HotBlockProfiler, Mos6502CoreAdapter, SelfHealingSupervisor,
};
use minifb::{Key, Window, WindowOptions};
use mos6502_core::{BUILTIN_6502_BENCH, DEFAULT_LOAD_ADDR};
use std::env;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const DISPLAY_WIDTH: usize = 64;
const DISPLAY_HEIGHT: usize = 32;
const SCALE: usize = 10;
const WINDOW_WIDTH: usize = DISPLAY_WIDTH * SCALE;
const WINDOW_HEIGHT: usize = DISPLAY_HEIGHT * SCALE;
const TARGET_FPS: u32 = 60;
const DEFAULT_CYCLES_PER_FRAME: usize = 10;
const DEFAULT_ROM_PATH: &str = "./roms/pong.ch8";

const PIXEL_ON_COLOR: u32 = 0x00F4_F4F6;
const PIXEL_OFF_COLOR: u32 = 0x0010_131A;

const KEY_MAP: [(Key, usize); 16] = [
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

#[derive(Debug, PartialEq, Eq)]
struct CliConfig {
    rom_path: Option<PathBuf>,
    core: String,
    supervise: Option<String>,
    game_id: String,
    use_demo: bool,
    cycles_per_frame: usize,
    headless_frames: Option<u64>,
    json_output: bool,
    show_help: bool,
}

impl Default for CliConfig {
    fn default() -> Self {
        Self {
            rom_path: None,
            core: "chip8".to_string(),
            supervise: None,
            game_id: "DEFAULT-TITLE".to_string(),
            use_demo: false,
            cycles_per_frame: DEFAULT_CYCLES_PER_FRAME,
            headless_frames: None,
            json_output: false,
            show_help: false,
        }
    }
}

fn parse_args<I, S>(args: I) -> Result<CliConfig, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut cfg = CliConfig::default();
    let mut iter = args.into_iter();

    while let Some(arg) = iter.next() {
        let arg = arg.as_ref();
        match arg {
            "-h" | "--help" => {
                cfg.show_help = true;
                return Ok(cfg);
            }
            "--demo" => {
                cfg.use_demo = true;
            }
            "--json" => {
                cfg.json_output = true;
            }
            "--core" => {
                let raw = iter
                    .next()
                    .ok_or_else(|| "Missing value for --core".to_string())?;
                let val = raw.as_ref().trim().to_ascii_lowercase();
                if val != "chip8" && val != "mos6502" {
                    return Err(format!("Unsupported --core '{val}'; expected chip8 or mos6502"));
                }
                cfg.core = val;
            }
            "--supervise" => {
                let raw = iter
                    .next()
                    .ok_or_else(|| "Missing value for --supervise".to_string())?;
                ExternalEmulatorKind::parse(raw.as_ref()).map_err(|e| e.to_string())?;
                cfg.supervise = Some(raw.as_ref().trim().to_ascii_lowercase());
            }
            "--game-id" => {
                let raw = iter
                    .next()
                    .ok_or_else(|| "Missing value for --game-id".to_string())?;
                if raw.as_ref().trim().is_empty() {
                    return Err("--game-id must be non-empty".to_string());
                }
                cfg.game_id = raw.as_ref().trim().to_string();
            }
            "--cycles-per-frame" => {
                let raw = iter
                    .next()
                    .ok_or_else(|| "Missing value for --cycles-per-frame".to_string())?;
                let parsed: usize = raw
                    .as_ref()
                    .parse()
                    .map_err(|_| format!("Invalid --cycles-per-frame value: {}", raw.as_ref()))?;
                if parsed == 0 {
                    return Err("--cycles-per-frame must be at least 1".to_string());
                }
                cfg.cycles_per_frame = parsed;
            }
            "--headless-frames" => {
                let raw = iter
                    .next()
                    .ok_or_else(|| "Missing value for --headless-frames".to_string())?;
                let parsed: u64 = raw
                    .as_ref()
                    .parse()
                    .map_err(|_| format!("Invalid --headless-frames value: {}", raw.as_ref()))?;
                if parsed == 0 {
                    return Err("--headless-frames must be at least 1".to_string());
                }
                cfg.headless_frames = Some(parsed);
            }
            other if other.starts_with('-') => {
                return Err(format!("Unknown option: {other}. Use --help for usage."));
            }
            path => {
                if cfg.rom_path.is_some() {
                    return Err(format!("Unexpected extra argument: {path}"));
                }
                cfg.rom_path = Some(PathBuf::from(path));
            }
        }
    }

    Ok(cfg)
}

fn print_usage() {
    println!(
        "\
EMU-OPS v0.2 – Multi-Core Emulator & Universal Self-Healing Supervisor

USAGE:
    emu-ops [OPTIONS] [ROM_PATH]

OPTIONS:
    --core <chip8|mos6502>    Built-in Rust CPU core (default: chip8)
    --demo                    Run built-in demo/benchmark program for selected core
    --supervise <EMU>         Run self-healing supervisor for external emulator
                              (ryubing, ryujinx, rpcs3, pcsx2, shadps4, dolphin, retroarch)
    --game-id <ID>            Title ID label for supervisor tuning profile
    --cycles-per-frame <N>    CPU instructions/cycles per 60 Hz frame (default: {DEFAULT_CYCLES_PER_FRAME})
    --headless-frames <N>     Run N frames without a window and print telemetry summary
    --json                    Emit machine-readable JSON telemetry/profile output
    -h, --help                Show this help message

CONTROLS:
    CHIP-8 Keypad:  1 2 3 4 / Q W E R / A S D F / Z X C V
    Built-in Demo:  A = Paddle Left, D = Paddle Right, Esc = Quit"
    );
}

fn load_rom_source(cfg: &CliConfig) -> Result<(String, Vec<u8>), io::Error> {
    if cfg.use_demo {
        return Ok(("Built-in Demo".to_string(), BUILTIN_DEMO_ROM.to_vec()));
    }

    if let Some(ref path) = cfg.rom_path {
        let data = fs::read(path).map_err(|err| {
            io::Error::new(
                err.kind(),
                format!("Unable to read CHIP-8 ROM at {}: {err}", path.display()),
            )
        })?;
        let label = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("ROM")
            .to_string();
        return Ok((label, data));
    }

    match fs::read(DEFAULT_ROM_PATH) {
        Ok(data) => Ok(("pong.ch8".to_string(), data)),
        Err(err) if err.kind() == ErrorKind::NotFound => {
            println!(
                "No ROM found at {DEFAULT_ROM_PATH}. Running built-in playable demo ROM.\n\
                 Tip: pass a ROM path (`emu-ops path/to/game.ch8`) or run `emu-ops --help`."
            );
            Ok(("Built-in Demo".to_string(), BUILTIN_DEMO_ROM.to_vec()))
        }
        Err(err) => Err(io::Error::new(
            err.kind(),
            format!("Unable to read CHIP-8 ROM at {DEFAULT_ROM_PATH}: {err}"),
        )),
    }
}

/// Execute `cycles_per_frame` CPU instructions followed by a single 60 Hz timer tick.
fn step_frame(
    cpu: &mut Cpu,
    memory: &mut Memory,
    graphics: &mut Graphics,
    keypad: &[bool; 16],
    cycles_per_frame: usize,
) {
    for _ in 0..cycles_per_frame {
        cpu.fetch(&memory.ram);
        if cpu.execute(&mut memory.ram, &mut graphics.display, keypad) {
            graphics.needs_render = true;
        }
    }
    cpu.tick();
}

/// Scale the 64x32 monochrome CHIP-8 display into the pre-allocated 640x320 RGB buffer.
fn render_framebuffer(display: &[[bool; DISPLAY_WIDTH]; DISPLAY_HEIGHT], buffer: &mut [u32]) {
    for (y, row) in display.iter().enumerate() {
        for (x, &lit) in row.iter().enumerate() {
            let color = if lit { PIXEL_ON_COLOR } else { PIXEL_OFF_COLOR };
            let base_y = y * SCALE;
            let base_x = x * SCALE;
            for sy in 0..SCALE {
                let row_offset = (base_y + sy) * WINDOW_WIDTH + base_x;
                buffer[row_offset..row_offset + SCALE].fill(color);
            }
        }
    }
}

fn count_lit_pixels(display: &[[bool; DISPLAY_WIDTH]; DISPLAY_HEIGHT]) -> usize {
    display
        .iter()
        .flat_map(|row| row.iter())
        .filter(|&&lit| lit)
        .count()
}

fn update_telemetry(
    perf_monitor: &mut PerfBudgetMonitor,
    health: &mut HealthDashboard,
    frame_time_ms: f32,
    compute_ms: f32,
    target_ms: f32,
) {
    let measured_fps = if frame_time_ms > 0.0 {
        (1000.0 / frame_time_ms).min(TARGET_FPS as f32 * 2.0)
    } else {
        TARGET_FPS as f32
    };
    perf_monitor.update(measured_fps);
    let frame_var = (frame_time_ms - target_ms).abs();
    health.update(HealthTelemetry {
        crash_prob: 0.0,
        frame_var,
        cache_hit: 1.0,
        audio_glitches: 0,
        input_lag_ms: compute_ms,
    });
}

fn run_headless(
    rom_label: &str,
    frames: u64,
    cycles_per_frame: usize,
    json_output: bool,
    cpu: &mut Cpu,
    memory: &mut Memory,
    graphics: &mut Graphics,
) -> (u32, usize, u64) {
    let keypad = [false; 16];
    let mut perf_monitor = PerfBudgetMonitor::new(PerformanceBudget::FixedFPS(TARGET_FPS));
    let mut health = HealthDashboard::new();
    let mut anomaly = AnomalyDetector::new();
    let mut save_states = RollingSaveStates::new(SaveStateConfig {
        max_states: 8,
        save_interval_secs: 1,
        compression_enabled: false,
    });
    let mut proactive_recoveries: u64 = 0;
    let target_ms = 1000.0 / TARGET_FPS as f32;
    let start = Instant::now();

    for frame in 1..=frames {
        let frame_start = Instant::now();
        step_frame(cpu, memory, graphics, &keypad, cycles_per_frame);
        let compute_ms = frame_start.elapsed().as_secs_f32() * 1000.0;
        let paced_ms = compute_ms.max(target_ms);

        anomaly.add_sample(TelemetrySample {
            memory_allocation_rate: 0.0,
            cache_miss_rate: 0.0,
            frame_time_ms: paced_ms,
            cpu_temp: 48.0,
            gpu_utilization: 35.0,
        });
        let crash_prob = anomaly.predict_crash();

        if save_states.update_frame(frame) {
            let mut snap = SaveState::new(frame, memory.ram.to_vec());
            if crash_prob < 0.25 {
                snap.mark_stable();
            }
            save_states.push_state(snap);
        }

        if anomaly.should_trigger_proactive_recovery() {
            if let Ok(recovered) = save_states.try_recovery() {
                if recovered.state_data.len() == memory.ram.len() {
                    memory.ram.copy_from_slice(&recovered.state_data);
                    proactive_recoveries += 1;
                }
            }
        }

        perf_monitor.update(if paced_ms > 0.0 {
            (1000.0 / paced_ms).min(TARGET_FPS as f32 * 2.0)
        } else {
            TARGET_FPS as f32
        });
        health.update(HealthTelemetry {
            crash_prob,
            frame_var: (paced_ms - target_ms).abs(),
            cache_hit: 1.0,
            audio_glitches: 0,
            input_lag_ms: compute_ms,
        });
    }

    let total_ms = start.elapsed().as_secs_f64() * 1000.0;
    let lit_pixels = count_lit_pixels(&graphics.display);
    let stats = save_states.get_stats();
    let score = health.score();

    if json_output {
        let escaped_rom = rom_label.replace('\\', "\\\\").replace('"', "\\\"");
        println!(
            "{{\"rom\":\"{escaped_rom}\",\"frames\":{frames},\"cycles_per_frame\":{cycles_per_frame},\
             \"pc\":\"0x{:03X}\",\"lit_pixels\":{lit_pixels},\"health_score\":{score},\
             \"crash_probability\":{:.4},\"saved_states\":{},\"stable_states\":{},\
             \"proactive_recoveries\":{proactive_recoveries},\"elapsed_ms\":{:.2}}}",
            cpu.pc,
            anomaly.predict_crash(),
            stats.total_states,
            stats.stable_states,
            total_ms
        );
    } else {
        println!(
            "EMU-OPS headless run complete: rom=\"{rom_label}\" frames={frames} \
             cycles_per_frame={cycles_per_frame} pc=0x{:03X} lit_pixels={lit_pixels} \
             health={score}/100 states={} recoveries={proactive_recoveries} elapsed={total_ms:.2}ms",
            cpu.pc, stats.total_states
        );
    }
    (score, stats.total_states, proactive_recoveries)
}

fn run_windowed(
    rom_label: &str,
    cycles_per_frame: usize,
    cpu: &mut Cpu,
    memory: &mut Memory,
    graphics: &mut Graphics,
) -> Result<(), Box<dyn std::error::Error>> {
    // Seed PRNG from wall clock for varied interactive gameplay.
    if let Ok(since_epoch) = SystemTime::now().duration_since(UNIX_EPOCH) {
        cpu.seed_rng(since_epoch.as_nanos() as u64);
    }

    let base_title = format!("EMU-OPS – {rom_label}");
    let mut window = Window::new(
        &base_title,
        WINDOW_WIDTH,
        WINDOW_HEIGHT,
        WindowOptions::default(),
    )?;
    // Handle 60 Hz pacing explicitly with a monotonic deadline so we never double-sleep.
    window.limit_update_rate(None);

    let frame_duration = Duration::from_nanos(1_000_000_000 / u64::from(TARGET_FPS));
    let target_ms = 1000.0 / TARGET_FPS as f32;
    let mut next_frame = Instant::now() + frame_duration;
    let mut last_tick = Instant::now();

    let mut buffer = vec![PIXEL_OFF_COLOR; WINDOW_WIDTH * WINDOW_HEIGHT];
    let mut keypad = [false; 16];
    let mut perf_monitor = PerfBudgetMonitor::new(PerformanceBudget::FixedFPS(TARGET_FPS));
    let mut health = HealthDashboard::new();
    let mut frame_count: u64 = 0;

    while window.is_open() && !window.is_key_down(Key::Escape) {
        let work_start = Instant::now();
        for &(key, chip_key) in &KEY_MAP {
            keypad[chip_key] = window.is_key_down(key);
        }

        step_frame(cpu, memory, graphics, &keypad, cycles_per_frame);

        if graphics.needs_render {
            render_framebuffer(&graphics.display, &mut buffer);
            window.update_with_buffer(&buffer, WINDOW_WIDTH, WINDOW_HEIGHT)?;
            graphics.needs_render = false;
        } else {
            // Always pump window & keyboard events even when no sprite changed.
            window.update();
        }
        let compute_ms = work_start.elapsed().as_secs_f32() * 1000.0;

        let now = Instant::now();
        if next_frame > now {
            std::thread::sleep(next_frame - now);
            next_frame += frame_duration;
        } else {
            // Reset deadline after stalls to avoid burst catch-up jitter.
            next_frame = Instant::now() + frame_duration;
        }

        let frame_now = Instant::now();
        let actual_ms = frame_now.duration_since(last_tick).as_secs_f32() * 1000.0;
        last_tick = frame_now;
        update_telemetry(&mut perf_monitor, &mut health, actual_ms, compute_ms, target_ms);

        frame_count += 1;
        if frame_count.is_multiple_of(30) {
            window.set_title(&format!(
                "{base_title} | {:.1} FPS | Health {}/100",
                perf_monitor.fps(),
                health.score()
            ));
        }
    }

    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = parse_args(env::args().skip(1)).map_err(|msg| {
        io::Error::new(ErrorKind::InvalidInput, msg)
    })?;

    if cfg.show_help {
        print_usage();
        return Ok(());
    }

    if let Some(ref emu_name) = cfg.supervise {
        let kind = ExternalEmulatorKind::parse(emu_name)?;
        let mut sup = SelfHealingSupervisor::new(kind, &cfg.game_id, TARGET_FPS);
        let frames = cfg.headless_frames.unwrap_or(120) as usize;
        let samples: Vec<TelemetrySample> = (0..frames)
            .map(|i| TelemetrySample {
                memory_allocation_rate: if i > frames * 2 / 3 { 0.45 } else { 0.12 },
                cache_miss_rate: if i > frames / 2 { 0.35 } else { 0.06 },
                frame_time_ms: if i > frames / 2 { 22.5 } else { 16.6 },
                cpu_temp: 62.0,
                gpu_utilization: 84.0,
            })
            .collect();
        let profile = sup.supervise_samples(&samples, false);
        if cfg.json_output {
            println!("{}", serde_json::to_string_pretty(&profile)?);
        } else {
            println!(
                "EMU-OPS Universal Supervisor ({emu_name} | config={}): game={} backend={} res={:.2}x audio={}ms health={}/100 sha256={}",
                kind.config_file_hint(),
                profile.game_id,
                profile.graphics_backend,
                profile.resolution_scale,
                profile.audio_buffer_ms,
                profile.health_score,
                &profile.profile_sha256[..16]
            );
        }
        return Ok(());
    }

    if cfg.core == "mos6502" {
        let program = if cfg.use_demo || cfg.rom_path.is_none() {
            BUILTIN_6502_BENCH.to_vec()
        } else {
            fs::read(cfg.rom_path.as_ref().unwrap())?
        };
        let mut core = Mos6502CoreAdapter::from_program(DEFAULT_LOAD_ADDR, &program)?;
        let mut profiler = HotBlockProfiler::new();
        let frames = cfg.headless_frames.unwrap_or(120);
        let cycles_budget = cfg.cycles_per_frame.max(300);
        let t0 = Instant::now();
        for _ in 0..frames {
            core.step_frame(cycles_budget, &mut profiler);
        }
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let hot = profiler.summarize(20);
        if cfg.json_output {
            println!(
                "{}",
                serde_json::json!({
                    "core": core.core_name(),
                    "frames": frames,
                    "cycles": core.total_cycles(),
                    "pc": format!("0x{:04X}", core.pc()),
                    "fib_zero_page": core.cpu.read(0x01),
                    "elapsed_ms": (elapsed_ms * 100.0).round() / 100.0,
                    "hot_block_profile": hot,
                })
            );
        } else {
            println!(
                "EMU-OPS mos6502 run complete: frames={frames} cycles={} pc=0x{:04X} jit_candidates={} top_hot_pc={} elapsed={elapsed_ms:.2}ms",
                core.total_cycles(),
                core.pc(),
                hot.jit_candidates,
                hot.top_hot_pc
            );
        }
        return Ok(());
    }

    let (rom_label, rom_data) = load_rom_source(&cfg)?;

    let mut cpu = Cpu::new();
    let mut memory = Memory::new();
    let mut graphics = Graphics::new();
    memory.load_rom(&rom_data)?;

    if let Some(frames) = cfg.headless_frames {
        run_headless(
            &rom_label,
            frames,
            cfg.cycles_per_frame,
            cfg.json_output,
            &mut cpu,
            &mut memory,
            &mut graphics,
        );
        return Ok(());
    }

    run_windowed(
        &rom_label,
        cfg.cycles_per_frame,
        &mut cpu,
        &mut memory,
        &mut graphics,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_args_defaults_and_options() {
        let default_cfg = parse_args::<[&str; 0], &str>([]).unwrap();
        assert_eq!(default_cfg, CliConfig::default());

        let demo_cfg = parse_args([
            "--core",
            "mos6502",
            "--demo",
            "--json",
            "--cycles-per-frame",
            "12",
            "--headless-frames",
            "60",
        ])
        .unwrap();
        assert_eq!(demo_cfg.core, "mos6502");
        assert!(demo_cfg.use_demo);
        assert!(demo_cfg.json_output);
        assert_eq!(demo_cfg.cycles_per_frame, 12);
        assert_eq!(demo_cfg.headless_frames, Some(60));
        assert_eq!(demo_cfg.rom_path, None);

        let sup_cfg = parse_args(["--supervise", "ryubing", "--game-id", "DEMO-1"]).unwrap();
        assert_eq!(sup_cfg.supervise.as_deref(), Some("ryubing"));
        assert_eq!(sup_cfg.game_id, "DEMO-1");

        let rom_cfg = parse_args(["roms/tetris.ch8"]).unwrap();
        assert_eq!(rom_cfg.rom_path, Some(PathBuf::from("roms/tetris.ch8")));
        assert!(!rom_cfg.use_demo);
        assert!(!rom_cfg.json_output);
    }

    #[test]
    fn parse_args_rejects_invalid_flags_and_zero_values() {
        assert!(parse_args(["--cycles-per-frame", "0"]).is_err());
        assert!(parse_args(["--headless-frames", "0"]).is_err());
        assert!(parse_args(["--core", "invalid"]).is_err());
        assert!(parse_args(["--supervise", "unknown_emu"]).is_err());
        assert!(parse_args(["--unknown-flag"]).is_err());
        assert!(parse_args(["a.ch8", "b.ch8"]).is_err());
    }

    #[test]
    fn render_framebuffer_scales_pixels_cleanly() {
        let mut display = [[false; DISPLAY_WIDTH]; DISPLAY_HEIGHT];
        display[0][0] = true;
        display[1][2] = true;
        let mut buffer = vec![0u32; WINDOW_WIDTH * WINDOW_HEIGHT];

        render_framebuffer(&display, &mut buffer);

        assert_eq!(buffer[0], PIXEL_ON_COLOR);
        assert_eq!(buffer[9 * WINDOW_WIDTH + 9], PIXEL_ON_COLOR);
        assert_eq!(buffer[10], PIXEL_OFF_COLOR);
        assert_eq!(buffer[10 * WINDOW_WIDTH + 20], PIXEL_ON_COLOR);
    }

    #[test]
    fn headless_demo_captures_rolling_savestates_and_stays_healthy() {
        let mut cpu = Cpu::new();
        let mut memory = Memory::new();
        let mut graphics = Graphics::new();
        memory.load_rom(BUILTIN_DEMO_ROM).unwrap();

        let (health, saved_states, recoveries) =
            run_headless("builtin-demo", 180, 10, true, &mut cpu, &mut memory, &mut graphics);
        assert!(health >= 80);
        assert!(saved_states >= 2);
        assert_eq!(recoveries, 0);
    }
}
