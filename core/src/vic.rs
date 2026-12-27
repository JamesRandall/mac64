//! The VIC-II, a cycle at a time, after Christian Bauer's description of it: what it reads when, the lines
//! where it takes the bus for a row of characters, sprites, borders, and the interrupts and collisions.
//!
//! What a cycle draws is worked out at the start of the next one, so what the processor wrote in it can show
//! from the pixel it would have: that's not the same one for a colour, a mode, and how a sprite's drawn.

use crate::state::{State, Sync};
use crate::sync_fields;

/// The picture: 32 of border each side of the 320, and lines 16 to 287.
pub const WIDTH: usize = 384;
pub const HEIGHT: usize = 272;
const FIRST: u16 = 16;
/// Where in a line the picture starts.
const LEFT: usize = 100;

/// The chip's 16 colours as RGBA, worked out from their brightness and place on the colour wheel.
pub const PALETTE: [u32; 16] = {
    // (Hundredths of brightness, and the two colour signals in thousandths of it.)
    const C: [(i32, i32, i32); 16] = [
        (0, 0, 0), (1000, 0, 0), (330, -52, 145), (640, 52, -145), (370, 104, 112), (540, -104, -112), (280, 153, 0), (740, -153, 0),
        (400, -140, 60), (290, -118, 98), (520, -52, 145), (350, 0, 0), (480, 0, 0), (840, -104, -112), (470, 153, 0), (640, 0, 0),
    ];
    const fn part(v: i32) -> u32 {
        (if v < 0 { 0 } else if v > 1000 { 255 } else { v * 255 / 1000 }) as u32
    }
    let mut p = [0; 16];
    let mut i = 0;
    while i < 16 {
        let (y, u, v) = C[i];
        let (r, g, b) = (y + v * 1140 / 1000, y - u * 396 / 1000 - v * 581 / 1000, y + u * 2029 / 1000);
        p[i] = part(r) | part(g) << 8 | part(b) << 16 | 0xFF00_0000;
        i += 1;
    }
    p
};

/// The same as a green monitor has them.
pub fn green() -> [u32; 16] {
    PALETTE.map(|c| {
        let y = ((c & 255) * 299 + (c >> 8 & 255) * 587 + (c >> 16 & 255) * 114) / 1000;
        y * 30 / 100 | y << 8 | y * 40 / 100 << 16 | 0xFF00_0000
    })
}

/// What it can see of memory, in the bank it's been given.
pub struct Memory<'a> {
    pub ram: &'a [u8],
    pub characters: &'a [u8],
    pub colour: &'a [u8],
    pub bank: u16,
    /// A cartridge that takes over the top of each bank.
    pub cartridge: Option<&'a [u8]>,
    /// What the processor's looking at, for when it's read before the bus is its own.
    pub cpu: u16,
}
impl Memory<'_> {
    #[inline(always)]
    fn read(&self, a: u16) -> u8 {
        if let Some(c) = self.cartridge {
            if a & 0x3000 == 0x3000 {
                return c[(a & 0xFFF) as usize % c.len().max(1)];
            }
        } else if a & 0x3000 == 0x1000 && self.bank & 0x4000 == 0 {
            return self.characters[(a & 0xFFF) as usize];
        }
        self.ram[(self.bank | a & 0x3FFF) as usize]
    }
}

#[derive(Clone, Copy, Default)]
pub struct Sprite {
    pointer: u8,
    /// Which byte of the 63 it's up to, and at the start of the line.
    mc: u8,
    base: u8,
    dma: bool,
    shown: bool,
    stretch: bool,
    data: u32,
    running: bool,
    /// The two bits that are showing, and whether it's time for the next.
    pixel: u8,
    half: bool,
    pair: bool,
}
sync_fields!(Sprite { pointer, mc, base, dma, shown, stretch, data, running, pixel, half, pair });

