//! A Commodore 64: the 6510 and everything round it, a cycle at a time.

use crate::cart::Cart;
use crate::cia::Cia;
use crate::cpu::{self, Cpu};
use crate::disc::Disc;
use crate::dos::Dos;
use crate::drive1541::Drive as Real;
use crate::iec::{Devices, Lines, Virtual};
use crate::keys::{self, Keys, NO_KEYS};
use crate::reu::Reu;
use crate::roms::Roms;
use crate::sid::Sid;
use crate::state::{State, Sync};
use crate::tape::{Deck, Tape};
use crate::vic::{self, Memory, Vic, PALETTE};
use std::collections::VecDeque;
use std::sync::Arc;

pub const PAL_HZ: u32 = 985_248;
pub const NTSC_HZ: u32 = 1_022_727;

/// What it is, and what's plugged into it.
#[derive(Clone, PartialEq)]
pub struct Hardware {
    pub ntsc: bool,
    /// The later SID, an 8580.
    pub sid8580: bool,
    /// K of memory in the REU: 0, 128, 256 or 512.
    pub reu: usize,
    /// Whether drives 8 and 9 are there.
    pub drives: [bool; 2],
    /// Use the 1541's own ROM, if there is one.
    pub true_drive: bool,
    pub printer: bool,
}
impl Default for Hardware {
    fn default() -> Self {
        Hardware { ntsc: false, sid8580: false, reu: 0, drives: [true, false], true_drive: true, printer: true }
    }
}

/// Something watched happened.
#[derive(Clone, Copy, Debug)]
pub struct Access {
    pub address: u16,
    pub value: u8,
    pub was: u8,
    pub write: bool,
}
pub const WATCH_READ: u8 = 1;
pub const WATCH_WRITE: u8 = 2;

#[derive(Default)]
pub struct Watch {
    pub marks: Vec<u8>,
    pub hits: Vec<Access>,
}

/// What answers in each 4K of the address space.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Place {
    Ram,
    Basic,
    Kernal,
    Characters,
    Io,
    CartLow,
    CartHigh,
    Nothing,
}

pub struct Drive {
    pub disc: Option<Arc<Disc>>,
    pub dos: Dos,
    pub real: Option<Box<Real>>,
}

impl Drive {
    /// Call after changing what's on its disc from outside.
    pub fn refresh(&mut self) {
        if let Some(r) = &mut self.real {
            r.insert(&self.disc);
        }
    }
}

pub struct Bus {
    pub now: u64,
    pub ram: Vec<u8>,
    pub colour: Vec<u8>,
    pub roms: Roms,
    /// Which bundled ones it falls back on.
    pub own: Roms,
    pub hardware: Hardware,
    /// The processor's port: which way each bit goes, and what it's been set to.
    pub ddr: u8,
    pub port: u8,
    port_held: u8,
    port_until: u64,
    map: [Place; 16],
    writes: [Place; 16],
    pub vic: Vic,
    pub sid: Sid,
    sid_at: u64,
    pub cia: [Cia; 2],
    pub cart: Option<Cart>,
    pub reu: Option<Reu>,
    pub tape: Deck,
    pub drives: [Drive; 2],
    /// The drives' own time.
    drive_now: u64,
    pub serial: Virtual,
    printer: Vec<u8>,
    /// What the host says is held, and what's being typed.
    pub keys: Keys,
    typed: [u8; 8],
    typing: VecDeque<u32>,
    type_wait: u8,
    type_key: u8,
    type_after: u16,
    /// A bit for each cycle just gone: whether an interrupt was asked for.
    irqs: u32,
    nmis: u32,
    nmi_line: bool,
    nmi_wait: bool,
    waited: bool,
    /// Where the processor's looking.
    address: u16,
    mains: u32,
    frame_seen: u32,
    /// What's been printed, and how much ever was.
    pub printed: Vec<u8>,
    pub printed_total: u64,
    pub watch: Option<Box<Watch>>,
    pub tape_sound: bool,
    steps: u32,
    click: f32,
    /// When something last went over the serial bus.
    pub busy_until: u64,
    moved: u32,
}

