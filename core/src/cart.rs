//! Cartridges, from CRT files: plain ones, and the commonest ways of switching between banks.

use crate::state::{State, Sync};
use std::sync::Arc;

const BANK: usize = 0x2000;
pub const KINDS: [(u16, &str); 14] = [
    (0, "Plain"), (1, "Action Replay"), (3, "Final Cartridge III"), (5, "Ocean"), (7, "Fun Play"), (8, "Super Games"), (10, "Epyx FastLoad"),
    (15, "Game System"), (17, "Dinamic"), (18, "Zaxxon"), (19, "Magic Desk"), (21, "COMAL-80"), (32, "EasyFlash"), (60, "GMod2"),
];

#[derive(Clone)]
pub struct Cart {
    pub kind: u16,
    pub name: String,
    /// What's at $8000 in each bank, and at $A000 or $E000.
    lo: Arc<Vec<u8>>,
    hi: Arc<Vec<u8>>,
    /// The lines as it starts: true is high, or off.
    start: (bool, bool),
    pub game: bool,
    pub exrom: bool,
    pub bank: u8,
    reg: u8,
    off: bool,
    ram: Vec<u8>,
    /// Its button's been pressed, and it's asking for the processor.
    pub nmi: bool,
    /// Epyx's comes back for a moment whenever it's touched.
    fade: u16,
    // Flash memory being programmed: how far through the commands.
    step: [u8; 2],
    flashed: bool,
    pub writes: u64,
}

impl Cart {
    pub fn is(d: &[u8]) -> bool {
        d.starts_with(b"C64 CARTRIDGE   ") || matches!(d.len(), 0x2000 | 0x4000) && d[4..9] == [0xC3, 0xC2, 0xCD, 0x38, 0x30]
    }

    pub fn open(d: &[u8]) -> Result<Cart, String> {
        let mut c = Cart { kind: 0, name: String::new(), lo: Arc::default(), hi: Arc::default(), start: (true, false), game: true, exrom: false, bank: 0, reg: 0, off: false, ram: vec![], nmi: false, fade: 0, step: [0; 2], flashed: false, writes: 0 };
        let (mut lo, mut hi) = (vec![], vec![]);
        if !d.starts_with(b"C64 CARTRIDGE   ") {
            lo = d[..BANK].to_vec();
            hi = d[BANK..].to_vec();
            c.start = (hi.is_empty(), false);
        } else {
            let bad = "That cartridge’s file is damaged.";
            let be = |at: usize, n: usize| d.get(at..at + n).map(|b| b.iter().fold(0usize, |v, b| v << 8 | *b as usize)).ok_or(bad);
            c.kind = be(0x16, 2)? as u16;
            if !KINDS.iter().any(|k| k.0 == c.kind) {
                return Err(format!("That cartridge is of a kind Mac64 doesn’t know (number {}).", c.kind));
            }
            c.start = (be(0x19, 1)? != 0, be(0x18, 1)? != 0);
            c.name = String::from_utf8_lossy(d.get(0x20..0x40).ok_or(bad)?).trim_matches(['\0', ' ']).to_string();
            let mut at = be(0x10, 4)?.max(0x40);
            while at + 16 <= d.len() && d[at..].starts_with(b"CHIP") {
                let (len, bank, load, size) = (be(at + 4, 4)?, be(at + 10, 2)?, be(at + 12, 2)?, be(at + 14, 2)?);
                let data = d.get(at + 16..at + 16 + size).ok_or(bad)?;
                at += len.max(16 + size);
                if bank >= 128 {
                    return Err(bad.into());
                }
                // (Ocean's, and the others with 8K at a time, are one row of banks wherever they say they go.)
                let one = matches!(c.kind, 5 | 7 | 15 | 17 | 19 | 60);
                for (i, part) in data.chunks(BANK).enumerate() {
                    let to = if i == 1 || load >= 0xA000 && !one { &mut hi } else { &mut lo };
                    if to.len() < (bank + 1) * BANK {
                        to.resize((bank + 1) * BANK, 0xFF);
                    }
                    for k in 0..BANK {
                        to[bank * BANK + k] = part[k % part.len()];
                    }
                    if load & 0x1FFF == 0x1000 && part.len() == 0x1000 {
                        to[bank * BANK..][..0x1000].fill(0xFF);
                    }
                }
            }
        }
        if lo.is_empty() && hi.is_empty() {
            return Err("There’s nothing in that cartridge.".into());
        }
        if c.kind == 32 {
            lo.resize(64 * BANK, 0xFF);
            hi.resize(64 * BANK, 0xFF);
        }
        c.ram = vec![0; match c.kind { 1 => BANK, 32 => 256, _ => 0 }];
        (c.lo, c.hi) = (Arc::new(lo), Arc::new(hi));
        c.reset();
        Ok(c)
    }

