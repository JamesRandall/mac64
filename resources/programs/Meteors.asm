; Meteors: dodge and shoot. A joystick in port 2, or the cursor keys and space.
;
; Written for Mac64. One loop, once round for each frame. Sprite 0 is the ship, 1 to 6 are meteors, and 7
; is its shot. Places across are kept in twos, so that they fit in a byte.

        .include "lib/c64.asm"

FONT    = $3800
SPRITES = $3000
STARS   = 240                   ; characters 240 to 255 are stars
SLOW    = FONT + STARS * 8      ; each a strip of eight, with one dot falling down it
FAST    = SLOW + 64
SHIP    = SPRITES / 64
SHOT    = SHIP + 1
ROCK    = SHIP + 2              ; two pictures, for it to tumble
BANG    = SHIP + 4              ; and four

frame   = $02
seed    = $03                   ; two bytes
stick   = $05                   ; what's held: up, down, left, right, fire
held    = $06                   ; whether fire was before
lives   = $07
level   = $08
hits    = $09                   ; until the next level
safe    = $0A                   ; frames for which nothing can hurt
temp    = $0B
flash   = $0C
boom    = $0D                   ; the noise's frames to go
zap     = $0E                   ; and the shot's
pointer = $10
where   = $12

        .org $0801
        .basic
        .run start

start:
        sei
        lda #$7F
        sta CIA1+13
        lda CIA1+13
        jsr letters
        lda #$1F                ; the screen at $0400, and our characters
        sta MEMORY
        lda #0
        sta BORDER
        sta BACK
        sta SPRITEWIDE
        sta SPRITETALL
        sta SPRITEBEHIND
        sta SPRITEXHI
        sta frame
        lda #$FE
        sta SPRITEMULTI         ; all but the ship
        lda #11
        sta $D025
        lda #1
        sta $D026
        lda #$5A
        sta seed
        sta seed+1

title:
        lda #0
        sta SPRITEON
        jsr space
        ldx #7
@words  lda heading,x
        sta SCREEN+7*40+16,x
        lda #7
        sta COLOURS+7*40+16,x
        dex
        bpl @words
        ldx #29
@more   lda heading2,x
        sta SCREEN+18*40+5,x
        lda #15
        sta COLOURS+18*40+5,x
        lda heading3,x
        sta SCREEN+12*40+5,x
        lda #14
        sta COLOURS+12*40+5,x
        dex
        bpl @more
        jsr music_start
@wait   jsr frameEnd
        jsr music
        inc frame
        jsr fall
        jsr random
        jsr read
        lda stick
        and #16
        bne @wait
        ldx #24
        lda #0
@quiet  sta SID,x
        dex
        bpl @quiet

game:
        jsr space
        ldx #39
@top    lda status,x
        ora #128
        sta SCREEN,x
        lda #14
        sta COLOURS,x
        dex
        bpl @top
        lda #3
        sta lives
        lda #1
        sta level
        lda #10
        sta hits
        lda #0
        sta boom
        sta zap
        sta flash
        sta shotOn
        lda #16
        sta held
        lda #15
        sta SID+24
        ldx #6
@rocks  jsr launch
        lda sixth,x             ; not all at once
        sta ry,x
        dex
        bne @rocks
        jsr ready
        jsr showLives

loop:
        jsr frameEnd
        jsr draw                ; first, while the beam's away
        inc frame
        jsr fall
        jsr read
        jsr move
        jsr shoot
        jsr rocks
        jsr noises
        lda lives
        bne loop

; It's over. The rocks go on falling until fire's pressed, or for a while.
        ldx #8
@over   lda overText,x
        sta SCREEN+11*40+15,x
        lda #1
        sta COLOURS+11*40+15,x
        dex
        bpl @over
        jsr best
        lda #200
        sta safe
@wait   jsr frameEnd
        jsr draw
        lda SPRITEON
        and #%11111110
        sta SPRITEON
        inc frame
        jsr fall
        jsr rocks
        jsr noises
        dec safe
        beq @title
        jsr read
        lda safe
        cmp #150
        bcs @wait
        lda stick
        and #16
        bne @wait
@title  jmp title