/// What the virtual devices can reach.
struct Outside<'a> {
    drives: &'a mut [Drive; 2],
    on: [bool; 2],
    printer: bool,
    printed: &'a mut Vec<u8>,
}
impl Outside<'_> {
    fn drive(&mut self, d: u8) -> Option<(&mut Dos, &mut Option<Arc<Disc>>)> {
        let i = (d as usize).wrapping_sub(8);
        (i < 2).then(|| { let d = &mut self.drives[i]; (&mut d.dos, &mut d.disc) })
    }
}
impl Devices for Outside<'_> {
    fn present(&self, d: u8) -> bool {
        d == 4 && self.printer || matches!(d, 8 | 9) && self.on[d as usize - 8]
    }
    fn open(&mut self, d: u8, ch: usize, name: &[u8]) {
        if let Some((dos, disc)) = self.drive(d) {
            dos.open(disc, ch, name);
        }
    }
    fn close(&mut self, d: u8, ch: usize) {
        if let Some((dos, disc)) = self.drive(d) {
            dos.close(disc, ch);
        }
    }
    fn write(&mut self, d: u8, ch: usize, v: u8) {
        match self.drive(d) {
            Some((dos, _)) => dos.write(ch, v),
            None => self.printed.extend([ch as u8, v]),
        }
    }
    fn done(&mut self, d: u8, ch: usize) {
        if let Some((dos, disc)) = self.drive(d) {
            dos.done(disc, ch);
        }
    }
    fn read(&mut self, d: u8, ch: usize) -> Option<(u8, bool)> {
        self.drive(d)?.0.read(ch)
    }
}

impl Bus {
    fn new(roms: Roms) -> Bus {
        let drive = || Drive { disc: None, dos: Dos::default(), real: None };
        Bus {
            now: 0, ram: vec![0; 0x10000], colour: vec![0; 0x400], own: roms.clone(), roms, hardware: Hardware::default(), ddr: 0, port: 0, port_held: 0, port_until: 0, map: [Place::Ram; 16], writes: [Place::Ram; 16],
            vic: Vic::new(false), sid: Sid::new(false, PAL_HZ), sid_at: 0, cia: [Cia::new(false), Cia::new(false)], cart: None, reu: None, tape: Deck::default(), drives: [drive(), drive()], drive_now: 0, serial: Virtual::default(), printer: vec![],
            keys: NO_KEYS, typed: [0; 8], typing: VecDeque::new(), type_wait: 0, type_key: 0, type_after: 0, irqs: 0, nmis: 0, nmi_line: false, nmi_wait: false, waited: false, address: 0, mains: 0, frame_seen: 0,
            printed: vec![], printed_total: 0, watch: None, tape_sound: true, steps: 0, click: 0.0, busy_until: 0, moved: 0,
        }
    }

    pub fn hz(&self) -> u32 {
        if self.hardware.ntsc { NTSC_HZ } else { PAL_HZ }
    }

    fn reset(&mut self) {
        (self.ddr, self.port) = (0, 0);
        self.catch_up();
        let (palette, muted) = (self.vic.palette, self.sid.muted);
        let frames = self.vic.frames;
        self.vic = Vic::new(self.hardware.ntsc);
        (self.vic.palette, self.vic.frames) = (palette, frames);
        let output = std::mem::take(&mut self.sid.output);
        self.sid = Sid::new(self.hardware.sid8580, self.hz());
        (self.sid.output, self.sid.muted) = (output, muted);
        self.cia = [Cia::new(self.hardware.sid8580), Cia::new(self.hardware.sid8580)];
        if let Some(c) = &mut self.cart {
            c.reset();
        }
        if let Some(r) = &mut self.reu {
            r.reset();
        }
        self.serial.reset();
        for d in &mut self.drives {
            d.dos.swapped();
            if let Some(r) = &mut d.real {
                r.reset();
            }
        }
        (self.irqs, self.nmis, self.nmi_line, self.nmi_wait, self.waited) = (0, 0, false, false, false);
        self.set_motor();
        self.stop_typing();
        self.remap();
    }

    // MARK: Time

    /// Everything but the processor, for a cycle.
    #[inline(always)]
    fn tick(&mut self) {
        self.now += 1;
        let bank = ((!self.cia[1].port_a() & 3) as u16) << 14;
        let cartridge = match &self.cart {
            Some(c) if !c.game && c.exrom => Some(c.picture()),
            _ => None,
        };
        self.vic.cycle(&Memory { ram: &self.ram, characters: &self.roms.characters, colour: &self.colour, bank, cartridge, cpu: self.address });
        self.cia[0].tick();
        self.cia[1].tick();
        if self.tape.tick() {
            self.cia[0].flag_line();
        }
        self.serial_tick();
        if self.now & 511 == 0 {
            self.slow();
        }
        if let Some(c) = &mut self.cart {
            if c.tick() {
                self.remap();
            }
        }
        let irq = self.vic.irq || self.cia[0].irq || self.reu.as_ref().is_some_and(|r| r.irq());
        self.irqs = self.irqs << 1 | irq as u32;
        let nmi = self.cia[1].irq || self.keys[10] & 1 != 0 || self.cart.as_ref().is_some_and(|c| c.nmi);
        // (It's the change that counts.)
        self.nmi_wait |= nmi && !self.nmi_line;
        self.nmi_line = nmi;
        self.nmis = self.nmis << 1 | self.nmi_wait as u32;
    }

    /// The SID's run in batches: this brings it up to now.
    pub fn catch_up(&mut self) {
        let n = (self.now - self.sid_at) as u32;
        self.sid_at = self.now;
        if n > 0 {
            self.sid.run(n);
        }
    }

