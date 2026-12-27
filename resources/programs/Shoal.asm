; Shoal: thirty-two fish, from a chip that has eight sprites.
;
; Written for Mac64, to be taken apart. Once the beam's past a sprite, the sprite can be moved further down
; the screen and drawn again. So each frame the fish are sorted by height; the highest eight are drawn; then, as
; each of those is finished with, an interrupt gives its sprite to the next fish down.

        .include "lib/c64.asm"

FISH    = 32
SPRITES = $3000
WIDTH   = 346                   ; where they come back to the other side

next    = $02                   ; the next fish to be given a sprite, from the top
which   = $03
due     = $04                   ; the main program's turn
time    = $05
temp    = $06
high    = $07
pointer = $08

        .org $0801
        .basic
        .run start

start:
        sei
        lda #$7F
        sta CIA1+13
        sta CIA2+13
        lda CIA1+13
        lda CIA2+13
        lda #$35                ; no ROMs
        sta 1
        jsr picture
        jsr music_start
        lda #0
        sta due
        sta time
        jsr sort
        jsr sort
        jsr list
        lda #<top
        sta $FFFE
        lda #>top
        sta $FFFF
        lda #<nothing
        sta $FFFA
        lda #>nothing
        sta $FFFB
        lda #1
        sta VICWANTS
        lda #$1B
        sta CONTROL1
        lda #40
        sta RASTER
        lda #$FF
        sta VICIRQ
        cli

; Once a frame, when the last fish has its sprite.
main:
        lda due
        beq main
        lda #0
        sta due
        inc time
        jsr music
        jsr swim
        jsr sort
        jsr list
        jmp main

; Moves every fish.
swim:
        ldx #FISH - 1
@fish   lda speed,x
        bmi @left
        clc
        adc xLow,x
        sta xLow,x
        lda xHigh,x
        adc #0
        sta xHigh,x
        beq @height
        lda xLow,x
        cmp #<WIDTH
        bcc @height
        lda #0
        sta xLow,x
        sta xHigh,x
        beq @height
@left   clc
        adc xLow,x
        sta xLow,x
        lda xHigh,x
        adc #$FF
        sta xHigh,x
        bpl @height
        lda #<WIDTH - 1
        sta xLow,x
        lda #>WIDTH
        sta xHigh,x
@height lda place,x             ; it goes up and down a little as it goes
        clc
        adc time
        tay
        lda depth,x
        clc
        adc wave,y
        sta yNow,x
        dex
        bpl @fish
        rts
nothing rti

; Puts "order" in order, highest first. It hardly changes from one frame to the next, so moving each up past
; any that it's now above is quick.
sort:
        ldx #1
@each   lda order,x
        sta which
        tay
        lda yNow,y
        sta temp
        stx high
@up     ldy order-1,x
        lda yNow,y
        cmp temp
        bcc @here
        beq @here
        tya
        sta order,x
        dex
        bne @up
@here   lda which
        sta order,x
        ldx high
        inx
        cpx #FISH
        bne @each
        rts

; Everything the interrupts will need, in the order they'll need it.
list:
        ldx #FISH - 1
@each   ldy order,x
        lda yNow,y
        sta listY,x
        lda xLow,y
        sta listX,x
        lda xHigh,y
        sta listHigh,x
        lda hues,y
        sta listColour,x
        lda speed,y             ; which way it faces, and its tail
        asl
        lda #0
        rol
        asl
        sta temp
        tya
        asl
        asl
        adc time
        lsr
        lsr
        lsr
        and #1
        ora temp
        ora #SPRITES / 64
        sta listShape,x
        dex
        bpl @each
        rts

; Above them all: the first eight have the sprites.
top:
        pha
        txa
        pha
        tya
        pha
        ldx #0
@each   jsr give
        inx
        cpx #8
        bne @each
        stx next
        jmp ask

; A sprite's finished with, and perhaps more than one.
again:
        pha
        txa
        pha
        tya
        pha
@more   ldx next
        jsr give
        inx
        stx next
        cpx #FISH
        beq last
        lda listY-8,x           ; when's the next one free? Now, or as good as?
        clc
        adc #22
        sec
        sbc RASTER
        bcc @more
        cmp #3
        bcc @more
ask     ldx next
        lda listY-8,x
        clc
        adc #22
        sta RASTER
        lda #<again
        ldx #>again
done    sta $FFFE
        stx $FFFF
        lda #1
        sta VICIRQ
        pla
        tay
        pla
        tax
        pla
        rti
last    inc due
        lda #40
        sta RASTER
        lda #<top
        ldx #>top
        jmp done