pub struct Vic {
    pub ntsc: bool,
    pub regs: [u8; 64],
    pub line: u16,
    /// From 1.
    pub cycle: u8,
    pub frame: Vec<u32>,
    pub frame_ready: bool,
    pub frames: u32,
    /// The processor has to wait.
    pub ba: bool,
    ba_for: u8,
    pub irq: bool,
    matched: bool,
    enabled: bool,
    pub bad: bool,
    pub idle: bool,
    pub vc: u16,
    pub vc_base: u16,
    pub rc: u8,
    vmli: u8,
    row: [u8; 40],
    row_colour: [u8; 40],
    /// The registers as they were before the last cycle, and whether they've changed.
    was: [u8; 64],
    changed: bool,
    /// What's been read for a sprite, on its way to being shown: whose, how many bytes, and those.
    arriving: (u8, u8, u8),
    /// The same for the picture.
    held: (u8, u8, u8),
    /// What's got as far as the pixels of changes to the modes and to how sprites are drawn.
    mode: u8,
    wide: u8,
    behind: u8,
    many: u8,
    // What was read last for the pictures, and what's going out.
    next: (u8, u8, u8),
    out: (u8, u8, u8),
    out_pair: u8,
    out_bits: u8,
    border: bool,
    border_v: bool,
    border_wanted: bool,
    sprites: [Sprite; 8],
    /// Whether any of them's to be seen.
    moving: bool,
    /// The last byte it read, which is what's on the bus when nothing else is.
    pub bus: u8,
    refresh: u8,
    pen: bool,
    pen_line: bool,
    pub palette: [u32; 16],
}
sync_fields!(Vic { ntsc, regs, line, cycle, frame_ready, frames, ba, ba_for, irq, matched, enabled, bad, idle, vc, vc_base, rc, vmli, row, row_colour, was, changed, arriving, held, mode, wide, behind, many, next, out, out_pair, out_bits, border, border_v, border_wanted, sprites, moving, bus, refresh, pen, pen_line });
impl Sync for (u8, u8, u8) {
    fn sync(&mut self, s: &mut State) {
        self.0.sync(s);
        self.1.sync(s);
        self.2.sync(s);
    }
}

impl Vic {
    pub fn new(ntsc: bool) -> Vic {
        Vic {
            ntsc, regs: [0; 64], line: 0, cycle: 0, frame: vec![0xFF00_0000; WIDTH * HEIGHT], frame_ready: false, frames: 0, ba: false, ba_for: 0, irq: false, matched: false, enabled: false, bad: false, idle: true, vc: 0, vc_base: 0, rc: 7, vmli: 0,
            row: [0; 40], row_colour: [0; 40], was: [0; 64], changed: false, arriving: (0, 0, 0), held: (0, 0, 0), mode: 0, wide: 0, behind: 0, many: 0, next: (0, 0, 0), out: (0, 0, 0), out_pair: 0, out_bits: 0, border: true, border_v: true, border_wanted: true, sprites: [Sprite::default(); 8], moving: false, bus: 0xFF, refresh: 0xFF, pen: false, pen_line: false, palette: PALETTE,
        }
    }
    pub fn lines(&self) -> u16 {
        if self.ntsc { 263 } else { 312 }
    }
    pub fn cycles(&self) -> u8 {
        if self.ntsc { 65 } else { 63 }
    }
    /// The rows of the picture that a television shows.
    pub fn visible(&self) -> (usize, usize) {
        if self.ntsc { (25, 235) } else { (0, HEIGHT) }
    }
    fn wanted(&self) -> u16 {
        self.regs[0x12] as u16 | (self.regs[0x11] as u16 & 0x80) << 1
    }
    /// The beam's place across, at the start of this cycle.
    fn x(&self) -> u16 {
        let c = self.cycle as u16;
        match (self.ntsc, c) {
            (false, ..14) => 404 + (c - 1) * 8,
            (true, ..14) => 412 + (c - 1) * 8,
            (true, 64..) => 4 + (c - 15) * 8,
            _ => 4 + (c - 14) * 8,
        }
    }
    fn raise(&mut self, flag: u8) {
        self.regs[0x19] |= flag;
        self.update_irq();
    }
    fn update_irq(&mut self) {
        self.irq = self.regs[0x19] & self.regs[0x1A] & 15 != 0;
    }

    #[inline(always)]
    fn check_bad(&mut self) {
        let line = self.line;
        if line == 0x30 && self.regs[0x11] & 0x10 != 0 {
            self.enabled = true;
        }
        self.bad = self.enabled && (0x30..=0xF7).contains(&line) && line as u8 & 7 == self.regs[0x11] & 7;
    }

