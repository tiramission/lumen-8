//! Two-pass assembler for the LUMEN-8 ISA (also compiled into the wasm).
//!
//! Syntax summary:
//!   label:            define a label at the current address
//!   NAME = expr       define a constant
//!   .org addr         set the current address
//!   .byte e1, "str"   emit raw bytes / ASCII strings
//!   .word e1, e2      emit 16-bit little-endian words
//!   .res n            reserve n zero bytes
//!   LDA #$10          instruction, operand syntax `#nn`, `nn`, `nn,X`, `nnn`, `(nn),Y`, `(nnnn)`
//!   ; comment         to end of line

use std::collections::{HashMap, HashSet};

use crate::cpu::{find_ins, Ins, ABS, ABSX, ABSY, ENTRY, IMM, IMP, IND, INDY, ZP, ZPX, ZPY};

pub struct AsmError {
    pub line: usize,
    pub msg: String,
}

pub struct AsmOutput {
    pub segs: Vec<(u16, Vec<u8>)>,
    pub symbols: Vec<(String, u32)>,
    pub errors: Vec<AsmError>,
    pub entry: u16,
    pub bytes: usize,
    pub line_addrs: Vec<Option<u16>>,
}

pub fn predefined() -> Vec<(&'static str, u32)> {
    vec![
        ("VRAM", 0x8000),
        ("RAM", 0xC000),
        ("IO", 0xF000),
        ("RAND", 0xF000),
        ("FRAME", 0xF001),
        ("KEYS", 0xF003),
        ("KEYP", 0xF004),
        ("MX", 0xF005),
        ("MY", 0xF006),
        ("MB", 0xF007),
        ("MP", 0xF008),
        ("SF0", 0xF010),
        ("SF1", 0xF011),
        ("SDUR", 0xF012),
        ("SWAVE", 0xF013),
        ("SVOL", 0xF014),
        ("K_LEFT", 1),
        ("K_RIGHT", 2),
        ("K_UP", 4),
        ("K_DOWN", 8),
        ("K_A", 16),
        ("K_B", 32),
        ("K_ENTER", 64),
        ("K_SHIFT", 128),
    ]
}

// ---------------------------------------------------------------------------
// Lexical helpers
// ---------------------------------------------------------------------------

fn strip_comment(line: &str) -> &str {
    let mut in_str = false;
    for (i, ch) in line.char_indices() {
        match ch {
            '"' => in_str = !in_str,
            ';' if !in_str => return &line[..i],
            _ => {}
        }
    }
    line
}

fn is_ident(s: &str) -> bool {
    let mut it = s.chars();
    match it.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    it.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn split_label(s: &str) -> (Option<&str>, &str) {
    if let Some(idx) = s.find(':') {
        let (a, b) = s.split_at(idx);
        let name = a.trim();
        if is_ident(name) {
            return (Some(name), b[1..].trim_start());
        }
    }
    (None, s)
}

/// Find a character at top level (outside quotes and parentheses).
fn find_top(s: &str, target: char) -> Option<usize> {
    let mut in_str = false;
    let mut depth = 0i32;
    for (i, ch) in s.char_indices() {
        if ch == '"' {
            in_str = !in_str;
            continue;
        }
        if in_str {
            continue;
        }
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            c if c == target && depth == 0 => return Some(i),
            _ => {}
        }
    }
    None
}

fn split_items(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut in_str = false;
    let mut depth = 0i32;
    let mut start = 0usize;
    for (i, ch) in s.char_indices() {
        if ch == '"' {
            in_str = !in_str;
            continue;
        }
        if in_str {
            continue;
        }
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                out.push(s[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    let last = s[start..].trim();
    if !last.is_empty() || !out.is_empty() {
        out.push(last);
    }
    out
}

fn find_equate(s: &str) -> Option<(&str, &str)> {
    let idx = find_top(s, '=')?;
    let (left, right) = s.split_at(idx);
    let left = left.trim();
    if is_ident(left) {
        Some((left, right[1..].trim()))
    } else {
        None
    }
}

fn parse_string_literal(item: &str) -> Option<Vec<u8>> {
    let t = item.trim();
    if !t.starts_with('"') || !t.ends_with('"') || t.len() < 2 {
        return None;
    }
    let inner = &t[1..t.len() - 1];
    let mut out = Vec::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push(b'\n'),
                Some('t') => out.push(b'\t'),
                Some('0') => out.push(0),
                Some('\\') => out.push(b'\\'),
                Some('"') => out.push(b'"'),
                Some(other) => out.extend(other.to_string().as_bytes()),
                None => return None,
            }
        } else if c.is_ascii() {
            out.push(c as u8);
        } else {
            out.extend(c.to_string().as_bytes());
        }
    }
    Some(out)
}

