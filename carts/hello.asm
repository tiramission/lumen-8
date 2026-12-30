; ==============================================================
;  HELLO - the first cartridge on the LUMEN-8
;  A bouncing block, cycling colours and a beep on every bounce.
;
;  Press F5 to assemble and run. Edit anything, press F5 again.
;  Things to try:
;    - change SIZE, or the start position in `start`
;    - change the colour maths in `main` (the AND #7 line)
;    - the block chirps when you press A (Z or SPACE)
; ==============================================================

; ---- zero page variables -------------------------------------
bx  = $10        ; block x position  (0..120)
by  = $11        ; block y position  (0..120)
vx  = $12        ; x velocity: 1 = right, $FF = left (-1)
vy  = $13        ; y velocity
col = $14        ; current colour

ptr = $20        ; 16-bit screen pointer: $20 = low, $21 = high
w   = $22        ; box width for drawbox
h   = $23        ; box height for drawbox
dc  = $24        ; box colour for drawbox
sx  = $25        ; box x for setptr
sy  = $26        ; box y for setptr
c0  = $27        ; scratch

SIZE = 8         ; block size in pixels

; ==============================================================
;  RESET - runs once when you press F5
; ==============================================================
start:
  LDA #60
  STA bx
  LDA #40
  STA by
  LDA #1
  STA vx
  STA vy
  JMP main

; ==============================================================
;  MAIN - runs once per frame, 60 times every second
; ==============================================================
main:
  ; 1. paint the whole screen dark blue (colour 1)
  LDA #1
  JSR clear_screen

  ; 2. move the block in x:  bx = bx + vx
  LDA bx
  ADD vx
  STA bx
  CMP #121
  BCC bx_ok
  ; out of range: either > 120 or wrapped below 0
  CMP #128
  BCS bx_low
  LDA #120
  BRA bx_set
bx_low:
  LDA #0
bx_set:
  STA bx
  LDA #0
  SUB vx
  STA vx
  JSR beep
bx_ok:

  ; 3. move the block in y
  LDA by
  ADD vy
  STA by
  CMP #121
  BCC by_ok
  CMP #128
  BCS by_low
  LDA #120
  BRA by_set
by_low:
  LDA #0
by_set:
  STA by
  LDA #0
  SUB vy
  STA vy
  JSR beep
by_ok:

  ; 4. cycle the colour through the bright half of the palette
  LDA FRAME
  LSR A
  LSR A
  LSR A
  AND #7
  ADD #8
  STA col

  ; 5. draw the block (see setptr / drawbox below)
  LDA bx
  STA sx
  LDA by
  STA sy
  LDA #SIZE
  STA w
  LDA #SIZE
  STA h
  LDA col
  STA dc
  JSR setptr
  JSR drawbox

  ; 6. press A (Z or SPACE) for a rising chirp
  LDA KEYP
  AND #K_A
  BEQ no_key
  LDA by
  ADD #100
  STA SF0
  LDA #2
  STA SF1
  LDA #8
  STA SDUR
  LDA #1
  STA SWAVE
no_key:
  VSYNC
  JMP main

; ==============================================================
;  beep - a short square blip whose pitch follows bx
; ==============================================================
beep:
  LDA bx
  ADD #100
  STA SF0          ; frequency low byte
  LDA #1
  STA SF1          ; frequency high byte -> 356..476 Hz
  LDA #4
  STA SDUR         ; 4 frames = 66 ms
  LDA #0
  STA SWAVE        ; square wave + trigger!
  RTS

; ==============================================================
;  clear_screen - fill all 16 KB of VRAM ($8000-$BFFF) with A
; ==============================================================
clear_screen:
  STA c0
  LDA #$00
  STA $20
  LDA #$80
  STA $21
  LDX #64          ; 64 pages of 256 bytes = 16384 bytes
cs_page:
  LDY #0
  LDA c0
cs_loop:
  STA ($20),Y
  INY
  BNE cs_loop
  INC $21
  DEX
  BNE cs_page
  RTS

; ==============================================================
;  setptr - point the screen pointer at pixel (sx, sy)
;  address = $8000 + sy*128 + sx
;        hi  = $80 + sy/2
;        lo  = sx + 128 when sy is odd
; ==============================================================
setptr:
  LDA sy
  LSR A
  CLC
  ADC #$80
  STA $21          ; hi = $80 + sy/2
  LDA sy
  AND #1
  BEQ sp_even
  LDA #128
  BRA sp_add
sp_even:
  LDA #0
sp_add:
  CLC
  ADC sx
  STA $20          ; lo = sx (+128 when sy is odd)
  RTS

; ==============================================================
;  drawbox - draw a w x h rectangle at ptr in colour dc
; ==============================================================
drawbox:
  LDX h
db_row:
  LDY #0
  LDA dc
db_col:
  STA ($20),Y
  INY
  CPY w
  BNE db_col
  ; pointer += 128 (one screen row)
  LDA $20
  CLC
  ADC #128
  STA $20
  BCC db_nc
  INC $21
db_nc:
  DEX
  BNE db_row
  RTS