; Waits for the bottom of the picture.
frameEnd:
        lda RASTER
        cmp #250
        beq frameEnd
@wait   lda RASTER
        cmp #250
        bne @wait
        rts

; What's held on the stick or the keys, as the stick has it: a bit's 0 if it is.
read:
        lda #$FF
        sta CIA1
        sta CIA1+2
        lda CIA1
        and #31
        sta stick
        lda #$7F                ; space
        sta CIA1
        lda CIA1+1
        and #16
        ora #15
        and stick
        sta stick
        lda #$FE                ; the cursor key for left and right
        sta CIA1
        lda CIA1+1
        and #4
        bne @done
        lda #$BD                ; is either SHIFT held? The rows for both, together
        sta CIA1
        lda CIA1+1
        and #$90
        cmp #$90
        beq @right
        lda stick
        and #%11011
        sta stick
        bne @done
@right  lda stick
        and #%10111
        sta stick
@done   lda #$FF
        sta CIA1
        rts

ready:
        lda #86
        sta shipX
        lda #120
        sta safe
        rts

move:
        lda safe
        beq @able
        dec safe
@able   lda stick
        and #4
        bne @notLeft
        lda shipX
        cmp #15
        bcc @notLeft
        dec shipX
        dec shipX
@notLeft
        lda stick
        and #8
        bne @notRight
        lda shipX
        cmp #158
        bcs @notRight
        inc shipX
        inc shipX
@notRight rts

; The shot: one at a time.
shoot:
        lda shotOn
        beq @none
        lda shotY
        sec
        sbc #7
        sta shotY
        cmp #40
        bcs @none
        lda #0
        sta shotOn
@none   lda stick
        and #16
        cmp held
        sta held
        beq @done               ; no change
        cmp #0
        bne @done               ; let go
        lda shotOn
        bne @done
        inc shotOn
        lda shipX
        sta shotX
        lda #206
        sta shotY
        lda #14
        sta zap
@done   rts

; Six meteors: on their way down, or going out with a bang.
rocks:
        ldx #6
@each   lda state,x
        beq @falling
        dec state,x             ; counting down the bang
        bne @next
@again  jsr launch
@next   dex
        bne @each
        rts
@falling
        lda level               ; faster by a sixteenth of a pixel for each level
        asl
        asl
        asl
        asl
        clc
        adc speed,x
        clc
        adc part,x
        sta part,x
        lda ry,x
        adc #1
        sta ry,x
        cmp #250
        bcs @again
@hit    lda shotOn              ; has the shot got it?
        beq @ship
        lda shotY
        sec
        sbc ry,x
        cmp #19
        bcs @ship
        lda shotX
        sec
        sbc rx,x
        clc
        adc #7
        cmp #15
        bcs @ship
        lda #0
        sta shotOn
        lda #16
        sta state,x
        sta boom
        jsr score
        jmp @next
@ship   lda safe                ; or has it got the ship?
        bne @missed
        lda ry,x
        cmp #195
        bcc @missed
        cmp #229
        bcs @missed
        lda shipX
        sec
        sbc rx,x
        clc
        adc #8
        cmp #17
        bcs @missed
        lda #16
        sta state,x
        lda #40
        sta boom
        lda #8
        sta flash
        dec lives
        jsr showLives
        jsr ready
@missed jmp @next

; Sends meteor X off again from the top.
launch:
        jsr random
        and #127
        clc
        adc #20
        sta rx,x
        lda seed+1
        and #63
        sta speed,x
        lda #28
        sta ry,x
        lda #0
        sta state,x
        lda seed
        and #7
        tay
        lda stones,y
        sta colour,x
        rts

random:
        lda seed
        asl
        rol seed+1
        bcc @no
        eor #$2D
@no     sta seed
        rts

; Ten points, and more on later levels.
score:
        ldy level
@more   lda #4                  ; the tens
        jsr add
        dey
        bne @more
        dec hits
        bne @done
        lda #10
        sta hits
        lda level
        cmp #9
        bcs @done
        inc level
        inc SCREEN+38
        lda #1
        sta flash
@done   rts
add:    stx temp
        tax
