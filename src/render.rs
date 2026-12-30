//! All drawing for the IDE. Everything here renders into the 768X480
//! software framebuffer - there is no CSS or DOM involved.

use crate::app::*;
use crate::carts::CARTS;
use crate::cpu::find_ins;
use crate::font;
use crate::gfx::{Gfx, PAL, H, W};

const C_BG: u32 = 0x090c12;
const C_TOPBAR: u32 = 0x0f1522;
const C_PANEL: u32 = 0x0d131e;
const C_PANEL2: u32 = 0x131c2d;
const C_LINE: u32 = 0x24304a;
const C_LINE2: u32 = 0x18202f;
const C_TEXT: u32 = 0xcdd6e4;
const C_DIM: u32 = 0x7c8aa3;
const C_MUTED: u32 = 0x4a5670;
const C_ACCENT: u32 = 0xffb454;
const C_ACCENT_HI: u32 = 0xffc978;
const C_TEAL: u32 = 0x4fd6be;
const C_CORAL: u32 = 0xff6b7a;
const C_GREEN: u32 = 0x9fe06a;
const C_BLUE: u32 = 0x6fb7ff;
const C_PURPLE: u32 = 0xb48cff;
const C_NUM: u32 = 0xff9a62;
const C_COMMENT: u32 = 0x4b5a75;
const C_SEL: u32 = 0x243a63;
const C_ERRBG: u32 = 0x3a1a26;
const C_PUNCT: u32 = 0x8b98b0;

fn fmt_thousands(mut n: u64) -> String {
    let mut parts = Vec::new();
    while n >= 1000 {
        parts.push(format!("{:03}", n % 1000));
        n /= 1000;
    }
    parts.push(format!("{}", n));
    parts.reverse();
    parts.join(",")
}

impl App {
    pub fn render(&mut self) {
        if !self.boot_done {
            render_boot(&mut self.gfx, self.boot_t);
            return;
        }
        // SAFETY: single-threaded; `g` points at `self.gfx` and the render
        // helpers never read `app.gfx`, so the two borrows are disjoint.
        let g: &mut Gfx = unsafe { &mut *(&mut self.gfx as *mut Gfx) };
        let app: &App = self;
        g.reset_clip();
        g.fill(0, 0, W, H, C_BG);
        render_topbar(g, app);
        render_editor(g, app);
        render_right(g, app);
        render_statusbar(g, app);
        match app.modal {
            Modal::Carts => render_carts(g, app),
            Modal::Help => render_help(g, app),
            Modal::None => {}
        }
    }
}

fn draw_logo(g: &mut Gfx, x: i32, y: i32, color: u32) {
    // A little 12X12 pixel sun.
    g.fill(x + 4, y + 4, 4, 4, color);
    // vertical rays
    g.fill(x + 5, y, 2, 2, color);
    g.fill(x + 5, y + 10, 2, 2, color);
    // horizontal rays
    g.fill(x, y + 5, 2, 2, color);
    g.fill(x + 10, y + 5, 2, 2, color);
    // diagonal sparks
    g.fill(x + 1, y + 1, 1, 1, color);
    g.fill(x + 10, y + 1, 1, 1, color);
    g.fill(x + 1, y + 10, 1, 1, color);
    g.fill(x + 10, y + 10, 1, 1, color);
}

fn draw_button(g: &mut Gfx, x: i32, y: i32, w: i32, h: i32, label: &str, primary: bool, hover: bool) {
    let tw = font::width(label);
    let tx = x + (w - tw) / 2;
    let ty = y + (h - 7) / 2;
    if primary {
        g.fill(x, y, w, h, if hover { C_ACCENT_HI } else { C_ACCENT });
        g.text(tx, ty, label, 0x1a1206);
    } else {
        g.fill(x, y, w, h, if hover { 0x1d2940 } else { C_PANEL2 });
        g.rect(x, y, w, h, if hover { C_ACCENT } else { C_LINE });
        g.text(tx, ty, label, if hover { 0xffffff } else { C_TEXT });
    }
}

