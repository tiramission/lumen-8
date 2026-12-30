//! The LUMEN-8 virtual machine: a tiny 8-bit CPU with 64 KB of address space.
//!
//! Every instruction is encoded as four bytes: `[op, mode, arg_lo, arg_hi]`.
//! Fixed width keeps the assembler and the VM dead simple and hard to break.

pub const MEM_SIZE: usize = 65536;
pub const VRAM_ADDR: u16 = 0x8000;
pub const RAM_ADDR: u16 = 0xC000;
pub const ENTRY: u16 = 0x0200;

/// Instructions a cartridge may execute in a single 60 Hz frame before it is
/// politely paused until the next frame (cooperative multitasking, 1980s style).
pub const MAX_STEPS: u32 = 900_000;

// ---- addressing modes -----------------------------------------------------
pub const IMP: u8 = 0;
pub const IMM: u8 = 1;
pub const ZP: u8 = 2;
pub const ZPX: u8 = 3;
pub const ZPY: u8 = 4;
pub const ABS: u8 = 5;
pub const ABSX: u8 = 6;
pub const ABSY: u8 = 7;
pub const INDY: u8 = 8;
pub const IND: u8 = 9;

/// Human-readable suffix for each addressing mode (used by the help screen).
pub fn mode_hint(mode: u8) -> &'static str {
    match mode {
        IMM => "#n",
        ZP => "$nn",
        ZPX => "$nn,X",
        ZPY => "$nn,Y",
        ABS => "$nnnn",
        ABSX => "$nnnn,X",
        ABSY => "$nnnn,Y",
        INDY => "($nn),Y",
        IND => "($nnnn)",
        _ => "",
    }
}

// ---- instruction table ----------------------------------------------------
pub struct Ins {
    pub name: &'static str,
    pub op: u8,
    pub modes: &'static [u8],
    pub doc: &'static str,
}

const M_LOAD: &[u8] = &[IMM, ZP, ZPX, ABS, ABSX, ABSY, INDY];
const M_STORE: &[u8] = &[ZP, ZPX, ZPY, ABS, ABSX, ABSY, INDY];
const M_ALU: &[u8] = &[IMM, ZP, ZPX, ABS, ABSX, ABSY];
const M_SHIFT: &[u8] = &[IMP, ZP, ZPX, ABS, ABSX];
const M_INCDEC: &[u8] = &[ZP, ZPX, ABS, ABSX];
const M_BRANCH: &[u8] = &[ABS];