@carry  inc SCREEN+7,x
        lda SCREEN+7,x
        cmp #$BA                ; past 9
        bne @done
        lda #$B0
        sta SCREEN+7,x
        dex
        bpl @carry
@done   ldx temp
        rts

showLives:
        ldy #2
@each   lda #$A0
        cpy lives
        bcs @gone
        lda #$DE                ; a little ship
@gone   sta SCREEN+27,y
        dey
        bpl @each
        rts

; Is it the best so far?
best:
        ldx #0
@each   lda SCREEN+7,x
        cmp status+19,x
        beq @same
        bcc @done
        ldx #5
@copy   lda SCREEN+7,x
        and #127
        sta status+19,x
        dex
        bpl @copy
        rts
@same   inx
        cpx #6
        bne @each
@done   rts

; Tells the VIC-II where everything is.
draw:
        lda #0
        sta where               ; the ninth bits, as they're found
        ldx #7
@each   txa
        asl
        tay
        lda shipX,x
        asl
        sta SPRITEX,y
        rol where
        lda shipY,x
        sta SPRITEY,y
        lda colour,x
        sta SPRITECOLOUR,x
        dex
        bpl @each
        lda where
        sta SPRITEXHI
        lda #SHIP
        sta POINTERS
        lda #SHOT
        sta POINTERS+7
        ldx #6
@shape  lda state,x
        bne @bang
        txa
        asl
        asl
        adc ry,x
        lsr
        lsr
        lsr
        lsr
        and #1
        ora #ROCK
        bne @put
@bang   eor #15
        lsr
        lsr
        and #3
        clc
        adc #BANG
@put    sta POINTERS,x
        dex
        bne @shape
        lda #%01111110
        ldy shotOn
        beq @noShot
        ora #128
@noShot sta temp
        lda safe                ; it blinks while it's safe
        and #4
        bne @hidden
        inc temp
@hidden lda temp
        sta SPRITEON
        lda flash
        beq @dark
        dec flash
        lda #2
@dark   sta BORDER
        rts

; Two noises: a bang on the third voice, and a shot on the first.
noises:
        lda boom
        beq @quiet
        cmp #16
        beq @strike
        cmp #40
        bne @on
@strike lda #0
        sta SID+18
        sta SID+19
        lda #$FA
        sta SID+20
@on     lda boom
        asl
        asl
        adc #2
        sta SID+15
        ldy #$81
        dec boom
        bne @set
        lda #$0B
        sta SID+19
        ldy #$80
@set    sty SID+18
@quiet  lda zap
        beq @done
        cmp #14
        bne @sweep
        lda #$20
        sta SID+4
        lda #$09
        sta SID+5
        lda #0
        sta SID+6
@sweep  lda zap
        asl
        asl
        asl
        sta SID+1
        lda #$21
        sta SID+4
        dec zap
@done   rts

; The stars fall by moving their dots down their strips: two strips, one at twice the speed. The whole
; sky's made of just those sixteen characters.
fall:
        ldx slowAt
        lda #0
        sta SLOW,x
        ldy fastAt
        sta FAST,y
        lda frame
        lsr
        bcs @fast
        inx
        cpx #64
        bne @slow
        ldx #0
@slow   stx slowAt
@fast   iny
        cpy #64
        bne @dots
        ldy #0
@dots   sty fastAt
        lda #$10
        sta SLOW,x
        lda #$04
        sta FAST,y
        rts

; An empty screen of stars.
space:
        lda #<(SCREEN+40)
        sta pointer
        lda #>SCREEN
        sta pointer+1
        ldx #0                  ; the row
@row    ldy #39
@across lda depths,y
        bmi @none
        clc
        adc rowOf,x
        and #7
        ora fasts,y
        ora #STARS
        bne @put
@none   lda #32
@put    sta (pointer),y
        lda pointer+1
        pha
        clc
        adc #>(COLOURS - SCREEN)
        sta pointer+1
        lda fasts,y
        beq @far
        lda #15
        bne @tint
@far    lda #11
@tint   sta (pointer),y
        pla
        sta pointer+1
        dey
        bpl @across
        lda pointer
        clc
        adc #40
        sta pointer
        bcc @same
        inc pointer+1