    pub fn kind_name(&self) -> &'static str {
        KINDS.iter().find(|k| k.0 == self.kind).map_or("Unknown", |k| k.1)
    }
    pub fn size(&self) -> usize {
        self.lo.len() + self.hi.len()
    }
    pub fn banks(&self) -> usize {
        (self.lo.len().max(self.hi.len())) / BANK
    }
    pub fn has_button(&self) -> bool {
        matches!(self.kind, 1 | 3)
    }
    /// So a state can tell it's the same cartridge.
    pub fn mark(&self) -> u32 {
        self.lo.iter().chain(self.hi.iter()).fold(0x811C_9DC5u32, |h, b| (h ^ *b as u32).wrapping_mul(0x0100_0193))
    }

    pub fn reset(&mut self) {
        (self.bank, self.reg, self.off, self.nmi, self.step) = (0, 0, false, false, [0; 2]);
        (self.game, self.exrom) = match self.kind {
            1 => (true, false),
            3 | 8 | 21 => (false, false),
            32 => (false, true),
            7 | 10 | 15 | 17 | 19 | 60 => (true, false),
            18 => (false, false),
            5 => (self.lo.len() > 0x40000 || self.start.0, false),
            _ => self.start,
        };
        self.fade = 512;
    }

    /// Its FREEZE button.
    pub fn freeze(&mut self) {
        if self.has_button() {
            (self.nmi, self.off, self.bank, self.reg, self.game, self.exrom) = (true, false, 0, 0, false, true);
        }
    }

    #[inline(always)]
    pub fn tick(&mut self) -> bool {
        if self.kind != 10 || self.fade == 0 {
            return false;
        }
        self.fade -= 1;
        if self.fade == 0 {
            self.exrom = true;
            return true;
        }
        false
    }

    fn lines(&mut self, game: bool, exrom: bool) {
        (self.game, self.exrom) = (game, exrom);
    }

    pub fn read_lo(&self, a: u16) -> u8 {
        let a = a as usize & 0x1FFF;
        if self.kind == 1 && self.reg & 0x20 != 0 {
            return self.ram[a];
        }
        let bank = if self.kind == 18 { 0 } else { self.bank as usize };
        self.lo.get(bank * BANK + a).or_else(|| self.lo.get(a)).copied().unwrap_or(0xFF)
    }
    pub fn read_hi(&self, a: u16) -> u8 {
        let a = a as usize & 0x1FFF;
        let from = if self.hi.is_empty() { &self.lo } else { &self.hi };
        from.get(self.bank as usize * BANK + a).or_else(|| from.get(a)).copied().unwrap_or(0xFF)
    }
    /// The top 4K of its high half, which is what the VIC-II sees if it's taken over.
    pub fn picture(&self) -> &[u8] {
        let from = if self.hi.is_empty() { &self.lo } else { &self.hi };
        let at = self.bank as usize * BANK + 0x1000;
        from.get(at..at + 0x1000).unwrap_or(&from[from.len() - 0x1000..])
    }
    /// Reading some of them moves things: true if the lines may have changed.
    pub fn touched(&mut self, a: u16) -> bool {
        match self.kind {
            10 => {
                self.fade = 512;
                std::mem::replace(&mut self.exrom, false)
            }
            18 if a < 0xA000 => {
                self.bank = (a >> 12 & 1) as u8;
                false
            }
            _ => false,
        }
    }
    pub fn write_lo(&mut self, a: u16, v: u8) {
        match self.kind {
            1 if self.reg & 0x20 != 0 => self.ram[a as usize & 0x1FFF] = v,
            32 => self.program(0, a, v),
            _ => {}
        }
    }
    pub fn write_hi(&mut self, a: u16, v: u8) {
        if self.kind == 32 {
            self.program(1, a, v);
        }
    }

    /// The EasyFlash's two AMD chips: programming a byte, and clearing a sector.
    fn program(&mut self, chip: usize, a: u16, v: u8) {
        let at = self.bank as usize * BANK + (a as usize & 0x1FFF);
        let s = &mut self.step[chip];
        let rom = if chip == 0 { &mut self.lo } else { &mut self.hi };
        let low = at & 0x7FF;
        *s = match (*s, low, v) {
            (3, ..) => {
                Arc::make_mut(rom)[at] &= v;
                (self.flashed, self.writes) = (true, self.writes + 1);
                0
            }
            (0 | 4, 0x555, 0xAA) => *s + 1,
            (1 | 5, 0x2AA, 0x55) => *s + 1,
            (2, 0x555, 0xA0) => 3,
            (2, 0x555, 0x80) => 4,
            (6, _, 0x30) => {
                let from = at & !0xFFFF;
                Arc::make_mut(rom)[from..from + 0x10000].fill(0xFF);
                (self.flashed, self.writes) = (true, self.writes + 1);
                0
            }
            (6, 0x555, 0x10) => {
                Arc::make_mut(rom).fill(0xFF);
                (self.flashed, self.writes) = (true, self.writes + 1);
                0
            }
            _ => 0,
        };
    }

    // The two pages of I/O it has, $DE00 and $DF00: `a` is the whole address.
    pub fn io_peek(&self, a: u16) -> Option<u8> {
        if self.off {
            return None;
        }
        let two = a & 0x100 != 0;
        match self.kind {
            1 if two => Some(self.read_lo(0x1F00 | a & 0xFF)),
            3 => Some(self.read_lo(0x1E00 | a & 0x1FF)),
            10 if two => Some(self.read_lo(0x1F00 | a & 0xFF)),
            32 if two => Some(self.ram[a as usize & 0xFF]),
            _ => None,
        }
    }
    pub fn io_read(&mut self, a: u16) -> (Option<u8>, bool) {
        let v = self.io_peek(a);
        let one = a & 0x100 == 0;
        let moved = match self.kind {
            10 if one => self.touched(a),
            15 if one => {
                self.lines(true, true);
                true
            }
            17 if one => {
                self.bank = a as u8 & 15;
                false
            }
            _ => false,
        };
        (v, moved)
    }
    /// True if the lines may have changed.
    pub fn io_write(&mut self, a: u16, v: u8) -> bool {
        let two = a & 0x100 != 0;
        if self.off {
            return false;
        }
        match self.kind {
            1 if !two => {
                self.reg = v;
                self.bank = v >> 3 & 3;
                self.lines(v & 1 == 0, v & 2 != 0);
                self.nmi &= v & 0x40 == 0;
                if v & 4 != 0 {
                    (self.off, self.nmi) = (true, false);
                    self.lines(true, true);
                }
            }
            1 if self.reg & 0x20 != 0 => self.ram[0x1F00 | a as usize & 0xFF] = v,
            3 if a & 0xFF == 0xFF && two => {
                self.bank = v & 15;
                self.lines(v & 0x20 != 0, v & 0x10 != 0);
                self.nmi = v & 0x40 == 0;
                self.off = v & 0x80 != 0;
            }
            5 if !two => self.bank = v & 0x3F,
            7 if !two => {
                self.bank = v >> 3 & 7 | (v & 1) << 3;
                let off = v & 0xC6 == 0x86;
                self.lines(true, off);
            }
            8 if two => {
                self.bank = v & 3;
                let off = v & 4 != 0;
                self.lines(off, off);
                self.off = v & 8 != 0;
            }
            15 if !two => {
                self.bank = a as u8 & 0x3F;
                self.lines(true, false);
            }
            10 if !two => return self.touched(a),
            19 if !two => {
                self.bank = v & 0x7F;
                self.lines(true, v & 0x80 != 0);
            }
            21 if !two => {
                self.bank = v & 3;
                let off = v & 0x40 != 0;
                self.lines(off, off);
            }
            32 if two => self.ram[a as usize & 0xFF] = v,
            32 if a & 2 == 0 => self.bank = v & 0x3F,
            32 => {
                self.reg = v;
                self.lines(v & 4 != 0 && v & 1 == 0, v & 2 == 0);
            }
            60 if !two => {
                self.bank = v & 0x3F;
                self.lines(true, v & 0x40 != 0);
            }
            _ => return false,
        }
        true
    }

    /// The cartridge as a CRT again, with what's been written to its flash memory.
    pub fn save(&self) -> Vec<u8> {
        let mut out = b"C64 CARTRIDGE   \0\0\0\x40\x01\0".to_vec();
        out.extend(self.kind.to_be_bytes());
        out.extend([self.start.1 as u8, self.start.0 as u8]);
        out.resize(0x20, 0);
        out.extend(self.name.bytes().take(31));
        out.resize(0x40, 0);
        for (rom, load) in [(&self.lo, 0x8000u16), (&self.hi, 0xA000)] {
            for (i, d) in rom.chunks(BANK).enumerate().filter(|(_, d)| d.iter().any(|b| *b != 0xFF)) {
                out.extend(b"CHIP");
                out.extend((d.len() as u32 + 16).to_be_bytes());
                out.extend((if self.kind == 32 { 2u16 } else { 0 }).to_be_bytes());
                out.extend((i as u16).to_be_bytes());
                out.extend(load.to_be_bytes());
                out.extend((d.len() as u16).to_be_bytes());
                out.extend(d);
            }
        }
        out
    }
}

impl Sync for Cart {
    fn sync(&mut self, s: &mut State) {
        self.game.sync(s);
        self.exrom.sync(s);
        self.bank.sync(s);
        self.reg.sync(s);
        self.off.sync(s);
        s.bytes(&mut self.ram);
        self.nmi.sync(s);
        self.fade.sync(s);
        self.step.sync(s);
        self.flashed.sync(s);
        self.writes.sync(s);
        if self.flashed {
            s.bytes(&mut Arc::make_mut(&mut self.lo)[..]);
            s.bytes(&mut Arc::make_mut(&mut self.hi)[..]);
        }
    }
}
