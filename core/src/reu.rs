//! The RAM Expansion Unit: up to 512K that copies itself to and from the C64's memory, a byte a cycle.

use crate::state::{State, Sync};

#[derive(Default)]
pub struct Reu {
    pub ram: Vec<u8>,
    pub status: u8,
    pub command: u8,
    pub c64: u16,
    pub at: u32,
    pub length: u16,
    mask: u8,
    control: u8,
    /// As they were set, for when it's asked to put them back.
    held: (u16, (u32, u16)),
    /// Ready, waiting for $FF00 to be written.
    pub armed: bool,
}

impl Reu {
    pub fn new(k: usize) -> Reu {
        let mut r = Reu { ram: vec![0; k * 1024], ..Reu::default() };
        r.reset();
        r
    }
    pub fn reset(&mut self) {
        *self = Reu { ram: std::mem::take(&mut self.ram), command: 0x10, length: 0xFFFF, held: (0, (0, 0xFFFF)), ..Reu::default() };
        self.status = if self.ram.len() > 128 << 10 { 0x10 } else { 0 };
    }
    pub fn irq(&self) -> bool {
        self.status & 0x80 != 0
    }
    pub fn peek(&self, r: u16) -> u8 {
        match r & 31 {
            0 => self.status,
            1 => self.command,
            2 => self.c64 as u8,
            3 => (self.c64 >> 8) as u8,
            4 => self.at as u8,
            5 => (self.at >> 8) as u8,
            6 => (self.at >> 16) as u8 | 0xF8,
            7 => self.length as u8,
            8 => (self.length >> 8) as u8,
            9 => self.mask | 0x1F,
            10 => self.control | 0x3F,
            _ => 0xFF,
        }
    }
    pub fn read(&mut self, r: u16) -> u8 {
        let v = self.peek(r);
        if r & 31 == 0 {
            self.status &= 0x1F;
        }
        v
    }
    /// True if it should start copying now.
    pub fn write(&mut self, r: u16, v: u8) -> bool {
        let h = &mut self.held;
        match r & 31 {
            1 => {
                self.command = v;
                if v & 0x80 != 0 {
                    self.armed = v & 0x10 == 0;
                    return !self.armed;
                }
            }
            2 => {
                h.0 = h.0 & 0xFF00 | v as u16;
                self.c64 = h.0;
            }
            3 => {
                h.0 = h.0 & 0xFF | (v as u16) << 8;
                self.c64 = h.0;
            }
            4 => {
                h.1 .0 = h.1 .0 & 0x7FF00 | v as u32;
                self.at = h.1 .0;
            }
            5 => {
                h.1 .0 = h.1 .0 & 0x700FF | (v as u32) << 8;
                self.at = h.1 .0;
            }
            6 => {
                h.1 .0 = h.1 .0 & 0xFFFF | (v as u32 & 7) << 16;
                self.at = h.1 .0;
            }
            7 => {
                h.1 .1 = h.1 .1 & 0xFF00 | v as u16;
                self.length = h.1 .1;
            }
            8 => {
                h.1 .1 = h.1 .1 & 0xFF | (v as u16) << 8;
                self.length = h.1 .1;
            }
            9 => {
                self.mask = v & 0xE0;
                self.raise(0);
            }
            10 => self.control = v & 0xC0,
            _ => {}
        }
        false
    }
    fn raise(&mut self, f: u8) {
        self.status |= f;
        if self.mask & 0x80 != 0 && self.status & self.mask & 0x60 != 0 {
            self.status |= 0x80;
        }
    }
    fn place(&self) -> usize {
        self.at as usize % self.ram.len()
    }
    pub fn load(&self) -> u8 {
        self.ram[self.place()]
    }
    pub fn store(&mut self, v: u8) {
        let at = self.place();
        self.ram[at] = v;
    }
    /// On to the next byte. False when that was the last.
    pub fn next(&mut self) -> bool {
        if self.control & 0x80 == 0 {
            self.c64 = self.c64.wrapping_add(1);
        }
        if self.control & 0x40 == 0 {
            self.at = self.at + 1 & 0x7FFFF;
        }
        if self.length == 1 {
            self.raise(0x40);
            return false;
        }
        self.length = self.length.wrapping_sub(1);
        true
    }
    /// Comparing, they weren't the same.
    pub fn differed(&mut self) {
        self.raise(0x20);
    }
    pub fn finish(&mut self) {
        if self.command & 0x20 != 0 {
            (self.c64, (self.at, self.length)) = self.held;
        }
        self.command = self.command & 0x7F | 0x10;
        self.armed = false;
    }
}
impl Sync for Reu {
    fn sync(&mut self, s: &mut State) {
        s.vec(&mut self.ram, 512 << 10);
        self.status.sync(s);
        self.command.sync(s);
        self.c64.sync(s);
        self.at.sync(s);
        self.length.sync(s);
        self.mask.sync(s);
        self.control.sync(s);
        self.held.sync(s);
        self.armed.sync(s);
        if s.loading() && self.ram.is_empty() {
            self.ram = vec![0; 1024];
            s.fail();
        }
    }
}
