//! Software framebuffer: every pixel of the IDE is composed here, in Rust,
//! and handed to the browser as a single RGBA buffer. No CSS, no DOM UI.

use crate::font;

pub const W: i32 = 768;
pub const H: i32 = 480;

#[inline]
pub const fn rgb(hex: u32) -> u32 {
    hex & 0x00FF_FFFF
}

/// The console's 16-colour palette (index 0..15 is what cartridges see in VRAM).
pub const PAL: [u32; 16] = [
    0x0b0e17, // 0  ink
    0x1b2338, // 1  dusk blue
    0x3c3a72, // 2  indigo
    0x8f3f74, // 3  plum
    0xe0505d, // 4  red
    0xf08a3c, // 5  orange
    0xf6c445, // 6  amber
    0xb9e05a, // 7  lime
    0x4cc38a, // 8  green
    0x28a99c, // 9  teal
    0x3ec7d9, // 10 cyan
    0x4a9be8, // 11 sky
    0x6c6fe8, // 12 blue-violet
    0xb7c3d8, // 13 silver
    0x7b88a3, // 14 slate
    0xf4f1e8, // 15 cream
];

pub struct Gfx {
    pub px: Vec<u32>,
    clip: (i32, i32, i32, i32),
}

impl Gfx {
    pub fn new() -> Self {
        Gfx { px: vec![0; (W * H) as usize], clip: (0, 0, W, H) }
    }

    #[inline]
    pub fn set_clip(&mut self, x: i32, y: i32, w: i32, h: i32) {
        let x0 = x.clamp(0, W);
        let y0 = y.clamp(0, H);
        let x1 = (x + w).clamp(0, W);
        let y1 = (y + h).clamp(0, H);
        self.clip = (x0, y0, x1.max(x0), y1.max(y0));
    }

    #[inline]
    pub fn reset_clip(&mut self) {
        self.clip = (0, 0, W, H);
    }

    #[inline]
    pub fn pixel(&mut self, x: i32, y: i32, c: u32) {
        if x >= self.clip.0 && x < self.clip.2 && y >= self.clip.1 && y < self.clip.3 {
            self.px[(y * W + x) as usize] = c | 0xFF00_0000;
        }
    }

    pub fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        let x0 = x.max(self.clip.0);
        let y0 = y.max(self.clip.1);
        let x1 = (x + w).min(self.clip.2);
        let y1 = (y + h).min(self.clip.3);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        for yy in y0..y1 {
            let row = (yy * W) as usize;
            self.px[row + x0 as usize..row + x1 as usize].fill(c | 0xFF00_0000);
        }
    }

    /// Alpha-blend a rectangle (a = 0..255). Used for modal shadows / dimming.
    pub fn blend(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32, a: i32) {
        let x0 = x.max(self.clip.0);
        let y0 = y.max(self.clip.1);
        let x1 = (x + w).min(self.clip.2);
        let y1 = (y + h).min(self.clip.3);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let ia = 256 - a;
        let cr = (c >> 16) & 0xFF;
        let cg = (c >> 8) & 0xFF;
        let cb = c & 0xFF;
        for yy in y0..y1 {
            let row = (yy * W) as usize;
            for xx in x0..x1 {
                let p = self.px[row + xx as usize];
                let r = ((p >> 16) & 0xFF) * (ia as u32) / 256 + cr * (a as u32) / 256;
                let g = ((p >> 8) & 0xFF) * (ia as u32) / 256 + cg * (a as u32) / 256;
                let b = (p & 0xFF) * (ia as u32) / 256 + cb * (a as u32) / 256;
                self.px[row + xx as usize] = 0xFF00_0000 | (r << 16) | (g << 8) | b;
            }
        }
    }

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        self.fill(x, y, w, 1, c);
        self.fill(x, y + h - 1, w, 1, c);
        self.fill(x, y, 1, h, c);
        self.fill(x + w - 1, y, 1, h, c);
    }

    pub fn hline(&mut self, x: i32, y: i32, w: i32, c: u32) {
        self.fill(x, y, w, 1, c);
    }

    pub fn vline(&mut self, x: i32, y: i32, h: i32, c: u32) {
        self.fill(x, y, 1, h, c);
    }

    /// Draw a single glyph at scale 1.
    #[inline]
    pub fn glyph(&mut self, x: i32, y: i32, ch: char, c: u32) {
        let g = font::glyph(ch);
        let (cx0, cy0, cx1, cy1) = self.clip;
        if x + 5 <= cx0 || x >= cx1 || y + 7 <= cy0 || y >= cy1 {
            return;
        }
        for (col, bits) in g.iter().enumerate() {
            let mut b = *bits;
            while b != 0 {
                let row = b.trailing_zeros() as i32;
                b &= b - 1;
                let py = y + row;
                if py >= cy0 && py < cy1 {
                    let px = x + col as i32;
                    if px >= cx0 && px < cx1 {
                        self.px[(py * W + px) as usize] = c | 0xFF00_0000;
                    }
                }
            }
        }
    }

    /// Draw a string at scale 1; returns the x where the next glyph would start.
    pub fn text(&mut self, x: i32, y: i32, s: &str, c: u32) -> i32 {
        self.text_scaled(x, y, s, c, 1)
    }

    pub fn text_scaled(&mut self, x: i32, y: i32, s: &str, c: u32, scale: i32) -> i32 {
        if scale == 1 {
            let mut cx = x;
            for ch in s.chars() {
                self.glyph(cx, y, ch, c);
                cx += font::ADVANCE;
            }
            return cx;
        }
        let mut cx = x;
        let (cx0, cy0, cx1, cy1) = self.clip;
        for ch in s.chars() {
            let g = font::glyph(ch);
            if cx + 5 * scale > cx0 && cx < cx1 {
                for (col, bits) in g.iter().enumerate() {
                    let mut b = *bits;
                    while b != 0 {
                        let row = b.trailing_zeros() as i32;
                        b &= b - 1;
                        let px = cx + col as i32 * scale;
                        let py = y + row * scale;
                        if py + scale > cy0 && py < cy1 {
                            self.fill(px, py, scale, scale, c);
                        }
                    }
                }
            }
            cx += font::ADVANCE * scale;
        }
        cx
    }

    /// Draw text with an explicit letter spacing (extra pixels between glyphs, at scale 1).
    pub fn text_tracked(&mut self, x: i32, y: i32, s: &str, c: u32, track: i32) -> i32 {
        let mut cx = x;
        for ch in s.chars() {
            self.text(cx, y, &ch.to_string(), c);
            cx += font::ADVANCE + track;
        }
        cx
    }
}
