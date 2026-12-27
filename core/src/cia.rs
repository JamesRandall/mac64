//! The 6526: two timers, a clock, a serial register and two ports. The timers' delays are passed along a
//! pipeline, a bit a cycle, after Wolfgang Lorenz's account of how the chip behaves.

use crate::sync_fields;

const COUNT_A0: u32 = 1;
const COUNT_A2: u32 = 4;
const COUNT_A3: u32 = 8;
const COUNT_B0: u32 = 0x10;
const COUNT_B1: u32 = 0x20;
const COUNT_B2: u32 = 0x40;
const COUNT_B3: u32 = 0x80;
const LOAD_A0: u32 = 0x100;
const LOAD_A1: u32 = 0x200;
/// It's just been loaded, and what's written to its latch goes straight through.
const LOAD_A2: u32 = 0x400;
const LOAD_B0: u32 = 0x800;
const LOAD_B1: u32 = 0x1000;
const LOAD_B2: u32 = 0x2000;
const PULSE_A0: u32 = 0x4000;
const PULSE_B0: u32 = 0x1_0000;
const IRQ0: u32 = 0x4_0000;
const IRQ1: u32 = 0x8_0000;
const ONCE_A: u32 = 0x10_0000;
const ONCE_B: u32 = 0x20_0000;
/// The last bit of a byte's gone, and the interrupt for it a few cycles later.
const SENT0: u32 = 0x40_0000;
const SENT: u32 = SENT0 << 4;
/// What comes from the bit before.
const KEEP: u32 = !(COUNT_A0 | COUNT_B0 | LOAD_A0 | LOAD_B0 | PULSE_A0 | PULSE_B0 | IRQ0 | ONCE_A | ONCE_B | SENT0);

#[derive(Clone, Default)]
pub struct Cia {
    pub pra: u8,
    pub prb: u8,
    pub ddra: u8,
    pub ddrb: u8,
    pub ta: u16,
    pub tb: u16,
    pub latch_a: u16,
    pub latch_b: u16,
    pub cra: u8,
    pub crb: u8,
    icr: u8,
    pub mask: u8,
    pub irq: bool,
    delay: u32,
    feed: u32,
    /// PB6 and PB7, when the timers have them.
    toggle: u8,
    pulse: u8,
    /// The later 6526A raises its interrupt a cycle sooner.
    pub newer: bool,
    // Hours, minutes, seconds, tenths, in decimal.
    pub tod: [u8; 4],
    pub alarm: [u8; 4],
    held: [u8; 4],
    holding: bool,
    stopped: bool,
    ticks: u8,
    sdr: u8,
    shift: u8,
    bits: u8,
    waiting: bool,
    low: bool,
    /// The alarm goes off when the time gets to it, not all the while it's there.
    rung: bool,
}
sync_fields!(Cia { pra, prb, ddra, ddrb, ta, tb, latch_a, latch_b, cra, crb, icr, mask, irq, delay, feed, toggle, pulse, newer, tod, alarm, held, holding, stopped, ticks, sdr, shift, bits, waiting, low, rung });

impl Cia {
    pub fn new(newer: bool) -> Cia {
        Cia { ta: 0xFFFF, tb: 0xFFFF, latch_a: 0xFFFF, latch_b: 0xFFFF, tod: [1, 0, 0, 0], stopped: true, newer, ..Cia::default() }
    }

    fn flag(&mut self, f: u8) {
        self.icr |= f;
        if self.mask & f != 0 && !self.irq {
            self.delay |= if self.newer { IRQ1 } else { IRQ0 };
        }
    }

    #[inline(always)]
    pub fn tick(&mut self) {
        let mut d = self.delay;
        // (Most cycles, only the timers count.)
        if d & COUNT_A3 != 0 {
            self.ta = self.ta.wrapping_sub(1);
        }
        if d & COUNT_B3 != 0 {
            self.tb = self.tb.wrapping_sub(1);
        }
        if self.ta == 0 && d & COUNT_A2 != 0 {
            self.toggle ^= 0x40;
            self.delay |= PULSE_A0;
            self.pulse |= 0x40;
            if (d | self.feed) & ONCE_A != 0 {
                self.cra &= !1;
                self.delay &= !(COUNT_A2 | 3);
                self.feed &= !COUNT_A0;
            }
            if self.crb & 0x41 == 0x41 {
                self.delay |= COUNT_B1;
            }
            self.delay |= LOAD_A1;
            self.flag(1);
            self.serial();
            d = self.delay;
        }
        if d & LOAD_A1 != 0 {
            self.ta = self.latch_a;
            self.delay &= !COUNT_A2;
        }
        if self.tb == 0 && self.delay & COUNT_B2 != 0 {
            self.toggle ^= 0x80;
            self.delay |= PULSE_B0;
            self.pulse |= 0x80;
            if (self.delay | self.feed) & ONCE_B != 0 {
                self.crb &= !1;
                self.delay &= !(COUNT_B2 | COUNT_B1 | COUNT_B0);
                self.feed &= !COUNT_B0;
            }
            self.delay |= LOAD_B1;
            self.flag(2);
        }
        if self.delay & LOAD_B1 != 0 {
            self.tb = self.latch_b;
            self.delay &= !COUNT_B2;
        }
        // (A pulse lasts a cycle, unless there's another straight after.)
        if self.pulse != 0 {
            if self.delay & PULSE_A0 == 0 {
                self.pulse &= !0x40;
            }
            if self.delay & PULSE_B0 == 0 {
                self.pulse &= !0x80;
            }
        }
        if self.delay & SENT != 0 {
            self.flag(8);
        }
        if self.delay & IRQ1 != 0 {
            self.irq = true;
        }
        self.delay = self.delay << 1 & KEEP | self.feed;
    }