    /// What only needs doing every 512 cycles.
    #[inline(never)]
    fn slow(&mut self) {
        self.catch_up();
        if self.now > self.port_until && self.ddr & 0xC0 == 0 {
            self.port_held &= 0x3F;
        }
        // The paddles, of whichever port's chosen.
        let pa = self.cia[0].port_a() >> 6;
        let k = &self.keys;
        self.sid.paddles = match pa {
            1 => [k[12], k[13]],
            2 => [k[14], k[15]],
            _ => [0xFF; 2],
        };
        let mut extra = 0.0;
        if self.tape_sound {
            let steps = self.drives.iter().filter_map(|d| d.real.as_ref()).map(|r| r.board.steps).fold(0u32, u32::wrapping_add);
            if steps != self.steps {
                self.click = 0.1;
            }
            self.steps = steps;
            if self.click > 0.002 {
                self.click *= -0.6;
                extra += self.click;
            }
            if self.tape.motor && self.tape.playing && self.tape.level() {
                extra += 0.03;
            }
        }
        self.sid.extra = extra;
        if self.serial.moved != self.moved {
            self.moved = self.serial.moved;
            self.busy_until = self.now + self.hz() as u64 / 2;
        }
        self.mains += 512 * if self.hardware.ntsc { 60 } else { 50 };
        if self.mains >= self.hz() {
            self.mains -= self.hz();
            self.cia[0].mains();
            self.cia[1].mains();
        }
        if self.vic.frames != self.frame_seen {
            self.frame_seen = self.vic.frames;
            self.type_next();
        }
    }

    // MARK: The serial bus

    /// What the C64's pulling.
    fn serial_out(&self) -> Lines {
        let v = self.cia[1].pra & self.cia[1].ddra;
        Lines { atn: v & 8 != 0, clk: v & 16 != 0, data: v & 32 != 0 }
    }
    /// The whole bus. `without` leaves out what the virtual devices do to it.
    #[inline(always)]
    fn serial_lines(&self, without: bool) -> Lines {
        let mut l = self.serial_out();
        if !without {
            (l.clk, l.data) = (l.clk | self.serial.clk, l.data | self.serial.data);
        }
        for d in &self.drives {
            if let Some(r) = &d.real {
                let o = r.lines(self.drive_now);
                (l.clk, l.data) = (l.clk | o.clk, l.data | o.data);
            }
        }
        l
    }
    #[inline(always)]
    fn serial_tick(&mut self) {
        let l = self.serial_lines(true);
        let on = [0, 1].map(|i| self.hardware.drives[i] && self.drives[i].real.is_none());
        let mut out = Outside { drives: &mut self.drives, on, printer: self.hardware.printer, printed: &mut self.printer };
        self.serial.tick(l, out.printer || on[0] || on[1], &mut out);
        if !self.printer.is_empty() {
            self.print();
        }
        if self.drives[0].real.is_some() || self.drives[1].real.is_some() {
            let l = self.serial_lines(false);
            let hz = self.hz();
            let was = self.drive_now;
            for d in &mut self.drives {
                if let Some(r) = &mut d.real {
                    let mut target = was;
                    r.tick(&mut target, hz, l, &mut d.disc);
                    self.drive_now = self.drive_now.max(target);
                }
            }
        }
    }
    #[inline(never)]
    fn print(&mut self) {
        // (Its second address says which characters it's to use.)
        for p in std::mem::take(&mut self.printer).chunks(2) {
            if let &[ch, v] = p {
                let small = ch == 7;
                let c = keys::printed(v, small);
                if let Some(c) = c {
                    let mut b = [0; 4];
                    self.printed.extend(c.encode_utf8(&mut b).bytes());
                    self.printed_total += c.len_utf8() as u64;
                }
            }
        }
        if self.printed.len() > 1 << 20 {
            self.printed.drain(..1 << 19);
        }
    }

    // MARK: Typing