// ---------------------------------------------------------------------------
// Expression evaluator
// ---------------------------------------------------------------------------

struct Parser<'a> {
    s: &'a [u8],
    pos: usize,
    syms: &'a HashMap<String, u32>,
}

impl<'a> Parser<'a> {
    fn ws(&mut self) {
        while self.pos < self.s.len() && (self.s[self.pos] as char).is_ascii_whitespace() {
            self.pos += 1;
        }
    }
    fn peek(&mut self) -> Option<u8> {
        self.ws();
        self.s.get(self.pos).copied()
    }
    fn expr(&mut self) -> Result<i64, String> {
        let mut v = self.term()?;
        loop {
            match self.peek() {
                Some(b'+') => {
                    self.pos += 1;
                    v += self.term()?;
                }
                Some(b'-') => {
                    self.pos += 1;
                    v -= self.term()?;
                }
                _ => return Ok(v),
            }
        }
    }
    fn term(&mut self) -> Result<i64, String> {
        let mut v = self.unary()?;
        loop {
            match self.peek() {
                Some(b'*') => {
                    self.pos += 1;
                    v *= self.unary()?;
                }
                Some(b'/') => {
                    self.pos += 1;
                    let r = self.unary()?;
                    if r == 0 {
                        return Err("division by zero".into());
                    }
                    v /= r;
                }
                _ => return Ok(v),
            }
        }
    }
    fn unary(&mut self) -> Result<i64, String> {
        match self.peek() {
            Some(b'-') => {
                self.pos += 1;
                Ok(-self.unary()?)
            }
            Some(b'+') => {
                self.pos += 1;
                self.unary()
            }
            _ => self.atom(),
        }
    }
    fn atom(&mut self) -> Result<i64, String> {
        let c = match self.peek() {
            Some(c) => c,
            None => return Err("incomplete expression".into()),
        };
        if c == b'(' {
            self.pos += 1;
            let v = self.expr()?;
            if self.peek() != Some(b')') {
                return Err("missing closing )".into());
            }
            self.pos += 1;
            return Ok(v);
        }
        if c == b'$' {
            self.pos += 1;
            let start = self.pos;
            while self.pos < self.s.len() && (self.s[self.pos] as char).is_ascii_hexdigit() {
                self.pos += 1;
            }
            if self.pos == start {
                return Err("missing hex digits after $".into());
            }
            let t = std::str::from_utf8(&self.s[start..self.pos]).unwrap();
            return i64::from_str_radix(t, 16).map_err(|_| "hex literal too long".into());
        }
        if c == b'%' {
            self.pos += 1;
            let start = self.pos;
            while self.pos < self.s.len() && (self.s[self.pos] == b'0' || self.s[self.pos] == b'1') {
                self.pos += 1;
            }
            if self.pos == start {
                return Err("missing binary digits after %".into());
            }
            let t = std::str::from_utf8(&self.s[start..self.pos]).unwrap();
            return i64::from_str_radix(t, 2).map_err(|_| "binary literal too long".into());
        }
        if c == b'\'' {
            self.pos += 1;
            let ch = if self.pos < self.s.len() && self.s[self.pos] == b'\\' {
                self.pos += 1;
                let e = *self.s.get(self.pos).ok_or("unterminated char literal")?;
                self.pos += 1;
                match e {
                    b'n' => b'\n',
                    b't' => b'\t',
                    b'0' => 0,
                    other => other,
                }
            } else {
                let v = *self.s.get(self.pos).ok_or("unterminated char literal")?;
                self.pos += 1;
                v
            };
            if self.s.get(self.pos) != Some(&b'\'') {
                return Err("char literal missing closing quote".into());
            }
            self.pos += 1;
            return Ok(ch as i64);
        }
        if c.is_ascii_digit() {
            // hex 0x.. or decimal
            if c == b'0' && matches!(self.s.get(self.pos + 1), Some(b'x') | Some(b'X')) {
                self.pos += 2;
                let start = self.pos;
                while self.pos < self.s.len() && (self.s[self.pos] as char).is_ascii_hexdigit() {
                    self.pos += 1;
                }
                let t = std::str::from_utf8(&self.s[start..self.pos]).unwrap();
                return i64::from_str_radix(t, 16).map_err(|_| "hex literal too long".into());
            }
            let start = self.pos;
            while self.pos < self.s.len() && self.s[self.pos].is_ascii_digit() {
                self.pos += 1;
            }
            let t = std::str::from_utf8(&self.s[start..self.pos]).unwrap();
            return t.parse::<i64>().map_err(|_| "number too large".into());
        }
        if c.is_ascii_alphabetic() || c == b'_' {
            let start = self.pos;
            while self.pos < self.s.len()
                && (self.s[self.pos].is_ascii_alphanumeric() || self.s[self.pos] == b'_')
            {
                self.pos += 1;
            }
            let t = std::str::from_utf8(&self.s[start..self.pos]).unwrap().to_ascii_uppercase();
            return match self.syms.get(&t) {
                Some(v) => Ok(*v as i64),
                None => Err(format!("undefined symbol {}", t)),
            };
        }
        Err(format!("unexpected character '{}'", c as char))
    }
}