pub static ISA: &[Ins] = &[
    Ins { name: "LDA", op: 0x01, modes: M_LOAD, doc: "A = value" },
    Ins { name: "LDX", op: 0x02, modes: &[IMM, ZP, ZPY, ABS, ABSY], doc: "X = value" },
    Ins { name: "LDY", op: 0x03, modes: &[IMM, ZP, ZPX, ABS, ABSX], doc: "Y = value" },
    Ins { name: "STA", op: 0x04, modes: M_STORE, doc: "store A into memory" },
    Ins { name: "STX", op: 0x05, modes: &[ZP, ZPY, ABS], doc: "store X into memory" },
    Ins { name: "STY", op: 0x06, modes: &[ZP, ZPX, ABS], doc: "store Y into memory" },
    Ins { name: "TAX", op: 0x07, modes: &[IMP], doc: "X = A" },
    Ins { name: "TXA", op: 0x08, modes: &[IMP], doc: "A = X" },
    Ins { name: "TAY", op: 0x09, modes: &[IMP], doc: "Y = A" },
    Ins { name: "TYA", op: 0x0A, modes: &[IMP], doc: "A = Y" },
    Ins { name: "TSX", op: 0x0B, modes: &[IMP], doc: "X = SP" },
    Ins { name: "TXS", op: 0x0C, modes: &[IMP], doc: "SP = X" },
    Ins { name: "PHA", op: 0x0D, modes: &[IMP], doc: "push A onto the stack" },
    Ins { name: "PLA", op: 0x0E, modes: &[IMP], doc: "pull A from the stack" },
    Ins { name: "PHP", op: 0x0F, modes: &[IMP], doc: "push flags (N Z C)" },
    Ins { name: "PLP", op: 0x10, modes: &[IMP], doc: "pull flags (N Z C)" },
    Ins { name: "ADD", op: 0x11, modes: M_ALU, doc: "A = A + v, C = carry" },
    Ins { name: "SUB", op: 0x12, modes: M_ALU, doc: "A = A - v, C = 1 if no borrow" },
    Ins { name: "AND", op: 0x13, modes: M_ALU, doc: "A = A & v" },
    Ins { name: "ORA", op: 0x14, modes: M_ALU, doc: "A = A | v" },
    Ins { name: "EOR", op: 0x15, modes: M_ALU, doc: "A = A ^ v" },
    Ins { name: "CMP", op: 0x16, modes: M_LOAD, doc: "compare A - v (Z=1 when equal)" },
    Ins { name: "CPX", op: 0x17, modes: &[IMM, ZP, ABS], doc: "compare X - v" },
    Ins { name: "CPY", op: 0x18, modes: &[IMM, ZP, ABS], doc: "compare Y - v" },
    Ins { name: "INC", op: 0x19, modes: M_INCDEC, doc: "memory += 1" },
    Ins { name: "DEC", op: 0x1A, modes: M_INCDEC, doc: "memory -= 1" },
    Ins { name: "INX", op: 0x1B, modes: &[IMP], doc: "X += 1" },
    Ins { name: "DEX", op: 0x1C, modes: &[IMP], doc: "X -= 1" },
    Ins { name: "INY", op: 0x1D, modes: &[IMP], doc: "Y += 1" },
    Ins { name: "DEY", op: 0x1E, modes: &[IMP], doc: "Y -= 1" },
    Ins { name: "ASL", op: 0x1F, modes: M_SHIFT, doc: "shift left, C = bit 7 (A if no operand)" },
    Ins { name: "LSR", op: 0x20, modes: M_SHIFT, doc: "shift right, C = bit 0" },
    Ins { name: "ROL", op: 0x21, modes: M_SHIFT, doc: "rotate left through C" },
    Ins { name: "ROR", op: 0x22, modes: M_SHIFT, doc: "rotate right through C" },
    Ins { name: "MUL", op: 0x23, modes: &[IMP], doc: "A = low 8 bits of A * X" },
    Ins { name: "JMP", op: 0x24, modes: &[ABS, IND], doc: "jump" },
    Ins { name: "JSR", op: 0x25, modes: &[ABS], doc: "call a subroutine" },
    Ins { name: "RTS", op: 0x26, modes: &[IMP], doc: "return from subroutine" },
    Ins { name: "BEQ", op: 0x27, modes: M_BRANCH, doc: "branch if Z = 1" },
    Ins { name: "BNE", op: 0x28, modes: M_BRANCH, doc: "branch if Z = 0" },
    Ins { name: "BCS", op: 0x29, modes: M_BRANCH, doc: "branch if C = 1" },
    Ins { name: "BCC", op: 0x2A, modes: M_BRANCH, doc: "branch if C = 0" },
    Ins { name: "BMI", op: 0x2B, modes: M_BRANCH, doc: "branch if N = 1" },
    Ins { name: "BPL", op: 0x2C, modes: M_BRANCH, doc: "branch if N = 0" },
    Ins { name: "BRA", op: 0x2D, modes: M_BRANCH, doc: "branch always" },
    Ins { name: "CLC", op: 0x2E, modes: &[IMP], doc: "C = 0" },
    Ins { name: "SEC", op: 0x2F, modes: &[IMP], doc: "C = 1" },
    Ins { name: "NOP", op: 0x30, modes: &[IMP], doc: "no operation" },
    Ins { name: "HLT", op: 0x31, modes: &[IMP], doc: "halt the CPU" },
    Ins { name: "ADC", op: 0x32, modes: M_ALU, doc: "A = A + v + C, C = carry" },
    Ins { name: "VSYNC", op: 0x33, modes: &[IMP], doc: "wait for the next frame (end of main loop)" },
];

pub fn find_ins(name: &str) -> Option<&'static Ins> {
    let up = name.to_ascii_uppercase();
    ISA.iter().find(|i| i.name == up)
}

// ---- I/O map --------------------------------------------------------------
pub const IO_RAND: u16 = 0xF000;
pub const IO_FRAME_LO: u16 = 0xF001;
pub const IO_FRAME_HI: u16 = 0xF002;
pub const IO_KEYS: u16 = 0xF003;
pub const IO_KEYP: u16 = 0xF004;
pub const IO_MX: u16 = 0xF005;
pub const IO_MY: u16 = 0xF006;
pub const IO_MB: u16 = 0xF007;
pub const IO_MP: u16 = 0xF008;
pub const IO_SFREQ_LO: u16 = 0xF010;
pub const IO_SFREQ_HI: u16 = 0xF011;
pub const IO_SDUR: u16 = 0xF012;
pub const IO_SWAVE: u16 = 0xF013;
pub const IO_SVOL: u16 = 0xF014;

