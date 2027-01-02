//! Multi-core `EmulatorCore` abstraction, JIT Hot-Block Profiler, and Universal
//! Self-Healing Emulator Supervisor for external emulators (Ryubing, Ryujinx,
//! RPCS3, PCSX2, shadPS4, Dolphin, RetroArch) and built-in native cores.

#![forbid(unsafe_code)]

use crate::features::{
    AnomalyDetector, CrashFingerprint, CrashMemory, DryRunEngine, FingerprintConfig,
    HealthDashboard, HealthTelemetry, PerfBudgetMonitor, PerformanceBudget, RollingSaveStates,
    SaveState, SaveStateConfig, Subsystem, SubsystemRecoveryManager, TelemetrySample,
};
use anyhow::{anyhow, Result};
use chip8_core::{Cpu as Chip8Cpu, Graphics as Chip8Graphics, Memory as Chip8Memory};
use mos6502_core::Cpu6502;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

/// Unified interface implemented by all built-in EMU-OPS CPU/hardware cores.
pub trait EmulatorCore {
    fn core_name(&self) -> &'static str;
    fn step_frame(&mut self, cycles_per_frame: usize, profiler: &mut HotBlockProfiler) -> u64;
    fn pc(&self) -> u16;
    fn total_cycles(&self) -> u64;
    fn snapshot_state(&self) -> Vec<u8>;
    fn restore_state(&mut self, state: &[u8]) -> Result<()>;
}

/// Built-in CHIP-8 adapter implementing `EmulatorCore`.
pub struct Chip8CoreAdapter {
    pub cpu: Chip8Cpu,
    pub memory: Chip8Memory,
    pub graphics: Chip8Graphics,
    pub keypad: [bool; 16],
    cycles: u64,
}

impl Chip8CoreAdapter {
    pub fn from_rom(rom: &[u8]) -> Result<Self> {
        let mut memory = Chip8Memory::new();
        memory.load_rom(rom)?;
        Ok(Self {
            cpu: Chip8Cpu::new(),
            memory,
            graphics: Chip8Graphics::new(),
            keypad: [false; 16],
            cycles: 0,
        })
    }
}

impl EmulatorCore for Chip8CoreAdapter {
    fn core_name(&self) -> &'static str {
        "chip8"
    }

    fn step_frame(&mut self, cycles_per_frame: usize, profiler: &mut HotBlockProfiler) -> u64 {
        for _ in 0..cycles_per_frame {
            profiler.record_pc(self.cpu.pc);
            self.cpu.fetch(&self.memory.ram);
            if self
                .cpu
                .execute(&mut self.memory.ram, &mut self.graphics.display, &self.keypad)
            {
                self.graphics.needs_render = true;
            }
            self.cycles += 1;
        }
        self.cpu.tick();
        cycles_per_frame as u64
    }

    fn pc(&self) -> u16 {
        self.cpu.pc
    }

    fn total_cycles(&self) -> u64 {
        self.cycles
    }

    fn snapshot_state(&self) -> Vec<u8> {
        self.memory.ram.to_vec()
    }

    fn restore_state(&mut self, state: &[u8]) -> Result<()> {
        if state.len() != self.memory.ram.len() {
            return Err(anyhow!("chip8 state length mismatch"));
        }
        self.memory.ram.copy_from_slice(state);
        Ok(())
    }
}

/// Built-in MOS 6502 adapter implementing `EmulatorCore`.
pub struct Mos6502CoreAdapter {
    pub cpu: Cpu6502,
}

impl Mos6502CoreAdapter {
    pub fn from_program(load_addr: u16, program: &[u8]) -> Result<Self> {
        let mut cpu = Cpu6502::new();
        cpu.load_program(load_addr, program)?;
        Ok(Self { cpu })
    }
}

impl EmulatorCore for Mos6502CoreAdapter {
    fn core_name(&self) -> &'static str {
        "mos6502"
    }

    fn step_frame(&mut self, cycles_per_frame: usize, profiler: &mut HotBlockProfiler) -> u64 {
        let mut consumed: u64 = 0;
        let target = cycles_per_frame.max(1) as u64;
        while consumed < target && !self.cpu.halted {
            profiler.record_pc(self.cpu.pc);
            consumed += self.cpu.step();
        }
        consumed
    }

    fn pc(&self) -> u16 {
        self.cpu.pc
    }

    fn total_cycles(&self) -> u64 {
        self.cpu.cycles
    }

    fn snapshot_state(&self) -> Vec<u8> {
        self.cpu.ram.clone()
    }

    fn restore_state(&mut self, state: &[u8]) -> Result<()> {
        if state.len() != self.cpu.ram.len() {
            return Err(anyhow!("mos6502 state length mismatch"));
        }
        self.cpu.ram.copy_from_slice(state);
        Ok(())
    }
}