    /// Types text as if at the keyboard. A \u{1} waits half a second, and a \u{2} presses PLAY on the tape.
    pub fn type_text(&mut self, t: &str) {
        for c in t.chars() {
            // (Either sort of letter's a key by itself: SHIFT makes graphics to begin with.)
            let c = if c.is_ascii_uppercase() && !self.small() { c.to_ascii_lowercase() } else { c };
            if matches!(c, '\u{1}' | '\u{2}') || c != '\r' && keys::for_character(c).is_some() {
                self.typing.push_back(c as u32);
            }
        }
    }
    /// Showing capitals and small letters, not capitals and graphics.
    pub fn small(&self) -> bool {
        self.vic.regs[0x18] & 2 != 0
    }
    pub fn is_typing(&self) -> bool {
        !self.typing.is_empty() || self.typed != [0; 8] || self.type_wait > 0
    }
    pub fn stop_typing(&mut self) {
        self.typing.clear();
        (self.type_wait, self.type_key, self.type_after) = (0, 0xFF, 0);
        self.typed = [0; 8];
    }
    /// SHIFT goes down before its key and up after it, or the KERNAL could look in between.
    fn type_next(&mut self) {
        if self.type_wait > 0 {
            self.type_wait -= 1;
            let k = self.type_key;
            match self.type_wait {
                5 if k != 0xFF => self.typed[k as usize >> 4] |= 1 << (k & 7),
                2 => self.typed = [0; 8],
                _ => {}
            }
            return;
        }
        // (Nobody's listening while it loads.)
        if self.now < self.busy_until || self.tape.running() && self.ram[0xCC] != 0 {
            return;
        }
        // (What follows PLAY's for when it's loaded. If that starts by itself it's not wanted.)
        if self.type_after > 0 {
            if self.tape.motor {
                self.type_after = 1;
                return;
            }
            if self.ram[0xCC] != 0 {
                self.type_after += 1;
                if self.type_after > 500 {
                    self.stop_typing();
                }
                return;
            }
            self.type_after = 0;
        }
        let Some(c) = self.typing.pop_front().and_then(char::from_u32) else { return };
        if c == '\u{2}' {
            self.tape.playing = self.tape.tape.is_some();
            self.type_after = 1;
            return;
        }
        if c == '\u{1}' {
            (self.type_wait, self.type_key) = (25, 0xFF);
            return;
        }
        let Some((key, shift)) = keys::for_character(c) else { return };
        (self.type_key, self.type_wait) = (key, 6);
        match shift {
            Some(s) => self.typed[s as usize >> 4] |= 1 << (s & 7),
            None => {
                self.type_wait = 5;
                self.typed[key as usize >> 4] |= 1 << (key & 7);
            }
        }
    }

    // MARK: Memory

    /// The bits of the processor's port that choose what's in memory.
    fn banking(&self) -> u8 {
        (self.port | !self.ddr) & 7
    }
    pub fn remap(&mut self) {
        let b = self.banking();
        let (lo, hi, ch) = (b & 1 != 0, b & 2 != 0, b & 4 != 0);
        let (game, exrom) = self.cart.as_ref().map_or((true, true), |c| (c.game, c.exrom));
        let mut m = [Place::Ram; 16];
        let mut w = m;
        if !game && exrom {
            // A cartridge that's taken everything over.
            m[1..].fill(Place::Nothing);
            m[8..10].fill(Place::CartLow);
            m[14..].fill(Place::CartHigh);
            m[13] = Place::Io;
            w = m;
        } else {
            if hi {
                m[14..].fill(Place::Kernal);
            }
            if lo && hi {
                m[10..12].fill(Place::Basic);
                if !exrom {
                    m[8..10].fill(Place::CartLow);
                }
            }
            if hi && !game && !exrom {
                m[10..12].fill(Place::CartHigh);
            }
            if hi || lo && (game || exrom || ch) {
                m[13] = if ch { Place::Io } else { Place::Characters };
            }
            if m[13] == Place::Io {
                w[13] = Place::Io;
            }
            if m[8] == Place::CartLow {
                w[8..10].fill(Place::CartLow);
            }
        }
        (self.map, self.writes) = (m, w);
    }
    pub fn place(&self, a: u16) -> Place {
        self.map[a as usize >> 12]
    }

    fn port_read(&self) -> u8 {
        let sense = if self.tape.playing { 0 } else { 0x10 };
        // (Bits nothing drives keep what they were last given, for a while. The motor's reads as nothing.)
        let v = (self.port | !self.ddr) & (self.port_held | 0x07 | sense);
        if self.ddr & 0x20 == 0 { v & !0x20 } else { v }
    }
    fn set_motor(&mut self) {
        self.tape.motor = self.ddr & 0x20 != 0 && self.port & 0x20 == 0;
    }
    fn port_write(&mut self, a: u16, v: u8) {
        if a == 0 {
            self.ddr = v;
        } else {
            self.port = v;
        }
        self.port_held = self.port_held & !self.ddr | self.port & self.ddr;
        if self.ddr & 0xC0 != 0 {
            self.port_until = self.now + self.hz() as u64 / 3;
        }
        let motor = self.tape.motor;
        self.set_motor();
        if motor != self.tape.motor && self.tape.motor {
            self.busy_until = self.now;
        }
        self.tape.write(self.port & self.ddr & 8 != 0);
        self.remap();
    }