@same   inx
        cpx #24
        bne @row
        ldx #39
@top    lda #32
        sta SCREEN,x
        dex
        bpl @top
        rts

; The ROM's characters, copied, with ours at the end.
letters:
        lda #$33
        sta 1
        lda #0
        sta pointer
        sta where
        lda #$D0
        sta pointer+1
        lda #>FONT
        sta where+1
        ldx #8
        ldy #0
@copy   lda (pointer),y
        sta (where),y
        iny
        bne @copy
        inc pointer+1
        inc where+1
        dex
        bne @copy
        lda #$37
        sta 1
        ldx #127
        lda #0
        sta slowAt
        sta fastAt
@clear  sta SLOW,x
        dex
        bpl @clear
        ldx #7
@ship   lda little,x
        sta FONT + $DE * 8,x
        dex
        bpl @ship
        rts

        .include "lib/music.asm"

heading  .screen "meteors!"
heading2 .screen "press fire, or space, to play "
heading3 .screen "joystick in port 2, or cursors"
overText .screen "game over"
status  .screen " score 000000 best 000000      level 1 "
little  .byte $FF ^ $18, $FF ^ $18, $FF ^ $3C, $FF ^ $3C, $FF ^ $7E, $FF ^ $FF, $FF ^ $DB, $FF ^ $81
stones  .byte 8, 9, 10, 12, 15, 8, 10, 5
sixth   .byte 0, 30, 62, 94, 126, 158, 190
slowAt  .byte 0
fastAt  .byte 0

; Eight of each, for the eight sprites: the ship, six meteors and the shot.
shipX   .byte 86
rx      = shipX
        .fill 6, 0
shotX   .byte 0
shipY   .byte 212
ry      = shipY
        .fill 6, 0
shotY   .byte 0
colour  .byte 3, 8, 9, 10, 12, 15, 8, 7
state   .fill 8, 0              ; 0 is falling, or it's how much of the bang there is to go
speed   .fill 8, 0
part    .fill 8, 0
shotOn  .byte 0
rowOf   .byte 0, 1, 2, 3, 4, 5, 6, 7, 0, 1, 2, 3, 4, 5, 6, 7, 0, 1, 2, 3, 4, 5, 6, 7
; For each column of the sky: where its star is in the strip, or none; and 8 if it's a fast one.
depths
        .byte 7, 2, 0, 3, 6, 255, 1, 0, 255, 1, 255, 3, 3, 5, 0, 1, 2, 0, 255, 255
        .byte 1, 255, 7, 255, 3, 6, 1, 6, 255, 3, 1, 2, 2, 0, 255, 0, 255, 4, 255, 2
fasts
        .byte 8, 0, 0, 0, 0, 0, 0, 8, 0, 0, 0, 8, 0, 8, 8, 0, 0, 0, 0, 0
        .byte 0, 0, 8, 0, 0, 0, 0, 8, 0, 0, 0, 8, 0, 0, 0, 0, 0, 8, 0, 8

        .org SPRITES
aShip
        .byte %00000000, %00011000, %00000000
        .byte %00000000, %00011000, %00000000
        .byte %00000000, %00111100, %00000000
        .byte %00000000, %00111100, %00000000
        .byte %00000000, %00111100, %00000000
        .byte %00000000, %01100110, %00000000
        .byte %00000000, %01100110, %00000000
        .byte %00000000, %11100111, %00000000
        .byte %00000000, %11111111, %00000000
        .byte %00010000, %11111111, %00001000
        .byte %00010001, %11111111, %10001000
        .byte %00010011, %11111111, %11001000
        .byte %00011011, %11111111, %11011000
        .byte %00111111, %11111111, %11111100
        .byte %01111111, %11111111, %11111110
        .byte %11111111, %11111111, %11111111
        .byte %11111101, %11111111, %10111111
        .byte %11110000, %11111111, %00001111
        .byte %11000000, %01111110, %00000011
        .byte %00000000, %01100110, %00000000
        .byte %00000000, %01100110, %00000000
        .byte 0
