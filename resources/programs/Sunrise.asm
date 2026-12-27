; Sunrise: colour bars, bobbing letters, a scroller and a tune.
;
; Written for Mac64, to be taken apart. Open it in the debugger and step through a frame.
;
; The bars change the border's colour and the background's together, once on every line of the picture. The
; processor has 63 cycles to a line, and changes have to be made while the beam's off the edge of the picture, so
; it all hangs on knowing exactly where the beam is: see “steady”.

        .include "lib/c64.asm"

ZONE    = 48                    ; the first line of the bars
LINES   = 112                   ; and how many there are
TEXT    = 163                   ; the screen's own rows of text come out here, below the bars
ROW     = SCREEN + 9 * 40
SPRITES = $3000                 ; eight letters, 64 bytes each

phase   = $02
fine    = $03                   ; the scroller's place, in pixels
next    = $04                   ; and in letters (two bytes)
count   = $06
work    = $08
colour  = $0A
saveA   = $0C
saveX   = $0D
saveY   = $0E

        .org $0801
        .basic                  ; a line of BASIC that starts it
        .run start

start:
        sei
        lda #$7F                ; no more interrupts from the timers
        sta CIA1+13
        sta CIA2+13
        lda CIA1+13
        lda CIA2+13
        jsr letters             ; (which needs the characters, before they're banked out)
        lda #$35                ; the ROMs out of the way, so interrupts come straight here
        sta 1
        jsr picture
        jsr music_start
        lda #0
        sta phase
        sta fine
        sta $3FFF               ; what's drawn where there's nothing to draw
        lda #<message
        sta next
        lda #>message
        sta next+1

        lda #<bars
        sta $FFFE
        lda #>bars
        sta $FFFF
        lda #<nothing
        sta $FFFA
        lda #>nothing
        sta $FFFB
        lda #1
        sta VICWANTS
        lda #ZONE - 3
        sta RASTER
        lda #$1B
        sta CONTROL1
        lda #$FF
        sta VICIRQ
        cli
wait    jmp wait                ; everything else happens in interrupts

nothing rti

; At the top of the bars. An interrupt comes when an instruction's finished, which can be seven cycles late, and
; that would show. So this asks for another on the next line, and waits for it among instructions that take only two.
bars:
        sta saveA
        stx saveX
        sty saveY
        lda #<steady
        sta $FFFE
        lda #>steady
        sta $FFFF
        inc RASTER
        lda #1
        sta VICIRQ
        tsx
        cli
        .repeat 24
        nop
        .endrepeat

; Now it's at most one cycle out. The last is found by looking at the line number just as it changes.
steady:
        txs                     ; (the interrupt that was interrupted is forgotten)
        ldx #8
@settle dex
        bne @settle
        nop
        bit $EA
        lda #ZONE - 2
        cmp RASTER
        beq @even               ; a branch takes a cycle more when it's taken
@even
        ldx #9
@over   dex
        bne @over
        nop
        nop
        ldy #0
        ; 63 cycles for each line. Every line's told that its row of letters hasn't come yet, by moving the picture
        ; down by one: otherwise every eighth line, the VIC-II would take 40 of them to look the letters up.
line:
        lda sky,y               ; 4
        sta BORDER              ; 4
        sta BACK                ; 4
        lda down,y              ; 4
        sta CONTROL1            ; 4
        ldx #6                  ; 2
@idle   dex                     ; 29, going round six times
        bne @idle
        bit $EA                 ; 3
        nop                     ; 2
        iny                     ; 2
        cpy #LINES              ; 2
        bne line                ; 3, except the last

        bit $EA
        lda #6
        sta BORDER
        sta BACK
        lda #$1B
        sta CONTROL1
        lda #<scroller
        ldx #>scroller
        ldy #TEXT + 70
        jmp done

; Above the scroller: the picture's shifted sideways for its row alone.
scroller:
        sta saveA
        stx saveX
        sty saveY
        lda fine
        and #7
        sta CONTROL2            ; (and 38 columns, so letters come and go at the edges)
        lda #<below
        ldx #>below
        ldy #TEXT + 80
        jmp done

; Below it there's time to get the next picture ready.
below:
        sta saveA
        stx saveX
        sty saveY
        lda #8
        sta CONTROL2
        inc phase
        jsr music
        jsr scroll
        jsr bob
        jsr paint
@off    bit CONTROL1            ; until the beam's off the bottom: line 300, or 256 and 44
        bpl @black
        lda RASTER
        cmp #44
        bcc @off
@black  lda #0
        sta BORDER
        sta BACK
        lda #<bars
        ldx #>bars
        ldy #ZONE - 3

; Asks for the next interrupt: its place in A and X, and its line in Y.
done:
        sta $FFFE
        stx $FFFF
        sty RASTER
        lda #1
        sta VICIRQ
        lda saveA
        ldx saveX
        ldy saveY
        rti

; Moves the message along by two pixels, or by a letter once it's gone eight.
scroll:
        lda fine
        sec
        sbc #2
        and #7
        sta fine
        cmp #6
        bne @done
        ldx #0
@move   lda ROW+1,x
        sta ROW,x
        inx
        cpx #39
        bne @move
        ldy #0
        lda (next),y
        bne @letter
        lda #<message
        sta next
        lda #>message
        sta next+1
        lda (next),y
@letter sta ROW+39
        inc next
        bne @done
        inc next+1
@done   rts

; Puts the letters where the wave has got to.
bob:
        ldx #0
        ldy #0
@each   txa
        asl
        asl
        asl
        adc phase
        adc phase
        stx work
        tax
        lda wave,x
        lsr
        lsr
        clc
        adc #TEXT + 5
        sta SPRITEY,y
        iny
        iny
        ldx work
        inx
        cpx #8
        bne @each
        rts

; Draws the sky, and over it five bars, back to front.
paint:
        ldx #LINES - 1
@clear  lda dawn,x
        sta sky,x
        dex
        bpl @clear
        lda #4
        sta count
@bar    ldx count
        lda paletteLow,x
        sta colour
        lda paletteHigh,x
        sta colour+1
        txa
        asl
        asl
        asl
        asl
        asl
        adc phase
        tax
        lda wave,x              ; 0 to 63
        clc
        adc count
        tax
        ldy #0
@line   lda (colour),y
        sta sky + 14,x
        inx
        iny
        cpy #15
        bne @line
        dec count
        bpl @bar
        rts

; The words that keep still, and the colours of the one that doesn't.
picture:
        ldx #0
@clear  lda #32
        sta SCREEN,x
        sta SCREEN+$100,x
        sta SCREEN+$200,x
        sta SCREEN+$2E8,x
        lda #14
        sta COLOURS,x
        sta COLOURS+$100,x
        sta COLOURS+$200,x
        sta COLOURS+$2E8,x
        inx
        bne @clear
        ldx #39
@tint   lda tints,x
        sta COLOURS + 9 * 40,x
        dex
        bpl @tint
        lda #$15
        sta MEMORY
        ldx #7
        ldy #14
@sprite txa
        clc
        adc #SPRITES / 64
        sta POINTERS,x
        lda bright,x
        sta SPRITECOLOUR,x
        lda across,x
        sta SPRITEX,y
        dey
        dey
        dex
        bpl @sprite
        lda #%11000000          ; the last two are past 255
        sta SPRITEXHI
        lda #0
        sta SPRITEBEHIND
        sta SPRITEMULTI
        lda #$FF
        sta SPRITEWIDE
        sta SPRITETALL
        sta SPRITEON
        rts

; Makes sprites of letters: the ROM's characters, with every pixel twice as wide and tall.
letters:
        lda #$33                ; the characters, where the chips' registers usually are
        sta 1
        ldx #0
@clear  lda #0
        sta SPRITES,x
        sta SPRITES+$100,x
        inx
        bne @clear
        lda #<SPRITES
        sta colour
        lda #>SPRITES
        sta colour+1
        lda #0
        sta count
@letter ldx count
        lda #$D0 / 8
        sta work+1
        lda title,x
        asl                     ; eight bytes to a character
        rol work+1
        asl
        rol work+1
        asl
        rol work+1
        sta work
        ldx #0                  ; which line of the character
@row    txa
        tay
        lda (work),y
        pha
        txa                     ; it's six bytes on for each: two lines of three
        asl
        sta phase
        asl
        adc phase
        adc #6                  ; (and two lines down, to be in the middle)
        tay
        pla
        pha
        lsr
        lsr
        lsr
        lsr
        jsr @wide
        pla
        and #15
        iny
        jsr @wide
        inx
        cpx #8
        bne @row
        lda colour
        clc
        adc #64
        sta colour
        bcc @same
        inc colour+1
@same   inc count
        lda count
        cmp #8
        bne @letter
        lda #$37
        sta 1
        rts
; Four pixels, as eight, on this line and the next.
@wide   stx phase
        tax
        lda twice,x
        ldx phase
        sta (colour),y
        pha
        tya
        clc
        adc #3
        tay
        pla
        sta (colour),y
        dey
        dey
        dey
        rts

        .include "lib/music.asm"

title   .screen "sunrise!"
across  .byte 42, 78, 114, 150, 186, 222, 2, 38
bright  .byte 7, 13, 3, 14, 4, 10, 15, 1
twice   .byte $00, $03, $0C, $0F, $30, $33, $3C, $3F, $C0, $C3, $CC, $CF, $F0, $F3, $FC, $FF
tints   .byte 11, 12, 15, 15, 1, 1, 1, 1, 1, 1, 7, 7, 7, 7, 15, 15, 10, 10, 10, 10, 10, 10, 15, 15, 7, 7, 7, 7, 1, 1, 1, 1, 1, 1, 1, 1, 15, 15, 12, 11
paletteLow  .byte <gold, <rose, <sea, <leaf, <plum
paletteHigh .byte >gold, >rose, >sea, >leaf, >plum
gold    .byte 9, 9, 8, 8, 10, 7, 7, 1, 7, 7, 10, 8, 8, 9, 9
rose    .byte 9, 2, 2, 8, 10, 10, 15, 1, 15, 10, 10, 8, 2, 2, 9
sea     .byte 6, 6, 4, 14, 14, 3, 3, 1, 3, 3, 14, 14, 4, 6, 6
leaf    .byte 9, 11, 5, 5, 5, 13, 13, 1, 13, 13, 5, 5, 5, 11, 9
plum    .byte 6, 6, 4, 4, 4, 10, 15, 1, 15, 10, 4, 4, 4, 6, 6

message .screen "        good morning! this is mac64, and these are its video and sound chips, being kept to time.   "
        .screen "every colour bar is the border and the background changed together, once a line, while the beam's off the edge...   "
        .screen "the letters are eight sprites, made from the character rom...   this row moves two pixels a frame, and everything else stays where it is...   "
        .screen "press nothing, enjoy the tune, or open the debugger and see how it's done.   "
        .byte 0

        .align 256              ; tables that mustn't cross a page, or reading them would take longer
wave
        .byte 32, 32, 33, 34, 35, 35, 36, 37, 38, 38, 39, 40, 41, 41, 42, 43
        .byte 44, 44, 45, 46, 46, 47, 48, 48, 49, 50, 50, 51, 51, 52, 53, 53
        .byte 54, 54, 55, 55, 56, 56, 57, 57, 58, 58, 59, 59, 59, 60, 60, 60
        .byte 61, 61, 61, 61, 62, 62, 62, 62, 62, 63, 63, 63, 63, 63, 63, 63
        .byte 63, 63, 63, 63, 63, 63, 63, 63, 62, 62, 62, 62, 62, 61, 61, 61
        .byte 61, 60, 60, 60, 59, 59, 59, 58, 58, 57, 57, 56, 56, 55, 55, 54
        .byte 54, 53, 53, 52, 51, 51, 50, 50, 49, 48, 48, 47, 46, 46, 45, 44
        .byte 44, 43, 42, 41, 41, 40, 39, 38, 38, 37, 36, 35, 35, 34, 33, 32
        .byte 32, 31, 30, 29, 28, 28, 27, 26, 25, 25, 24, 23, 22, 22, 21, 20
        .byte 19, 19, 18, 17, 17, 16, 15, 15, 14, 13, 13, 12, 12, 11, 10, 10
        .byte 9, 9, 8, 8, 7, 7, 6, 6, 5, 5, 4, 4, 4, 3, 3, 3
        .byte 2, 2, 2, 2, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0
        .byte 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 2, 2, 2
        .byte 2, 3, 3, 3, 4, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9
        .byte 9, 10, 10, 11, 12, 12, 13, 13, 14, 15, 15, 16, 17, 17, 18, 19
        .byte 19, 20, 21, 22, 22, 23, 24, 25, 25, 26, 27, 28, 28, 29, 30, 31
dawn
        .byte 0, 0, 0, 0, 6, 0, 0, 0, 6, 0, 6, 0, 6, 6, 6, 0
        .byte 6, 6, 6, 6, 6, 6, 6, 6, 4, 6, 6, 6, 4, 6, 4, 6
        .byte 4, 4, 4, 6, 4, 4, 4, 4, 4, 4, 4, 4, 2, 4, 2, 4
        .byte 2, 4, 2, 4, 2, 2, 2, 2, 2, 2, 2, 2, 8, 2, 2, 2
        .byte 8, 2, 8, 2, 8, 8, 8, 2, 8, 8, 8, 8, 8, 8, 8, 8
        .byte 10, 8, 8, 8, 10, 8, 10, 8, 10, 10, 10, 10, 10, 10, 10, 10
        .byte 10, 10, 10, 10, 7, 10, 7, 10, 7, 10, 7, 10, 7, 7, 7, 7
; A line that isn't “bad” is one whose number's end isn't the picture's scroll: so it's always one ahead.
down
        .byte 26, 27, 28, 29, 30, 31, 24, 25, 26, 27, 28, 29, 30, 31, 24, 25
        .byte 26, 27, 28, 29, 30, 31, 24, 25, 26, 27, 28, 29, 30, 31, 24, 25
        .byte 26, 27, 28, 29, 30, 31, 24, 25, 26, 27, 28, 29, 30, 31, 24, 25
        .byte 26, 27, 28, 29, 30, 31, 24, 25, 26, 27, 28, 29, 30, 31, 24, 25
        .byte 26, 27, 28, 29, 30, 31, 24, 25, 26, 27, 28, 29, 30, 31, 24, 25
        .byte 26, 27, 28, 29, 30, 31, 24, 25, 26, 27, 28, 29, 30, 31, 24, 25
        .byte 26, 27, 28, 29, 30, 31, 24, 25, 26, 27, 28, 29, 30, 31, 24, 25
        .align 256
sky     .fill 112, 0