    /// Timer A running out turns the serial clock over. Each time it falls a bit goes out, and it's
    /// ready for another byte when the last one has.
    fn serial(&mut self) {
        if self.cra & 0x40 == 0 {
            return;
        }
        if self.low {
            self.low = false;
        } else if self.bits > 0 || self.waiting {
            if self.bits == 0 {
                self.waiting = false;
                (self.shift, self.bits) = (self.sdr, 8);
            }
            self.low = true;
            self.bits -= 1;
            if self.bits == 0 {
                self.delay |= SENT0;
            }
        }
    }

    /// The falling edge of its FLAG line: the cassette's signal, or a serial device asking.
    pub fn flag_line(&mut self) {
        self.flag(16);
    }

    /// What port B's pins would be, with the timers' outputs.
    pub fn port_b(&self) -> u8 {
        let mut v = self.prb | !self.ddrb;
        for (r, bit) in [(self.cra, 0x40), (self.crb, 0x80)] {
            if r & 2 != 0 {
                let on = if r & 4 != 0 { self.toggle & bit } else { self.pulse & bit };
                v = v & !bit | on;
            }
        }
        v
    }
    pub fn port_a(&self) -> u8 {
        self.pra | !self.ddra
    }

    /// The mains, 50 or 60 times a second.
    pub fn mains(&mut self) {
        if self.stopped {
            return;
        }
        self.ticks += 1;
        if self.ticks < if self.cra & 0x80 != 0 { 5 } else { 6 } {
            return;
        }
        self.ticks = 0;
        let up = |v: &mut u8, end: u8| {
            *v = if *v & 15 == 9 { (*v & 0xF0) + 0x10 & 0x7F } else { *v & 0xF0 | (*v + 1) & 15 };
            let over = *v == end;
            if over {
                *v = 0;
            }
            over
        };
        let t = &mut self.tod;
        t[3] = (t[3] + 1) & 15;
        if t[3] == 10 {
            t[3] = 0;
            if up(&mut t[2], 0x60) && up(&mut t[1], 0x60) {
                let pm = t[0] & 0x80;
                let mut h = t[0] & 0x1F;
                h = if h == 0x12 { 1 } else if h == 9 { 0x10 } else { h & 0x10 | (h + 1) & 15 };
                t[0] = h | if h == 0x12 { pm ^ 0x80 } else { pm };
            }
        }
        self.alarm_now();
    }
    fn alarm_now(&mut self) {
        let now = self.tod == self.alarm;
        if now && !self.rung {
            self.flag(4);
        }
        self.rung = now;
    }