fn render_topbar(g: &mut Gfx, app: &App) {
    g.fill(0, 0, W, TOP_H, C_TOPBAR);
    g.hline(0, TOP_H - 1, W, C_LINE);
    draw_logo(g, 11, 8, C_ACCENT);
    g.text_scaled(30, 7, "LUMEN-8", C_ACCENT, 2);
    g.vline(122, 7, 14, C_LINE);
    let title = format!("{}.ASM", CARTS[app.cart_id].title);
    g.text(131, 11, &title, C_DIM);
    // little "edited" dot
    if app.editor.dirty {
        g.fill(131 + font::width(&title) + 6, 12, 4, 4, C_ACCENT);
    }
    for (id, label, bx, by, bw, bh) in app.topbar_buttons() {
        let hover = app.mx >= bx && app.mx < bx + bw && app.my >= by && app.my < by + bh;
        draw_button(g, bx, by, bw, bh, &label, id == 1, hover);
    }
}

fn is_predef(word: &str) -> bool {
    matches!(
        word,
        "VRAM" | "RAM" | "IO" | "RAND" | "FRAME" | "KEYS" | "KEYP" | "MX" | "MY" | "MB" | "MP"
            | "SF0" | "SF1" | "SDUR" | "SWAVE" | "SVOL" | "K_LEFT" | "K_RIGHT" | "K_UP" | "K_DOWN"
            | "K_A" | "K_B" | "K_ENTER" | "K_SHIFT"
    )
}

fn highlight_line(chars: &[char]) -> Vec<u32> {
    let n = chars.len();
    let mut out = vec![C_TEXT; n];
    // locate comment (outside strings)
    let mut comment_at = n;
    let mut in_str = false;
    for (k, &c) in chars.iter().enumerate() {
        if c == '"' {
            in_str = !in_str;
        } else if c == ';' && !in_str {
            comment_at = k;
            break;
        }
    }
    for k in comment_at..n {
        out[k] = C_COMMENT;
    }
    let mut i = 0;
    while i < comment_at {
        let c = chars[i];
        if c == '"' {
            out[i] = C_GREEN;
            i += 1;
            while i < comment_at && chars[i] != '"' {
                out[i] = C_GREEN;
                i += 1;
            }
            if i < comment_at {
                out[i] = C_GREEN;
                i += 1;
            }
            continue;
        }
        if c == '$' || c == '%' || c.is_ascii_digit() {
            let mut j = i + 1;
            while j < comment_at && chars[j].is_ascii_alphanumeric() {
                j += 1;
            }
            for k in i..j {
                out[k] = C_NUM;
            }
            i = j;
            continue;
        }
        if c.is_ascii_alphabetic() || c == '_' || (c == '.' && i + 1 < comment_at && chars[i + 1].is_ascii_alphabetic()) {
            let mut j = i + 1;
            while j < comment_at && (chars[j].is_ascii_alphanumeric() || chars[j] == '_') {
                j += 1;
            }
            let word: String = chars[i..j].iter().collect::<String>().to_ascii_uppercase();
            let mut k = j;
            while k < comment_at && chars[k] == ' ' {
                k += 1;
            }
            let color = if k < comment_at && chars[k] == ':' {
                C_TEAL
            } else if c == '.' {
                C_PURPLE
            } else if find_ins(&word).is_some() {
                C_ACCENT
            } else if is_predef(&word) {
                C_BLUE
            } else {
                C_TEXT
            };
            for t in i..j {
                out[t] = color;
            }
            i = j;
            continue;
        }
        if "(),#:+-*/=<>".contains(c) {
            out[i] = C_PUNCT;
        }
        i += 1;
    }
    out
}

