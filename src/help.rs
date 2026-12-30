//! Field manual: the text shown in the Help overlay. Built at startup,
//! including the instruction-set table generated from the live ISA table.

use crate::cpu::{mode_hint, ISA};

pub struct HelpLine {
    pub style: u8, // 0 text, 1 heading, 2 teal, 3 muted, 4 blue, 5 dim
    pub text: String,
    pub gap: i32,
}

pub fn build() -> Vec<HelpLine> {
    let mut v: Vec<HelpLine> = Vec::new();

    let heading = |v: &mut Vec<HelpLine>, s: &str| {
        v.push(HelpLine { style: 1, text: s.to_string(), gap: 19 });
        v.push(HelpLine { style: 0, text: String::new(), gap: 3 });
    };
    let text = |v: &mut Vec<HelpLine>, s: &str| v.push(HelpLine { style: 0, text: s.to_string(), gap: 15 });
    let dim = |v: &mut Vec<HelpLine>, s: &str| v.push(HelpLine { style: 3, text: s.to_string(), gap: 15 });
    let teal = |v: &mut Vec<HelpLine>, s: &str| v.push(HelpLine { style: 2, text: s.to_string(), gap: 15 });
    let blue = |v: &mut Vec<HelpLine>, s: &str| v.push(HelpLine { style: 4, text: s.to_string(), gap: 15 });

    blue(&mut v, "LUMEN-8 FIELD MANUAL");
    v.push(HelpLine { style: 5, text: "A FANTASY 8-BIT CONSOLE THAT LIVES ENTIRELY IN ONE".into(), gap: 15 });
    v.push(HelpLine { style: 5, text: "WEBASSEMBLY MODULE. THIS SCREEN IS A 768X480 SOFTWARE".into(), gap: 15 });
    v.push(HelpLine { style: 5, text: "FRAMEBUFFER DRAWN BY RUST, PIXEL BY PIXEL - INCLUDING".into(), gap: 15 });
    v.push(HelpLine { style: 5, text: "THIS MANUAL. NO FRAMEWORK, NO DOM, ONE CANVAS.".into(), gap: 15 });
    v.push(HelpLine { style: 0, text: String::new(), gap: 6 });

    heading(&mut v, "1. CONTROLS");
    text(&mut v, "  F5  ASSEMBLE + RUN        F8  STOP CPU");
    text(&mut v, "  F1  THIS MANUAL           F2  CARTRIDGE SHELF");
    text(&mut v, "  CTRL+Z UNDO   CTRL+A ALL   CTRL+C COPY   CTRL+V PASTE");
    text(&mut v, "  SHIFT+ARROWS SELECT       MOUSE CLICK / DRAG IN THE EDITOR");
    text(&mut v, "  WHEEL SCROLLS THE EDITOR AND THIS MANUAL");
    text(&mut v, "  GAME KEYS: ARROWS = D-PAD, Z OR SPACE = A, X = B, ENTER, SHIFT");
    text(&mut v, "  TOUCH DEVICES: KB BUTTON OPENS THE SOFT KEYBOARD, RUN/STOP/");
    text(&mut v, "  CARTS/HELP/SND BUTTONS SIT BELOW THE SCREEN, THE GAMEPAD");
    text(&mut v, "  APPEARS WHILE A CARTRIDGE RUNS, PINCH TO ZOOM AND PAN");

    heading(&mut v, "2. MEMORY MAP (64 KB)");
    text(&mut v, "  $0000-$00FF  ZERO PAGE: VARIABLES AND INDIRECT POINTERS");
    text(&mut v, "  $0100-$01FF  STACK (SP STARTS AT $FF, GROWS DOWN)");
    text(&mut v, "  $0200-$7FFF  PROGRAM AND DATA (YOUR CARTRIDGE LIVES HERE)");
    teal(&mut v, "  $8000-$BFFF  VRAM: 128X128 PIXELS, 1 BYTE PER PIXEL (0-15)");
    teal(&mut v, "               PIXEL (X,Y) = $8000 + Y*128 + X");
    text(&mut v, "  $C000-$EFFF  GENERAL RAM (12 KB)");
    text(&mut v, "  $F000-$F014  I/O REGISTERS (SEE BELOW)");

    heading(&mut v, "3. I/O REGISTERS");
    text(&mut v, "  $F000 RAND     READ A RANDOM BYTE");
    text(&mut v, "  $F001 FRAME    FRAME COUNTER LOW BYTE (60 HZ)");
    text(&mut v, "  $F002 FRAME+1  FRAME COUNTER HIGH BYTE");
    text(&mut v, "  $F003 KEYS     KEYS CURRENTLY HELD");
    text(&mut v, "  $F004 KEYP     KEYS PRESSED THIS FRAME (USE FOR TRIGGERS)");
    text(&mut v, "  $F005 MX       MOUSE X IN SCREEN SPACE (0-127)");
    text(&mut v, "  $F006 MY       MOUSE Y IN SCREEN SPACE (0-127)");
    text(&mut v, "  $F007 MB       MOUSE BUTTONS (BIT0 = LEFT HELD)");
    text(&mut v, "  $F008 MP       MOUSE CLICKED THIS FRAME");
    text(&mut v, "  $F010 SF0/SF1  SOUND FREQUENCY IN HZ (16 BIT LO/HIGH)");
    text(&mut v, "  $F012 SDUR     SOUND LENGTH IN FRAMES (1 = 16.6 MS)");
    text(&mut v, "  $F013 SWAVE    WAVE 0=SQUARE 1=SAW 2=TRIANGLE 3=NOISE");
    text(&mut v, "                 WRITING SWAVE TRIGGERS THE SOUND");
    text(&mut v, "  $F014 SVOL     VOLUME 0-15 (RESET VALUE 8)");

    heading(&mut v, "4. KEY BITS (KEYS / KEYP)");
    text(&mut v, "  $01 LEFT    $02 RIGHT   $04 UP      $08 DOWN");
    text(&mut v, "  $10 A       $20 B       $40 ENTER   $80 SHIFT");
    text(&mut v, "  PREDEFINED: K_LEFT K_RIGHT K_UP K_DOWN K_A K_B K_ENTER");
    text(&mut v, "  K_SHIFT.  Z, SPACE = A;  X = B;  ARROWS = D-PAD.");
    text(&mut v, "  KEYP RESETS EVERY FRAME; KEYS STAYS WHILE HELD.");

    heading(&mut v, "5. ASSEMBLER SYNTAX");
    text(&mut v, "  LABEL:             DEFINE A LABEL AT THE CURRENT ADDRESS");
    text(&mut v, "  NAME = EXPR        DEFINE A CONSTANT (USE BEFORE IT IS NEEDED)");
    text(&mut v, "  .ORG ADDR          SET CURRENT ADDRESS (DEFAULT $0200)");
    text(&mut v, "  .BYTE 1,$02,\"HI\"   EMIT BYTES AND ASCII STRINGS");
    text(&mut v, "  .WORD LABEL,...    EMIT 16-BIT LITTLE-ENDIAN WORDS");
    text(&mut v, "  .RES 64            RESERVE N ZERO BYTES");
    text(&mut v, "  NUMBERS: 123  $7F  %1010  'A'    OPERATORS: + - * / ( )");
    text(&mut v, "  MODES:  #NN IMMEDIATE      $NN ZERO PAGE     $NNNN ABSOLUTE");
    text(&mut v, "          $NN,X  $NNNN,Y INDEXED           ($NN),Y INDIRECT INDEXED");
    text(&mut v, "          (ADDR) INDIRECT (JMP ONLY)");
    text(&mut v, "  A LITERAL <= $FF PICKS ZERO PAGE; A LABEL PICKS ABSOLUTE.");
    text(&mut v, "  FORCE WITH <EXPR (ZERO PAGE) OR >EXPR (ABSOLUTE).");
    text(&mut v, "  PREDEFINED: VRAM RAM IO RAND FRAME KEYS KEYP MX MY MB MP");
    text(&mut v, "              SF0 SF1 SDUR SWAVE SVOL AND THE K_* KEY BITS");
    text(&mut v, "  COMMENTS START WITH ; AND RUN TO THE END OF THE LINE");

    heading(&mut v, "6. INSTRUCTION SET");
    for ins in ISA {
        let modes: Vec<&str> = ins
            .modes
            .iter()
            .map(|m| mode_hint(*m))
            .filter(|s| !s.is_empty())
            .collect();
        let line = format!("  {:<4} {:<30} {}", ins.name, modes.join(" "), ins.doc);
        text(&mut v, &line);
    }
    dim(&mut v, "  FLAGS: Z = RESULT IS ZERO, N = BIT 7 SET, C = CARRY / NO BORROW");
    dim(&mut v, "  ADD AND SUB SET C; CMP SETS C WHEN A >= V. BRANCHES TAKE A FULL");
    dim(&mut v, "  16-BIT TARGET ADDRESS - NO PAGE LIMIT LIKE OLD 8-BIT CPUS.");
    dim(&mut v, "  SHIFT INSTRUCTIONS ACCEPT NO OPERAND TO WORK ON A, OR AN ADDRESS.");

    heading(&mut v, "7. TIPS");
    text(&mut v, "  - EVERY INSTRUCTION IS 4 BYTES: [OP] [MODE] [LO] [HI].");
    text(&mut v, "  - A CARTRIDGE GETS 900,000 INSTRUCTIONS PER FRAME, THEN YIELDS.");
    text(&mut v, "  - RUN WORKS ON A COPY: EDIT THE SOURCE AND PRESS F5 AGAIN.");
    text(&mut v, "  - SHELF THUMBNAILS ARE RENDERED BY ACTUALLY RUNNING EACH CART.");
    text(&mut v, "  - THE WHOLE SITE IS ONE HTML FILE + ONE WASM MODULE + SMALL GLUE.");
    dim(&mut v, "  - LUMEN-8 | MIT LICENSE | GITHUB.COM/TIRAMISSION/LUMEN-8");

    v
}