pub fn eval_expr(s: &str, syms: &HashMap<String, u32>) -> Result<i64, String> {
    let mut p = Parser { s: s.as_bytes(), pos: 0, syms };
    let v = p.expr()?;
    p.ws();
    if p.pos != p.s.len() {
        return Err(format!("trailing junk in expression: {}", &s[p.pos..]));
    }
    Ok(v)
}

// ---------------------------------------------------------------------------
// Operand parsing
// ---------------------------------------------------------------------------

fn has_mode(mn: &Ins, mode: u8) -> bool {
    mn.modes.contains(&mode)
}

fn is_single_ident(s: &str) -> bool {
    is_ident(s.trim())
}

/// Should a plain operand prefer zero-page addressing? Yes when it is a
/// literal value <= $FF, or a constant (not a label) known to fit in a byte.
fn prefer_zp(base: &str, v: i64, zp_syms: &HashSet<String>) -> bool {
    if !(0..=0xFF).contains(&v) {
        return false;
    }
    if eval_expr(base, &HashMap::new()).is_ok() {
        return true;
    }
    is_single_ident(base) && zp_syms.contains(&base.trim().to_ascii_uppercase())
}

fn parse_operand(
    mn: &Ins,
    opnd: &str,
    syms: &HashMap<String, u32>,
    zp_syms: &HashSet<String>,
) -> Result<(u8, u16), String> {
    let t = opnd.trim();
    if t.is_empty() {
        if has_mode(mn, IMP) {
            return Ok((IMP, 0));
        }
        return Err(format!("{} needs an operand", mn.name));
    }

    // Accumulator form: `LSR A` is accepted for shift/rotate instructions
    if t.eq_ignore_ascii_case("A") && has_mode(mn, IMP) {
        return Ok((IMP, 0));
    }

    // Immediate
    if let Some(rest) = t.strip_prefix('#') {
        if !has_mode(mn, IMM) {
            return Err(format!("{} does not support immediate mode", mn.name));
        }
        let v = if let Some(rest) = rest.strip_prefix('<') {
            let v = eval_expr(rest, syms)?;
            v & 0xFF
        } else if let Some(rest) = rest.strip_prefix('>') {
            let v = eval_expr(rest, syms)?;
            (v >> 8) & 0xFF
        } else {
            eval_expr(rest, syms)?
        };
        if !(-128..=255).contains(&v) {
            return Err(format!("immediate {} out of 8-bit range (-128..255)", v));
        }
        return Ok((IMM, (v & 0xFF) as u16));
    }

    // Indirect forms: (expr),Y  or  (expr)
    if t.starts_with('(') {
        let mut depth = 0i32;
        let mut close = None;
        for (i, ch) in t.char_indices() {
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        close = Some(i);
                        break;
                    }
                }
                _ => {}
            }
        }
        if let Some(ci) = close {
            let inner = &t[1..ci];
            let after = t[ci + 1..].trim();
            if after.is_empty() {
                if has_mode(mn, IND) {
                    let v = eval_expr(inner, syms)?;
                    return Ok((IND, (v & 0xFFFF) as u16));
                }
                return Err(format!("{} does not support (nnnn) indirect mode", mn.name));
            }
            if after == ",Y" || after == ",y" {
                if has_mode(mn, INDY) {
                    let v = eval_expr(inner, syms)?;
                    if !(0..=255).contains(&v) {
                        return Err(format!("($nn),Y pointer must be in zero page ($00-$FF), got ${:X}", v));
                    }
                    return Ok((INDY, v as u16));
                }
                return Err(format!("{} does not support ($nn),Y mode", mn.name));
            }
            // otherwise: fall through and let the expression parser deal with it
        }
    }

    // Indexed: expr,X / expr,Y
    if let Some(ci) = find_top(t, ',') {
        let (base, idx) = t.split_at(ci);
        let idx = idx[1..].trim();
        let (zmode, amode) = match idx.to_ascii_uppercase().as_str() {
            "X" => (ZPX, ABSX),
            "Y" => (ZPY, ABSY),
            _ => return Err(format!("bad index register ',{}' (use ,X or ,Y)", idx)),
        };
        let (force, base) = split_force(base.trim());
        let v = eval_expr(base, syms)?;
        let want_zp = match force {
            Some(true) => true,
            Some(false) => false,
            None => prefer_zp(base, v, zp_syms),
        };
        let (mode, ok) = pick_mode(mn, want_zp, zmode, amode);
        if !ok {
            return Err(format!(
                "{} does not support {} mode",
                mn.name,
                crate::cpu::mode_hint(if want_zp { zmode } else { amode })
            ));
        }
        check_addr(v)?;
        return Ok((mode, (v & 0xFFFF) as u16));
    }

    // Plain address / immediate-like value / branch target
    let (force, base) = split_force(t);
    let v = eval_expr(base, syms)?;
    if has_mode(mn, IMP) && !has_mode(mn, ABS) && !has_mode(mn, ZP) {
        return Err(format!("{} takes no operand", mn.name));
    }
    let want_zp = match force {
        Some(true) => true,
        Some(false) => false,
        None => prefer_zp(base, v, zp_syms),
    };
    let (mode, ok) = pick_mode(mn, want_zp, ZP, ABS);
    if !ok {
        return Err(format!(
            "{} does not support {} mode",
            mn.name,
            crate::cpu::mode_hint(if want_zp { ZP } else { ABS })
        ));
    }
    check_addr(v)?;
    Ok((mode, (v & 0xFFFF) as u16))
}