    pub fn cycle(&mut self, m: &Memory) {
        if self.cycle > 0 {
            self.draw(self.cycle);
        }
        self.cycle += 1;
        if self.cycle > self.cycles() {
            self.cycle = 1;
            // (Turning the screen on at the very end of its line still counts.)
            self.enabled |= self.line == 0x30 && self.regs[0x11] & 0x10 != 0;
            self.line += 1;
            if self.line == self.lines() {
                // (The last line lasts a cycle more, and the first one less.)
                self.line = 0;
            }
            if self.line == if self.ntsc { 13 } else { 288 } {
                self.frame_ready = true;
                self.frames = self.frames.wrapping_add(1);
            }
            if self.line == 0x30 {
                self.enabled = false;
            }
            if self.line == 0 {
                self.vc_base = 0;
                self.pen = false;
                if self.pen_line {
                    self.pen_now();
                }
            }
        }
        let c = self.cycle;
        let line = self.line;
        self.check_bad();
        self.check_top(line);
        if c != 1 || line != 0 {
            let same = line == self.wanted();
            if same && !self.matched {
                self.raise(1);
            }
            self.matched = same;
        }

        // The first half of the cycle is always the VIC-II's own.
        let late = self.ntsc as u8;
        match c {
            16..=55 => self.graphics(m),
            // (It keeps the memory fresh, five rows a line.)
            11..=15 => {
                if c == 11 && line == 0 {
                    self.refresh = 0xFF;
                }
                self.bus = m.read(0x3F00 | self.refresh as u16);
                self.refresh = self.refresh.wrapping_sub(1);
            }
            _ => self.bus = m.read(0x3FFF),
        }
        // (Too late for what it's just read.)
        self.idle &= !self.bad;
        match c {
            14 => {
                self.vc = self.vc_base;
                self.vmli = 0;
                if self.bad {
                    self.rc = 0;
                }
            }
            16 => {
                for s in &mut self.sprites {
                    if s.stretch {
                        s.base = s.mc;
                        if s.base == 63 {
                            s.dma = false;
                        }
                    }
                }
            }
            58 => {
                if self.rc == 7 {
                    self.vc_base = self.vc;
                    self.idle = !self.bad;
                }
                if !self.idle {
                    self.rc = (self.rc + 1) & 7;
                }
            }
            _ => {}
        }
        if c == 55 + late || c == 56 + late {
            for i in 0..8 {
                let on = |r: usize| self.regs[r] >> i & 1 != 0;
                let (tall, wanted) = (on(0x17), on(0x15) && self.regs[i * 2 + 1] == line as u8);
                let s = &mut self.sprites[i];
                if c == 55 + late && tall {
                    s.stretch = !s.stretch;
                }
                if !tall {
                    s.stretch = true;
                }
                if wanted && !s.dma {
                    s.dma = true;
                    s.base = 0;
                    s.stretch = !tall;
                }
            }
        }
        if c == 58 + late {
            for i in 0..8 {
                let same = self.regs[0x15] >> i & 1 != 0 && self.regs[i * 2 + 1] == line as u8;
                let s = &mut self.sprites[i];
                s.mc = s.base;
                if !s.dma {
                    s.shown = false;
                } else if same {
                    s.shown = true;
                }
            }
            self.moving = self.sprites.iter().any(|s| s.shown || s.running);
        }

        // Which sprite's turn it is, if any, and who's about to need the bus.
        let slot = (c + self.cycles() - 58 - late) % self.cycles();
        let mut ba = self.bad && (12..=54).contains(&c);
        if slot < 16 || slot >= self.cycles() - 3 {
            for ahead in 0..=3 {
                let at = (slot + ahead) % self.cycles();
                // (It's asked for three cycles before.)
                ba |= at < 16 && self.sprites[at as usize / 2].dma;
            }
        }
        self.ba_for = if ba { self.ba_for.saturating_add(1) } else { 0 };
        self.ba = ba;
        if slot < 16 {
            self.fetch_sprite(m, slot as usize / 2, slot & 1 != 0);
        }
        // The second half, when it has the bus: a row of characters.
        if self.bad && (15..=54).contains(&c) {
            let at = self.vmli as usize;
            if self.ba_for > 3 {
                self.row[at] = m.read((self.regs[0x18] as u16 & 0xF0) << 6 | self.vc);
                self.row_colour[at] = m.colour[self.vc as usize] & 15;
            } else {
                self.row[at] = 0xFF;
                self.row_colour[at] = m.ram[m.cpu as usize] & 15;
            }
        }
    }