/// Tracks per-PC execution density to identify hot basic blocks for JIT compilation.
#[derive(Debug, Default, Clone)]
pub struct HotBlockProfiler {
    hits: HashMap<u16, u64>,
    total_hits: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HotBlockSummary {
    pub total_instructions: u64,
    pub unique_pcs: usize,
    pub jit_candidates: usize,
    pub top_hot_pc: String,
    pub top_hot_hits: u64,
    pub top_hot_coverage_pct: f64,
}

impl HotBlockProfiler {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record_pc(&mut self, pc: u16) {
        *self.hits.entry(pc).or_insert(0) += 1;
        self.total_hits = self.total_hits.saturating_add(1);
    }

    #[must_use]
    pub fn summarize(&self, hot_threshold: u64) -> HotBlockSummary {
        let mut top_pc = 0u16;
        let mut top_hits = 0u64;
        let mut candidates = 0usize;
        for (&pc, &count) in &self.hits {
            if count >= hot_threshold {
                candidates += 1;
            }
            if count > top_hits || (count == top_hits && pc < top_pc) {
                top_hits = count;
                top_pc = pc;
            }
        }
        let cov = if self.total_hits > 0 {
            (top_hits as f64 / self.total_hits as f64) * 100.0
        } else {
            0.0
        };
        HotBlockSummary {
            total_instructions: self.total_hits,
            unique_pcs: self.hits.len(),
            jit_candidates: candidates,
            top_hot_pc: format!("0x{top_pc:04X}"),
            top_hot_hits: top_hits,
            top_hot_coverage_pct: (cov * 100.0).round() / 100.0,
        }
    }
}

/// Supported external emulators supervised legally via runtime config & telemetry tuning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExternalEmulatorKind {
    Ryubing,
    Ryujinx,
    Rpcs3,
    Pcsx2,
    ShadPs4,
    Dolphin,
    RetroArch,
}