fn render_editor(g: &mut Gfx, app: &App) {
    let ed = &app.editor;
    g.fill(EP_X, EP_Y, EP_W, EP_H, C_PANEL);
    g.rect(EP_X, EP_Y, EP_W, EP_H, C_LINE);
    // gutter
    g.fill(EP_X + 1, EP_Y + 1, GUTTER, EP_H - 2, 0x0b101a);
    g.vline(EP_X + 1 + GUTTER, EP_Y + 1, EP_H - 2, C_LINE2);

    let sel = ed.sel();

    for vis in 0..VISIBLE_LINES {
        let li = ed.scroll + vis;
        if li >= ed.lines.len() {
            break;
        }
        let y = TEXT_Y + vis as i32 * LINE_H;
        let is_cur = li == ed.cy;
        let is_err = app.err_lines.contains(&(li + 1));
        if is_err {
            g.fill(EP_X + 1, y - 1, EP_W - 2, LINE_H, C_ERRBG);
        } else if is_cur {
            g.fill(EP_X + 1, y - 1, EP_W - 2, LINE_H, 0x0f1a2b);
        }
        // gutter number
        let num = format!("{}", li + 1);
        let nw = font::width(&num);
        let ncolor = if is_err {
            C_CORAL
        } else if is_cur {
            C_ACCENT
        } else {
            C_MUTED
        };
        g.text(EP_X + GUTTER - 5 - nw, y, &num, ncolor);
    }

    // text area (clipped)
    g.set_clip(EP_X + 1 + GUTTER, EP_Y + 1, EP_W - GUTTER - 3, EP_H - 2);
    for vis in 0..VISIBLE_LINES {
        let li = ed.scroll + vis;
        if li >= ed.lines.len() {
            break;
        }
        let y = TEXT_Y + vis as i32 * LINE_H;
        let chars = &ed.lines[li];
        let colors = highlight_line(chars);

        // selection background
        if let Some(((sy, sx), (ey, ex))) = sel {
            if li >= sy && li <= ey {
                let c0 = if li == sy { sx } else { 0 };
                let c1 = if li == ey { ex } else { chars.len() + 1 };
                let x0 = TEXT_X + c0 as i32 * CHAR_W - 1;
                let x1 = TEXT_X + c1 as i32 * CHAR_W - 1;
                g.fill(x0, y - 1, (x1 - x0).max(2), LINE_H, C_SEL);
            }
        }

        for (ci, &ch) in chars.iter().enumerate() {
            let cx = TEXT_X + ci as i32 * CHAR_W;
            if cx > EP_X + EP_W - 6 {
                break;
            }
            g.glyph(cx, y, ch, colors[ci]);
        }
    }

    // cursor
    if ed.cy >= ed.scroll && ed.cy < ed.scroll + VISIBLE_LINES {
        let blink_on = ((app.blink_t / 530.0) as i64) % 2 == 0;
        if blink_on {
            let vis = ed.cy - ed.scroll;
            let y = TEXT_Y + vis as i32 * LINE_H;
            let cx = TEXT_X + ed.cx as i32 * CHAR_W;
            g.fill(cx - 1, y - 1, 7, 9, C_ACCENT);
            if ed.cx < ed.lines[ed.cy].len() {
                let ch = ed.lines[ed.cy][ed.cx];
                g.glyph(cx, y, ch, 0x1a1206);
            }
        }
    }
    g.reset_clip();
}