    /// The keyboard and joysticks, as each of the CIA's ports sees them.
    fn keyboard(&self) -> (u8, u8) {
        let (mut a, mut b) = (self.cia[0].port_a() & !(self.keys[9] & 31), self.cia[0].port_b() & !(self.keys[8] & 31));
        // (Through keys that are down, either pulls the other low.)
        for _ in 0..2 {
            for i in 0..8 {
                let k = self.keys[i] | self.typed[i];
                if k != 0 {
                    if a >> i & 1 == 0 {
                        b &= !k;
                    }
                    if !b & k != 0 {
                        a &= !(1 << i);
                    }
                }
            }
        }
        (a, b)
    }
    fn pen(&mut self) {
        let low = self.keyboard().1 & 16 == 0;
        self.vic.light_pen(low);
    }
    pub fn set_keys(&mut self, k: Keys) {
        self.keys = k;
        self.pen();
    }

    fn cia2_a(&self) -> u8 {
        let l = self.serial_lines(false);
        self.cia[1].port_a() & 0x3F | (!l.clk as u8) << 6 | (!l.data as u8) << 7
    }

    /// Reads I/O without disturbing it.
    fn io_peek(&self, a: u16) -> u8 {
        match a >> 8 & 15 {
            0..=3 => self.vic.peek(a),
            4..=7 => self.sid.peek(a),
            8..=11 => self.colour[a as usize & 0x3FF] & 15 | self.vic.bus & 0xF0,
            12 => match a & 15 {
                0 => self.keyboard().0,
                1 => self.keyboard().1,
                r => self.cia[0].peek(r),
            },
            13 if a & 15 == 0 => self.cia2_a(),
            13 => self.cia[1].peek(a),
            15 if self.reu.is_some() => self.reu.as_ref().unwrap().peek(a),
            _ => self.cart.as_ref().and_then(|c| c.io_peek(a)).unwrap_or(self.vic.bus),
        }
    }
    fn io_read(&mut self, a: u16) -> u8 {
        if a & 0xC00 == 0x400 {
            self.catch_up();
        }
        let v = self.io_peek(a);
        match a >> 8 & 15 {
            0..=3 => {
                self.vic.read(a);
            }
            12 => {
                self.cia[0].read(a);
            }
            13 => {
                self.cia[1].read(a);
            }
            15 if self.reu.is_some() => {
                self.reu.as_mut().unwrap().read(a);
            }
            14 | 15 => {
                if let Some(c) = &mut self.cart {
                    if c.io_read(a).1 {
                        self.remap();
                    }
                }
            }
            _ => {}
        }
        v
    }
    fn io_write(&mut self, a: u16, v: u8) {
        match a >> 8 & 15 {
            0..=3 => self.vic.write(a, v),
            4..=7 => {
                self.catch_up();
                self.sid.write(a, v);
            }
            8..=11 => self.colour[a as usize & 0x3FF] = v & 15,
            12 => {
                self.cia[0].write(a, v);
                if a & 15 < 4 {
                    self.pen();
                }
            }
            13 => self.cia[1].write(a, v),
            n => {
                if n == 15 {
                    if let Some(r) = &mut self.reu {
                        if r.write(a, v) {
                            self.copy();
                        }
                        return;
                    }
                }
                if let Some(c) = &mut self.cart {
                    if c.io_write(a, v) {
                        self.remap();
                    }
                }
            }
        }
    }

    /// The REU takes the bus.
    fn copy(&mut self) {
        let Some(mut r) = self.reu.take() else { return };
        let kind = r.command & 3;
        loop {
            self.wait();
            let a = r.c64;
            match kind {
                0 => r.store(self.look(a)),
                1 => self.put(a, r.load()),
                2 => {
                    let v = self.look(a);
                    self.put(a, r.load());
                    self.wait();
                    r.store(v);
                }
                _ => {
                    if self.look(a) != r.load() {
                        r.next();
                        r.differed();
                        break;
                    }
                }
            }
            if !r.next() {
                break;
            }
        }
        r.finish();
        self.reu = Some(r);
    }

    /// A cycle, and as many more as the VIC-II wants.
    #[inline(always)]
    fn wait(&mut self) {
        self.tick();
        self.waited = false;
        while self.vic.ba {
            self.waited = true;
            self.tick();
        }
    }