    fn graphics(&mut self, m: &Memory) {
        let control = self.regs[0x11];
        let extended = if control & 0x40 != 0 { 0x39FF } else { 0x3FFF };
        if self.idle {
            self.bus = m.read(extended);
            self.next = (self.bus, 0, 0);
            return;
        }
        let i = self.vmli as usize;
        let (ch, colour) = (self.row[i], self.row_colour[i]);
        let base = self.regs[0x18] as u16;
        let a = if control & 0x20 != 0 { (base & 8) << 10 | self.vc << 3 | self.rc as u16 } else { (base & 14) << 10 | (ch as u16) << 3 | self.rc as u16 };
        self.bus = m.read(a & extended);
        self.next = (self.bus, ch, colour);
        self.vc = (self.vc + 1) & 0x3FF;
        self.vmli = (self.vmli + 1).min(39);
    }

    fn fetch_sprite(&mut self, m: &Memory, i: usize, second: bool) {
        let s = &mut self.sprites[i];
        let mut bytes = [0; 2];
        if !second {
            s.pointer = m.read((self.regs[0x18] as u16 & 0xF0) << 6 | 0x3F8 | i as u16);
            self.bus = s.pointer;
        }
        if s.dma {
            for k in 0..if second { 2 } else { 1 } {
                let v = m.read((s.pointer as u16) << 6 | s.mc as u16);
                if second && k == 0 {
                    self.bus = v;
                }
                bytes[k] = v;
                s.mc = (s.mc + 1) & 63;
            }
        }
        self.arriving = (i as u8 | if second { 0x90 } else { 0x80 } | (s.dma as u8) << 6, bytes[0], bytes[1]);
    }

    /// The border's top and bottom. (It stops at once, but only starts from the left or a new line.)
    #[inline(always)]
    fn check_top(&mut self, line: u16) {
        let tall = self.regs[0x11] & 8 != 0;
        if line == if tall { 51 } else { 55 } && self.regs[0x11] & 0x10 != 0 {
            (self.border_v, self.border_wanted) = (false, false);
        } else if line == if tall { 251 } else { 247 } {
            self.border_wanted = true;
        }
        if self.cycle == 1 {
            self.border_v = self.border_wanted;
        }
    }

    /// What each pair of bits is, for a character and its colour.
    #[inline(always)]
    fn colours(mode: u8, ch: u8, colour: u8) -> ([u8; 4], bool) {
        const R: u8 = 0x80;
        let c = colour & 15;
        match mode {
            0 => ([R | 0x21, 0, c, c], false),
            1 if colour & 8 == 0 => ([R | 0x21, 0, c & 7, c & 7], false),
            1 => ([R | 0x21, R | 0x22, R | 0x23, c & 7], true),
            2 => ([ch & 15, 0, ch >> 4, ch >> 4], false),
            3 => ([R | 0x21, ch >> 4, ch & 15, c], true),
            4 => ([R | (0x21 + (ch >> 6)), 0, c, c], false),
            // (The ones that aren't meant to be are black, but sprites still bump into them.)
            5 => ([0; 4], colour & 8 != 0),
            6 => ([0; 4], false),
            _ => ([0; 4], true),
        }
    }

