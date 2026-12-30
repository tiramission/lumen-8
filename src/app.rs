//! Application state for the LUMEN-8 IDE: editor, assembler plumbing,
//! VM timing, input routing and modal state. Rendering lives in `render.rs`.

use crate::asm::{assemble, AsmOutput};
use crate::carts::CARTS;
use crate::cpu::{Cpu, SoundEvent, MAX_STEPS};
use crate::gfx::Gfx;
use crate::help;

pub const K_LEFT: u32 = 1;
pub const K_RIGHT: u32 = 2;
pub const K_UP: u32 = 3;
pub const K_DOWN: u32 = 4;
pub const K_ENTER: u32 = 5;
pub const K_BACKSPACE: u32 = 6;
pub const K_DELETE: u32 = 7;
pub const K_TAB: u32 = 8;
pub const K_ESC: u32 = 9;
pub const K_HOME: u32 = 10;
pub const K_END: u32 = 11;
pub const K_PGUP: u32 = 12;
pub const K_PGDN: u32 = 13;
pub const K_F1: u32 = 14;
pub const K_F2: u32 = 15;
pub const K_F5: u32 = 16;
pub const K_F8: u32 = 17;
pub const K_Z: u32 = 30;
pub const K_X: u32 = 31;
pub const K_SPACE: u32 = 32;
pub const K_SHIFT: u32 = 33;
/// Ctrl+<letter>: code = 100 + uppercase ASCII code of the letter.
pub const K_CTRL: u32 = 100;

pub const MOD_SHIFT: u8 = 1;
pub const MOD_CTRL: u8 = 2;

// ---- layout constants (shared by render + hit testing) --------------------
pub const TOP_H: i32 = 28;

pub const EP_X: i32 = 8; // editor panel
pub const EP_Y: i32 = 36;
pub const EP_W: i32 = 452;
pub const EP_H: i32 = 410;
pub const GUTTER: i32 = 40;
pub const TEXT_X: i32 = EP_X + 1 + GUTTER + 4; // 53
pub const TEXT_Y: i32 = EP_Y + 5; // 41
pub const TEXT_W: i32 = EP_X + EP_W - 4 - TEXT_X; // ~403
pub const TEXT_H: i32 = EP_H - 8;
pub const LINE_H: i32 = 10;
pub const VISIBLE_LINES: usize = 40;
pub const CHAR_W: i32 = 6;

pub const SCR_X: i32 = 486; // console screen on the canvas (256x256 = 2x of 128x128)
pub const SCR_Y: i32 = 50;
pub const SCR_S: i32 = 256;

pub const BEZEL_X: i32 = 468;
pub const BEZEL_Y: i32 = 36;
pub const BEZEL_W: i32 = 292;
pub const BEZEL_H: i32 = 286;

pub const CPUP_X: i32 = 468; // cpu panel
pub const CPUP_Y: i32 = 330;
pub const CPUP_W: i32 = 292;
pub const CPUP_H: i32 = 116;

pub const MODAL_X: i32 = 24;
pub const MODAL_Y: i32 = 34;
pub const MODAL_W: i32 = 720;
pub const MODAL_H: i32 = 412;

#[derive(Clone, Copy, PartialEq)]
pub enum RunState {
    Stopped,
    Running,
    Halted,
    Error,
}

#[derive(Clone, Copy, PartialEq)]
pub enum StatusKind {
    Info,
    Ok,
    Err,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Modal {
    None,
    Carts,
    Help,
}

pub enum Ev {
    Key { code: u32, mods: u8, down: bool },
    Char(char),
}

pub enum MouseEv {
    Down(i32, i32, u32),
    Up(i32, i32, u32),
}

pub struct Editor {
    pub lines: Vec<Vec<char>>,
    pub cx: usize,
    pub cy: usize,
    pub anchor: Option<(usize, usize)>,
    pub scroll: usize,
    undo: Vec<(Vec<Vec<char>>, usize, usize)>,
    coalesce: bool,
    pub dirty: bool,
}

impl Editor {
    pub fn from_str(s: &str) -> Self {
        let mut lines: Vec<Vec<char>> = s.lines().map(|l| l.chars().collect()).collect();
        if lines.is_empty() {
            lines.push(Vec::new());
        }
        Editor {
            lines,
            cx: 0,
            cy: 0,
            anchor: None,
            scroll: 0,
            undo: Vec::new(),
            coalesce: false,
            dirty: false,
        }
    }