fn split_force(s: &str) -> (Option<bool>, &str) {
    if let Some(rest) = s.strip_prefix('<') {
        (Some(true), rest.trim())
    } else if let Some(rest) = s.strip_prefix('>') {
        (Some(false), rest.trim())
    } else {
        (None, s)
    }
}

fn pick_mode(mn: &Ins, want_zp: bool, zmode: u8, amode: u8) -> (u8, bool) {
    let first = if want_zp { zmode } else { amode };
    if has_mode(mn, first) {
        return (first, true);
    }
    let second = if want_zp { amode } else { zmode };
    if has_mode(mn, second) {
        // e.g. `LDA $0010` written as literal 16 > 255 handled above; a symbol
        // that happens to be <= 255 still assembles as absolute — fine.
        return (second, true);
    }
    (first, false)
}

fn check_addr(v: i64) -> Result<(), String> {
    if !(-32768..=65535).contains(&v) {
        return Err(format!("address {} out of 16-bit range", v));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Two-pass assembly
// ---------------------------------------------------------------------------

pub fn assemble(src: &str) -> AsmOutput {
    let lines: Vec<&str> = src.lines().collect();
    let mut errors: Vec<AsmError> = Vec::new();
    let mut syms: HashMap<String, u32> = HashMap::new();
    let mut orig_names: HashMap<String, String> = HashMap::new();
    for (k, v) in predefined() {
        syms.insert(k.to_string(), v);
    }
    let mut user_syms: HashSet<String> = HashSet::new();
    let mut zp_syms: HashSet<String> = HashSet::new();
    for (k, v) in predefined() {
        if v <= 0xFF {
            zp_syms.insert(k.to_string());
        }
    }
    let mut line_addrs: Vec<Option<u16>> = vec![None; lines.len()];

    // ---------------- pass 1: addresses & labels ----------------
    let mut pc: u32 = ENTRY as u32;
    for (idx, raw) in lines.iter().enumerate() {
        let lineno = idx + 1;
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        let (label, rest) = split_label(line);
        if let Some(l) = label {
            let up = l.to_ascii_uppercase();
            if user_syms.contains(&up) {
                errors.push(AsmError { line: lineno, msg: format!("duplicate label: {}", l) });
            }
            user_syms.insert(up.clone());
            orig_names.insert(up.clone(), l.to_string());
            zp_syms.remove(&up);
            syms.insert(up, pc & 0xFFFF);
            line_addrs[idx] = Some(pc as u16);
        }
        if rest.is_empty() {
            continue;
        }
        if line_addrs[idx].is_none() {
            line_addrs[idx] = Some(pc as u16);
        }
        if let Some((name, expr)) = find_equate(rest) {
            match eval_expr(expr, &syms) {
                Ok(v) => {
                    let up = name.to_ascii_uppercase();
                    user_syms.insert(up.clone());
                    orig_names.insert(up.clone(), name.to_string());
                    if (0..=0xFF).contains(&v) {
                        zp_syms.insert(up.clone());
                    } else {
                        zp_syms.remove(&up);
                    }
                    syms.insert(up, (v & 0xFFFF) as u32);
                }
                Err(e) => errors.push(AsmError { line: lineno, msg: e }),
            }
            continue;
        }
        if let Some(d) = rest.strip_prefix('.') {
            let mut it = d.splitn(2, |c: char| c.is_ascii_whitespace());
            let name = it.next().unwrap_or("").to_ascii_lowercase();
            let arg = it.next().unwrap_or("").trim();
            match name.as_str() {
                "org" => match eval_expr(arg, &syms) {
                    Ok(v) if (0..=0xFFFF).contains(&v) => pc = v as u32,
                    Ok(v) => errors.push(AsmError { line: lineno, msg: format!(".org ${:X} out of range", v) }),
                    Err(e) => errors.push(AsmError { line: lineno, msg: e }),
                },
                "byte" => {
                    let items = split_items(arg);
                    if items.is_empty() {
                        errors.push(AsmError { line: lineno, msg: ".byte needs at least one value".into() });
                    } else {
                        let mut n = 0usize;
                        for item in &items {
                            if let Some(bytes) = parse_string_literal(item) {
                                n += bytes.len();
                            } else {
                                n += 1;
                            }
                        }
                        pc += n as u32;
                    }
                }
                "word" => {
                    let items = split_items(arg);
                    if items.is_empty() {
                        errors.push(AsmError { line: lineno, msg: ".word needs at least one value".into() });
                    } else {
                        pc += 2 * items.len() as u32;
                    }
                }
                "res" => match eval_expr(arg, &syms) {
                    Ok(v) if (0..=0xFFFF).contains(&v) => pc += v as u32,
                    Ok(_) => errors.push(AsmError { line: lineno, msg: ".res size out of range".into() }),
                    Err(e) => errors.push(AsmError { line: lineno, msg: e }),
                },
                _ => errors.push(AsmError { line: lineno, msg: format!("unknown directive .{}", name) }),
            }
            continue;
        }
        let name = rest.split_whitespace().next().unwrap_or("");
        if find_ins(name).is_none() {
            errors.push(AsmError { line: lineno, msg: format!("unknown instruction: {}", name) });
            pc += 4;
        } else {
            pc += 4;
        }
    }

    if !errors.is_empty() {
        return AsmOutput {
            segs: Vec::new(),
            symbols: Vec::new(),
            errors,
            entry: ENTRY,
            bytes: 0,
            line_addrs,
        };
    }

    // ---------------- pass 2: emit bytes ----------------
    let mut pc: u32 = ENTRY as u32;
    let mut segs: Vec<(u16, Vec<u8>)> = Vec::new();
    let mut cur: Vec<u8> = Vec::new();
    let mut cur_start: u32 = ENTRY as u32;
    let mut entry: Option<u16> = None;
    let mut bytes_total = 0usize;

    for (idx, raw) in lines.iter().enumerate() {
        let lineno = idx + 1;
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        let (_label, rest) = split_label(line);
        if rest.is_empty() || find_equate(rest).is_some() {
            continue;
        }
        if let Some(d) = rest.strip_prefix('.') {
            let mut it = d.splitn(2, |c: char| c.is_ascii_whitespace());
            let name = it.next().unwrap_or("").to_ascii_lowercase();
            let arg = it.next().unwrap_or("").trim();
            match name.as_str() {
                "org" => {
                    if let Ok(v) = eval_expr(arg, &syms) {
                        if !cur.is_empty() {
                            segs.push((cur_start as u16, std::mem::take(&mut cur)));
                        }
                        pc = v as u32;
                        cur_start = pc;
                    }
                }
                "byte" => {
                    for item in split_items(arg) {
                        if let Some(bytes) = parse_string_literal(item) {
                            bytes_total += bytes.len();
                            cur.extend_from_slice(&bytes);
                            pc += bytes.len() as u32;
                        } else {
                            match eval_expr(item, &syms) {
                                Ok(v) => {
                                    cur.push((v & 0xFF) as u8);
                                    pc += 1;
                                    bytes_total += 1;
                                }
                                Err(e) => errors.push(AsmError { line: lineno, msg: e }),
                            }
                        }
                    }
                }
                "word" => {
                    for item in split_items(arg) {
                        match eval_expr(item, &syms) {
                            Ok(v) => {
                                cur.push((v & 0xFF) as u8);
                                cur.push(((v >> 8) & 0xFF) as u8);
                                pc += 2;
                                bytes_total += 2;
                            }
                            Err(e) => errors.push(AsmError { line: lineno, msg: e }),
                        }
                    }
                }
                "res" => {
                    if let Ok(v) = eval_expr(arg, &syms) {
                        let n = v as usize;
                        cur.resize(cur.len() + n, 0);
                        pc += n as u32;
                        bytes_total += n;
                    }
                }
                _ => {}
            }
            continue;
        }
        let mut it = rest.splitn(2, |c: char| c.is_ascii_whitespace());
        let name = it.next().unwrap_or("");
        let opnd = it.next().unwrap_or("").trim();
        let mn = match find_ins(name) {
            Some(m) => m,
            None => continue,
        };
        if entry.is_none() {
            entry = Some(pc as u16);
        }
        match parse_operand(mn, opnd, &syms, &zp_syms) {
            Ok((mode, val)) => {
                cur.push(mn.op);
                cur.push(mode);
                cur.push((val & 0xFF) as u8);
                cur.push((val >> 8) as u8);
                pc += 4;
                bytes_total += 4;
            }
            Err(e) => errors.push(AsmError { line: lineno, msg: e }),
        }
    }
    if !cur.is_empty() {
        segs.push((cur_start as u16, cur));
    }

    let mut symbols: Vec<(String, u32)> = user_syms
        .iter()
        .map(|up| (orig_names.get(up).cloned().unwrap_or_else(|| up.clone()), syms[up]))
        .collect();
    symbols.sort_by(|a, b| a.0.to_ascii_uppercase().cmp(&b.0.to_ascii_uppercase()));

    AsmOutput {
        segs: if errors.is_empty() { segs } else { Vec::new() },
        symbols,
        errors,
        entry: entry.unwrap_or(ENTRY),
        bytes: bytes_total,
        line_addrs,
    }
}
