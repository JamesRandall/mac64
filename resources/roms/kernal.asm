; Mac64’s changes to Open ROMs’ KERNAL (open-roms.bin, from its commit ad178dbe): the C64’s ROM here is that
; with these laid over it. They make files with secondary addresses work, and add saving to tape.
;
; Copyright (c) 2026 the Mac64 authors. Like Open ROMs itself, this is free software under the GNU Lesser
; General Public License, version 3 or later: see Licences/Open ROMs.txt.

chrout  = $FFD2
unlisten = $FFAE
listen  = $F4CD                 ; Open ROMs’ own, for a device in A
command = $FABE                 ; sends the byte in txbyte under ATN
finish  = $F647                 ; and lets ATN go
flush   = $F8A9
unlink  = $F2A1                 ; takes file Y out of the tables
saving  = $FF23                 ; “SAVING” and the name
wrongdev = $FF49
message = $E971
begin   = $FB81                 ; no interrupts, no picture to get in the way of the timing, and the motor on
stop    = $FB76                 ; and back again

fnlen   = $B7
second  = $B9
fnaddr  = $BB
from    = $C1
until   = $AE
txbyte  = $A4
fat     = $0263
sat     = $026D

; CHKIN and CHKOUT talked to a file’s logical number, not its secondary address, and wouldn’t have 1 or 0.
        .org $FC47
        jmp $FC51
        .org $FC5C
        lda sat,y
        .org $E521
        jmp $E529
        .org $E534
        lda sat,y

; A byte to send waits its turn, but it was kept where nothing looked for it.
        .org $FA12
        sta txbyte
; Telling a drive which channel to talk on asked it to open one.
        .org $F388
        ora #$60

; The colours a C64 starts with: light blue on blue, and one for each sprite.
        .org $E5A0
        jsr clear
        lda #$1B
        sta $D011
        lda #$C8
        sta $D016
        lda #$14
        sta $D018
        stx $D019               ; (X is $FF, which does to clear the interrupts.)
        ldx #14
        stx $D020
each:   lda colours - 1,x
        sta $D020,x
        dex
        bne each
        beq screen
        .org $E5C6
screen:
        .org $F285
clear:  lda #0
        ldx #$2E
wipe:   sta $D000,x
        dex
        bpl wipe
        rts
        .org $FC35
        ldx #14
        .org $EA16                      ; and the same once a tape’s loaded
        lda #14
        .org $FB30
        lda #14

; CLOSE never told the drive.
        .org $FF61
        jsr flush
        lda fat,y
        jsr listen
        lda sat,y
        and #$0F
        ora #$E0
        sta txbyte
        jsr command
        jsr finish
        jsr unlisten
        jmp unlink

; It looked for drives with a parallel cable, turning CIA 2’s interrupts off. Those routines make room for this.
        .org $E583
        bit $FE7A
        .org $E77C
        bit $FE7A
        .org $F085
        bit $FE7A

; SAVE to device 1. A pulse is a wave of one of three lengths: a bit’s two of them, and a byte starts with
; a long and a middling one, and ends with a bit that makes its ones odd.
short   = 31                    ; how many times round, for half of each
medium  = 45
long    = 61

count   = $A3
pages   = $A5
copy    = $A6
parity  = $9B
byte    = $BD
sum     = $A7
at      = $9E
start   = $AC
end     = $C3
buffer  = $033C

        .org $F5FA
        jmp tapesave

        .org $F6F9
tapesave:
        cmp #1
        beq mine
        jmp wrongdev
mine:   jsr saving
        lda $01                 ; until the keys are down
        and #$10
        beq ready
        ldx #$35                ; “PRESS PLAY ON TAPE”
        jsr message
asked:  lda $01
        and #$10
        bne asked
ready:  ldy #191                ; the header: what sort it is, where it’s from and to, and its name
        sty $C0                 ; the interrupts aren’t to start the motor again once it’s done
        lda #' '