    pub fn peek(&self, r: u16) -> u8 {
        let t = if self.holding { &self.held } else { &self.tod };
        match r & 15 {
            0 => self.port_a(),
            1 => self.port_b(),
            2 => self.ddra,
            3 => self.ddrb,
            4 => self.ta as u8,
            5 => (self.ta >> 8) as u8,
            6 => self.tb as u8,
            7 => (self.tb >> 8) as u8,
            n @ 8..=11 => t[11 - n as usize],
            12 => self.sdr,
            13 => self.icr | (self.irq as u8) << 7,
            14 => self.cra,
            _ => self.crb,
        }
    }
    /// (The ports are read by whoever knows what's plugged in.)
    pub fn read(&mut self, r: u16) -> u8 {
        let v = self.peek(r);
        match r & 15 {
            13 => {
                self.icr = 0;
                self.irq = false;
                self.delay &= !(IRQ0 | IRQ1);
            }
            11 if !self.holding => {
                self.held = self.tod;
                self.holding = true;
            }
            8 => self.holding = false,
            _ => {}
        }
        v
    }
    pub fn write(&mut self, r: u16, v: u8) {
        match r & 15 {
            0 => self.pra = v,
            1 => self.prb = v,
            2 => self.ddra = v,
            3 => self.ddrb = v,
            4 => {
                self.latch_a = self.latch_a & 0xFF00 | v as u16;
                if self.delay & LOAD_A2 != 0 {
                    self.ta = self.latch_a;
                }
            }
            5 => {
                self.latch_a = self.latch_a & 0xFF | (v as u16) << 8;
                if self.delay & LOAD_A2 != 0 {
                    self.ta = self.latch_a;
                }
                if self.cra & 1 == 0 {
                    self.delay |= LOAD_A0;
                }
            }
            6 => {
                self.latch_b = self.latch_b & 0xFF00 | v as u16;
                if self.delay & LOAD_B2 != 0 {
                    self.tb = self.latch_b;
                }
            }
            7 => {
                self.latch_b = self.latch_b & 0xFF | (v as u16) << 8;
                if self.delay & LOAD_B2 != 0 {
                    self.tb = self.latch_b;
                }
                if self.crb & 1 == 0 {
                    self.delay |= LOAD_B0;
                }
            }
            n @ 8..=11 => {
                let i = 11 - n as usize;
                let v = v & [0x9F, 0x7F, 0x7F, 0x0F][i];
                if self.crb & 0x80 != 0 {
                    self.alarm[i] = v;
                } else {
                    // (Setting 12 turns AM and PM over.)
                    self.tod[i] = if i == 0 && v & 0x1F == 0x12 { v ^ 0x80 } else { v };
                    match i {
                        0 => self.stopped = true,
                        3 if self.stopped => (self.stopped, self.ticks) = (false, 0),
                        _ => {}
                    }
                }
                self.alarm_now();
            }
            12 => {
                self.sdr = v;
                if self.cra & 0x40 != 0 {
                    self.waiting = true;
                }
            }
            13 => {
                self.mask = if v & 0x80 != 0 { self.mask | v & 31 } else { self.mask & !v };
                if self.mask & self.icr & 31 != 0 && !self.irq {
                    self.delay |= if self.newer { IRQ1 } else { IRQ0 };
                }
            }
            14 => {
                if v & 0x21 == 1 {
                    self.delay |= COUNT_A0 | 2;
                    self.feed |= COUNT_A0;
                } else {
                    self.delay &= !(COUNT_A0 | 2);
                    self.feed &= !COUNT_A0;
                }
                if v & 8 != 0 { self.feed |= ONCE_A } else { self.feed &= !ONCE_A }
                if v & 16 != 0 {
                    self.delay |= LOAD_A0;
                }
                if v & 1 != 0 && self.cra & 1 == 0 {
                    self.toggle |= 0x40;
                }
                if (v ^ self.cra) & 0x40 != 0 {
                    (self.bits, self.low, self.waiting) = (0, false, false);
                }
                self.cra = v & 0xEF;
            }
            _ => {
                if v & 0x61 == 1 {
                    self.delay |= COUNT_B0 | COUNT_B1;
                    self.feed |= COUNT_B0;
                } else {
                    self.delay &= !(COUNT_B0 | COUNT_B1);
                    self.feed &= !COUNT_B0;
                }
                if v & 8 != 0 { self.feed |= ONCE_B } else { self.feed &= !ONCE_B }
                if v & 16 != 0 {
                    self.delay |= LOAD_B0;
                }
                if v & 1 != 0 && self.crb & 1 == 0 {
                    self.toggle |= 0x80;
                }
                self.crb = v & 0xEF;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_timer_counts() {
        let mut c = Cia::new(false);
        c.write(4, 5);
        c.write(5, 0);
        c.write(13, 0x81);
        for _ in 0..4 {
            c.tick();
        }
        assert_eq!(c.ta, 5);
        c.write(14, 1);
        let mut seen = vec![];
        for _ in 0..12 {
            c.tick();
            seen.push((c.read(4), c.irq));
        }
        // It starts two cycles late, and its interrupt comes a cycle after it reaches nothing.
        let n: Vec<u8> = seen.iter().map(|s| s.0).collect();
        assert_eq!(n, [5, 5, 4, 3, 2, 1, 5, 5, 4, 3, 2, 1]);
        assert_eq!(seen.iter().position(|s| s.1), Some(7));
    }

    #[test]
    fn the_clock_tells_the_time() {
        let mut c = Cia::new(false);
        for (r, v) in [(11, 0x11), (10, 0x59), (9, 0x59), (8, 9)] {
            c.write(r, v);
        }
        for _ in 0..6 {
            c.mains();
        }
        assert_eq!(c.tod, [0x92, 0, 0, 0]);
    }
}
