; ==============================================================
;  LIFE - Conway's Game of Life on a 64x64 torus
;  Each buffer is 66x66 bytes (one cell of dead padding on every
;  side) so the 8 neighbours are just constant offsets.
;  One generation every 5 frames. Press A to reseed.
; ==============================================================

cur_lo = $1C     ; 16-bit pointer to the current buffer
cur_hi = $1D
nxt_lo = $1E     ; 16-bit pointer to the next buffer
nxt_hi = $1F

row    = $15
frames = $16
cnt    = $14

start:
  ; cur = $C000, nxt = $D200
  LDA #$00
  STA cur_lo
  STA nxt_lo
  LDA #$C0
  STA cur_hi
  LDA #$D2
  STA nxt_hi
  ; zero both buffers (18 pages = 4608 bytes each, ample for 66*66)
  LDA #$00
  STA $20
  LDA #$C0
  STA $21
  LDX #18
  JSR fill_zero
  LDA #$00
  STA $20
  LDA #$D2
  STA $21
  LDX #18
  JSR fill_zero
  JSR seed
  JMP main

; fill X pages at ($20) with zero
fill_zero:
  LDY #0
  LDA #0
fz_loop:
  STA ($20),Y
  INY
  BNE fz_loop
  INC $21
  DEX
  BNE fz_loop
  RTS

; --------------------------------------------------------------
;  seed - randomise the interior of the current buffer (25% alive)
; --------------------------------------------------------------
seed:
  ; working pointer = cur + 67   (row 1, column 1)
  LDA cur_lo
  ADD #67
  STA $20
  LDA cur_hi
  STA $21
  BCC seed_nc
  INC $21
seed_nc:
  LDA #64
  STA row
seed_row:
  LDX #64
  LDY #0
seed_col:
  LDA RAND
  AND #3
  BEQ seed_alive
  LDA #0
  BRA seed_put
seed_alive:
  LDA #1
seed_put:
  STA ($20),Y
  INY
  DEX
  BNE seed_col
  ; advance 64 written + 2 padding columns = 66
  LDA $20
  ADD #66
  STA $20
  BCC seed_nc2
  INC $21
seed_nc2:
  LDA row
  SUB #1
  STA row
  BNE seed_row
  RTS

; --------------------------------------------------------------
;  main - step every 5 frames, then repaint the whole screen
; --------------------------------------------------------------
main:
  LDA KEYP
  AND #K_A
  BEQ no_key
  JSR seed
no_key:
  INC frames
  LDA frames
  CMP #5
  BCC render
  LDA #0
  STA frames
  JSR step_gen
render:
  JSR render_grid
  VSYNC
  JMP main

; --------------------------------------------------------------
;  step_gen - one generation, then swap cur and nxt
; --------------------------------------------------------------
step_gen:
  LDA cur_lo
  STA $10
  LDA cur_hi
  STA $11
  LDA nxt_lo
  STA $12
  LDA nxt_hi
  STA $13
  LDA #0
  STA row
sg_row:
  LDX #0
sg_cell:
  ; sum the 8 neighbours (offsets from the top-left neighbour)
  LDY #0
  LDA ($10),Y
  STA cnt
  LDY #1
  LDA ($10),Y
  ADD cnt
  STA cnt
  LDY #2
  LDA ($10),Y
  ADD cnt
  STA cnt
  LDY #66
  LDA ($10),Y
  ADD cnt
  STA cnt
  LDY #68
  LDA ($10),Y
  ADD cnt
  STA cnt
  LDY #132
  LDA ($10),Y
  ADD cnt
  STA cnt
  LDY #133
  LDA ($10),Y
  ADD cnt
  STA cnt
  LDY #134
  LDA ($10),Y
  ADD cnt
  STA cnt
  ; born on 3; survives on 2; otherwise dies
  LDA cnt
  CMP #3
  BEQ sg_alive
  CMP #2
  BNE sg_dead
  LDY #67
  LDA ($10),Y
  BNE sg_alive
sg_dead:
  LDA #0
  BRA sg_put
sg_alive:
  LDA #1
sg_put:
  LDY #67
  STA ($12),Y
  ; advance both pointers
  INC $10
  BNE sg_n1
  INC $11
sg_n1:
  INC $12
  BNE sg_n2
  INC $13
sg_n2:
  INX
  CPX #64
  BNE sg_cell
  ; next row: skip the two padding columns
  LDA $10
  ADD #2
  STA $10
  BCC sg_n3
  INC $11
sg_n3:
  LDA $12
  ADD #2
  STA $12
  BCC sg_n4
  INC $13
sg_n4:
  INC row
  LDA row
  CMP #64
  BCC sg_row
  ; swap cur <-> nxt
  LDA cur_lo
  LDX nxt_lo
  STA nxt_lo
  STX cur_lo
  LDA cur_hi
  LDX nxt_hi
  STA nxt_hi
  STX cur_hi
  RTS

; --------------------------------------------------------------
;  render_grid - blow the 64x64 cells up to the 128x128 screen
; --------------------------------------------------------------
render_grid:
  ; source = cur + 67
  LDA cur_lo
  ADD #67
  STA $20
  LDA cur_hi
  STA $21
  BCC rg_nc
  INC $21
rg_nc:
  LDA #0
  STA row
rg_row:
  ; destination = $8000 + row*256  ->  lo = 0, hi = $80 + row
  LDA #0
  STA $30
  LDA row
  ADD #$80
  STA $31
  LDX #64
rg_cell:
  LDY #0
  LDA ($20),Y
  BEQ rg_dead
  LDA #10
  BRA rg_put
rg_dead:
  LDA #1
rg_put:
  STA ($30),Y
  INY
  STA ($30),Y
  LDY #128
  STA ($30),Y
  INY
  STA ($30),Y
  ; source pointer += 1
  INC $20
  BNE rg_n1
  INC $21
rg_n1:
  ; destination pointer += 2
  LDA $30
  ADD #2
  STA $30
  BCC rg_n2
  INC $31
rg_n2:
  DEX
  BNE rg_cell
  INC row
  LDA row
  CMP #64
  BCS rg_done
  ; next row: source += 2 (two padding columns)
  LDA $20
  ADD #2
  STA $20
  BCC rg_row
  INC $21
  BRA rg_row
rg_done:
  RTS