    #[inline(always)]
    fn wanted_mode(&self) -> u8 {
        self.regs[0x11] >> 4 & 6 | self.regs[0x16] >> 4 & 1
    }
    /// The eight pixels round the middle of a cycle.
    #[inline(always)]
    fn draw(&mut self, c: u8) {
        // Mostly it's border, with nothing going on behind it.
        if self.border && !self.moving && !(16..=17).contains(&c) {
            self.put([0xA0; 8], c);
        } else {
            self.draw_all(c);
        }
        if self.changed {
            (self.mode, self.wide, self.behind, self.many) = (self.wanted_mode(), self.regs[0x1D], self.regs[0x1B], self.regs[0x1C]);
            self.was = self.regs;
            self.changed = false;
        }
        self.held = self.next;
        if self.arriving.0 != 0 {
            self.arrive();
        }
    }
    fn arrive(&mut self) {
        let (what, a, b) = std::mem::take(&mut self.arriving);
        let s = &mut self.sprites[what as usize & 7];
        if what & 0x10 == 0 {
            s.running = false;
        }
        if what & 0x40 != 0 {
            s.data = if what & 0x10 != 0 { s.data << 16 | (a as u32) << 8 | b as u32 } else { s.data << 8 | a as u32 } & 0xFF_FFFF;
        }
    }
    /// Looks the colours up. All but the first are what the processor's just made them.
    #[inline(always)]
    fn put(&mut self, px: [u8; 8], c: u8) {
        let row = self.line.wrapping_sub(FIRST) as usize;
        // (NTSC's frame goes on from the last line to the first few.)
        let row = if self.ntsc && self.line < 13 { self.line as usize + 247 } else { row };
        let at = c as usize * 8 - 4;
        if row < HEIGHT && (LEFT..LEFT + WIDTH).contains(&at) {
            let to = row * WIDTH + at - LEFT;
            let regs = &self.regs;
            for (p, c) in self.frame[to..to + 8].iter_mut().zip(px) {
                let c = if c & 0x80 != 0 { regs[c as usize & 63] } else { c };
                *p = self.palette[c as usize & 15];
            }
            if px[0] & 0x80 != 0 {
                self.frame[to] = self.palette[self.was[px[0] as usize & 63] as usize & 15];
            }
        }
    }

    fn draw_all(&mut self, c: u8) {
        let x = self.x() - 4;
        let scroll = self.was[0x16] as u16 & 7;
        let wanted = self.wanted_mode();
        let mut px = [0u8; 8];
        // Which pixels count as in front, for sprites.
        let mut front = 0u8;
        if (16..=57).contains(&c) {
            let (mut colours, mut double) = Self::colours(self.mode, self.out.1, self.out.2);
            for (k, p) in px.iter_mut().enumerate() {
                if k >= 4 && self.changed {
                    // (Turning a mode on is quicker than turning it off.)
                    self.mode = match k {
                        4 | 5 => self.mode | wanted & 6,
                        6 => self.mode & 1 | wanted & 6,
                        _ => wanted,
                    };
                    (colours, double) = Self::colours(self.mode, self.out.1, self.out.2);
                }
                if k as u16 == scroll {
                    self.out = if self.border_v || c == 16 || c == 57 { (0, 0, 0) } else { self.held };
                    self.out_pair = 0;
                    (colours, double) = Self::colours(self.mode, self.out.1, self.out.2);
                }
                let bits = self.out.0;
                if double {
                    if self.out_pair == 0 {
                        self.out_bits = bits >> 6;
                    }
                } else {
                    self.out_bits = bits >> 6 & 2 | bits >> 7;
                }
                self.out_pair ^= 1;
                self.out.0 = bits << 1;
                front |= (self.out_bits >> 1) << k;
                *p = colours[self.out_bits as usize & 3];
            }
        } else {
            self.out = (0, 0, 0);
            px = [if matches!(self.mode, 0 | 1 | 3 | 4) { 0xA1 } else { 0 }; 8];
        }
        if self.moving {
            self.draw_sprites(x, &mut px, front);
        }

        // The border goes over everything.
        let (left, right) = if self.was[0x16] & 8 == 0 { (31, 335) } else { (24, 344) };
        for (k, p) in px.iter_mut().enumerate() {
            let x = x + k as u16;
            if x == left {
                self.border_v = self.border_wanted;
                if !self.border_v {
                    self.border = false;
                }
            } else if x == right {
                self.border = true;
            }
            if self.border {
                *p = 0xA0;
            }
        }
        self.put(px, c);
    }