    pub fn to_string(&self) -> String {
        self.lines
            .iter()
            .map(|l| l.iter().collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn snap(&mut self, coalesce: bool) {
        if coalesce && self.coalesce {
            return;
        }
        if self.undo.len() >= 100 {
            self.undo.remove(0);
        }
        self.undo.push((self.lines.clone(), self.cx, self.cy));
        self.coalesce = coalesce;
        self.dirty = true;
    }

    pub fn undo(&mut self) -> bool {
        if let Some((l, cx, cy)) = self.undo.pop() {
            self.lines = l;
            self.cx = cx;
            self.cy = cy;
            self.anchor = None;
            self.coalesce = false;
            self.clamp();
            true
        } else {
            false
        }
    }

    fn clamp(&mut self) {
        if self.lines.is_empty() {
            self.lines.push(Vec::new());
        }
        if self.cy >= self.lines.len() {
            self.cy = self.lines.len() - 1;
        }
        if self.cx > self.lines[self.cy].len() {
            self.cx = self.lines[self.cy].len();
        }
    }

    /// Normalized selection as ((line, col), (line, col)) - start inclusive, end exclusive.
    pub fn sel(&self) -> Option<((usize, usize), (usize, usize))> {
        let (ax, ay) = self.anchor?;
        let a = (ay, ax);
        let b = (self.cy, self.cx);
        if a == b {
            None
        } else if a < b {
            Some((a, b))
        } else {
            Some((b, a))
        }
    }

    fn delete_sel_raw(&mut self) -> bool {
        if let Some(((sy, sx), (ey, ex))) = self.sel() {
            if sy == ey {
                self.lines[sy].drain(sx..ex);
            } else {
                let tail: Vec<char> = self.lines[ey][ex..].to_vec();
                self.lines[sy].truncate(sx);
                self.lines[sy].extend(tail);
                self.lines.drain(sy + 1..=ey);
            }
            self.cy = sy;
            self.cx = sx;
            self.anchor = None;
            true
        } else {
            false
        }
    }

    pub fn selected_text(&self) -> String {
        match self.sel() {
            None => String::new(),
            Some(((sy, sx), (ey, ex))) => {
                if sy == ey {
                    self.lines[sy][sx..ex].iter().collect()
                } else {
                    let mut out = String::new();
                    out.extend(&self.lines[sy][sx..]);
                    for l in &self.lines[sy + 1..ey] {
                        out.push('\n');
                        out.extend(l);
                    }
                    out.push('\n');
                    out.extend(&self.lines[ey][..ex]);
                    out
                }
            }
        }
    }

    pub fn insert_char(&mut self, c: char) {
        if self.sel().is_some() {
            self.snap(false);
            self.delete_sel_raw();
        } else {
            self.snap(true);
        }
        let line = &mut self.lines[self.cy];
        line.insert(self.cx, c);
        self.cx += 1;
    }

    pub fn insert_newline(&mut self) {
        self.snap(false);
        self.delete_sel_raw();
        // auto-indent: copy leading spaces of the current line
        let lead = self.lines[self.cy].iter().take_while(|c| **c == ' ').count();
        let cut = self.cx.max(lead.min(self.lines[self.cy].len()));
        let rest = self.lines[self.cy].split_off(cut);
        let mut newline: Vec<char> = vec![' '; lead];
        newline.extend(rest);
        self.lines.insert(self.cy + 1, newline);
        self.cy += 1;
        self.cx = lead.min(self.lines[self.cy].len());
    }

    pub fn backspace(&mut self) {
        if self.sel().is_some() {
            self.snap(false);
            self.delete_sel_raw();
            return;
        }
        self.snap(true);
        if self.cx > 0 {
            self.lines[self.cy].remove(self.cx - 1);
            self.cx -= 1;
        } else if self.cy > 0 {
            let cur = self.lines.remove(self.cy);
            self.cy -= 1;
            self.cx = self.lines[self.cy].len();
            self.lines[self.cy].extend(cur);
        }
    }

    pub fn delete(&mut self) {
        if self.sel().is_some() {
            self.snap(false);
            self.delete_sel_raw();
            return;
        }
        self.snap(true);
        if self.cx < self.lines[self.cy].len() {
            self.lines[self.cy].remove(self.cx);
        } else if self.cy + 1 < self.lines.len() {
            let next = self.lines.remove(self.cy + 1);
            self.lines[self.cy].extend(next);
        }
    }

    pub fn insert_text(&mut self, text: &str) {
        self.snap(false);
        self.delete_sel_raw();
        for ch in text.chars() {
            match ch {
                '\r' => {}
                '\n' => {
                    let rest = self.lines[self.cy].split_off(self.cx);
                    self.lines.insert(self.cy + 1, rest);
                    self.cy += 1;
                    self.cx = 0;
                }
                c if (c as u32) >= 32 && (c as u32) < 127 => {
                    self.lines[self.cy].insert(self.cx, c);
                    self.cx += 1;
                }
                _ => {}
            }
        }
    }

    fn begin_move(&mut self, shift: bool) {
        if shift {
            if self.anchor.is_none() {
                self.anchor = Some((self.cx, self.cy));
            }
        } else {
            self.anchor = None;
        }
    }

    pub fn move_left(&mut self, shift: bool, word: bool) {
        self.begin_move(shift);
        if word {
            let line = &self.lines[self.cy];
            let mut i = self.cx;
            while i > 0 && line[i - 1] == ' ' {
                i -= 1;
            }
            while i > 0 && line[i - 1] != ' ' {
                i -= 1;
            }
            self.cx = i;
            return;
        }
        if self.cx > 0 {
            self.cx -= 1;
        } else if self.cy > 0 {
            self.cy -= 1;
            self.cx = self.lines[self.cy].len();
        }
    }

    pub fn move_right(&mut self, shift: bool, word: bool) {
        self.begin_move(shift);
        if word {
            let line = &self.lines[self.cy];
            let mut i = self.cx;
            while i < line.len() && line[i] != ' ' {
                i += 1;
            }
            while i < line.len() && line[i] == ' ' {
                i += 1;
            }
            self.cx = i;
            return;
        }
        if self.cx < self.lines[self.cy].len() {
            self.cx += 1;
        } else if self.cy + 1 < self.lines.len() {
            self.cy += 1;
            self.cx = 0;
        }
    }

    pub fn move_vert(&mut self, dy: i32, shift: bool) {
        self.begin_move(shift);
        let n = self.lines.len() as i32;
        let ny = (self.cy as i32 + dy).clamp(0, n - 1) as usize;
        self.cy = ny;
        self.cx = self.cx.min(self.lines[ny].len());
    }

    pub fn move_home(&mut self, shift: bool, doc: bool) {
        self.begin_move(shift);
        if doc {
            self.cy = 0;
        }
        self.cx = 0;
    }

    pub fn move_end(&mut self, shift: bool, doc: bool) {
        self.begin_move(shift);
        if doc {
            self.cy = self.lines.len() - 1;
        }
        self.cx = self.lines[self.cy].len();
    }

    pub fn goto_line(&mut self, line: usize) {
        self.cy = line.min(self.lines.len() - 1);
        self.cx = 0;
        self.anchor = None;
    }

    pub fn clamp_scroll(&mut self) {
        let max = self.lines.len().saturating_sub(VISIBLE_LINES);
        if self.scroll > max {
            self.scroll = max;
        }
    }

    pub fn ensure_visible(&mut self) {
        if self.cy < self.scroll {
            self.scroll = self.cy;
        }
        if self.cy >= self.scroll + VISIBLE_LINES {
            self.scroll = self.cy - VISIBLE_LINES + 1;
        }
        self.clamp_scroll();
    }
}

pub struct App {
    pub gfx: Gfx,
    pub editor: Editor,
    pub cpu: Cpu,
    pub cart_id: usize,
    pub run: RunState,
    pub asm_bytes: usize,
    pub asm_syms: usize,
    pub asm_lines: usize,
    pub line_addrs: Vec<Option<u16>>,
    pub err_lines: Vec<usize>,
    pub status: (StatusKind, String),
    pub modal: Modal,
    pub help_lines: Vec<help::HelpLine>,
    pub help_scroll: i32,
    pub help_max: i32,
    pub shelf_thumbs: Vec<Option<Vec<u32>>>,
    pub shelf_sel: usize,
    pub shelf_hover: i32,
    pub shelf_ready: bool,
    pub sound_on: bool,
    pub boot_t: f64,
    pub boot_done: bool,
    pub last_ms: f64,
    pub time_acc: f64,
    pub blink_t: f64,
    pub hover_btn: bool,
    // input
    events: Vec<Ev>,
    mouse_events: Vec<MouseEv>,
    pub mx: i32,
    pub my: i32,
    pub mouse_down: bool,
    pub clicked: bool,
    pub released: bool,
    wheel: i32,
    drag_editor: bool,
    console_held: u8,
    console_press: u8,
    pub fps: f32,
    frame_t: f64,
    tick_n: u32,
    // paste staging
    pub scratch: Vec<u8>,
}

impl App {
    pub fn new() -> Self {
        let boot_lines = help::build();
        App {
            gfx: Gfx::new(),
            editor: Editor::from_str(CARTS[0].source),
            cpu: Cpu::new(),
            cart_id: 0,
            run: RunState::Stopped,
            asm_bytes: 0,
            asm_syms: 0,
            asm_lines: CARTS[0].source.lines().count(),
            line_addrs: Vec::new(),
            err_lines: Vec::new(),
            status: (StatusKind::Info, "READY".into()),
            modal: Modal::None,
            help_lines: boot_lines,
            help_scroll: 0,
            help_max: 0,
            shelf_thumbs: Vec::new(),
            shelf_sel: 0,
            shelf_hover: -1,
            shelf_ready: false,
            sound_on: true,
            boot_t: 0.0,
            boot_done: false,
            last_ms: 0.0,
            time_acc: 0.0,
            blink_t: 0.0,
            hover_btn: false,
            events: Vec::new(),
            mouse_events: Vec::new(),
            mx: -1,
            my: -1,
            mouse_down: false,
            clicked: false,
            released: false,
            wheel: 0,
            drag_editor: false,
            console_held: 0,
            console_press: 0,
            fps: 60.0,
            frame_t: 0.0,
            tick_n: 0,
            scratch: Vec::new(),
        }
    }

    // ---- input entry points (called from wasm exports) --------------------

    pub fn push_mouse_move(&mut self, x: i32, y: i32) {
        self.mx = x;
        self.my = y;
    }

    pub fn push_mouse_down(&mut self, x: i32, y: i32, btn: u32) {
        self.mx = x;
        self.my = y;
        self.mouse_events.push(MouseEv::Down(x, y, btn));
    }

    pub fn push_mouse_up(&mut self, x: i32, y: i32, btn: u32) {
        self.mx = x;
        self.my = y;
        self.mouse_events.push(MouseEv::Up(x, y, btn));
    }

    pub fn push_wheel(&mut self, dy: i32) {
        self.wheel += dy;
    }

    pub fn push_key(&mut self, code: u32, mods: u8, down: bool) {
        self.events.push(Ev::Key { code, mods, down });
    }

    pub fn push_char(&mut self, c: char) {
        self.events.push(Ev::Char(c));
    }

    pub fn push_paste_text(&mut self, text: &str) {
        // route through the event queue as chars, preserving newlines
        for ch in text.chars() {
            self.events.push(Ev::Char(ch));
        }
    }

    pub fn set_status(&mut self, kind: StatusKind, text: String) {
        self.status = (kind, text);
    }

    // ---- cartridge lifecycle ----------------------------------------------

    pub fn load_cart(&mut self, idx: usize, autorun: bool) {
        let idx = idx.min(CARTS.len() - 1);
        self.cart_id = idx;
        self.editor = Editor::from_str(CARTS[idx].source);
        self.asm_lines = CARTS[idx].source.lines().count();
        self.err_lines.clear();
        self.run = RunState::Stopped;
        self.cpu = Cpu::new();
        self.line_addrs.clear();
        self.asm_bytes = 0;
        self.asm_syms = 0;
        self.modal = Modal::None;
        if autorun {
            self.run_cart();
        } else {
            self.set_status(StatusKind::Info, format!("LOADED {} - PRESS F5 TO RUN", CARTS[idx].title));
        }
    }

    pub fn run_cart(&mut self) {
        let src = self.editor.to_string();
        let out: AsmOutput = assemble(&src);
        self.line_addrs = out.line_addrs.clone();
        if !out.errors.is_empty() {
            self.err_lines = out.errors.iter().map(|e| e.line).collect();
            self.run = RunState::Error;
            let e0 = &out.errors[0];
            self.set_status(StatusKind::Err, format!("LINE {}: {}", e0.line, e0.msg));
            self.editor.goto_line(e0.line.saturating_sub(1));
            self.editor.ensure_visible();
            return;
        }
        self.err_lines.clear();
        self.cpu = Cpu::new();
        self.cpu.load(&out.segs, out.entry);
        self.asm_bytes = out.bytes;
        self.asm_syms = out.symbols.len();
        self.run = RunState::Running;
        self.time_acc = 0.0;
        self.set_status(
            StatusKind::Ok,
            format!("ASSEMBLED OK | {} BYTES | {} SYMBOLS - RUNNING", out.bytes, out.symbols.len()),
        );
    }

    pub fn stop_cart(&mut self) {
        if self.run == RunState::Running {
            self.run = RunState::Stopped;
            self.set_status(StatusKind::Info, "STOPPED".into());
        }
    }

    // ---- per-frame tick -----------------------------------------------------

    pub fn tick(&mut self, now_ms: f64) {
        let dt = if self.last_ms == 0.0 { 16.0 } else { (now_ms - self.last_ms).clamp(0.0, 100.0) };
        self.last_ms = now_ms;
        self.frame_t += dt;
        self.tick_n += 1;
        if self.frame_t >= 500.0 {
            self.fps = (self.tick_n as f64 * 1000.0 / self.frame_t) as f32;
            self.frame_t = 0.0;
            self.tick_n = 0;
        }
        self.blink_t += dt;

        let had_input = self.process_input();

        if !self.boot_done {
            self.boot_t += dt / 1000.0;
            if self.boot_t >= 1.7 || (self.boot_t > 0.15 && had_input) {
                self.boot_done = true;
                self.load_cart(0, true);
            }
            return;
        }

        if self.run == RunState::Running {
            self.time_acc += dt;
            let step_ms = 1000.0 / 60.0;
            let mut n = 0;
            while self.time_acc >= step_ms && n < 3 {
                self.time_acc -= step_ms;
                self.step_vm();
                n += 1;
                if self.run != RunState::Running {
                    break;
                }
            }
            if self.time_acc > step_ms * 2.0 {
                self.time_acc = 0.0;
            }
        } else {
            self.time_acc = 0.0;
        }
    }

    pub fn console_keys(&self) -> u8 {
        self.console_held
    }

    fn step_vm(&mut self) {
        // Mouse in console coordinates
        let sx = (self.mx - SCR_X) / 2;
        let sy = (self.my - SCR_Y) / 2;
        let inside = self.mx >= SCR_X && self.mx < SCR_X + SCR_S && self.my >= SCR_Y && self.my < SCR_Y + SCR_S;
        if inside {
            self.cpu.mx = sx.clamp(0, 127) as u8;
            self.cpu.my = sy.clamp(0, 127) as u8;
        }
        self.cpu.mb = if inside && self.mouse_down { 1 } else { 0 };
        self.cpu.mp = if inside && self.clicked { 1 } else { 0 };
        self.cpu.keys = self.console_keys();
        self.cpu.keys_p = self.console_press;
        self.console_press = 0;
        self.cpu.step_budget = MAX_STEPS;
        self.cpu.run_frame();
        if self.cpu.halted {
            self.run = RunState::Halted;
            self.set_status(StatusKind::Info, "PROGRAM HALTED (HLT)".into());
        }
        if let Some(f) = self.cpu.fault.clone() {
            self.run = RunState::Error;
            let line = self.pc_to_line(self.cpu.pc.wrapping_sub(4));
            let msg = match line {
                Some(l) => format!("RUNTIME: {} - LINE {}", f, l + 1),
                None => format!("RUNTIME: {}", f),
            };
            self.set_status(StatusKind::Err, msg);
            if let Some(l) = line {
                self.err_lines = vec![l + 1];
                self.editor.goto_line(l);
                self.editor.ensure_visible();
            }
        }
        // flush sound events
        if self.sound_on {
            let mut evs: Vec<SoundEvent> = std::mem::take(&mut self.cpu.sound);
            for ev in evs.drain(..) {
                crate::sound::emit(ev.freq, ev.dur_frames, ev.wave, ev.vol);
            }
        } else {
            self.cpu.sound.clear();
        }
    }

    fn pc_to_line(&self, pc: u16) -> Option<usize> {
        let mut best: Option<(usize, u16)> = None;
        for (i, a) in self.line_addrs.iter().enumerate() {
            if let Some(addr) = a {
                if *addr <= pc {
                    match best {
                        Some((_, ba)) if ba >= *addr => {}
                        _ => best = Some((i, *addr)),
                    }
                }
            }
        }
        best.map(|(i, _)| i)
    }

    // ---- input processing ---------------------------------------------------

    /// Returns true if any input happened this tick.
    fn process_input(&mut self) -> bool {
        let mut any = false;
        let mut clicked = false;
        let mut released = false;
        let mut right_clicked = false;
        let mut click_btn = 0u32;
        for ev in std::mem::take(&mut self.mouse_events) {
            any = true;
            match ev {
                MouseEv::Down(x, y, btn) => {
                    self.mx = x;
                    self.my = y;
                    let was = self.mouse_down;
                    self.mouse_down = true;
                    if !was {
                        clicked = true;
                        click_btn = btn;
                        if btn == 2 {
                            right_clicked = true;
                        }
                    }
                }
                MouseEv::Up(x, y, _) => {
                    self.mx = x;
                    self.my = y;
                    self.mouse_down = false;
                    released = true;
                }
            }
        }
        self.clicked = clicked;
        self.released = released;

        let wheel = std::mem::take(&mut self.wheel);
        if wheel != 0 {
            any = true;
            self.handle_wheel(wheel);
        }

        if clicked {
            self.handle_click(click_btn);
        }
        if right_clicked {
            // right click in editor: clear selection
            if self.modal == Modal::None && self.in_editor(self.mx, self.my) {
                self.editor.anchor = None;
            }
        }

        // Drag-select in the editor
        if self.mouse_down && self.drag_editor && self.modal == Modal::None {
            if self.in_editor(self.mx, self.my) {
                self.editor_set_cursor_from_mouse(true);
            }
        }
        if released {
            self.drag_editor = false;
        }

        let events = std::mem::take(&mut self.events);
        if !events.is_empty() {
            any = true;
        }
        for ev in events {
            match ev {
                Ev::Key { code, mods, down } => self.handle_key(code, mods, down),
                Ev::Char(c) => self.handle_char(c),
            }
        }
        any
    }

    fn in_editor(&self, x: i32, y: i32) -> bool {
        x >= EP_X && x < EP_X + EP_W && y >= EP_Y && y < EP_Y + EP_H
    }

    fn handle_wheel(&mut self, dy: i32) {
        let lines = if dy > 0 { 3 } else { -3 };
        match self.modal {
            Modal::Carts => {}
            Modal::Help => {
                self.help_scroll = (self.help_scroll + lines).clamp(0, self.help_max.max(0));
            }
            Modal::None => {
                if self.in_editor(self.mx, self.my) {
                    let cur = self.editor.scroll as i32 + lines;
                    self.editor.scroll = cur.max(0) as usize;
                    self.editor.clamp_scroll();
                }
            }
        }
    }

    fn handle_click(&mut self, _btn: u32) {
        let (x, y) = (self.mx, self.my);
        match self.modal {
            Modal::Carts => {
                if x >= MODAL_X && x < MODAL_X + MODAL_W && y >= MODAL_Y && y < MODAL_Y + MODAL_H {
                    // rows
                    let rows_y = MODAL_Y + 38;
                    let row_h = 56;
                    if y >= rows_y {
                        let idx = ((y - rows_y) / row_h) as usize;
                        if idx < CARTS.len() && x >= MODAL_X + 8 && x < MODAL_X + MODAL_W - 8 {
                            self.load_cart(idx, true);
                            return;
                        }
                    }
                } else {
                    self.modal = Modal::None;
                }
            }
            Modal::Help => {
                if !(x >= MODAL_X && x < MODAL_X + MODAL_W && y >= MODAL_Y && y < MODAL_Y + MODAL_H) {
                    self.modal = Modal::None;
                }
            }
            Modal::None => {
                // topbar buttons
                for (id, _label, bx, by, bw, bh) in self.topbar_buttons() {
                    if x >= bx && x < bx + bw && y >= by && y < by + bh {
                        self.click_button(id);
                        return;
                    }
                }
                if self.in_editor(x, y) {
                    self.editor_set_cursor_from_mouse(false);
                    self.drag_editor = true;
                }
            }
        }
    }

    pub fn topbar_buttons(&self) -> Vec<(u8, String, i32, i32, i32, i32)> {
        let items: [(u8, &str); 5] = [
            (5, if self.sound_on { "SND ON" } else { "SND OFF" }),
            (4, "HELP F1"),
            (3, "CARTS F2"),
            (2, "STOP F8"),
            (1, "RUN F5"),
        ];
        let mut out = Vec::new();
        let mut x = 768 - 8;
        for (id, label) in items {
            let w = crate::font::width(label) + 16;
            let bx = x - w;
            out.push((id, label.to_string(), bx, 5, w, 18));
            x = bx - 5;
        }
        out.reverse();
        out
    }

    fn click_button(&mut self, id: u8) {
        self.command(id as u32);
    }

    /// Shared entry point for the top-bar buttons and the touch toolbar
    /// (`l8_cmd`): 1 run, 2 stop, 3 cartridge shelf, 4 field manual, 5 sound.
    pub fn command(&mut self, id: u32) {
        match id {
            1 => self.run_cart(),
            2 => self.stop_cart(),
            3 => self.open_carts(),
            4 => self.open_help(),
            5 => {
                self.sound_on = !self.sound_on;
                let s = if self.sound_on { "SOUND ON" } else { "SOUND OFF" };
                self.set_status(StatusKind::Info, s.into());
            }
            _ => {}
        }
    }

    /// True while a cartridge is executing (the touch gamepad shows itself then).
    pub fn is_running(&self) -> bool {
        self.run == RunState::Running
    }

    pub fn open_carts(&mut self) {
        if self.modal == Modal::Carts {
            self.modal = Modal::None;
            return;
        }
        self.modal = Modal::Carts;
        self.shelf_sel = self.cart_id;
        self.shelf_hover = -1;
        if !self.shelf_ready {
            self.generate_thumbs();
            self.shelf_ready = true;
        }
    }

    pub fn open_help(&mut self) {
        if self.modal == Modal::Help {
            self.modal = Modal::None;
            return;
        }
        self.modal = Modal::Help;
        self.help_scroll = 0;
        // content height: 16 px per line, view height ~ 340
        let view = 336;
        let total = self.help_lines.len() as i32 * 15 + 12;
        self.help_max = (total - view).max(0);
    }

    fn generate_thumbs(&mut self) {
        let mut thumbs = Vec::with_capacity(CARTS.len());
        for cart in CARTS {
            thumbs.push(Self::cart_thumb(cart.source));
        }
        self.shelf_thumbs = thumbs;
    }

    fn cart_thumb(source: &str) -> Option<Vec<u32>> {
        let out = assemble(source);
        if !out.errors.is_empty() {
            return None;
        }
        let mut cpu = Cpu::new();
        cpu.load(&out.segs, out.entry);
        cpu.step_budget = 260_000;
        let target_frames = 40;
        for _ in 0..target_frames {
            cpu.run_frame();
            if cpu.halted || cpu.fault.is_some() {
                break;
            }
        }
        let vram = cpu.vram();
        let mut t = vec![0u32; 48 * 48];
        for y in 0..48usize {
            for x in 0..48usize {
                let sx = x * 128 / 48;
                let sy = y * 128 / 48;
                t[y * 48 + x] = crate::gfx::PAL[(vram[sy * 128 + sx] & 15) as usize];
            }
        }
        Some(t)
    }

    fn editor_set_cursor_from_mouse(&mut self, extend: bool) {
        let line = (self.editor.scroll as i32 + (self.my - TEXT_Y) / LINE_H).clamp(0, self.editor.lines.len() as i32 - 1) as usize;
        let col_raw = ((self.mx - TEXT_X) + CHAR_W - 1) / CHAR_W;
        let col = col_raw.clamp(0, self.editor.lines[line].len() as i32) as usize;
        if extend {
            if self.editor.anchor.is_none() {
                self.editor.anchor = Some((self.editor.cx, self.editor.cy));
            }
        } else {
            self.editor.anchor = None;
        }
        self.editor.cy = line;
        self.editor.cx = col;
    }

    fn handle_key(&mut self, code: u32, mods: u8, down: bool) {
        // console key tracking (independent of UI focus)
        let cbit: u8 = match code {
            K_LEFT => 1,
            K_RIGHT => 2,
            K_UP => 4,
            K_DOWN => 8,
            K_Z | K_SPACE => 16,
            K_X => 32,
            K_ENTER => 64,
            K_SHIFT => 128,
            _ => 0,
        };
        if cbit != 0 {
            if down {
                if self.console_held & cbit == 0 {
                    self.console_press |= cbit;
                }
                self.console_held |= cbit;
            } else {
                self.console_held &= !cbit;
            }
        }
        if !down {
            return;
        }
        let shift = mods & MOD_SHIFT != 0;
        let ctrl = mods & MOD_CTRL != 0;

        // global hotkeys
        match code {
            K_F5 => {
                self.run_cart();
                return;
            }
            K_F8 => {
                self.stop_cart();
                return;
            }
            K_F1 => {
                self.open_help();
                return;
            }
            K_F2 => {
                self.open_carts();
                return;
            }
            K_ESC => {
                if self.modal != Modal::None {
                    self.modal = Modal::None;
                } else {
                    self.editor.anchor = None;
                }
                return;
            }
            _ => {}
        }

        // modal key handling
        match self.modal {
            Modal::Carts => {
                match code {
                    K_UP => {
                        if self.shelf_sel > 0 {
                            self.shelf_sel -= 1;
                        }
                    }
                    K_DOWN => {
                        if self.shelf_sel + 1 < CARTS.len() {
                            self.shelf_sel += 1;
                        }
                    }
                    K_ENTER => {
                        let i = self.shelf_sel;
                        self.load_cart(i, true);
                    }
                    _ => {}
                }
                return;
            }
            Modal::Help => {
                let page = 20;
                match code {
                    K_UP => self.help_scroll = (self.help_scroll - 15).clamp(0, self.help_max.max(0)),
                    K_DOWN => self.help_scroll = (self.help_scroll + 15).clamp(0, self.help_max.max(0)),
                    K_PGUP => self.help_scroll = (self.help_scroll - page * 15).clamp(0, self.help_max.max(0)),
                    K_PGDN => self.help_scroll = (self.help_scroll + page * 15).clamp(0, self.help_max.max(0)),
                    K_HOME => self.help_scroll = 0,
                    K_END => self.help_scroll = self.help_max.max(0),
                    _ => {}
                }
                return;
            }
            Modal::None => {}
        }

        // editor shortcuts
        if ctrl && code >= K_CTRL {
            let ch = (code - K_CTRL) as u8 as char;
            match ch {
                'Z' => {
                    self.editor.undo();
                    self.editor.ensure_visible();
                }
                'A' => {
                    self.editor.anchor = Some((0, 0));
                    self.editor.cy = self.editor.lines.len() - 1;
                    self.editor.cx = self.editor.lines[self.editor.cy].len();
                }
                'C' => {
                    let t = self.editor.selected_text();
                    if !t.is_empty() {
                        crate::sound::copy(&t);
                        self.set_status(StatusKind::Info, format!("COPIED {} CHARS", t.len()));
                    }
                }
                _ => {}
            }
            return;
        }

        match code {
            K_LEFT => self.editor.move_left(shift, ctrl),
            K_RIGHT => self.editor.move_right(shift, ctrl),
            K_UP => self.editor.move_vert(-1, shift),
            K_DOWN => self.editor.move_vert(1, shift),
            K_HOME => self.editor.move_home(shift, ctrl),
            K_END => self.editor.move_end(shift, ctrl),
            K_PGUP => self.editor.move_vert(-(VISIBLE_LINES as i32), shift),
            K_PGDN => self.editor.move_vert(VISIBLE_LINES as i32, shift),
            K_BACKSPACE => self.editor.backspace(),
            K_DELETE => self.editor.delete(),
            K_ENTER => self.editor.insert_newline(),
            K_TAB => {
                self.editor.insert_char(' ');
                self.editor.insert_char(' ');
            }
            _ => return,
        }
        self.editor.ensure_visible();
    }

    fn handle_char(&mut self, c: char) {
        if self.modal != Modal::None {
            return;
        }
        if c == '\n' {
            self.editor.insert_newline();
        } else if c == '\t' {
            self.editor.insert_char(' ');
            self.editor.insert_char(' ');
        } else if (c as u32) >= 32 && (c as u32) < 127 {
            self.editor.insert_char(c);
        }
        self.editor.ensure_visible();
    }
}