impl ExternalEmulatorKind {
    pub fn parse(raw: &str) -> Result<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "ryubing" => Ok(Self::Ryubing),
            "ryujinx" => Ok(Self::Ryujinx),
            "rpcs3" => Ok(Self::Rpcs3),
            "pcsx2" => Ok(Self::Pcsx2),
            "shadps4" => Ok(Self::ShadPs4),
            "dolphin" => Ok(Self::Dolphin),
            "retroarch" => Ok(Self::RetroArch),
            other => Err(anyhow!(
                "unsupported emulator '{other}'; expected one of: ryubing, ryujinx, rpcs3, pcsx2, shadps4, dolphin, retroarch"
            )),
        }
    }

    #[must_use]
    pub fn config_file_hint(self) -> &'static str {
        match self {
            Self::Ryubing | Self::Ryujinx => "Config.json",
            Self::Rpcs3 => "config/custom_configs/config_<TITLEID>.yml",
            Self::Pcsx2 => "inis/PCSX2.ini",
            Self::ShadPs4 => "user/config.toml",
            Self::Dolphin => "Config/GFX.ini",
            Self::RetroArch => "retroarch.cfg",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TuningProfile {
    pub emulator: ExternalEmulatorKind,
    pub game_id: String,
    pub graphics_backend: String,
    pub async_shader_compile: bool,
    pub resolution_scale: f32,
    pub target_fps: u32,
    pub frame_pacing_guard: bool,
    pub audio_buffer_ms: u32,
    pub spu_or_jit_threads: u32,
    pub rollbacks_applied: u32,
    pub health_score: u32,
    pub actions_taken: Vec<String>,
    pub profile_sha256: String,
}

impl TuningProfile {
    pub fn baseline(emulator: ExternalEmulatorKind, game_id: &str, target_fps: u32) -> Self {
        let mut profile = Self {
            emulator,
            game_id: game_id.to_string(),
            graphics_backend: "Vulkan".to_string(),
            async_shader_compile: true,
            resolution_scale: 1.0,
            target_fps: target_fps.max(30),
            frame_pacing_guard: true,
            audio_buffer_ms: 40,
            spu_or_jit_threads: match emulator {
                ExternalEmulatorKind::Rpcs3 | ExternalEmulatorKind::ShadPs4 => 6,
                ExternalEmulatorKind::Ryubing | ExternalEmulatorKind::Ryujinx => 4,
                _ => 2,
            },
            rollbacks_applied: 0,
            health_score: 100,
            actions_taken: vec!["initialized Vulkan + async shader baseline".to_string()],
            profile_sha256: String::new(),
        };
        profile.seal_hash();
        profile
    }

    pub fn seal_hash(&mut self) {
        let canonical = format!(
            "{:?}|{}|{}|{}|{:.2}|{}|{}|{}",
            self.emulator,
            self.game_id,
            self.graphics_backend,
            self.async_shader_compile,
            self.resolution_scale,
            self.target_fps,
            self.audio_buffer_ms,
            self.spu_or_jit_threads
        );
        let mut h = Sha256::new();
        h.update(canonical.as_bytes());
        self.profile_sha256 = hex::encode(h.finalize());
    }
}

/// Closed-loop self-healing supervisor unifying all EMU-OPS reliability engines.
pub struct SelfHealingSupervisor {
    pub profile: TuningProfile,
    pub save_states: RollingSaveStates,
    pub crash_memory: CrashMemory,
    pub anomaly: AnomalyDetector,
    pub subsystems: SubsystemRecoveryManager,
    pub perf: PerfBudgetMonitor,
    pub health: HealthDashboard,
    pub dry_run: DryRunEngine,
}

impl SelfHealingSupervisor {
    #[must_use]
    pub fn new(emulator: ExternalEmulatorKind, game_id: &str, target_fps: u32) -> Self {
        let mut subsystems = SubsystemRecoveryManager::new();
        subsystems.register(Subsystem::GpuEmulation);
        subsystems.register(Subsystem::AudioMixer);
        subsystems.register(Subsystem::CpuCore);

        Self {
            profile: TuningProfile::baseline(emulator, game_id, target_fps),
            save_states: RollingSaveStates::new(SaveStateConfig {
                max_states: 8,
                save_interval_secs: 1,
                compression_enabled: false,
            }),
            crash_memory: CrashMemory::new(FingerprintConfig::default()),
            anomaly: AnomalyDetector::new(),
            subsystems,
            perf: PerfBudgetMonitor::new(PerformanceBudget::FixedFPS(target_fps.max(30))),
            health: HealthDashboard::new(),
            dry_run: DryRunEngine::new(),
        }
    }

    /// Observe a live or simulated telemetry window, apply safe self-healing tuning,
    /// and automatically rollback/fallback if instability or shader/GPU crashes occur.
    pub fn supervise_samples(&mut self, samples: &[TelemetrySample], simulated_gpu_crash: bool) -> TuningProfile {
        let target_ms = 1000.0 / self.profile.target_fps as f32;
        for (idx, sample) in samples.iter().enumerate() {
            let frame = (idx + 1) as u64;
            self.anomaly.add_sample(*sample);
            self.dry_run.record(frame);

            let fps = if sample.frame_time_ms > 0.0 {
                (1000.0 / sample.frame_time_ms).min(self.profile.target_fps as f32 * 2.0)
            } else {
                self.profile.target_fps as f32
            };
            self.perf.update(fps);

            if self.save_states.update_frame(frame) {
                let mut snap = SaveState::new(frame, format!("checkpoint-{frame}").into_bytes());
                if self.anomaly.predict_crash() < 0.30 {
                    snap.mark_stable();
                }
                self.save_states.push_state(snap);
            }

            // Self-healing step 1: dry-run validate resolution drop when FPS lags budget.
            if fps < self.profile.target_fps as f32 * 0.85 && self.profile.resolution_scale > 0.5 {
                let candidate = (self.profile.resolution_scale - 0.25).max(0.5);
                let (_pred_fps, stable) = self.dry_run.simulate(candidate);
                if stable {
                    self.profile.resolution_scale = candidate;
                    self.profile.actions_taken.push(format!(
                        "scaled resolution to {:.2}x after FPS dip ({:.1} FPS)",
                        candidate, fps
                    ));
                }
            }

            // Self-healing step 2: widen audio buffer on high frame-time variance.
            let frame_var = (sample.frame_time_ms - target_ms).abs();
            if frame_var > 8.0 && self.profile.audio_buffer_ms < 80 {
                self.profile.audio_buffer_ms = 80;
                self.profile
                    .actions_taken
                    .push("expanded audio buffer to 80ms to absorb frame-pacing jitter".to_string());
            }

            self.health.update(HealthTelemetry {
                crash_prob: self.anomaly.predict_crash(),
                frame_var,
                cache_hit: (1.0 - sample.cache_miss_rate).clamp(0.0, 1.0),
                audio_glitches: u32::from(frame_var > 12.0),
                input_lag_ms: sample.frame_time_ms * 0.25,
            });
        }

        if simulated_gpu_crash || self.anomaly.should_trigger_proactive_recovery() {
            let fp = CrashFingerprint::new(&[0xDEAD_0001], &[0x4C, 0x00], &[0x01], 0xDEAD_0001);
            let _repeat = self.crash_memory.record_crash(fp);
            let _ = self.subsystems.record_failure(Subsystem::GpuEmulation);
            if self.save_states.try_recovery().is_ok() {
                self.profile.rollbacks_applied += 1;
                self.profile
                    .actions_taken
                    .push("restored verified stable rolling save-state checkpoint".to_string());
            }
            if self.profile.graphics_backend == "Vulkan" {
                self.profile.graphics_backend = "OpenGL-SafeFallback".to_string();
                self.profile.async_shader_compile = false;
                self.profile.actions_taken.push(
                    "switched graphics backend to OpenGL-SafeFallback (sync shaders) after crash"
                        .to_string(),
                );
            }
            let _ = self.subsystems.recover(Subsystem::GpuEmulation);
        }

        self.profile.health_score = self.health.score();
        self.profile.seal_hash();
        self.profile.clone()
    }
}

/// Persistent JSON game-profile store with SHA-256 tamper verification.
pub fn save_profile(profile: &TuningProfile, path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(profile)?;
    fs::write(path, format!("{json}\n"))?;
    Ok(())
}

pub fn load_verified_profile(path: &Path) -> Result<TuningProfile> {
    let raw = fs::read_to_string(path)?;
    let profile: TuningProfile = serde_json::from_str(&raw)?;
    let mut check = profile.clone();
    check.seal_hash();
    if check.profile_sha256 != profile.profile_sha256 {
        return Err(anyhow!("tuning profile SHA-256 mismatch (file tampered)"));
    }
    Ok(profile)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chip8_core::BUILTIN_DEMO_ROM;
    use mos6502_core::{BUILTIN_6502_BENCH, DEFAULT_LOAD_ADDR};

    #[test]
    fn multicore_adapters_and_hot_block_profiler_work_for_chip8_and_6502() {
        let mut c8 = Chip8CoreAdapter::from_rom(BUILTIN_DEMO_ROM).unwrap();
        let mut c8_prof = HotBlockProfiler::new();
        for _ in 0..60 {
            c8.step_frame(10, &mut c8_prof);
        }
        let c8_sum = c8_prof.summarize(10);
        assert!(c8_sum.total_instructions == 600);
        assert!(c8_sum.jit_candidates >= 1);

        let mut m6502 = Mos6502CoreAdapter::from_program(DEFAULT_LOAD_ADDR, BUILTIN_6502_BENCH).unwrap();
        let mut m_prof = HotBlockProfiler::new();
        let snap = m6502.snapshot_state();
        for _ in 0..20 {
            m6502.step_frame(300, &mut m_prof);
        }
        let m_sum = m_prof.summarize(20);
        assert!(m_sum.total_instructions > 500);
        assert!(m_sum.jit_candidates >= 1);
        assert!(m6502.restore_state(&snap).is_ok());
    }

    #[test]
    fn universal_supervisor_heals_stutter_and_recovers_gpu_crash_with_verified_profile() {
        let mut sup = SelfHealingSupervisor::new(ExternalEmulatorKind::Ryubing, "DEMO-0100", 60);
        let samples: Vec<TelemetrySample> = (0..120)
            .map(|i| TelemetrySample {
                memory_allocation_rate: if i > 80 { 0.85 } else { 0.1 },
                cache_miss_rate: if i > 80 { 0.65 } else { 0.05 },
                frame_time_ms: if i > 60 { 28.0 } else { 16.6 },
                cpu_temp: 64.0,
                gpu_utilization: 88.0,
            })
            .collect();

        let tuned = sup.supervise_samples(&samples, true);
        assert!(tuned.resolution_scale < 1.0);
        assert_eq!(tuned.graphics_backend, "OpenGL-SafeFallback");
        assert!(tuned.rollbacks_applied >= 1);
        assert_eq!(tuned.audio_buffer_ms, 80);

        let tmp = std::env::temp_dir().join("emu_ops_test_profile.json");
        save_profile(&tuned, &tmp).unwrap();
        let loaded = load_verified_profile(&tmp).unwrap();
        assert_eq!(loaded.profile_sha256, tuned.profile_sha256);
        let _ = fs::remove_file(&tmp);
    }
}
