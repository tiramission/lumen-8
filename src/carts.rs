//! Built-in cartridges. Each one is a real LUMEN-8 assembly program that is
//! assembled by the in-browser assembler, exactly like user code.

pub struct CartDef {
    pub title: &'static str,
    pub tagline: &'static str,
    pub blurb: &'static str,
    pub source: &'static str,
}

pub static CARTS: &[CartDef] = &[
    CartDef {
        title: "HELLO",
        tagline: "BOUNCE - COLOR - BEEP",
        blurb: "STARTER CART: READ THE COMMENTS, THEN CHANGE SOMETHING",
        source: include_str!("../carts/hello.asm"),
    },
    CartDef {
        title: "SNAKE",
        tagline: "EAT - GROW - DO NOT BITE YOURSELF",
        blurb: "ARROWS TURN - TOROIDAL SCREEN - SPEED RISES WITH LENGTH",
        source: include_str!("../carts/snake.asm"),
    },
    CartDef {
        title: "BREAKOUT",
        tagline: "PADDLE - BALL - FORTY BRICKS",
        blurb: "MOUSE OR LEFT/RIGHT MOVES THE PADDLE - CLEAR THE WALL",
        source: include_str!("../carts/breakout.asm"),
    },
    CartDef {
        title: "PLASMA",
        tagline: "TWO SINE TABLES ON THE FRAMEBUFFER",
        blurb: "PURE MATH, 64X64 QUADS, ZERO SPRITES - A DEMOSCENE CLASSIC",
        source: include_str!("../carts/plasma.asm"),
    },
    CartDef {
        title: "PAINT",
        tagline: "MOUSE PAINT - SIXTEEN COLOURS",
        blurb: "CLICK-DRAG TO DRAW - A/B OR LEFT/RIGHT CYCLES COLOUR - ENTER CLEARS",
        source: include_str!("../carts/paint.asm"),
    },
    CartDef {
        title: "LIFE",
        tagline: "CONWAY'S GAME OF LIFE - 64X64",
        blurb: "TOROIDAL CELLULAR AUTOMATON - PRESS A TO RESEED",
        source: include_str!("../carts/life.asm"),
    },
];
