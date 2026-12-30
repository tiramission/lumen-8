; ==============================================================
;  SNAKE - eat, grow, do not bite yourself
;  Arrows (or Z/X/A/B/Enter/Shift - the d-pad is the arrows)
;  turn the snake. The screen wraps around like a torus.
; ==============================================================

tl   = $10       ; tail index in the body ring (oldest cell)
hd   = $11       ; head index in the body ring (newest cell)
ln   = $12       ; current length
dirx = $13       ; 1 = right, $FF = left, 0 = none
diry = $14       ; 1 = down,  $FF = up,   0 = none
food = $15       ; food cell = y*16 + x
tick = $16       ; frame timer
spd  = $17       ; frames per step (smaller = faster)
cell = $18       ; new head cell
cnt  = $19       ; loop counter
idx  = $1A       ; loop index
hx   = $1B
hy   = $1C

ptr = $20
w   = $22
h   = $23
dc  = $24
sx  = $25
sy  = $26
tmp = $27
s0  = $28

BODY = $C000     ; 256-byte ring buffer of body cells

start:
  JSR new_game
  JMP main

; --------------------------------------------------------------
;  new_game - reset length, position, direction, speed and food
; --------------------------------------------------------------
new_game:
  LDA #0
  STA tick
  STA tl
  LDA #2
  STA hd
  ; body = cells (6,8) (7,8) (8,8)     cell = y*16 + x
  LDA #(8*16+6)
  STA BODY
  LDA #(8*16+7)
  STA BODY+1
  LDA #(8*16+8)
  STA BODY+2
  LDA #3
  STA ln
  LDA #1
  STA dirx
  LDA #0
  STA diry
  LDA #9
  STA spd
  JSR new_food
  JSR draw_all
  RTS

; --------------------------------------------------------------
;  new_food - pick a random cell for the apple
; --------------------------------------------------------------
new_food:
  LDA RAND
  AND #15
  STA food
  LDA RAND
  AND #15
  ASL A
  ASL A
  ASL A
  ASL A
  ORA food
  STA food
  RTS

; --------------------------------------------------------------
;  main - wait spd frames, then take one step
; --------------------------------------------------------------
main:
  INC tick
  LDA tick
  CMP spd
  BCC main_end
  LDA #0
  STA tick
  JSR step_game
main_end:
  VSYNC
  JMP main

; --------------------------------------------------------------
;  step_game - read input, move, collide, eat, redraw
; --------------------------------------------------------------
step_game:
  ; ---- 1. steer (a reversal is ignored) ----
  LDA KEYS
  AND #K_LEFT
  BEQ try_right
  LDA dirx
  CMP #1
  BEQ try_right
  LDA #255
  STA dirx
  LDA #0
  STA diry
  BRA do_move
try_right:
  LDA KEYS
  AND #K_RIGHT
  BEQ try_up
  LDA dirx
  CMP #255
  BEQ try_up
  LDA #1
  STA dirx
  LDA #0
  STA diry
  BRA do_move
try_up:
  LDA KEYS
  AND #K_UP
  BEQ try_down
  LDA diry
  CMP #1
  BEQ try_down
  LDA #0
  STA dirx
  LDA #255
  STA diry
  BRA do_move
try_down:
  LDA KEYS
  AND #K_DOWN
  BEQ do_move
  LDA diry
  CMP #255
  BEQ do_move
  LDA #0
  STA dirx
  LDA #1
  STA diry

do_move:
  ; ---- 2. head cell -> (hx, hy) ----
  LDX hd
  LDA BODY,X
  AND #15
  STA hx
  LDA BODY,X
  LSR A
  LSR A
  LSR A
  LSR A
  STA hy
  ; ---- 3. apply direction, wrapping on the 16x16 grid ----
  LDA hx
  ADD dirx
  AND #15
  STA hx
  LDA hy
  ADD diry
  AND #15
  STA hy
  ; ---- 4. new cell = hy*16 + hx ----
  LDA hy
  ASL A
  ASL A
  ASL A
  ASL A
  ORA hx
  STA cell
  ; ---- 5. self collision? walk all len cells from the tail ----
  LDA tl
  STA idx
  LDA ln
  STA cnt
coll_loop:
  LDA cnt
  BEQ coll_ok
  LDX idx
  LDA BODY,X
  CMP cell
  BEQ collide
  INC idx
  DEC cnt
  BRA coll_loop
collide:
  ; buzz and start over
  LDA #110
  STA SF0
  LDA #1
  STA SF1
  LDA #20
  STA SDUR
  LDA #3
  STA SWAVE
  JSR new_game
  RTS
coll_ok:
  ; ---- 6. push the new head ----
  LDA hd
  ADD #1
  STA hd
  TAX
  LDA cell
  STA BODY,X
  INC ln
  ; ---- 7. food? ----
  LDA cell
  CMP food
  BEQ eat
  ; no: drop the oldest cell
  LDA tl
  ADD #1
  STA tl
  DEC ln
  BRA redraw
eat:
  ; blip, new apple, and speed up with length
  LDA #140
  STA SF0
  LDA #2
  STA SF1
  LDA #6
  STA SDUR
  LDA #2
  STA SWAVE
  JSR new_food
  LDA #9
  STA s0
  LDA ln
  CMP #12
  BCC spd_apply
  LDA #7
  STA s0
  LDA ln
  CMP #24
  BCC spd_apply
  LDA #5
  STA s0
spd_apply:
  LDA s0
  STA spd
redraw:
  JSR draw_all
  RTS

; --------------------------------------------------------------
;  draw_all - clear VRAM, draw the apple and every body cell
; --------------------------------------------------------------
draw_all:
  LDA #0
  JSR clear_screen
  ; ---- apple: 8x8 red block ----
  LDA food
  AND #15
  ASL A
  ASL A
  ASL A
  STA sx
  LDA food
  LSR A
  LSR A
  LSR A
  LSR A
  ASL A
  ASL A
  ASL A
  STA sy
  LDA #8
  STA w
  STA h
  LDA #4
  STA dc
  JSR setptr
  JSR drawbox
  ; ---- body: walk the ring from tail to head ----
  LDA tl
  STA idx
  LDA ln
  STA cnt
body_loop:
  LDA cnt
  BEQ body_done
  LDA #9
  STA dc
  LDA idx
  CMP hd
  BNE not_head
  LDA #15
  STA dc
not_head:
  LDX idx
  LDA BODY,X
  JSR draw_cell
  INC idx
  DEC cnt
  BRA body_loop
body_done:
  RTS

; A = cell -> 6x6 block at (x*8+1, y*8+1) in colour dc
draw_cell:
  STA tmp
  AND #15
  ASL A
  ASL A
  ASL A
  ADD #1
  STA sx
  LDA tmp
  LSR A
  LSR A
  LSR A
  LSR A
  ASL A
  ASL A
  ASL A
  ADD #1
  STA sy
  LDA #6
  STA w
  STA h
  JSR setptr
  JSR drawbox
  RTS

; ==============================================================
;  helpers shared with every cartridge: clear_screen / setptr / drawbox
; ==============================================================
clear_screen:
  STA tmp
  LDA #$00
  STA $20
  LDA #$80
  STA $21
  LDX #64
cs_page:
  LDY #0
  LDA tmp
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
