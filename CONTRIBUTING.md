# Contributing to EMU-OPS

## Repository Layout (Implemented Today)

- `cores/chip8/src/` — CHIP-8 emulator core (`Cpu`, `Memory`, `Graphics`)
- `cores/chip8/tests/` — Headless CHIP-8 opcode and synthetic program integration tests
- `src/main.rs` — Desktop window runner (`minifb`) loading `./roms/pong.ch8`
- `src/lib.rs` and `src/features.rs` — Experimental save-state rollback, crash fingerprinting, anomaly detection, subsystem recovery, and performance-budget primitives

> **Note:** The Python AI agent (`agent/main.py`) and `requirements.txt` described in the vision README are roadmap items and are not yet implemented in this repository.

## Prerequisites

- Stable Rust toolchain (`rustup` / `cargo`)
- **Linux only** (required by `minifb` for X11 windowing):
  ```bash
  sudo apt-get update && sudo apt-get install -y libx11-dev libxi-dev libxrandr-dev libxcursor-dev libxinerama-dev
  ```

## Build, Test, and Lint

Run all checks across the entire Cargo workspace (including `cores/chip8`):

```bash
cargo check --workspace --all-targets
cargo test --workspace
cargo clippy --workspace --all-targets
```

## Running the CHIP-8 Emulator

1. Obtain a legal CHIP-8 ROM (EMU-OPS does not bundle copyrighted ROMs) and save it as:
   ```text
   ./roms/pong.ch8
   ```
2. Launch the emulator:
   ```bash
   cargo run --release
   ```
3. Controls (`Esc` exits):
   - CHIP-8 hex keypad `1 2 3 C / 4 5 6 D / 7 8 9 E / A 0 B F` maps to PC keys `1 2 3 4 / Q W E R / A S D F / Z X C V`.

## Adding a New Core

- Create `cores/<your_system>/` mirroring the `cores/chip8/` crate layout and add it to `[workspace].members` in the root `Cargo.toml`.
- Add headless unit and integration tests so the core can be verified without a display server.
