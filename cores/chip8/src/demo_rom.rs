//! Built-in CC0 original CHIP-8 demo ROM ("EMU-OPS Bounce & Paddle").
//!
//! Features:
//! - 60 Hz vblank-style sync via the CHIP-8 delay timer (`Fx15` / `Fx07`) right before drawing
//! - Zero-flicker bouncing 3x3 diamond ball colliding cleanly with all 4 walls
//! - Interactive 8x1 player paddle controlled via CHIP-8 keys `0x7` (A = left) and `0x9` (D = right)
//! - Subroutine call/return (`2nnn` / `00EE`) for on-demand paddle redraw

/// Original CC0 playable CHIP-8 demo ROM (109 bytes, loaded at `0x200`).
#[rustfmt::skip]
pub const BUILTIN_DEMO_ROM: &[u8] = &[
    // --- Initialization (0x200..0x214) ---
    0x00, 0xE0, // 0x200: CLS
    0x60, 0x0A, // 0x202: LD V0, 10        (ball X)
    0x61, 0x08, // 0x204: LD V1, 8         (ball Y)
    0x62, 0x01, // 0x206: LD V2, +1        (ball dX)
    0x63, 0x01, // 0x208: LD V3, +1        (ball dY)
    0x64, 0x1C, // 0x20A: LD V4, 28        (paddle X, centered, even 0..=56)
    0x65, 0x1E, // 0x20C: LD V5, 30        (paddle Y)
    0xA2, 0x6C, // 0x20E: LD I, 0x26C      (PADDLE_SPRITE)
    0xD4, 0x51, // 0x210: DRW V4, V5, 1    (draw initial paddle)
    0xA2, 0x68, // 0x212: LD I, 0x268      (BALL_SPRITE)
    0xD0, 0x13, // 0x214: DRW V0, V1, 3    (draw initial ball)

    // --- Main Loop: Compute Next Paddle Position (0x216..0x22A) ---
    0x87, 0x40, // 0x216: LD V7, V4        (V7 = next paddle X)
    0x66, 0x07, // 0x218: LD V6, 0x7       (key 7 / 'A' = left)
    0xE6, 0x9E, // 0x21A: SKP V6
    0x12, 0x22, // 0x21C: JP 0x222         (CHECK_RIGHT)
    0x37, 0x00, // 0x21E: SE V7, 0
    0x77, 0xFE, // 0x220: ADD V7, -2
    0x66, 0x09, // 0x222: LD V6, 0x9       (key 9 / 'D' = right)
    0xE6, 0x9E, // 0x224: SKP V6
    0x12, 0x2C, // 0x226: JP 0x22C         (CALC_BALL)
    0x37, 0x38, // 0x228: SE V7, 56
    0x77, 0x02, // 0x22A: ADD V7, +2

    // --- Compute Next Ball Position & Wall Bounces (0x22C..0x242) ---
    0x88, 0x00, // 0x22C: LD V8, V0
    0x88, 0x24, // 0x22E: ADD V8, V2       (V8 = next ball X)
    0x89, 0x10, // 0x230: LD V9, V1
    0x89, 0x34, // 0x232: ADD V9, V3       (V9 = next ball Y)
    0x48, 0x00, // 0x234: SNE V8, 0
    0x62, 0x01, // 0x236: LD V2, +1        (bounce left wall)
    0x48, 0x3D, // 0x238: SNE V8, 61
    0x62, 0xFF, // 0x23A: LD V2, -1        (bounce right wall)
    0x49, 0x00, // 0x23C: SNE V9, 0
    0x63, 0x01, // 0x23E: LD V3, +1        (bounce top wall)
    0x49, 0x1C, // 0x240: SNE V9, 28
    0x63, 0xFF, // 0x242: LD V3, -1        (bounce bottom wall / paddle line)

    // --- 60 Hz Timer Sync Before Redraw (0x244..0x24E) ---
    0xA2, 0x68, // 0x244: LD I, 0x268      (pre-load BALL_SPRITE)
    0x66, 0x01, // 0x246: LD V6, 1         (1 tick = 1/60 s)
    0xF6, 0x15, // 0x248: LD DT, V6
    0xF6, 0x07, // 0x24A: LD V6, DT        (WAIT_TIMER)
    0x36, 0x00, // 0x24C: SE V6, 0
    0x12, 0x4A, // 0x24E: JP 0x24A

    // --- Atomic Erase & Redraw (0x250..0x25C) ---
    0xD0, 0x13, // 0x250: DRW V0, V1, 3    (erase old ball)
    0x80, 0x80, // 0x252: LD V0, V8        (commit new ball X)
    0x81, 0x90, // 0x254: LD V1, V9        (commit new ball Y)
    0xD0, 0x13, // 0x256: DRW V0, V1, 3    (draw new ball)
    0x54, 0x70, // 0x258: SE V4, V7        (skip paddle redraw when stationary)
    0x22, 0x5E, // 0x25A: CALL 0x25E       (REDRAW_PADDLE)
    0x12, 0x16, // 0x25C: JP 0x216         (loop)

    // --- Subroutine: REDRAW_PADDLE (0x25E..0x266) ---
    0xA2, 0x6C, // 0x25E: LD I, 0x26C      (PADDLE_SPRITE)
    0xD4, 0x51, // 0x260: DRW V4, V5, 1    (erase old paddle)
    0x84, 0x70, // 0x262: LD V4, V7        (commit new paddle X)
    0xD4, 0x51, // 0x264: DRW V4, V5, 1    (draw new paddle)
    0x00, 0xEE, // 0x266: RET

    // --- Sprites (0x268..0x26C) ---
    0x40, 0xE0, 0x40, 0x00, // 0x268: 3x3 diamond ball (.#./###/.#.) + pad
    0xFF,                   // 0x26C: 8x1 solid paddle bar
];