aShot
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00111100, %00000000
        .byte %00000000, %00111100, %00000000
        .byte %00000000, %00111100, %00000000
        .byte %00000000, %00101000, %00000000
        .byte %00000000, %00101000, %00000000
        .byte %00000000, %00101000, %00000000
        .byte %00000000, %00101000, %00000000
        .byte %00000000, %00101000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte 0
aRock
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00001010, %00000000
        .byte %00000000, %00101010, %00000000
        .byte %00000000, %10101010, %10000000
        .byte %00000011, %10011010, %10000000
        .byte %00000010, %10101010, %01100000
        .byte %00001010, %10101010, %10100000
        .byte %00001010, %10101010, %10100000
        .byte %00001010, %10101010, %10100000
        .byte %00001001, %10101010, %10100000
        .byte %00101010, %10100110, %10100100
        .byte %00101010, %10101010, %10010100
        .byte %00101010, %10101010, %01010100
        .byte %00101010, %10101010, %01010000
        .byte %00011010, %10101001, %01010000
        .byte %00001010, %01100101, %01010000
        .byte %00001010, %10100101, %01010000
        .byte %00000010, %10010101, %01000000
        .byte %00000000, %01010101, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte 0
aRock2
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %10000000, %00000000
        .byte %00000010, %11101000, %00000000
        .byte %00001011, %10101010, %10000000
        .byte %00001010, %10101010, %10100000
        .byte %00000110, %10101010, %10100000
        .byte %00001010, %10011010, %10100000
        .byte %00001010, %10101010, %01100000
        .byte %00001010, %10101010, %10101000
        .byte %00001010, %10101010, %10100100
        .byte %00001010, %10101010, %10100000
        .byte %00001001, %10101010, %10010100
        .byte %00001010, %10100110, %01010100
        .byte %00001010, %10101010, %01010100
        .byte %00001010, %10101001, %01010100
        .byte %00001010, %10100101, %01010000
        .byte %00000010, %10100101, %01010000
        .byte %00000010, %01010101, %01010000
        .byte %00000010, %01010100, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte 0
aBang1
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00001100, %00000000
        .byte %00000000, %00110010, %00000000
        .byte %00000000, %11101111, %11000000
        .byte %00000000, %11111111, %00000000
        .byte %00000000, %11111111, %11000000
        .byte %00000011, %00101010, %11000000
        .byte %00000000, %10111110, %00000000
        .byte %00000000, %11111111, %00000000
        .byte %00000000, %00110000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte 0
aBang2
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %10111100, %11000000
        .byte %00000010, %11100000, %10000000
        .byte %00000010, %10000011, %11000000
        .byte %00000010, %00101010, %10000000
        .byte %00001010, %10000000, %00000000
        .byte %00001011, %00000010, %10000000
        .byte %00000000, %00000000, %10100000
        .byte %00000010, %10101100, %10000000
        .byte %00000000, %00100000, %00000000
        .byte %00000000, %00101110, %10000000
        .byte %00000000, %00001110, %00000000
        .byte %00000000, %00101000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte 0
aBang3
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %01000000, %00000000
        .byte %00000000, %00000101, %00100000
        .byte %00000010, %10100000, %00000000
        .byte %00000000, %10100010, %00100000
        .byte %00001000, %10000110, %00000000
        .byte %00000000, %00000010, %00000000
        .byte %00000010, %10000000, %10000000
        .byte %00000010, %01000000, %00010000
        .byte %00000000, %00000000, %10000100
        .byte %00010000, %10000000, %00000000
        .byte %00000000, %01001000, %00000000
        .byte %00000000, %00100100, %01100000
        .byte %00001000, %00001000, %00000000
        .byte %00000000, %00100000, %00000000
        .byte %00000000, %00001000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte 0
aBang4
        .byte %00000000, %00010000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %10000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00001000
        .byte %00010000, %00100101, %00000000
        .byte %00000000, %00000000, %01000000
        .byte %00100110, %00000000, %00100000
        .byte %00000000, %00000000, %00000000
        .byte %00000001, %00000000, %00001000
        .byte %01100000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00100010, %00000000, %01001000
        .byte %00000100, %00000000, %00000000
        .byte %00000001, %00000000, %00001000
        .byte %00000000, %00000000, %00010000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %01000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte 0