#[derive(Clone, Copy, Debug)]
pub struct SoundEvent {
    pub freq: u16,
    pub dur_frames: u8,
    pub wave: u8,
    pub vol: u8,
}

pub struct Cpu {
    pub mem: Vec<u8>,
    pub a: u8,
    pub x: u8,
    pub y: u8,
    pub sp: u8,
    pub pc: u16,
    pub z: bool,
    pub n: bool,
    pub c: bool,
    pub halted: bool,
    pub waiting: bool,
    pub fault: Option<String>,
    pub frame: u32,
    rng: u32,
    pub keys: u8,
    pub keys_p: u8,
    pub mx: u8,
    pub my: u8,
    pub mb: u8,
    pub mp: u8,
    sfreq: u16,
    sdur: u8,
    swave: u8,
    svol: u8,
    pub sound: Vec<SoundEvent>,
    pub steps: u64,
    pub steps_frame: u32,
    pub step_budget: u32,
}

impl Cpu {
    pub fn new() -> Self {
        Cpu {
            mem: vec![0; MEM_SIZE],
            a: 0,
            x: 0,
            y: 0,
            sp: 0xFF,
            pc: ENTRY,
            z: false,
            n: false,
            c: false,
            halted: false,
            waiting: false,
            fault: None,
            frame: 0,
            rng: 0x1234_5678,
            keys: 0,
            keys_p: 0,
            mx: 0,
            my: 0,
            mb: 0,
            mp: 0,
            sfreq: 0,
            sdur: 0,
            swave: 0,
            svol: 8,
            sound: Vec::new(),
            steps: 0,
            steps_frame: 0,
            step_budget: MAX_STEPS,
        }
    }

    /// Wipe memory and load the assembled segments.
    pub fn load(&mut self, segs: &[(u16, Vec<u8>)], entry: u16) {
        self.mem.fill(0);
        for (addr, bytes) in segs {
            let start = *addr as usize;
            let end = (start + bytes.len()).min(MEM_SIZE);
            if end > start {
                self.mem[start..end].copy_from_slice(&bytes[..end - start]);
            }
        }
        self.a = 0;
        self.x = 0;
        self.y = 0;
        self.sp = 0xFF;
        self.pc = entry;
        self.z = false;
        self.n = false;
        self.c = false;
        self.halted = false;
        self.waiting = false;
        self.fault = None;
        self.frame = 0;
        self.sfreq = 0;
        self.sdur = 0;
        self.swave = 0;
        self.svol = 8;
        self.sound.clear();
        self.steps = 0;
        self.steps_frame = 0;
        self.step_budget = MAX_STEPS;
        self.keys = 0;
        self.keys_p = 0;
    }

    #[inline]
    pub fn vram(&self) -> &[u8] {
        &self.mem[VRAM_ADDR as usize..VRAM_ADDR as usize + 16384]
    }

    #[inline]
    fn set_zn(&mut self, v: u8) {
        self.z = v == 0;
        self.n = (v & 0x80) != 0;
    }

    #[inline]
    fn push(&mut self, v: u8) {
        self.mem[0x100 + self.sp as usize] = v;
        self.sp = self.sp.wrapping_sub(1);
    }

    #[inline]
    fn pop(&mut self) -> u8 {
        self.sp = self.sp.wrapping_add(1);
        self.mem[0x100 + self.sp as usize]
    }

