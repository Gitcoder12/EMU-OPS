# EmuOps — CHIP-8 Emulator Research Prototype

[![License: MIT](https://img.shields.io/badge/license-MIT-yellow.svg)](LICENSE)
[![Language: Rust](https://img.shields.io/badge/language-Rust-orange.svg)](https://www.rust-lang.org/)

EmuOps is an experimental Rust emulator project exploring a longer-term idea: **observable, measurable and recoverable emulation**.

The current executable target is a CHIP-8 interpreter with a small minifb desktop frontend. Research on other emulator projects informs the roadmap, but planned AI-assisted tuning and recovery capabilities are not represented as shipped features.

## Current implementation

Implemented in the CHIP-8 prototype:

- CPU register, stack and opcode execution for the currently implemented instruction set.
- 4 KiB memory with the standard font data.
- ROM loading at address `0x200`, with empty and oversized ROM rejection.
- A 64 × 32 monochrome display.
- Keyboard input through minifb.
- Delay and sound timers advanced once per emulated 60 Hz frame in the current frontend loop.
- Unit tests for ROM loading boundaries and memory preservation.

**Known limitations:** this is an early CHIP-8 prototype, not a cycle-accurate emulator. Opcode coverage, CHIP-8 dialect quirks, CPU bounds safety, deterministic timing, audio output, save states, and compatibility-suite results still need systematic verification. The frontend currently runs a fixed instruction budget per frame.

## Build and run

Prerequisites: stable Rust and the platform development libraries required by [minifb](https://github.com/emoon/rust_minifb).

Build:

```bash
cargo build --workspace --release
```

Run with a legally obtained CHIP-8 ROM:

```bash
cargo run --release -- path/to/your-rom.ch8
```

A ROM path is required. EmuOps does not generate dummy ROM files or bundle copyrighted ROMs, firmware or encryption keys.

Run tests:

```bash
cargo test --workspace
```

Run formatting and lint checks:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
```

## Architecture

```text
ROM file
  |
  v
Input validation
  |
  v
CHIP-8 memory <----> CPU
  |                  |
  +------> Display <-+
             |
             v
       minifb frontend
```

The core crate is under `cores/chip8`; the desktop frontend is currently in `src/main.rs`.

## Research

- [Emulator research directory](docs/EMULATOR_RESEARCH.md) — curated project catalogue and research workflow.
- [Engineering takeaways](docs/ENGINEERING_TAKEAWAYS.md) — lessons translated into proposed EmuOps engineering work.
- [Machine-readable catalogue](data/emulators.json) — structured emulator project records.
- [Research entry point](RESEARCH.md).

The catalogue is a curated seed list, not an exhaustive or automatically verified directory. Project status, forks, releases and licenses must be rechecked against canonical sources before relying on them.

## Roadmap

### P0 — correctness and safety
- [x] Validate ROM size and reject empty ROMs before modifying memory.
- [x] Require an explicit ROM path; do not create placeholder ROMs.
- [x] Advance CHIP-8 timers at the frontend's 60 Hz frame cadence, not per opcode.
- [ ] Make instruction fetch, stack operations and memory access bounds-safe.
- [ ] Define CHIP-8 dialect/quirk profiles.
- [ ] Add opcode-level tests and public-domain/homebrew test fixtures.
- [ ] Add deterministic clock and timer tests.

### P1 — observability and state
- [ ] Structured execution events and bounded instruction trace.
- [ ] Versioned save states with validation and round-trip tests.
- [ ] Reproducible correctness and performance benchmark harness.
- [ ] Fault-injection tests and deterministic recovery.

### P2 — bounded adaptive research
- [ ] Deterministic configuration policy and baseline measurements.
- [ ] Optional AI adviser that proposes schema-validated changes only.
- [ ] Benchmark-gated acceptance and automatic rollback of regressions.
- [ ] Experiment provenance and reproducibility records.

AI must remain outside the instruction execution hot path. The emulator core must remain usable offline and without a model provider.

## Engineering principles

1. Correctness before performance.
2. Reproducible evidence before compatibility claims.
3. Explicit errors instead of silent fallback behavior.
4. Bounded, validated inputs and state.
5. Measure optimizations against a stable baseline.
6. Treat AI output as an untrusted proposal; deterministic policy and tests decide whether it is accepted.
7. Attribute research and respect upstream licenses. Do not copy code without reviewing its license and preserving required notices.

## Legal and safety note

Use homebrew, public-domain test programs or software you are legally entitled to use. EmuOps does not distribute commercial game ROMs, copyrighted firmware or encryption keys. Do not run untrusted ROMs, plugins or build scripts on systems containing sensitive data.

## Project status

**Experimental / early prototype.** The current scope is CHIP-8. This repository does not yet claim production readiness, broad console compatibility, automatic crash recovery, real-time hardware telemetry, JIT optimization or autonomous self-healing.