; Gives fish X of the list its sprite.
give:
        txa
        and #7
        tay
        lda listColour,x
        sta SPRITECOLOUR,y
        lda listShape,x
        sta POINTERS,y
        lda SPRITEXHI
        and without,y
        sta SPRITEXHI
        lda listHigh,x
        beq @low
        lda SPRITEXHI
        ora with,y
        sta SPRITEXHI
@low    tya
        asl
        tay
        lda listX,x
        sta SPRITEX,y
        lda listY,x
        sta SPRITEY,y
        rts

; The sea, its bed, and what grows there.
picture:
        lda #14
        sta BORDER
        lda #6
        sta BACK
        ldx #0
@clear  lda #32
        sta SCREEN,x
        sta SCREEN+$100,x
        sta SCREEN+$200,x
        sta SCREEN+$2E8,x
        lda #5
        sta COLOURS,x
        sta COLOURS+$100,x
        sta COLOURS+$200,x
        sta COLOURS+$2E8,x
        inx
        bne @clear
        ldx #39
@sea    lda #160                ; the surface, with waves under it
        sta SCREEN,x
        txa
        and #3
        tay
        lda ripple,y
        sta SCREEN+40,x
        lda #14
        sta COLOURS,x
        sta COLOURS+40,x
        lda words,x
        ora #128
        sta SCREEN+24*40,x
        lda #8
        sta COLOURS+24*40,x
        lda bed,x
        sta SCREEN+23*40,x
        lda #8
        sta COLOURS+23*40,x
        dex
        bpl @sea
        ldx #0                  ; each weed is a column, a height and a colour
@weed   lda weeds,x
        bmi @planted
        clc
        adc #<(SCREEN+23*40)
        sta pointer
        lda #>(SCREEN+23*40)
        adc #0
        sta pointer+1
        ldy weeds+1,x
        lda weeds+2,x
        sta temp
@stalk  sty which
        ldy #0
        tya
        lda which
        and #1
        clc
        adc #40                 ; ( and ), which join
        sta (pointer),y
        lda pointer+1
        pha
        clc
        adc #>(COLOURS-SCREEN)
        sta pointer+1
        lda temp
        sta (pointer),y
        pla
        sta pointer+1
        lda pointer
        sec
        sbc #40
        sta pointer
        bcs @same
        dec pointer+1
@same   ldy which
        dey
        bne @stalk
        inx
        inx
        inx
        bne @weed
@planted
        lda #$15
        sta MEMORY
        lda #$FF
        sta SPRITEON
        sta SPRITEMULTI
        lda #%10101010          ; every other one swims behind the weeds
        sta SPRITEBEHIND
        lda #0
        sta SPRITEXHI
        sta SPRITEWIDE
        sta SPRITETALL
        sta $D025               ; black, for eyes
        lda #1
        sta $D026               ; and white
        rts

        .include "lib/music.asm"

ripple  .byte $78, $E2, $78, $77
words   .screen "     eight sprites, thirty-two fish     "
with    .byte 1, 2, 4, 8, 16, 32, 64, 128
without .byte 254, 253, 251, 247, 239, 223, 191, 127
weeds   .byte 2, 7, 5, 4, 4, 13, 11, 9, 5, 12, 5, 13, 19, 3, 5, 26, 8, 13, 27, 10, 5, 29, 4, 5, 35, 6, 13, 37, 9, 5, $FF
bed
        .byte 121, 100, 121, 100, 111, 98, 111, 111, 100, 121, 121, 111, 100, 100, 121, 100
        .byte 100, 111, 100, 100, 98, 111, 111, 100, 100, 121, 121, 111, 98, 111, 121, 98
        .byte 98, 98, 121, 111, 100, 100, 111, 121
depth
        .byte 62, 67, 71, 76, 80, 85, 90, 94, 99, 103, 108, 113, 117, 122, 126, 131
        .byte 136, 140, 145, 149, 154, 159, 163, 168, 172, 177, 182, 186, 191, 195, 200, 205
speed
        .byte 1, 2, 1, 3, 255, 254, 1, 253, 2, 255, 1, 254, 1, 2, 1, 3
        .byte 255, 254, 1, 253, 2, 255, 1, 254, 1, 2, 1, 3, 255, 254, 1, 253
hues
        .byte 7, 15, 13, 14, 3, 10, 4, 8, 7, 15, 13, 14, 3, 10, 4, 8
        .byte 7, 15, 13, 14, 3, 10, 4, 8, 7, 15, 13, 14, 3, 10, 4, 8