    #[inline]
    fn next_rand(&mut self) -> u8 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x >> 16) as u8
    }

    #[inline]
    pub fn read(&mut self, addr: u16) -> u8 {
        match addr {
            IO_RAND => self.next_rand(),
            IO_FRAME_LO => self.frame as u8,
            IO_FRAME_HI => (self.frame >> 8) as u8,
            IO_KEYS => self.keys,
            IO_KEYP => self.keys_p,
            IO_MX => self.mx,
            IO_MY => self.my,
            IO_MB => self.mb,
            IO_MP => self.mp,
            IO_SFREQ_LO => self.sfreq as u8,
            IO_SFREQ_HI => (self.sfreq >> 8) as u8,
            IO_SDUR => self.sdur,
            IO_SWAVE => self.swave,
            IO_SVOL => self.svol,
            _ => self.mem[addr as usize],
        }
    }

    #[inline]
    pub fn write(&mut self, addr: u16, v: u8) {
        match addr {
            IO_SFREQ_LO => self.sfreq = (self.sfreq & 0xFF00) | v as u16,
            IO_SFREQ_HI => self.sfreq = (self.sfreq & 0x00FF) | ((v as u16) << 8),
            IO_SDUR => self.sdur = v,
            IO_SVOL => self.svol = v & 0x0F,
            IO_SWAVE => {
                self.swave = v & 0x03;
                if self.sfreq >= 20 && self.sdur > 0 && self.svol > 0 {
                    self.sound.push(SoundEvent {
                        freq: self.sfreq,
                        dur_frames: self.sdur,
                        wave: self.swave,
                        vol: self.svol,
                    });
                }
            }
            _ => self.mem[addr as usize] = v,
        }
    }

    #[inline]
    fn addr(&self, mode: u8, arg: u16) -> u16 {
        match mode {
            ZP => arg & 0xFF,
            ZPX => (arg as u8).wrapping_add(self.x) as u16,
            ZPY => (arg as u8).wrapping_add(self.y) as u16,
            ABS => arg,
            ABSX => arg.wrapping_add(self.x as u16),
            ABSY => arg.wrapping_add(self.y as u16),
            INDY => {
                let p = (arg & 0xFF) as usize;
                let base = self.mem[p] as u16 | ((self.mem[(p + 1) & 0xFF] as u16) << 8);
                base.wrapping_add(self.y as u16)
            }
            _ => arg,
        }
    }

    #[inline]
    fn operand(&mut self, mode: u8, arg: u16) -> u8 {
        if mode == IMM {
            arg as u8
        } else {
            let a = self.addr(mode, arg);
            self.read(a)
        }
    }

    /// Execute one instruction.
    pub fn step(&mut self) {
        let pc = self.pc as usize;
        if pc + 3 >= MEM_SIZE {
            self.fault = Some("PC out of bounds".into());
            return;
        }
        let op = self.mem[pc];
        let mode = self.mem[pc + 1];
        let arg = self.mem[pc + 2] as u16 | ((self.mem[pc + 3] as u16) << 8);
        self.pc = self.pc.wrapping_add(4);
        self.steps += 1;
        self.steps_frame += 1;

        match op {
            0x01 => {
                let v = self.operand(mode, arg);
                self.a = v;
                self.set_zn(v);
            }
            0x02 => {
                let v = self.operand(mode, arg);
                self.x = v;
                self.set_zn(v);
            }
            0x03 => {
                let v = self.operand(mode, arg);
                self.y = v;
                self.set_zn(v);
            }
            0x04 => {
                let v = self.a;
                let a = self.addr(mode, arg);
                self.write(a, v);
            }
            0x05 => {
                let v = self.x;
                let a = self.addr(mode, arg);
                self.write(a, v);
            }
            0x06 => {
                let v = self.y;
                let a = self.addr(mode, arg);
                self.write(a, v);
            }
            0x07 => {
                self.x = self.a;
                self.set_zn(self.x);
            }
            0x08 => {
                self.a = self.x;
                self.set_zn(self.a);
            }
            0x09 => {
                self.y = self.a;
                self.set_zn(self.y);
            }
            0x0A => {
                self.a = self.y;
                self.set_zn(self.a);
            }
            0x0B => {
                self.x = self.sp;
                self.set_zn(self.x);
            }
            0x0C => {
                self.sp = self.x;
            }
            0x0D => self.push(self.a),
            0x0E => {
                self.a = self.pop();
                self.set_zn(self.a);
            }
            0x0F => {
                let f = (self.c as u8) | ((self.z as u8) << 1) | ((self.n as u8) << 2);
                self.push(f);
            }
            0x10 => {
                let f = self.pop();
                self.c = (f & 1) != 0;
                self.z = (f & 2) != 0;
                self.n = (f & 4) != 0;
            }
            0x11 => {
                let v = self.operand(mode, arg);
                let sum = self.a as u16 + v as u16;
                self.c = sum > 0xFF;
                self.a = sum as u8;
                self.set_zn(self.a);
            }
            0x12 => {
                let v = self.operand(mode, arg);
                let (r, borrow) = self.a.overflowing_sub(v);
                self.a = r;
                self.c = !borrow;
                self.set_zn(r);
            }
            0x13 => {
                let v = self.operand(mode, arg);
                self.a &= v;
                self.set_zn(self.a);
            }
            0x14 => {
                let v = self.operand(mode, arg);
                self.a |= v;
                self.set_zn(self.a);
            }
            0x15 => {
                let v = self.operand(mode, arg);
                self.a ^= v;
                self.set_zn(self.a);
            }
            0x16 => {
                let v = self.operand(mode, arg);
                let (r, borrow) = self.a.overflowing_sub(v);
                self.c = !borrow;
                self.set_zn(r);
            }
            0x17 => {
                let v = self.operand(mode, arg);
                let (r, borrow) = self.x.overflowing_sub(v);
                self.c = !borrow;
                self.set_zn(r);
            }
            0x18 => {
                let v = self.operand(mode, arg);
                let (r, borrow) = self.y.overflowing_sub(v);
                self.c = !borrow;
                self.set_zn(r);
            }
            0x19 => {
                let a = self.addr(mode, arg);
                let v = self.read(a).wrapping_add(1);
                self.write(a, v);
                self.set_zn(v);
            }
            0x1A => {
                let a = self.addr(mode, arg);
                let v = self.read(a).wrapping_sub(1);
                self.write(a, v);
                self.set_zn(v);
            }
            0x1B => {
                self.x = self.x.wrapping_add(1);
                self.set_zn(self.x);
            }
            0x1C => {
                self.x = self.x.wrapping_sub(1);
                self.set_zn(self.x);
            }
            0x1D => {
                self.y = self.y.wrapping_add(1);
                self.set_zn(self.y);
            }
            0x1E => {
                self.y = self.y.wrapping_sub(1);
                self.set_zn(self.y);
            }
            0x1F | 0x20 | 0x21 | 0x22 => {
                let is_a = mode == IMP;
                let a = if is_a { 0 } else { self.addr(mode, arg) };
                let v = if is_a { self.a } else { self.read(a) };
                let (nv, nc) = match op {
                    0x1F => (v << 1, (v & 0x80) != 0),
                    0x20 => (v >> 1, (v & 1) != 0),
                    0x21 => ((v << 1) | self.c as u8, (v & 0x80) != 0),
                    _ => ((v >> 1) | ((self.c as u8) << 7), (v & 1) != 0),
                };
                self.c = nc;
                self.set_zn(nv);
                if is_a {
                    self.a = nv;
                } else {
                    self.write(a, nv);
                }
            }
            0x23 => {
                // MUL: A = low8(A * X)
                self.a = (self.a as u16 * self.x as u16) as u8;
                self.set_zn(self.a);
            }
            0x24 => {
                if mode == IND {
                    let lo = self.read(arg) as u16;
                    let hi = self.read(arg.wrapping_add(1)) as u16;
                    self.pc = lo | (hi << 8);
                } else {
                    self.pc = arg;
                }
            }
            0x25 => {
                let ret = self.pc;
                self.push((ret >> 8) as u8);
                self.push(ret as u8);
                self.pc = arg;
            }
            0x26 => {
                let lo = self.pop() as u16;
                let hi = self.pop() as u16;
                self.pc = lo | (hi << 8);
            }
            0x27 => {
                if self.z {
                    self.pc = arg;
                }
            }
            0x28 => {
                if !self.z {
                    self.pc = arg;
                }
            }
            0x29 => {
                if self.c {
                    self.pc = arg;
                }
            }
            0x2A => {
                if !self.c {
                    self.pc = arg;
                }
            }
            0x2B => {
                if self.n {
                    self.pc = arg;
                }
            }
            0x2C => {
                if !self.n {
                    self.pc = arg;
                }
            }
            0x2D => {
                self.pc = arg;
            }
            0x2E => self.c = false,
            0x2F => self.c = true,
            0x30 => {}
            0x31 => self.halted = true,
            0x33 => self.waiting = true,
            0x32 => {
                let v = self.operand(mode, arg) as u16;
                let sum = self.a as u16 + v + self.c as u16;
                self.c = sum > 0xFF;
                self.a = sum as u8;
                self.set_zn(self.a);
            }
            other => {
                self.fault = Some(format!("illegal opcode ${:02X} @ ${:04X}", other, self.pc.wrapping_sub(4)));
            }
        }
    }

    /// Run one 60 Hz frame. Returns the number of instructions executed.
    pub fn run_frame(&mut self) -> u32 {
        self.steps_frame = 0;
        self.waiting = false;
        while self.steps_frame < self.step_budget && !self.halted && !self.waiting && self.fault.is_none() {
            self.step();
        }
        self.frame = self.frame.wrapping_add(1);
        self.keys_p = 0;
        self.mp = 0;
        self.steps_frame
    }

    /// Flags packed as text, e.g. "N0 Z1 C0".
    pub fn flags_text(&self) -> String {
        format!("N{} Z{} C{}", self.n as u8, self.z as u8, self.c as u8)
    }
}