blank:  sta buffer,y
        dey
        bne blank
        lda second
        and #1
        asl
        ora #1
        sta buffer
        ldx #1
where:  lda from,x
        sta buffer+1,x
        lda until,x
        sta buffer+3,x
        dex
        bpl where
name:   cpy fnlen               ; (Y’s 0 again)
        beq named
        lda (fnaddr),y
        sta buffer+5,y
        iny
        bne name
named:  jsr begin
        lda #<buffer
        ldx #>buffer
        sta start
        stx start+1
        lda #<(buffer+192)
        sta end
        stx end+1
        lda #$6A
        jsr block
        ldx #1
place:  lda from,x
        sta start,x
        lda until,x
        sta end,x
        dex
        bpl place
        lda #$1A
        jsr block
        jsr stop
        cli
        clc
        rts
block:  sta pages               ; a leader, then everything twice
        lda #0
        jsr leader
        lda #$80
        sta copy
again:  lda #9
        sta pages
down:   lda pages
        ora copy
        jsr write
        dec pages
        bne down
        jsr rewind
data:   ldy #0
        lda (at),y
        jsr write
        inc at
        bne same
        inc at+1
same:   lda at
        cmp end
        lda at+1
        sbc end+1
        bcc data
        lda sum
        jsr write
        jsr ending
        asl copy
        bcs again
        rts

        .org $E6BA              ; (over a loader for drives with a parallel cable)
write:  sta byte
        eor sum
        sta sum
        lda #long
        jsr pulse
        lda #medium
        jsr pulse
        lda #8
        sta count
        lda #1
        sta parity
bits:   lsr byte
        bcc zero
        inc parity
zero:   jsr bit
        dec count
        bne bits
        lsr parity
bit:    lda #short
        bcc first
        lda #medium
first:  pha
        jsr pulse
        pla
        eor #short ^ medium
pulse:  ldy #2
half:   pha
        lda $01
        eor #8
        sta $01
        pla
        tax
wait:   dex
        bne wait
        dey
        bne half
        rts

        .org $FE7A              ; (where it looked for one)
ending: lda #long
        jsr pulse
        lda #1
        sta pages
        lda #$50
leader: sta count
more:   lda #short
        jsr pulse
        dec count
        bne more
        dec pages
        bne more
        rts

        .org $E4C4              ; (after the end of BASIC)
rewind: lda start
        sta at
        lda start+1
        sta at+1
        lda #0
        sta sum
        rts

; An interrupt gets to its handler in just as many cycles as programs that count them expect.
        .org $EA53
        pha
        txa
        pha
        tya
        pha
        tsx
        lda $0104,x
        and #$10
        beq by_irq
        jmp ($0316)
by_irq: jmp ($0314)
colours:
        .byte 6, 1, 2, 3, 4, 0, 1, 2, 3, 4, 5, 6, 7
; (The last’s 12, whatever’s above it, so it can be the first of what was in the way of the next thing.)
moved:  .byte $3C, $02, $07, $00
onward: inc $C3
        bne done
        inc $C4
done:   rts

; GETIN with no key waiting said it had failed, and so BASIC's GET stopped the program.
        .org $F146
        clc

; Programs jump to two more places that they know: to look at the keyboard, and to end an interrupt.
        .org $EA87
        jmp $FF9F
        .org $E8B5
        cmp moved,x
        .org $FEBC
        pla
        tay
        pla
        tax
        pla
        rti
; What was there’s in three pieces now.
        .org $FEC2
past:   lda $C4
        cmp $AF
        bne $FEB8
        beq lower
        .org $FE95
lower:  lda $C3
        bcs $FEB9
        .org $FEB9
        cmp $AE
        rts
        .org $E9E6
        jsr onward
        jsr past
        .org $EE72
        jsr onward
        .org $EEF9
        jsr onward
        .org $F02D
        jsr past
        .org $F0A6
        jsr onward
        jsr past

        .org $F281
        sei
        jmp ($0318)