    /// What the processor sees.
    #[inline(always)]
    pub fn peek(&self, a: u16) -> u8 {
        let at = a as usize;
        match self.map[at >> 12] {
            Place::Ram if a < 2 => if a == 0 { self.ddr } else { self.port_read() },
            Place::Ram => self.ram[at],
            Place::Basic => self.roms.basic[at & 0x1FFF],
            Place::Kernal => self.roms.kernal[at & 0x1FFF],
            Place::Characters => self.roms.characters[at & 0xFFF],
            Place::Io => self.io_peek(a),
            Place::CartLow => self.cart.as_ref().map_or(0xFF, |c| c.read_lo(a)),
            Place::CartHigh => self.cart.as_ref().map_or(0xFF, |c| c.read_hi(a)),
            Place::Nothing => self.vic.bus,
        }
    }
    #[inline(always)]
    fn look(&mut self, a: u16) -> u8 {
        match self.map[a as usize >> 12] {
            Place::Io => self.io_read(a),
            Place::CartLow | Place::CartHigh => {
                let v = self.peek(a);
                if self.cart.as_mut().is_some_and(|c| c.touched(a)) {
                    self.remap();
                }
                v
            }
            _ => self.peek(a),
        }
    }
    #[inline(always)]
    fn put(&mut self, a: u16, v: u8) {
        match self.writes[a as usize >> 12] {
            Place::Ram => {
                if a < 2 {
                    self.port_write(a, v);
                    // (What reaches the memory under it is whatever the VIC-II last read.)
                    self.ram[a as usize] = self.vic.bus;
                } else {
                    self.ram[a as usize] = v;
                }
            }
            Place::Io => self.io_write(a, v),
            p @ (Place::CartLow | Place::CartHigh) => {
                if let Some(c) = &mut self.cart {
                    if p == Place::CartLow { c.write_lo(a, v) } else { c.write_hi(a, v) }
                    if c.game || !c.exrom {
                        self.ram[a as usize] = v;
                    }
                }
            }
            _ => {}
        }
    }

    /// Changes memory: the RAM under a ROM, and the chips where they're to be seen.
    pub fn poke(&mut self, a: u16, v: u8) {
        self.put(a, v);
    }

    /// Any memory there is: 0 to $FFFF as the processor sees it, $10000 up all the RAM, $20000 colour,
    /// $21000 the characters, $22000 BASIC, $24000 the KERNAL, $30000 each drive's memory, and $80000 up the REU's.
    pub fn peek_any(&self, a: u32) -> u8 {
        let i = a as usize;
        match a {
            0..=0xFFFF => self.peek(a as u16),
            0x1_0000..=0x1_FFFF => self.ram[i & 0xFFFF],
            0x2_0000..=0x2_03FF => self.colour[i & 0x3FF],
            0x2_1000..=0x2_1FFF => self.roms.characters[i & 0xFFF],
            0x2_2000..=0x2_3FFF => self.roms.basic[i & 0x1FFF],
            0x2_4000..=0x2_5FFF => self.roms.kernal[i & 0x1FFF],
            0x3_0000..=0x3_0FFF => self.drives[i >> 11 & 1].real.as_ref().map_or(0xFF, |r| r.board.ram[i & 0x7FF]),
            _ => self.reu.as_ref().and_then(|r| r.ram.get(i.wrapping_sub(0x8_0000))).copied().unwrap_or(0xFF),
        }
    }
    pub fn poke_any(&mut self, a: u32, v: u8) -> bool {
        let i = a as usize;
        match a {
            0..=0xFFFF => self.poke(a as u16, v),
            0x1_0000..=0x1_FFFF => self.ram[i & 0xFFFF] = v,
            0x2_0000..=0x2_03FF => self.colour[i & 0x3FF] = v & 15,
            0x3_0000..=0x3_0FFF => match &mut self.drives[i >> 11 & 1].real {
                Some(r) => r.board.ram[i & 0x7FF] = v,
                None => return false,
            },
            _ => match self.reu.as_mut().and_then(|r| r.ram.get_mut(i.wrapping_sub(0x8_0000))) {
                Some(b) => *b = v,
                None => return false,
            },
        }
        true
    }

    #[inline(never)]
    fn note(&mut self, address: u16, value: u8, was: u8, write: bool) {
        if let Some(w) = &mut self.watch {
            if w.marks[address as usize] & if write { WATCH_WRITE } else { WATCH_READ } != 0 {
                w.hits.push(Access { address, value, was, write });
            }
        }
    }
}

