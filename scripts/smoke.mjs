// Node smoke test for web/lumen8.wasm — instantiates the module with stubbed
// host imports, runs a few frames and checks the exported API + framebuffer.
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const bytes = readFileSync(join(root, 'web', 'lumen8.wasm'));

let sounds = 0, copied = 0;
const imports = {
  env: {
    host_sound(freq, dur, wave, vol) { sounds++; },
    host_copy(ptr, len) { copied++; },
  },
};

const { instance } = await WebAssembly.instantiate(bytes, imports);
const ex = instance.exports;
const need = ['memory', 'l8_fb', 'l8_frame', 'l8_mouse_move', 'l8_mouse_down', 'l8_mouse_up',
  'l8_wheel', 'l8_key', 'l8_char', 'l8_scratch', 'l8_paste', 'l8_cmd', 'l8_running'];
for (const n of need) if (!(n in ex)) throw new Error('missing export ' + n);

let t = 0;
const tick = (n = 1) => { for (let i = 0; i < n; i++) { t += 16.7; ex.l8_frame(t); } };

tick(130); // past the boot animation, HELLO cartridge auto-loads and runs

// touch toolbar path: STOP, RUN, SND, shelf, manual — then close the modal
if (ex.l8_running() !== 1) throw new Error('HELLO should be running after boot');
ex.l8_cmd(2); tick(2);
if (ex.l8_running() !== 0) throw new Error('l8_cmd(2) should stop the CPU');
ex.l8_cmd(1); tick(2);
if (ex.l8_running() !== 1) throw new Error('l8_cmd(1) should assemble + run');
ex.l8_cmd(5); tick(1);
ex.l8_cmd(4); tick(2); ex.l8_cmd(4); tick(2); // manual open/close
ex.l8_cmd(3); tick(2); ex.l8_cmd(3); tick(2); // shelf open/close

const fbPtr = ex.l8_fb();
const px = new Uint32Array(ex.memory.buffer, fbPtr, 768 * 480);
let nonBlack = 0;
for (let i = 0; i < px.length; i++) if (px[i] !== 0) nonBlack++;
if (nonBlack < 1000) throw new Error('framebuffer looks empty: ' + nonBlack);

// press F2 (14) to open the cartridge shelf, then Enter (5) to load cart #1
ex.l8_key(15, 0, 1); tick(2); ex.l8_key(15, 0, 0); tick(2);
ex.l8_key(5, 0, 1); tick(2); ex.l8_key(5, 0, 0); tick(200);

// type into the editor: Ctrl+A (100 + 65), then a few chars
ex.l8_key(165, 2, 1); ex.l8_key(165, 2, 0); tick(2);
for (const ch of 'LDA #7\nNOP\n') { ex.l8_char(ch.codePointAt(0)); tick(1); }
// F5 = assemble + run the edited program
ex.l8_key(16, 0, 1); tick(2); ex.l8_key(16, 0, 0); tick(30);

// paste path
const paste = new TextEncoder().encode('  HLT\n');
const sp = ex.l8_scratch(paste.length);
new Uint8Array(ex.memory.buffer, sp, paste.length).set(paste);
ex.l8_paste(paste.length);
tick(5);

console.log(`wasm ok: ${bytes.length} bytes, fb non-black ${nonBlack}/${px.length}, sounds=${sounds}, copied=${copied}`);
