; ==============================================================
;  PAINT - draw on the screen with the mouse
;  Hold the mouse button (inside the console screen) and drag.
;  A or RIGHT: next colour     B or LEFT: previous colour
;  ENTER: clear the canvas
; ==============================================================

col = $10

ptr = $20
w   = $22
h   = $23
dc  = $24
sx  = $25
sy  = $26

start:
  LDA #0
  JSR clear_screen
  LDA #6
  STA col
  JMP main

main:
  ; ---- keys: cycle colour / clear ----
  LDA KEYP
  AND #K_A
  BNE next_col
  LDA KEYP
  AND #K_RIGHT
  BEQ chk_prev
next_col:
  LDA col
  ADD #1
  AND #15
  BEQ next_col
  STA col
  BRA keys_done
chk_prev:
  LDA KEYP
  AND #K_B
  BEQ chk_left
  LDA col
  SUB #1
  AND #15
  BNE prev_ok
  LDA #15
prev_ok:
  STA col
  BRA keys_done
chk_left:
  LDA KEYP
  AND #K_LEFT
  BEQ chk_clear
  LDA col
  SUB #1
  AND #15
  BNE prev_ok2
  LDA #15
prev_ok2:
  STA col
  BRA keys_done
chk_clear:
  LDA KEYP
  AND #K_ENTER
  BEQ keys_done
  LDA #0
  JSR clear_screen
keys_done:
  ; ---- draw a 3x3 dab while the left button is held ----
  LDA MB
  AND #1
  BEQ swatch
  ; sx = clamp(MX - 1, 0, 125)
  LDA MX
  BEQ mx0
  CMP #126
  BCS mxhi
  SUB #1
  STA sx
  BRA mxd
mx0:
  LDA #0
  STA sx
  BRA mxd
mxhi:
  LDA #125
  STA sx
mxd:
  ; sy = clamp(MY - 1, 0, 125)
  LDA MY
  BEQ my0
  CMP #126
  BCS myhi
  SUB #1
  STA sy
  BRA myd
my0:
  LDA #0
  STA sy
  BRA myd
myhi:
  LDA #125
  STA sy
myd:
  LDA #3
  STA w
  STA h
  LDA col
  STA dc
  JSR setptr
  JSR drawbox
swatch:
  ; colour swatch in the top-right corner
  LDA #118
  STA sx
  LDA #2
  STA sy
  LDA #8
  STA w
  STA h
  LDA col
  STA dc
  JSR setptr
  JSR drawbox
  VSYNC
  JMP main

; ==============================================================
;  helpers shared with every cartridge: clear_screen / setptr / drawbox
; ==============================================================
clear_screen:
  STA $27
  LDA #$00
  STA $20
  LDA #$80
  STA $21
  LDX #64
cs_page:
  LDY #0
  LDA $27
cs_loop:
  STA ($20),Y
  INY
  BNE cs_loop
  INC $21
  DEX
  BNE cs_page
  RTS

setptr:
  LDA sy
  LSR A
  CLC
  ADC #$80
  STA $21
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
  STA $20
  RTS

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
