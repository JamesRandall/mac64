; A tune on three voices, for a program to play. Call music_start once, then music fifty times a second.
; It's four bars of chords, over and over, with a melody of eight on top. Written for Mac64.
;
; Uses $F0 to $F7.

m_wait  = $F0                   ; frames until the next sixteenth
m_step  = $F1                   ; which sixteenth, of 128
m_note  = $F2                   ; what the melody's playing
m_age   = $F3                   ; and for how many frames
m_turn  = $F4                   ; which of a chord's notes
m_root  = $F5
m_temp  = $F6
m_width = $F7
TEMPO   = 6

music_start:
        ldx #24
        lda #0
@clear  sta SID,x
        dex
        bpl @clear
        ldx #7
@zero   sta m_wait,x
        dex
        bpl @zero
        lda #$FF
        sta m_step
        lda #1
        sta m_wait
        ; Bass: a short pulse. Chords: a quiet one that hangs on. Melody: slower to come and go.
        lda #$09
        sta SID+5
        lda #$40
        sta SID+6
        lda #$0A
        sta SID+12
        lda #$61
        sta SID+13
        lda #$18
        sta SID+19
        lda #$A8
        sta SID+20
        lda #$05
        sta SID+3
        lda #$02
        sta SID+10
        lda #$F1                ; the bass goes through the filter
        sta SID+23
        lda #$1C
        sta SID+24
        rts

music:
        dec m_wait
        beq @next
        jmp m_effects
@next   lda #TEMPO
        sta m_wait
        inc m_step
        lda m_step
        and #127
        sta m_step
        ; Which chord: one for every bar of sixteen, and there are four.
        lsr
        lsr
        lsr
        lsr
        and #3
        tax
        lda m_roots,x
        sta m_root
        ; The bass jumps about by octaves.
        lda m_step
        and #15
        tay
        lda m_bass,y
        bmi @noBass
        clc
        adc m_root
        tay
        lda #$40
        sta SID+4
        lda m_low,y
        sta SID
        lda m_high,y
        sta SID+1
        lda #$41
        sta SID+4
@noBass
        ; Chords are struck again on every other beat.
        lda m_step
        and #7
        cmp #4
        bne @noChord
        lda #$40
        sta SID+11
        lda #$41
        sta SID+11
@noChord
        ldy m_step
        lda m_melody,y
        beq m_effects           ; hold it
        bmi @rest
        sta m_note
        lda #0
        sta m_age
        lda #$20
        sta SID+18
        ldy m_note
        lda m_low,y
        sta SID+14
        lda m_high,y
        sta SID+15
        lda #$21
        sta SID+18
        bne m_effects
@rest   lda #$20
        sta SID+18

; What moves between the notes.
m_effects:
        ; A chord is its three notes in turn, too quick to tell apart.
        ldx m_turn
        inx
        cpx #3
        bcc @turn
        ldx #0
@turn   stx m_turn
        lda m_step
        lsr
        lsr
        lsr
        lsr
        and #3
        asl
        asl
        clc
        adc m_turn
        tax
        lda m_chords,x
        tay
        lda m_low,y
        sta SID+7
        lda m_high,y
        sta SID+8
        ; The bass's filter closes after each note.
        lda m_wait
        asl
        asl
        asl
        adc #20
        sta SID+22
        ; Pulses that change width sound like more than one.
        inc m_width
        lda m_width
        bpl @up
        eor #$FF
@up     asl
        sta SID+9
        sta SID+2
        ; The melody trembles once it's been held for a while.
        inc m_age
        lda m_age
        cmp #14
        bcc @done
        lsr
        and #3
        tax
        ldy m_note
        lda m_low,y
        clc
        adc m_wobble,x
        sta SID+14
        lda m_high,y
        adc #0
        sta SID+15
@done   rts

m_wobble .byte 0, 24, 48, 24
; The bars' chords: A minor, F, C and G. Notes are counted in semitones.
m_roots .byte 21, 17, 24, 19
m_chords .byte 45, 48, 52, 0, 41, 45, 48, 0, 43, 48, 52, 0, 43, 47, 50, 0
m_bass  .byte 0, $FF, 0, 12, $FF, 0, 12, $FF, 0, $FF, 0, 12, $FF, 7, 12, 10
; Eight bars of melody, by the sixteenth. 0 holds the note, and $FF lets it go.
m_melody
        .byte 64, 0, 0, 62, 0, 0, 60, 0, 57, 0, 0, 0, 60, 0, 62, 0
        .byte 60, 0, 0, 57, 0, 0, 53, 0, 57, 0, 0, 0, 0, 0, $FF, 0
        .byte 55, 0, 0, 60, 0, 0, 64, 0, 67, 0, 0, 64, 0, 0, 62, 0
        .byte 62, 0, 0, 59, 0, 0, 55, 0, 59, 0, 60, 0, 62, 0, 0, 0
        .byte 64, 0, 0, 69, 0, 0, 67, 0, 64, 0, 0, 0, 62, 0, 60, 0
        .byte 69, 0, 0, 67, 0, 0, 65, 0, 60, 0, 0, 0, 62, 0, 64, 0
        .byte 67, 0, 0, 0, 64, 0, 60, 0, 64, 0, 62, 0, 60, 0, 0, 0
        .byte 59, 0, 0, 0, 62, 0, 0, 0, 55, 0, 57, 0, 59, 0, $FF, 0

; Every note's frequency, eight octaves of them, for a PAL C64.
m_low
        .byte $16, $27, $39, $4B, $5F, $74, $8A, $A1, $BA, $D4, $F0, $0E
        .byte $2D, $4E, $71, $96, $BE, $E7, $14, $42, $74, $A9, $E0, $1B
        .byte $5A, $9C, $E2, $2D, $7B, $CF, $27, $85, $E8, $51, $C1, $37
        .byte $B4, $38, $C4, $59, $F7, $9D, $4E, $0A, $D0, $A2, $81, $6D
        .byte $67, $70, $89, $B2, $ED, $3B, $9C, $13, $A0, $45, $02, $DA
        .byte $CE, $E0, $11, $64, $DA, $76, $39, $26, $40, $89, $04, $B4
        .byte $9C, $C0, $23, $C8, $B4, $EB, $72, $4C, $80, $12, $08, $68
        .byte $39, $80, $45, $90, $68, $D6, $E3, $99, $00, $24, $10, $FF
m_high
        .byte $01, $01, $01, $01, $01, $01, $01, $01, $01, $01, $01, $02
        .byte $02, $02, $02, $02, $02, $02, $03, $03, $03, $03, $03, $04
        .byte $04, $04, $04, $05, $05, $05, $06, $06, $06, $07, $07, $08
        .byte $08, $09, $09, $0A, $0A, $0B, $0C, $0D, $0D, $0E, $0F, $10
        .byte $11, $12, $13, $14, $15, $17, $18, $1A, $1B, $1D, $1F, $20
        .byte $22, $24, $27, $29, $2B, $2E, $31, $34, $37, $3A, $3E, $41
        .byte $45, $49, $4E, $52, $57, $5C, $62, $68, $6E, $75, $7C, $83
        .byte $8B, $93, $9C, $A5, $AF, $B9, $C4, $D0, $DD, $EA, $F8, $FF