place
        .byte 0, 67, 134, 201, 12, 79, 146, 213, 24, 91, 158, 225, 36, 103, 170, 237
        .byte 48, 115, 182, 249, 60, 127, 194, 5, 72, 139, 206, 17, 84, 151, 218, 29
xLow
        .byte 0, 113, 226, 83, 106, 219, 76, 99, 212, 69, 92, 205, 62, 85, 198, 55
        .byte 78, 191, 48, 71, 184, 41, 64, 177, 34, 57, 170, 27, 50, 163, 20, 43
xHigh
        .byte 0, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1
        .byte 0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0
order
        .byte 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15
        .byte 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31
yNow    .fill FISH, 0
listX   .fill FISH, 0
listHigh .fill FISH, 0
listY   .fill FISH, 0
listColour .fill FISH, 0
listShape .fill FISH, 0
        .align 256
wave
        .byte 8, 8, 8, 9, 9, 9, 9, 9, 10, 10, 10, 10, 10, 11, 11, 11
        .byte 11, 11, 11, 12, 12, 12, 12, 12, 12, 13, 13, 13, 13, 13, 13, 14
        .byte 14, 14, 14, 14, 14, 14, 14, 15, 15, 15, 15, 15, 15, 15, 15, 15
        .byte 15, 15, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16
        .byte 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 15
        .byte 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 14, 14, 14, 14, 14, 14
        .byte 14, 14, 13, 13, 13, 13, 13, 13, 12, 12, 12, 12, 12, 12, 11, 11
        .byte 11, 11, 11, 11, 10, 10, 10, 10, 10, 9, 9, 9, 9, 9, 8, 8
        .byte 8, 8, 8, 7, 7, 7, 7, 7, 6, 6, 6, 6, 6, 5, 5, 5
        .byte 5, 5, 5, 4, 4, 4, 4, 4, 4, 3, 3, 3, 3, 3, 3, 2
        .byte 2, 2, 2, 2, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1
        .byte 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0
        .byte 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1
        .byte 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2
        .byte 2, 2, 3, 3, 3, 3, 3, 3, 4, 4, 4, 4, 4, 4, 5, 5
        .byte 5, 5, 5, 5, 6, 6, 6, 6, 6, 7, 7, 7, 7, 7, 8, 8

; The fish: two pictures facing right, then two facing left. 01 is black, 10 its own colour and 11 white.
        .org SPRITES
right
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00101000, %00000000
        .byte %00000000, %10101010, %00000000
        .byte %10000010, %10101010, %10100000
        .byte %10100010, %10111010, %10101000
        .byte %10101010, %10111010, %11011010
        .byte %00101010, %10101110, %11111010
        .byte %00101010, %10101110, %10101010
        .byte %10101010, %10111010, %10100101
        .byte %10100010, %10111010, %10101000
        .byte %10000010, %10101010, %10100000
        .byte %00000000, %10111111, %00000000
        .byte %00000000, %00101000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte 0
rightToo
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00101000, %00000000
        .byte %00000000, %10101010, %00000000
        .byte %00100010, %10101010, %10100000
        .byte %00100010, %10111010, %10101000
        .byte %00101010, %10111010, %11011010
        .byte %00101010, %10101110, %11111010
        .byte %00101010, %10101110, %10101010
        .byte %00101010, %10111010, %10100101
        .byte %00100010, %10111010, %10101000
        .byte %00100010, %10101010, %10100000
        .byte %00000000, %10111111, %00000000
        .byte %00000000, %00101000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte 0
left
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00101000, %00000000
        .byte %00000000, %10101010, %00000000
        .byte %00001010, %10101010, %10000010
        .byte %00101010, %10101110, %10001010
        .byte %10100111, %10101110, %10101010
        .byte %10101111, %10111010, %10101000
        .byte %10101010, %10111010, %10101000
        .byte %01011010, %10101110, %10101010
        .byte %00101010, %10101110, %10001010
        .byte %00001010, %10101010, %10000010
        .byte %00000000, %11111110, %00000000
        .byte %00000000, %00101000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte 0
leftToo
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00101000, %00000000
        .byte %00000000, %10101010, %00000000
        .byte %00001010, %10101010, %10001000
        .byte %00101010, %10101110, %10001000
        .byte %10100111, %10101110, %10101000
        .byte %10101111, %10111010, %10101000
        .byte %10101010, %10111010, %10101000
        .byte %01011010, %10101110, %10101000
        .byte %00101010, %10101110, %10001000
        .byte %00001010, %10101010, %10001000
        .byte %00000000, %11111110, %00000000
        .byte %00000000, %00101000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte %00000000, %00000000, %00000000
        .byte 0