fn render_right(g: &mut Gfx, app: &App) {
    // ---- bezel + screen ----
    g.fill(BEZEL_X, BEZEL_Y, BEZEL_W, BEZEL_H, 0x070a10);
    g.rect(BEZEL_X, BEZEL_Y, BEZEL_W, BEZEL_H, C_LINE);
    g.hline(BEZEL_X + 1, BEZEL_Y + 1, BEZEL_W - 2, 0x101827);

    // screen border
    g.rect(SCR_X - 1, SCR_Y - 1, SCR_S + 2, SCR_S + 2, 0x2c3a55);

    // screen pixels (128X128 @ 2x)
    let vram = app.cpu.vram();
    let fb = &mut g.px;
    for y in 0..128usize {
        let row = &vram[y * 128..y * 128 + 128];
        let py = (SCR_Y as usize) + y * 2;
        let base0 = py * (W as usize);
        let base1 = (py + 1) * (W as usize);
        for x in 0..128usize {
            let c = PAL[(row[x] & 15) as usize];
            let px = (SCR_X as usize) + x * 2;
            fb[base0 + px] = c;
            fb[base0 + px + 1] = c;
            fb[base1 + px] = c;
            fb[base1 + px + 1] = c;
        }
    }

    // bezel status strip
    let (led, label) = match app.run {
        RunState::Running => (C_ACCENT, "RUNNING"),
        RunState::Stopped => (0x37435c, "STOPPED"),
        RunState::Halted => (C_TEAL, "HALTED"),
        RunState::Error => (C_CORAL, "ERROR"),
    };
    let ly = BEZEL_Y + BEZEL_H - 16;
    g.fill(BEZEL_X + 12, ly + 1, 4, 4, led);
    g.text(BEZEL_X + 20, ly, label, C_DIM);
    let right = "128X128 | 16 COL";
    g.text(BEZEL_X + BEZEL_W - 12 - font::width(right), ly, right, C_MUTED);

    // ---- cpu panel ----
    g.fill(CPUP_X, CPUP_Y, CPUP_W, CPUP_H, C_PANEL);
    g.rect(CPUP_X, CPUP_Y, CPUP_W, CPUP_H, C_LINE);
    let x0 = CPUP_X + 10;
    let y0 = CPUP_Y + 8;
    let cpu = &app.cpu;
    g.text(
        x0,
        y0,
        &format!("PC {:04X}  A {:02X}  X {:02X}  Y {:02X}  SP {:02X}", cpu.pc, cpu.a, cpu.x, cpu.y, cpu.sp),
        C_TEXT,
    );
    g.text(x0, y0 + 11, &format!("{}   FRAME {:05}", cpu.flags_text(), cpu.frame), C_DIM);
    // state row: label + colored value + cycles
    let sx = g.text(x0, y0 + 22, "STATE ", C_DIM);
    let (stxt, scol) = match app.run {
        RunState::Running => ("RUNNING", C_ACCENT),
        RunState::Stopped => ("STOPPED", C_DIM),
        RunState::Halted => ("HALTED", C_TEAL),
        RunState::Error => ("ERROR", C_CORAL),
    };
    let sx = g.text(sx, y0 + 22, stxt, scol);
    let cyc = format!("CYCLES {}", fmt_thousands(cpu.steps));
    let cw = font::width(&cyc);
    g.text(CPUP_X + CPUP_W - 10 - cw, y0 + 22, &cyc, C_DIM);
    let _ = sx;

    g.text(
        x0,
        y0 + 33,
        &format!("CART {} | {} B | {} LOC", CARTS[app.cart_id].title, app.asm_bytes, app.asm_lines),
        C_DIM,
    );

    // key caps
    let masks: [u8; 8] = [1, 2, 4, 8, 16, 32, 64, 128];
    let labels = ["L", "R", "U", "D", "A", "B", "E", "S"];
    let held = app.console_keys();
    let ky = y0 + 47;
    for i in 0..8 {
        let kx = x0 + i as i32 * 22;
        let lit = held & masks[i] != 0;
        if lit {
            g.fill(kx, ky, 20, 15, C_ACCENT);
            g.text(kx + 7, ky + 4, labels[i], 0x1a1206);
        } else {
            g.fill(kx, ky, 20, 15, 0x101a2c);
            g.rect(kx, ky, 20, 15, C_LINE);
            g.text(kx + 7, ky + 4, labels[i], C_MUTED);
        }
    }
    let m = format!("X{:03} Y{:03}", cpu.mx, cpu.my);
    g.text(CPUP_X + CPUP_W - 10 - font::width(&m), ky + 4, &m, C_DIM);
}

