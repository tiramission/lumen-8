; ==============================================================
;  BREAKOUT - paddle, ball, forty bricks
;  Move the paddle with the mouse (inside the console screen)
;  or with LEFT / RIGHT. Clear the wall to rebuild it.
; ==============================================================

bx   = $10       ; ball x (0..126)
by   = $11       ; ball y (0..126)
vx   = $12       ; 1 or $FF (-1)
vy   = $13
px   = $14       ; paddle x (0..112)
oldx = $15       ; ball position at the end of the last frame
oldy = $16
oldpx = $17      ; paddle x at the end of the last frame
wall = $18       ; bricks remaining
r    = $19
c    = $1A
t0   = $1C       ; tone: frequency low
t1   = $1D       ; tone: frequency high
t2   = $1E       ; tone: length in frames
tw   = $1F       ; tone: wave

ptr  = $20
w    = $22
h    = $23
dc   = $24
sx   = $25
sy   = $26
tmp  = $27

start:
  JSR new_wall
  JSR reset_ball
  LDA #56
  STA px
  STA oldpx
  JMP main

; --------------------------------------------------------------
;  new_wall - clear the screen and draw 8 x 5 bricks
; --------------------------------------------------------------
new_wall:
  LDA #0
  JSR clear_screen
  LDA #40
  STA wall
  LDA #0
  STA r
nw_row:
  LDA r
  CMP #5
  BCS nw_done
  LDA #0
  STA c
nw_col:
  LDA c
  CMP #8
  BCS nw_next_row
  LDA c
  ASL A
  ASL A
  ASL A
  ASL A
  STA sx
  LDA r
  ASL A
  ASL A
  ASL A
  ADD #8
  STA sy
  LDA #15
  STA w
  LDA #6
  STA h
  LDA r
  ADD #4
  STA dc
  JSR setptr
  JSR drawbox
  INC c
  BRA nw_col
nw_next_row:
  INC r
  BRA nw_row
nw_done:
  RTS

; --------------------------------------------------------------
;  reset_ball - serve from the middle, moving up
; --------------------------------------------------------------
reset_ball:
  LDA #60
  STA bx
  LDA #84
  STA by
  STA oldy
  LDA bx
  STA oldx
  LDA #1
  STA vx
  LDA #255
  STA vy
  RTS

; --------------------------------------------------------------
;  main - one frame
; --------------------------------------------------------------
main:
  ; ---- 1. paddle: follow the mouse (snap to 8 px), then keys ----
  LDA MX
  AND #$78
  CMP #113
  BCC pad_ok
  LDA #112
pad_ok:
  STA px
  LDA KEYS
  AND #K_LEFT
  BEQ pad_right
  LDA px
  CMP #2
  BCC pad_zero
  SUB #2
  STA px
  BRA pad_right
pad_zero:
  LDA #0
  STA px
pad_right:
  LDA KEYS
  AND #K_RIGHT
  BEQ pad_draw
  LDA px
  ADD #2
  CMP #113
  BCC pad_r_ok
  LDA #112
pad_r_ok:
  STA px
pad_draw:
  LDA px
  CMP oldpx
  BEQ pad_same
  ; erase old paddle (16x4 at y=120)
  LDA oldpx
  STA sx
  LDA #120
  STA sy
  LDA #16
  STA w
  LDA #4
  STA h
  LDA #0
  STA dc
  JSR setptr
  JSR drawbox
  ; draw new paddle in cyan (10)
  LDA px
  STA sx
  LDA #120
  STA sy
  LDA #16
  STA w
  LDA #4
  STA h
  LDA #10
  STA dc
  JSR setptr
  JSR drawbox
  LDA px
  STA oldpx
pad_same:
  ; ---- 2. erase the old ball ----
  LDA oldx
  STA sx
  LDA oldy
  STA sy
  LDA #2
  STA w
  STA h
  LDA #0
  STA dc
  JSR setptr
  JSR drawbox
  ; ---- 3. move in x ----
  LDA bx
  ADD vx
  STA bx
  CMP #127
  BCC bx_peek
  ; wall: undo the move, flip vx
  LDA bx
  SUB vx
  STA bx
  LDA #0
  SUB vx
  STA vx
  JSR snd_wall
  BRA bx_done