    fn draw_sprites(&mut self, x: u16, px: &mut [u8; 8], front: u8) {
        let mut any = [0u8; 8];
        let ground = *px;
        for (k, p) in px.iter_mut().enumerate() {
            if k >= 6 && self.changed {
                (self.wide, self.behind) = (self.regs[0x1D], self.regs[0x1B]);
                if k == 7 {
                    // (Changing this starts its pairs again.)
                    let changed = self.many ^ self.regs[0x1C];
                    self.many = self.regs[0x1C];
                    for (i, s) in self.sprites.iter_mut().enumerate() {
                        s.pair &= changed >> i & 1 == 0;
                    }
                }
            }
            for i in (0..8).rev() {
                let s = &mut self.sprites[i];
                if !s.running {
                    let at = self.was[i * 2] as u16 | (self.was[0x10] as u16 >> i & 1) << 8;
                    if !s.shown || x + k as u16 != at || s.data == 0 {
                        continue;
                    }
                    (s.running, s.half, s.pair, s.pixel) = (true, true, true, 0);
                }
                let on = |v: u8| v >> i & 1 != 0;
                if s.half {
                    if !on(self.many) {
                        s.pixel = (s.data >> 22) as u8 & 2;
                    } else {
                        if s.pair {
                            s.pixel = (s.data >> 22) as u8 & 3;
                        }
                        s.pair = !s.pair;
                    }
                    s.data = s.data << 1 & 0xFF_FFFF;
                }
                s.half = !on(self.wide) || !s.half;
                if s.pixel != 0 {
                    any[k] |= 1 << i;
                    // (The lowest number wins, and if it goes behind the picture the others don't show through.)
                    *p = if on(self.behind) && front >> k & 1 != 0 { ground[k] } else { [0, 0xA5, 0xA7 + i as u8, 0xA6][s.pixel as usize] };
                } else if s.data == 0 {
                    s.running = false;
                }
            }
        }
        let (mut together, mut touching) = (0, 0);
        for (k, a) in any.iter().enumerate() {
            if a & a.wrapping_sub(1) != 0 {
                together |= a;
            }
            if front >> k & 1 != 0 {
                touching |= a;
            }
        }
        for (r, v, flag) in [(0x1E, together, 4), (0x1F, touching, 2)] {
            if v != 0 {
                if self.regs[r] == 0 {
                    self.raise(flag);
                }
                self.regs[r] |= v;
            }
        }
    }

    pub fn peek(&self, r: u16) -> u8 {
        let r = r as usize & 63;
        let v = self.regs[r];
        match r {
            0x11 => v & 0x7F | (self.line >> 1) as u8 & 0x80,
            0x12 => self.line as u8,
            0x16 => v | 0xC0,
            0x18 => v | 1,
            0x19 => v & 15 | 0x70 | (self.irq as u8) << 7,
            0x1A => v | 0xF0,
            0x20..=0x2E => v | 0xF0,
            0x2F.. => 0xFF,
            _ => v,
        }
    }
    pub fn read(&mut self, r: u16) -> u8 {
        let v = self.peek(r);
        if matches!(r & 63, 0x1E | 0x1F) {
            self.regs[r as usize & 63] = 0;
        }
        v
    }
    pub fn write(&mut self, r: u16, v: u8) {
        let r = r as usize & 63;
        self.changed = true;
        match r {
            0x13 | 0x14 | 0x1E | 0x1F => return,
            0x19 => {
                self.regs[0x19] &= !v & 15;
                return self.update_irq();
            }
            0x17 => {
                // (Clearing it just as the line's bytes are counted muddles the count.)
                for (i, s) in self.sprites.iter_mut().enumerate() {
                    if v >> i & 1 == 0 && !s.stretch {
                        if self.cycle == 15 {
                            s.mc = 0x2A & s.base & s.mc | 0x15 & (s.base | s.mc);
                        }
                        s.stretch = true;
                    }
                }
            }
            _ => {}
        }
        self.regs[r] = v;
        if r == 0x1A {
            self.update_irq();
        }
        if r == 0x11 || r == 0x12 {
            // (Moving it to the line it's on counts as getting there.)
            let same = self.line == self.wanted();
            if same && !self.matched {
                self.raise(1);
            }
            self.matched = same;
        }
    }

    /// The light pen's line, which a joystick's fire button in port 1 pulls too.
    pub fn light_pen(&mut self, low: bool) {
        if low && !self.pen_line {
            self.pen_now();
        }
        self.pen_line = low;
    }
    fn pen_now(&mut self) {
        if !self.pen && self.line != self.lines() - 1 {
            self.pen = true;
            self.regs[0x13] = (self.x() / 2 + 4) as u8;
            self.regs[0x14] = self.line as u8;
            self.raise(8);
        }
    }
}

impl Vic {
    /// Whether what a state gave it could be so.
    pub fn sound(&self) -> bool {
        self.line < self.lines() && self.cycle <= self.cycles() && self.vc < 0x400 && self.vc_base < 0x400 && self.rc < 8 && self.vmli < 40 && self.sprites.iter().all(|s| s.mc < 64 && s.base < 64)
    }
}