fn render_statusbar(g: &mut Gfx, app: &App) {
    let y0 = 452;
    g.fill(0, y0, W, H - y0, C_TOPBAR);
    g.hline(0, y0, W, C_LINE);
    let (kind, text) = &app.status;
    let col = match kind {
        StatusKind::Ok => C_GREEN,
        StatusKind::Err => C_CORAL,
        StatusKind::Info => C_TEXT,
    };
    // little status square
    g.fill(12, y0 + 11, 5, 5, col);
    g.set_clip(22, y0 + 1, 330, 26);
    g.text(22, y0 + 10, text, col);
    g.reset_clip();

    let hint = "F5 RUN | F8 STOP | F1 HELP | F2 CARTS";
    let hw = font::width(hint);
    g.text(392, y0 + 10, hint, 0x3a4660);

    let pos = format!("LN {}  COL {}", app.editor.cy + 1, app.editor.cx + 1);
    let pw = font::width(&pos);
    g.text(W - 12 - pw, y0 + 10, &pos, C_DIM);
    let _ = hw;
}

fn render_carts(g: &mut Gfx, app: &App) {
    g.blend(0, 0, W, H, 0x02040a, 168);
    g.fill(MODAL_X + 5, MODAL_Y + 5, MODAL_W, MODAL_H, 0x04060b);
    g.fill(MODAL_X, MODAL_Y, MODAL_W, MODAL_H, 0x0e1524);
    g.rect(MODAL_X, MODAL_Y, MODAL_W, MODAL_H, C_LINE);
    g.text(MODAL_X + 16, MODAL_Y + 12, "CARTRIDGE SHELF", C_ACCENT);
    let r = "UP/DOWN SELECT | ENTER LOAD | F2/ESC CLOSE";
    g.text(MODAL_X + MODAL_W - 16 - font::width(r), MODAL_Y + 12, r, C_MUTED);
    g.hline(MODAL_X + 1, MODAL_Y + 30, MODAL_W - 2, C_LINE2);

    let rows_y = MODAL_Y + 38;
    let row_h = 56;
    for (i, cart) in CARTS.iter().enumerate() {
        let ry = rows_y + i as i32 * row_h;
        let active = app.shelf_sel == i;
        if active {
            g.fill(MODAL_X + 6, ry, MODAL_W - 12, 54, 0x17233c);
            g.rect(MODAL_X + 6, ry, MODAL_W - 12, 54, 0x3a4c72);
        }
        // thumbnail
        let tx = MODAL_X + 16;
        let ty = ry + 3;
        g.fill(tx - 1, ty - 1, 50, 50, 0x05070d);
        if let Some(th) = app.shelf_thumbs.get(i).and_then(|o| o.as_ref()) {
            for yy in 0..48usize {
                for xx in 0..48usize {
                    g.px[(ty + yy as i32) as usize * W as usize + (tx + xx as i32) as usize] = th[yy * 48 + xx];
                }
            }
        } else {
            g.fill(tx, ty, 48, 48, 0x1b2338);
        }
        let ix = tx + 60;
        g.text(ix, ry + 7, &format!("{:02}", i + 1), C_MUTED);
        g.text(ix + 24, ry + 7, cart.title, if active { C_ACCENT } else { C_TEXT });
        g.text(ix, ry + 20, cart.tagline, C_DIM);
        g.text(ix, ry + 32, cart.blurb, C_MUTED);
        if app.cart_id == i {
            let s = "LOADED";
            g.text(MODAL_X + MODAL_W - 16 - font::width(s), ry + 22, s, C_TEAL);
        } else if active {
            let s = "ENTER";
            g.text(MODAL_X + MODAL_W - 16 - font::width(s), ry + 22, s, C_ACCENT);
        }
        g.hline(MODAL_X + 8, ry + 55, MODAL_W - 16, C_LINE2);
    }
}