bx_peek:
  LDA bx
  STA sx
  LDA by
  STA sy
  JSR peek
  CMP #0
  BEQ bx_done
  CMP #9
  BEQ bx_paddle
  ; brick: erase it, flip vx
  JSR erase_brick
  LDA #0
  SUB vx
  STA vx
  BRA bx_done
bx_paddle:
  LDA #0
  SUB vx
  STA vx
bx_done:
  ; ---- 4. move in y ----
  LDA by
  ADD vy
  STA by
  CMP #127
  BCC by_peek
  CMP #128
  BCS by_top
  ; bottom edge: ball lost, serve again
  LDA by
  SUB vy
  STA by
  JSR snd_miss
  JSR reset_ball
  BRA ball_draw
by_top:
  LDA by
  SUB vy
  STA by
  LDA #0
  SUB vy
  STA vy
  JSR snd_wall
  BRA by_done
by_peek:
  LDA bx
  STA sx
  LDA by
  STA sy
  JSR peek
  CMP #0
  BEQ by_done
  CMP #9
  BEQ by_paddle
  ; brick from above or below
  JSR erase_brick
  LDA #0
  SUB vy
  STA vy
  BRA by_done
by_paddle:
  ; bounce up, with english from the paddle position
  LDA #0
  SUB vy
  STA vy
  LDA px
  ADD #8
  STA tmp
  LDA bx
  CMP tmp
  BCC paddle_left
  LDA #1
  STA vx
  BRA paddle_snd
paddle_left:
  LDA #255
  STA vx
paddle_snd:
  JSR snd_paddle
by_done:
ball_draw:
  ; ---- 5. draw the ball (2x2 cream block) ----
  LDA bx
  STA sx
  LDA by
  STA sy
  LDA #2
  STA w
  STA h
  LDA #15
  STA dc
  JSR setptr
  JSR drawbox
  LDA bx
  STA oldx
  LDA by
  STA oldy
  VSYNC
  JMP main

; --------------------------------------------------------------
;  peek - A = VRAM colour at (sx, sy)
; --------------------------------------------------------------
peek:
  JSR setptr
  LDY #0
  LDA ($20),Y
  RTS

; --------------------------------------------------------------
;  erase_brick - wipe the 16x6 brick under the ball, count it down
; --------------------------------------------------------------
erase_brick:
  LDA bx
  AND #$F0
  STA sx
  LDA by
  AND #$F8
  STA sy
  LDA #16
  STA w
  LDA #6
  STA h
  LDA #0
  STA dc
  JSR setptr
  JSR drawbox
  DEC wall
  BNE eb_snd
  ; wall cleared: rebuild it and serve again
  JSR new_wall
  JSR reset_ball
  LDA #<660
  STA t0
  LDA #2
  STA t1
  LDA #14
  STA t2
  LDA #1
  JMP beep
eb_snd:
  JSR snd_brick
  RTS

; --------------------------------------------------------------
;  sounds
; --------------------------------------------------------------
; play a tone: t0/t1 = frequency, t2 = frames, A = wave
beep:
  STA tw
  LDA t0
  STA SF0
  LDA t1
  STA SF1
  LDA t2
  STA SDUR
  LDA tw
  STA SWAVE
  RTS

snd_wall:
  LDA #220
  STA t0
  LDA #0
  STA t1
  LDA #3
  STA t2
  LDA #2
  JMP beep

snd_brick:
  LDA #<420
  STA t0
  LDA #1
  STA t1
  LDA #4
  STA t2
  LDA #0
  JMP beep

snd_paddle:
  LDA #<300
  STA t0
  LDA #1
  STA t1
  LDA #4
  STA t2
  LDA #0
  JMP beep

snd_miss:
  LDA #140
  STA t0
  LDA #0
  STA t1
  LDA #16
  STA t2
  LDA #3
  JMP beep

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