impl cpu::Bus for Bus {
    #[inline(always)]
    fn fetch(&mut self, a: u16) -> u8 {
        self.address = a;
        self.wait();
        self.look(a)
    }
    #[inline(always)]
    fn read(&mut self, a: u16) -> u8 {
        self.address = a;
        self.wait();
        let v = self.look(a);
        if self.watch.is_some() {
            self.note(a, v, v, false);
        }
        v
    }
    #[inline(always)]
    fn idle(&mut self, a: u16) {
        self.address = a;
        self.wait();
        self.look(a);
    }
    #[inline(always)]
    fn write(&mut self, a: u16, v: u8) {
        self.address = a;
        self.tick();
        if self.watch.is_some() {
            self.note(a, v, self.peek(a), true);
        }
        self.put(a, v);
        if a == 0xFF00 && self.reu.as_ref().is_some_and(|r| r.armed) {
            self.copy();
        }
    }
    #[inline(always)]
    fn waiting(&self, ago: u32) -> (bool, bool) {
        (self.irqs >> ago & 1 != 0, self.nmis >> ago & 1 != 0)
    }
    fn take_nmi(&mut self) {
        (self.nmi_wait, self.nmis) = (false, 0);
    }
    #[inline(always)]
    fn waited(&self) -> bool {
        self.waited
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stop {
    /// It ran for as long as it was asked.
    Done,
    Frame,
    Debugger,
}

pub struct C64 {
    pub cpu: Cpu,
    pub bus: Bus,
}

const MAGIC: &[u8; 8] = b"MAC64\x00\x01\x00";

impl C64 {
    /// `roms` is BASIC, the KERNAL and the characters: 20K.
    pub fn new(roms: &[u8]) -> Result<C64, String> {
        let mut c = C64 { cpu: Cpu::default(), bus: Bus::new(Roms::bundled(roms)?) };
        c.power_cycle();
        Ok(c)
    }

    /// Off and on again: memory's forgotten, and comes back in the chips' usual stripes.
    pub fn power_cycle(&mut self) {
        let b = &mut self.bus;
        for (i, v) in b.ram.iter_mut().enumerate() {
            *v = if i & 0x80 != 0 { 0xFF } else { 0 };
        }
        b.colour.fill(0);
        b.reu = (b.hardware.reu > 0).then(|| Reu::new(b.hardware.reu));
        for i in 0..2 {
            let real = b.hardware.drives[i] && b.hardware.true_drive;
            b.drives[i].real = b.roms.drive.clone().filter(|_| real).map(|r| Box::new(Real::new(r, i as u8)));
            b.drives[i].dos = Dos::default();
            let d = &mut b.drives[i];
            if let Some(r) = &mut d.real {
                r.insert(&d.disc);
            }
        }
        b.drive_now = 0;
        self.cpu = Cpu::default();
        self.reset();
    }
    pub fn reset(&mut self) {
        self.bus.reset();
        self.cpu.reset();
    }

    pub fn set_hardware(&mut self, h: Hardware, roms: Roms) {
        (self.bus.hardware, self.bus.roms) = (h, roms);
        self.power_cycle();
    }

    #[inline(always)]
    pub fn step(&mut self) {
        self.cpu.step(&mut self.bus);
    }

    /// Runs until a time, or until a frame ends if asked.
    pub fn run(&mut self, target: u64, frame: bool) -> Stop {
        while self.bus.now < target {
            self.cpu.step(&mut self.bus);
            if self.bus.vic.frame_ready {
                self.bus.vic.frame_ready = false;
                if frame {
                    return Stop::Frame;
                }
            }
        }
        Stop::Done
    }

    pub fn seconds(&self) -> f64 {
        self.bus.now as f64 / self.bus.hz() as f64
    }
    /// Waiting on something slow that nobody would mind hurrying: a tape, a disc, or typing.
    pub fn is_loading(&self) -> bool {
        let b = &self.bus;
        b.tape.running() || b.is_typing() || b.now < b.busy_until
    }

    // MARK: Tapes, discs and cartridges

    pub fn insert_tape(&mut self, t: Option<Arc<Tape>>) {
        self.bus.tape.insert(t);
    }
    pub fn insert_disc(&mut self, drive: usize, d: Option<Arc<Disc>>) {
        let x = &mut self.bus.drives[drive & 1];
        x.disc = d;
        x.dos.swapped();
        if let Some(r) = &mut x.real {
            r.insert(&x.disc);
        }
    }
    /// Plugging one in means turning it off and on.
    pub fn insert_cart(&mut self, c: Option<Cart>) {
        self.bus.cart = c;
        self.power_cycle();
    }

    // MARK: States

    fn sync(&mut self, s: &mut State) {
        self.cpu.sync(s);
        let b = &mut self.bus;
        b.now.sync(s);
        b.sid_at = b.now;
        s.bytes(&mut b.ram);
        s.bytes(&mut b.colour);
        b.ddr.sync(s);
        b.port.sync(s);
        b.port_held.sync(s);
        b.port_until.sync(s);
        b.vic.sync(s);
        b.sid.sync(s);
        b.cia.sync(s);
        if let Some(c) = &mut b.cart {
            c.sync(s);
        }
        if let Some(r) = &mut b.reu {
            r.sync(s);
        }
        b.tape.sync(s);
        for d in &mut b.drives {
            d.dos.sync(s);
            if let Some(r) = &mut d.real {
                r.sync(s);
            }
        }
        b.drive_now.sync(s);
        b.serial.sync(s);
        b.keys.sync(s);
        b.typed.sync(s);
        s.deque(&mut b.typing, 1 << 20);
        b.type_after.sync(s);
        for x in [&mut b.type_wait, &mut b.type_key] {
            x.sync(s);
        }
        for x in [&mut b.irqs, &mut b.nmis, &mut b.mains, &mut b.frame_seen, &mut b.moved] {
            x.sync(s);
        }
        for x in [&mut b.nmi_line, &mut b.nmi_wait, &mut b.waited] {
            x.sync(s);
        }
        b.address.sync(s);
        b.busy_until.sync(s);
    }

    /// What the machine is, ahead of what it's doing: a state only fits the same one.
    fn sync_kind(h: &mut Hardware, marks: &mut [u32; 4], cart: &mut u32, s: &mut State) {
        h.ntsc.sync(s);
        h.sid8580.sync(s);
        h.reu.sync(s);
        h.drives.sync(s);
        h.true_drive.sync(s);
        h.printer.sync(s);
        marks.sync(s);
        cart.sync(s);
    }

    pub fn save_state(&mut self) -> Vec<u8> {
        let mut s = State::saver();
        self.bus.catch_up();
        s.bytes(&mut MAGIC.clone());
        let mut cart = self.bus.cart.as_ref().map_or(0, |c| c.mark());
        C64::sync_kind(&mut self.bus.hardware.clone(), &mut self.bus.roms.marks(), &mut cart, &mut s);
        self.sync(&mut s);
        let mut frame: Vec<u8> = self.bus.vic.frame.iter().map(|p| PALETTE.iter().chain(&vic::green()).position(|c| c == p).unwrap_or(0) as u8 & 15).collect();
        s.bytes(&mut frame);
        s.finish()
    }

    pub fn load_state(&mut self, d: &[u8]) -> Result<(), String> {
        if !d.starts_with(MAGIC) {
            return Err(if d.starts_with(b"MAC64") { "That state’s from another version of Mac64." } else { "That isn’t a Mac64 state." }.into());
        }
        // A damaged one shouldn't leave the machine half changed.
        let before = self.save_state();
        if let Err(e) = self.restore(&d[8..]) {
            let _ = self.restore(&before[8..]);
            return Err(e);
        }
        Ok(())
    }
    fn restore(&mut self, d: &[u8]) -> Result<(), String> {
        let bad = || String::from("That state’s damaged.");
        let mut s = State::loader(d);
        let (mut h, mut marks, mut cart) = (Hardware::default(), [0; 4], 0);
        C64::sync_kind(&mut h, &mut marks, &mut cart, &mut s);
        if !matches!(h.reu, 0 | 128 | 256 | 512) {
            return Err(bad());
        }
        let b = &mut self.bus;
        let ours = b.roms.marks();
        if marks != ours {
            // The bundled ones are always to hand.
            let own = b.own.marks();
            if (0..3).all(|i| marks[i] == ours[i] || marks[i] == own[i]) && (marks[3] == ours[3] || marks[3] == 0 || !h.true_drive) {
                let pick = |i: usize, a: &Arc<Vec<u8>>, o: &Arc<Vec<u8>>| if marks[i] == ours[i] { a.clone() } else { o.clone() };
                b.roms = Roms { basic: pick(0, &b.roms.basic, &b.own.basic), kernal: pick(1, &b.roms.kernal, &b.own.kernal), characters: pick(2, &b.roms.characters, &b.own.characters), drive: b.roms.drive.clone().filter(|_| marks[3] != 0) };
            } else {
                let i = (0..4).find(|i| marks[*i] != ours[*i] && (*i == 3 || marks[*i] != own[*i])).unwrap_or(1);
                return Err(format!("It was saved with a different {}: choose the same one in the ROMs window.", ["BASIC ROM", "KERNAL ROM", "character ROM", "1541 ROM"][i]));
            }
        }
        // (Flash memory that's been written to since is put right by the state itself.)
        match &b.cart {
            _ if cart == 0 => b.cart = None,
            Some(c) if c.mark() == cart || c.kind == 32 => {}
            _ => return Err("It was saved with a cartridge that isn’t plugged in.".into()),
        }
        let (now, keep) = (b.now, std::mem::take(&mut b.sid.output));
        if h != b.hardware || b.vic.ntsc != h.ntsc || b.drives.iter().enumerate().any(|(i, d)| d.real.is_some() != (h.drives[i] && h.true_drive && b.roms.drive.is_some())) {
            b.hardware = h;
            self.power_cycle();
        }
        (self.bus.now, self.bus.sid_at) = (now, now);
        self.bus.sid.output = keep;
        self.sync(&mut s);
        let mut frame = vec![0u8; vic::WIDTH * vic::HEIGHT];
        s.bytes(&mut frame);
        let b = &mut self.bus;
        let palette = b.vic.palette;
        for (p, c) in b.vic.frame.iter_mut().zip(&frame) {
            *p = palette[*c as usize & 15];
        }
        b.vic.ntsc = b.hardware.ntsc;
        b.vic.frame_ready = false;
        let ok = s.complete() && b.vic.sound();
        if !ok {
            b.vic = Vic::new(b.hardware.ntsc);
            b.vic.palette = palette;
            return Err(bad());
        }
        b.set_motor();
        b.remap();
        Ok(())
    }
}
