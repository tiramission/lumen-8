; ==============================================================
;  PLASMA - two sine tables added together
;  Every frame we compute a 64x64 field and blow each cell up
;  to a 2x2 quad on the 128x128 screen. No sprites, pure math.
; ==============================================================

t1   = $10       ; time phase for the x wave
t2   = $11       ; time phase for the y wave (t1 * 2)
row  = $12
rowc = $13       ; SIN[(row + t2) & 63]
x    = $14

main:
  LDA FRAME
  LSR A            ; t = frame / 2  (slower = smoother)
  STA t1
  ASL A            ; t2 = (t * 2) & 63
  AND #63
  STA t2
  LDA #0
  STA row
row_loop:
  LDA row
  CMP #64
  BCS frame_end
  ; rowc = SIN[(row + t2) & 63]
  ADD t2
  AND #63
  TAX
  LDA SIN,X
  STA rowc
  ; screen pointer = $8000 + row*256  ->  lo = 0, hi = $80 + row
  LDA #0
  STA $20
  LDA row
  ADD #$80
  STA $21
  LDA #0
  STA x
x_loop:
  LDA x
  CMP #64
  BCS next_row
  ; colour = (SIN[(x + t1) & 63] + rowc) >> 1     (0..15)
  ADD t1
  AND #63
  TAX
  LDA SIN,X
  ADD rowc
  LSR A
  ; write a 2x2 quad: offsets 0,1 and 128,129 from the pointer
  LDY #0
  STA ($20),Y
  INY
  STA ($20),Y
  LDY #128
  STA ($20),Y
  INY
  STA ($20),Y
  ; pointer += 2 (next column pair)
  LDA $20
  ADD #2
  STA $20
  INC x
  BRA x_loop
next_row:
  INC row
  BRA row_loop
frame_end:
  VSYNC
  JMP main

; 64-step sine table scaled to 0..15
SIN:
  .byte 8,8,9,10,10,11,12,12,13,13,14,14,14,15,15,15
  .byte 15,15,15,15,14,14,14,13,13,12,12,11,10,10,9,8
  .byte 8,7,6,5,5,4,3,3,2,2,1,1,1,0,0,0
  .byte 0,0,0,0,1,1,1,2,2,3,3,4,5,5,6,7
