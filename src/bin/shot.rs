//! Native inspection tool: assembles & runs every cartridge, renders the IDE
//! natively and writes PNG screenshots (no external crates needed).
//!
//!   cargo run --bin shot -- test
//!   cargo run --bin shot -- carts [frames]
//!   cargo run --bin shot -- ide <boot|main|carts|help> <out.png>

use std::fs;
use std::path::Path;

use lumen8::app::App;
use lumen8::asm::assemble;
use lumen8::carts::CARTS;
use lumen8::cpu::Cpu;
use lumen8::gfx::{PAL, H, W};

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { 0xEDB8_8320 ^ (crc >> 1) } else { crc >> 1 };
        }
    }
    crc ^ 0xFFFF_FFFF
}

fn adler32(data: &[u8]) -> u32 {
    let mut a = 1u32;
    let mut b = 0u32;
    for &x in data {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn chunk(out: &mut Vec<u8>, typ: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(typ);
    out.extend_from_slice(data);
    let mut c = Vec::with_capacity(4 + data.len());
    c.extend_from_slice(typ);
    c.extend_from_slice(data);
    out.extend_from_slice(&crc32(&c).to_be_bytes());
}

fn write_png(path: &str, w: u32, h: u32, rgb: &[u8]) {
    if let Some(parent) = Path::new(path).parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut raw = Vec::with_capacity((w as usize * 3 + 1) * h as usize);
    for y in 0..h as usize {
        raw.push(0);
        raw.extend_from_slice(&rgb[y * w as usize * 3..(y + 1) * w as usize * 3]);
    }
    let mut z: Vec<u8> = vec![0x78, 0x01];
    let mut i = 0;
    while i < raw.len() {
        let n = (raw.len() - i).min(65535);
        let last: u8 = if i + n >= raw.len() { 1 } else { 0 };
        z.push(last);
        z.extend_from_slice(&(n as u16).to_le_bytes());
        z.extend_from_slice(&(!(n as u16)).to_le_bytes());
        z.extend_from_slice(&raw[i..i + n]);
        i += n;
    }
    z.extend_from_slice(&adler32(&raw).to_be_bytes());
    let mut out = Vec::new();
    out.extend_from_slice(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    fs::write(path, &out).expect("write png");
    println!("wrote {} ({}x{})", path, w, h);
}

fn fb_to_rgb(px: &[u32]) -> Vec<u8> {
    let mut rgb = Vec::with_capacity(px.len() * 3);
    for &p in px {
        rgb.push(((p >> 16) & 0xFF) as u8);
        rgb.push(((p >> 8) & 0xFF) as u8);
        rgb.push((p & 0xFF) as u8);
    }
    rgb
}

fn vram_png(vram: &[u8], scale: usize, path: &str) {
    let s = 128 * scale;
    let mut rgb = Vec::with_capacity(s * s * 3);
    for y in 0..s {
        for x in 0..s {
            let c = PAL[(vram[(y / scale) * 128 + (x / scale)] & 15) as usize];
            rgb.push(((c >> 16) & 0xFF) as u8);
            rgb.push(((c >> 8) & 0xFF) as u8);
            rgb.push((c & 0xFF) as u8);
        }
    }
    write_png(path, s as u32, s as u32, &rgb);
}

fn cmd_carts(frames: u32) {
    for cart in CARTS {
        let out = assemble(cart.source);
        if !out.errors.is_empty() {
            println!("[{}] ASSEMBLY ERRORS ({}):", cart.title, out.errors.len());
            for e in &out.errors {
                println!("   line {}: {}", e.line, e.msg);
            }
            continue;
        }
        let mut cpu = Cpu::new();
        cpu.load(&out.segs, out.entry);
        let mut max_steps = 0u32;
        let mut sum_steps = 0u64;
        for _ in 0..frames {
            let s = cpu.run_frame();
            max_steps = max_steps.max(s);
            sum_steps += s as u64;
            if cpu.halted || cpu.fault.is_some() {
                break;
            }
        }
        // checksum of the final VRAM to see if something was drawn
        let lit = cpu.vram().iter().filter(|b| **b != 0).count();
        println!(
            "[{}] ok: {} bytes, {} symbols, entry ${:04X}, lines {} | avg {:.0} steps/frame, max {}, lit px {} | halted {} fault {:?}",
            cart.title,
            out.bytes,
            out.symbols.len(),
            out.entry,
            cart.source.lines().count(),
            sum_steps as f64 / frames as f64,
            max_steps,
            lit,
            cpu.halted,
            cpu.fault
        );
        vram_png(cpu.vram(), 3, &format!("out/carts/{}.png", cart.title));
    }
}

fn cmd_ide(scene: &str, out_path: &str) {
    let mut app = App::new();
    let mut t = 0.0f64;
    if scene == "boot" {
        for _ in 0..58 {
            t += 16.7;
            app.tick(t);
            app.render();
        }
    } else {
        for _ in 0..140 {
            t += 16.7;
            app.tick(t);
            app.render();
        }
        match scene {
            "main" => {}
            "carts" => {
                app.open_carts();
                app.render();
            }
            "help" => {
                app.open_help();
                app.render();
            }
            "help2" => {
                app.open_help();
                app.help_scroll = 900;
                app.render();
            }
            _ => {}
        }
    }
    let rgb = fb_to_rgb(&app.gfx.px);
    write_png(out_path, W as u32, H as u32, &rgb);
    println!(
        "boot_done={} run={:?} status={:?} steps={} err_lines={:?}",
        app.boot_done,
        app.run as u8,
        app.status.1,
        app.cpu.steps,
        app.err_lines
    );
}

fn expect_asm_error(src: &str, needle: &str) {
    let out = assemble(src);
    assert!(!out.errors.is_empty(), "expected an error for: {src}");
    let joined: String = out.errors.iter().map(|e| e.msg.clone()).collect::<Vec<_>>().join(" | ");
    assert!(
        joined.to_ascii_lowercase().contains(&needle.to_ascii_lowercase()),
        "error for `{src}` was `{joined}`, wanted `{needle}`"
    );
}

fn cmd_test() {
    // --- assembler smoke tests ---
    let out = assemble("start: LDA #$10\n STA $20\n JMP start\n");
    assert!(out.errors.is_empty(), "basic program failed: {:?}", out.errors.iter().map(|e| &e.msg).collect::<Vec<_>>());
    assert_eq!(out.bytes, 12);
    assert_eq!(out.entry, 0x0200);

    let out = assemble("ptr = $20\nLDA #1\nLDA ptr\nLDA ptr,X\nLDA $1234\nLDA $1234,Y\nLDA (ptr),Y\nJMP (ptr)\n");
    assert!(out.errors.is_empty(), "{:?}", out.errors.iter().map(|e| &e.msg).collect::<Vec<_>>());
    let bytes = &out.segs[0].1;
    // second instruction: LDA zp
    assert_eq!(&bytes[4..8], &[0x01, 2, 0x20, 0x00]);
    // third: LDA zp,X
    assert_eq!(&bytes[8..12], &[0x01, 3, 0x20, 0x00]);
    // fourth: LDA abs
    assert_eq!(&bytes[12..16], &[0x01, 5, 0x34, 0x12]);
    // fifth: LDA abs,Y
    assert_eq!(&bytes[16..20], &[0x01, 7, 0x34, 0x12]);
    // sixth: LDA (zp),Y
    assert_eq!(&bytes[20..24], &[0x01, 8, 0x20, 0x00]);
    // seventh: JMP (abs)
    assert_eq!(&bytes[24..28], &[0x24, 9, 0x20, 0x00]);

    expect_asm_error("FOO #1", "unknown instruction");
    expect_asm_error("LDA", "needs");
    expect_asm_error("LDA #$1FF", "8-bit");
    expect_asm_error("JMP", "needs");
    expect_asm_error("HLT #1", "does not support");
    expect_asm_error("LDA #NOPE", "undefined");
    expect_asm_error("start: NOP\nstart: NOP", "duplicate");

    // forward references and data directives
    let out = assemble("  JMP main\nMSG: .byte \"HI\", 0, '!'\nTAB: .word main, MSG\n  .org $0300\nmain: HLT\n");
    assert!(out.errors.is_empty(), "{:?}", out.errors.iter().map(|e| &e.msg).collect::<Vec<_>>());
    assert_eq!(out.segs.len(), 2);

    // --- cpu semantics ---
    let out = assemble(
        "  LDA #200\n  ADD #100\n  STA $10\n  LDA #5\n  SUB #7\n  STA $11\n  LDA #3\n  STA $12\n  LDA #4\n  LDX #5\n  MUL\n  STA $13\n  HLT\n",
    );
    assert!(out.errors.is_empty());
    let mut cpu = Cpu::new();
    cpu.load(&out.segs, out.entry);
    while !cpu.halted {
        cpu.step();
    }
    assert_eq!(cpu.mem[0x10], 44);
    assert_eq!(cpu.mem[0x11], 254);
    assert_eq!(cpu.mem[0x13], 20);

    // stack + jsr/rts + indirect
    let out = assemble(
        "  LDA #$34\n  PHA\n  LDA #$12\n  PHA\n  JSR sub\n  HLT\nsub:\n  PLA\n  STA $20\n  PLA\n  STA $21\n  PLA\n  STA $10\n  PLA\n  STA $11\n  LDA $21\n  PHA\n  LDA $20\n  PHA\n  RTS\n",
    );
    assert!(out.errors.is_empty());
    let mut cpu = Cpu::new();
    cpu.load(&out.segs, out.entry);
    while !cpu.halted && cpu.fault.is_none() {
        cpu.step();
    }
    assert_eq!(cpu.mem[0x10], 0x12);
    assert_eq!(cpu.mem[0x11], 0x34);

    // --- every cartridge assembles cleanly and runs without faults ---
    for cart in CARTS {
        let out = assemble(cart.source);
        if !out.errors.is_empty() {
            for e in &out.errors {
                eprintln!("[{}] line {}: {}", cart.title, e.line, e.msg);
            }
            panic!("cartridge {} failed to assemble", cart.title);
        }
        let mut cpu = Cpu::new();
        cpu.load(&out.segs, out.entry);
        for f in 0..600 {
            cpu.run_frame();
            if cpu.fault.is_some() {
                panic!("cartridge {} faulted at frame {}: {:?}", cart.title, f, cpu.fault);
            }
            if cpu.halted {
                break;
            }
        }
        assert!(cpu.vram().iter().any(|b| *b != 0), "cartridge {} drew nothing", cart.title);
        println!("cart {} ok ({} bytes)", cart.title, out.bytes);
    }

    // --- editor behaviour ---
    let ed = lumen8::app::Editor::from_str("  LDA #1\n  STA $10\n");
    let mut ed = ed;
    ed.cy = 0;
    ed.cx = 8;
    ed.insert_char('X');
    assert_eq!(ed.lines[0].iter().collect::<String>(), "  LDA #1X");
    ed.backspace();
    assert_eq!(ed.lines[0].iter().collect::<String>(), "  LDA #1");
    ed.insert_newline();
    assert_eq!(ed.lines.len(), 3);
    assert_eq!(ed.cx, 2);
    assert!(ed.undo());
    assert_eq!(ed.lines.len(), 2);

    println!("ALL TESTS PASSED");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).map(|s| s.as_str()).unwrap_or("test");
    match cmd {
        "carts" => cmd_carts(args.get(2).and_then(|s| s.parse().ok()).unwrap_or(90)),
        "ide" => {
            let scene = args.get(2).map(|s| s.as_str()).unwrap_or("main");
            let out = args.get(3).map(|s| s.as_str()).unwrap_or("out/ide.png");
            cmd_ide(scene, out);
        }
        "test" => cmd_test(),
        other => eprintln!("unknown command: {other}"),
    }
}
