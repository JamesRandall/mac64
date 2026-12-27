//! SID tunes: a PSID file has only a tune's code, so this gives it something small to run in.

use crate::asm;
use crate::expr::Scope;

pub struct Tune {
    pub title: String,
    pub author: String,
    pub released: String,
    pub songs: u16,
    pub first: u16,
    pub newer: bool,
    pub ntsc: bool,
    pub load: u16,
    pub data: Vec<u8>,
    init: u16,
    play: u16,
    speed: u32,
    /// Written for a real C64, or for its BASIC.
    real: bool,
    basic: bool,
}

struct Nothing;
impl Scope for Nothing {
    fn name(&self, _: &str) -> Option<i64> {
        None
    }
    fn read(&self, _: u32, _: u32) -> u32 {
        0
    }
}

impl Tune {
    pub fn is(d: &[u8]) -> bool {
        d.starts_with(b"PSID") || d.starts_with(b"RSID")
    }
    pub fn open(d: &[u8]) -> Result<Tune, String> {
        let bad = || String::from("That tune’s file is damaged.");
        let be = |at: usize| d.get(at..at + 2).map(|b| u16::from_be_bytes([b[0], b[1]])).ok_or_else(bad);
        // (Its words are in Windows' version of Latin 1, near enough.)
        let words = |at: usize| d.get(at..at + 32).map(|b| b.iter().take_while(|c| **c != 0).map(|c| *c as char).collect::<String>().trim().to_string()).ok_or_else(bad);
        let (version, start, mut load) = (be(4)?, be(6)? as usize, be(8)?);
        let mut data = d.get(start..).ok_or_else(bad)?;
        if load == 0 {
            load = u16::from_le_bytes([*data.first().ok_or_else(bad)?, *data.get(1).ok_or_else(bad)?]);
            data = &data[2..];
        }
        let flags = if version >= 2 { be(0x76)? } else { 0 };
        let init = be(10)?;
        let real = d.starts_with(b"RSID");
        if data.is_empty() || load as usize + data.len() > 0x10000 {
            return Err(bad());
        }
        Ok(Tune {
            title: words(0x16)?, author: words(0x36)?, released: words(0x56)?, songs: be(14)?.clamp(1, 256), first: be(16)?.max(1), newer: flags >> 4 & 3 == 2, ntsc: flags >> 2 & 3 == 2, load, data: data.to_vec(),
            init: if init == 0 { load } else { init }, play: be(12)?, speed: (be(0x12)? as u32) << 16 | be(0x14)? as u32, real, basic: real && flags & 2 != 0,
        })
    }

    /// Whether it's to be run as a BASIC program.
    pub fn is_basic(&self) -> bool {
        self.basic
    }

    /// What plays it, and where that starts: a page the tune doesn't use. SPACE goes on to the next song.
    pub fn player(&self, song: u16) -> Result<(u16, Vec<u8>), String> {
        let end = self.load as usize + self.data.len();
        let at = [0xC000usize, 0xCF00, 0x0800, 0x9F00, 0x0340, 0x7F00, 0x4000, 0x1000, 0x2000].into_iter().find(|p| p + 0x100 <= self.load as usize || *p >= end).unwrap_or(0x0340);
        // (Which ROMs are out of its way.)
        let bank = |a: u16| match a {
            0xD000..=0xDFFF => 0x34,
            0xE000.. => 0x35,
            0xA000.. => 0x36,
            _ => 0x37,
        };
        let top = end - 1;
        let bank = bank(self.init).min(bank(self.play)).min(if self.real { 0x37 } else { bank(top.min(0xCFFF) as u16) });
        let timer = if self.speed >> (song.min(32) - 1) & 1 != 0 { 1 } else { 0 };
        let source = format!(
            "
start:  sei
        cld
        ldx #$FF
        txs
        lda #$7F
        sta $DC0D
        sta $DD0D
        lda $DC0D
        lda #0
        sta $D01A
        ldx #24
quiet:  sta $D400,x
        dex
        bpl quiet
        lda #15
        sta $D418
        .if {play}
        lda #<irq
        ldx #>irq
        sta $0314
        stx $0315
        lda #<raw
        ldx #>raw
        sta $FFFE
        stx $FFFF
        .endif
        lda #{bank}
        sta 1
        lda song
        ldx #0
        ldy #0
        jsr {init}
        lda #{outside}
        sta 1
        .if {play}
        sei
        .if {timer}
        lda #$81
        sta $DC0D
        lda #1
        sta $DC0E
        .else
        lda #0
        sta $D012
        lda #$1B
        sta $D011
        lda #1
        sta $D01A
        lda #$FF
        sta $D019
        .endif
        .endif
        cli
wait:   lda #$7F
        sta $DC00
        lda $DC01
        and #$10
        bne wait
hold:   lda $DC01
        and #$10
        beq hold
        ldx song
        inx
        cpx #{songs}
        bcc next
        ldx #0
next:   stx song
        jmp start
raw:    pha
        txa
        pha
        tya
        pha
irq:    lda $D019
        sta $D019
        lda $DC0D
        lda 1
        pha
        lda #{bank}
        sta 1
        jsr {play}
        pla
        sta 1
        pla
        tay
        pla
        tax
        pla
        rti
song:   .byte {song}
",
            init = self.init, outside = bank.max(0x35), play = self.play, songs = self.songs.min(255), song = (song.max(1) - 1) as u8
        );
        let p = asm::assemble(&source, at as u16, &Nothing)?;
        Ok((at as u16, p.lines.iter().flat_map(|l| l.bytes.clone()).collect()))
    }
}