fn render_help(g: &mut Gfx, app: &App) {
    g.blend(0, 0, W, H, 0x02040a, 168);
    g.fill(MODAL_X + 5, MODAL_Y + 5, MODAL_W, MODAL_H, 0x04060b);
    g.fill(MODAL_X, MODAL_Y, MODAL_W, MODAL_H, 0x0e1524);
    g.rect(MODAL_X, MODAL_Y, MODAL_W, MODAL_H, C_LINE);
    g.text(MODAL_X + 16, MODAL_Y + 12, "FIELD MANUAL", C_ACCENT);
    let r = "WHEEL/UP/DOWN SCROLL | F1/ESC CLOSE";
    g.text(MODAL_X + MODAL_W - 16 - font::width(r), MODAL_Y + 12, r, C_MUTED);
    g.hline(MODAL_X + 1, MODAL_Y + 30, MODAL_W - 2, C_LINE2);

    let cx0 = MODAL_X + 16;
    let cy0 = MODAL_Y + 38;
    let ch = 348;
    let cw = MODAL_W - 40;
    g.set_clip(cx0, cy0, cw, ch);
    let mut y = cy0 - app.help_scroll;
    for hl in &app.help_lines {
        if y > cy0 - 20 && y < cy0 + ch {
            let col = match hl.style {
                1 => C_ACCENT,
                2 => C_TEAL,
                3 => C_MUTED,
                4 => C_BLUE,
                5 => C_DIM,
                _ => C_TEXT,
            };
            g.text(cx0, y, &hl.text, col);
            if hl.style == 1 {
                g.hline(cx0, y + 9, font::width(&hl.text), 0x3a4660);
            }
        }
        y += hl.gap;
    }
    g.reset_clip();

    // scrollbar
    let total = app.help_lines.iter().map(|l| l.gap).sum::<i32>() + 12;
    let view = ch;
    let sb_x = MODAL_X + MODAL_W - 14;
    g.fill(sb_x, cy0, 4, ch, 0x18202f);
    if total > view {
        let th = (ch * view / total).max(24);
        let maxs = app.help_max.max(1);
        let tpos = ((ch - th) as f32 * (app.help_scroll.min(maxs) as f32 / maxs as f32)) as i32;
        g.fill(sb_x, cy0 + tpos, 4, th, 0x44557a);
    }
}

fn render_boot(g: &mut Gfx, t: f64) {
    g.reset_clip();
    g.fill(0, 0, W, H, 0x070a10);
    // faint scan lines for a CRT feel
    for y in (0..H).step_by(3) {
        g.blend(0, y, W, 1, 0x000000, 40);
    }
    let s = "LUMEN-8";
    let sc = 4;
    let w = font::width(s) * sc;
    let x = (W - w) / 2;
    let y = 150;
    // soft glow behind the logo
    g.blend(x - 30, y - 14, w + 60, 60, 0x3a2a10, 70);
    g.text_scaled(x, y, s, C_ACCENT, sc);
    let sub = "WEBASSEMBLY FANTASY CONSOLE";
    let sw = sub.len() as i32 * 7 - 1;
    g.text_tracked((W - sw) / 2, y + 44, sub, 0x6b7892, 1);

    // progress bar
    let t01 = (t / 1.55).clamp(0.0, 1.0) as f32;
    let bx = (W - 240) / 2;
    g.rect(bx, 250, 240, 8, 0x25304a);
    let fill_w = (236.0 * t01) as i32;
    if fill_w > 0 {
        g.fill(bx + 2, 252, fill_w, 4, C_ACCENT);
    }

    let logs = [
        "CPU    LUMEN-8 | 8-BIT | 64 KB",
        "VIDEO  128 X 128 | 16 COLOURS | 1 BYTE/PIXEL",
        "AUDIO  SQUARE | SAW | TRIANGLE | NOISE",
        "HOST   RUST > WASM32 | ZERO FRAMEWORK | ONE CANVAS",
    ];
    for (i, l) in logs.iter().enumerate() {
        if t > 0.2 + i as f64 * 0.24 {
            g.text(240, 296 + i as i32 * 12, l, 0x46536d);
        }
    }
    if ((t * 2.2) as i64) % 2 == 0 {
        let hint = "PRESS ANY KEY TO SKIP";
        g.text((W - font::width(hint)) / 2, 430, hint, 0x2f3a52);
    }
}
