//! LUMEN-8 — an 8-bit fantasy console whose entire IDE runs in WebAssembly.
//!
//! This crate is compiled twice:
//!   * `cdylib` for wasm32-unknown-unknown → `web/lumen8.wasm` (the site)
//!   * `rlib` for native targets → tests and `src/bin/shot.rs` screenshots

#![allow(static_mut_refs)]

pub mod app;
pub mod asm;
pub mod carts;
pub mod cpu;
pub mod font;
pub mod gfx;
pub mod help;
pub mod render;
pub mod sound;

use app::App;

static mut APP: Option<App> = None;
/// Canvas-ready copy of the framebuffer: bytes laid out as [R, G, B, A]
/// (logical pixels inside `Gfx` are 0x00RRGGBB; Canvas ImageData wants
/// little-endian 0xAABBGGRR with alpha 0xFF).
static mut OUT: Option<Vec<u32>> = None;

fn out_buf() -> &'static mut Vec<u32> {
    unsafe { OUT.get_or_insert_with(|| vec![0u32; (gfx::W * gfx::H) as usize]) }
}

fn app() -> &'static mut App {
    unsafe { APP.get_or_insert_with(App::new) }
}

// ---------------------------------------------------------------------------
// WebAssembly exports (called from the ~70 lines of JS glue)
// ---------------------------------------------------------------------------

/// Pointer to the 768x480 RGBA framebuffer (bytes R,G,B,A) inside linear memory.
#[no_mangle]
pub extern "C" fn l8_fb() -> *const u32 {
    out_buf().as_ptr()
}

/// Advance the application by one animation frame and repaint the framebuffer.
#[no_mangle]
pub extern "C" fn l8_frame(now_ms: f64) {
    let a = app();
    a.tick(now_ms);
    a.render();
    let out = out_buf();
    for (dst, src) in out.iter_mut().zip(a.gfx.px.iter()) {
        let r = (src >> 16) & 0xFF;
        let g = (src >> 8) & 0xFF;
        let b = src & 0xFF;
        *dst = 0xFF00_0000 | (b << 16) | (g << 8) | r;
    }
}

#[no_mangle]
pub extern "C" fn l8_mouse_move(x: f32, y: f32) {
    app().push_mouse_move(x.round() as i32, y.round() as i32);
}

#[no_mangle]
pub extern "C" fn l8_mouse_down(x: f32, y: f32, btn: u32) {
    app().push_mouse_down(x.round() as i32, y.round() as i32, btn);
}

#[no_mangle]
pub extern "C" fn l8_mouse_up(x: f32, y: f32, btn: u32) {
    app().push_mouse_up(x.round() as i32, y.round() as i32, btn);
}

#[no_mangle]
pub extern "C" fn l8_wheel(dy: f32) {
    let d = if dy > 0.0 { 1 } else if dy < 0.0 { -1 } else { 0 };
    app().push_wheel(d);
}

#[no_mangle]
pub extern "C" fn l8_key(code: u32, mods: u32, down: u32) {
    app().push_key(code, mods as u8, down != 0);
}

#[no_mangle]
pub extern "C" fn l8_char(cp: u32) {
    if let Some(c) = char::from_u32(cp) {
        app().push_char(c);
    }
}

/// Reserve a scratch buffer for pasted text; returns a pointer into wasm memory.
#[no_mangle]
pub extern "C" fn l8_scratch(len: u32) -> *mut u8 {
    let a = app();
    a.scratch.resize(len as usize, 0);
    a.scratch.as_mut_ptr()
}

/// Consume `len` bytes of UTF-8 text from the scratch buffer as pasted input.
#[no_mangle]
pub extern "C" fn l8_paste(len: u32) {
    let a = app();
    let n = (len as usize).min(a.scratch.len());
    let text = String::from_utf8_lossy(&a.scratch[..n]).into_owned();
    a.push_paste_text(&text);
}

/// Toolbar command: 1 run, 2 stop, 3 shelf, 4 manual, 5 toggle sound.
/// Lets the touch toolbar drive the console without synthetic mouse clicks.
#[no_mangle]
pub extern "C" fn l8_cmd(cmd: u32) {
    app().command(cmd);
}

/// 1 while a cartridge is running, 0 otherwise (touch gamepad visibility).
#[no_mangle]
pub extern "C" fn l8_running() -> u32 {
    if app().is_running() {
        1
    } else {
        0
    }
}
