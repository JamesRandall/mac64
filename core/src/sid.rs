//! The SID, 6581 or 8580, a cycle at a time: three voices with their envelopes' quirks, ring modulation and
//! sync, the filter, and the volume register that plays samples.
//!
//! How many cycles each thing takes to have its effect follows what the authors of reSID found by looking at
//! real chips. The analogue parts are models: the filter's a plain state-variable one with each chip's range
//! of frequencies, and mixed waveforms come from bits pulling their neighbours down.

use crate::state::{State, Sync};
use crate::sync_fields;

pub const RATE: u32 = 44_100;

/// What the counter gets to between steps, for attack; decay and release count these three times over on average.
const RATES: [u16; 16] = [8, 31, 62, 94, 148, 219, 266, 312, 391, 976, 1953, 3125, 3906, 11719, 19531, 31250];
const ATTACK: u8 = 0;
const DECAY: u8 = 1;
const RELEASE: u8 = 2;

#[derive(Clone, Copy, Default)]
pub struct Voice {
    pub freq: u16,
    pub pw: u16,
    pub control: u8,
    pub ad: u8,
    pub sr: u8,
    newer: bool,
    phase: u32,
    /// Where it was a cycle ago, which pulses (and in an 8580 the others) come from.
    before: u32,
    noise: u32,
    /// Cycles until the noise moves on.
    shifting: u8,
    /// Its top bit's just gone up, which is what the next voice syncs to.
    rose: bool,
    tested: u32,
    /// What it's putting out, in 12 bits, and as the last waveform left it.
    pub wave: u16,
    faded: u32,
    pub envelope: u8,
    /// What the processor sees of it.
    seen: u8,
    stage: u8,
    next_stage: u8,
    /// Cycles until the stage changes, a step's taken, and the slower counter starts again.
    staging: u8,
    stepping: u8,
    slowing: u8,
    rate: u16,
    period: u16,
    again: bool,
    exp: u8,
    slow: u8,
    slow_next: u8,
    done: bool,
}
sync_fields!(Voice { freq, pw, control, ad, sr, newer, phase, before, noise, shifting, rose, tested, wave, faded, envelope, seen, stage, next_stage, staging, stepping, slowing, rate, period, again, exp, slow, slow_next, done });

impl Voice {
    fn new(newer: bool) -> Voice {
        Voice { newer, phase: 0x55_5555, before: 0x55_5555, noise: 0x7F_FFFE, slow: 1, stage: RELEASE, period: RATES[0], done: true, ..Voice::default() }
    }

    fn write(&mut self, r: usize, v: u8) {
        match r {
            0 => self.freq = self.freq & 0xFF00 | v as u16,
            1 => self.freq = self.freq & 0xFF | (v as u16) << 8,
            2 => self.pw = self.pw & 0xF00 | v as u16,
            3 => self.pw = self.pw & 0xFF | (v as u16 & 15) << 8,
            4 => {
                if (v ^ self.control) & 1 != 0 {
                    self.gate(v & 1 != 0);
                }
                let (was, now) = (self.control >> 4, v >> 4);
                if v & 8 != 0 && self.control & 8 == 0 {
                    (self.phase, self.shifting, self.tested) = (0, 0, 0);
                } else if v & 8 == 0 && self.control & 8 != 0 {
                    // Letting go of test moves the noise on, and what it was mixed with can get into it first.
                    if was > 8 && now != 8 && !(was == 12 && (!self.newer || now != 9 && now != 14)) {
                        self.wear();
                    }
                    self.noise = (self.noise << 1 | !self.noise >> 17 & 1) & 0x7F_FFFF;
                }
                self.control = v;
            }
            5 => {
                self.ad = v;
                self.set_period();
            }
            _ => {
                self.sr = v;
                self.set_period();
            }
        }
    }
    fn set_period(&mut self) {
        self.period = RATES[match self.stage {
            ATTACK => self.ad >> 4,
            DECAY => self.ad & 15,
            _ => self.sr & 15,
        } as usize];
    }
    /// The start of an attack or a release, which take a few cycles to come about.
    fn gate(&mut self, on: bool) {
        if on {
            self.next_stage = ATTACK;
            // (The decay's rate is used by accident for the first of them.)
            self.stage = DECAY;
            self.set_period();
            self.staging = 2;
            if self.again || self.slowing == 2 {
                self.stepping = if self.slow == 1 || self.slowing == 2 { 2 } else { 4 };
            } else if self.slowing == 1 {
                self.staging = 3;
            }
        } else {
            self.next_stage = RELEASE;
            self.staging = if self.stepping > 0 { 3 } else { 2 };
        }
    }

    #[inline(always)]
    fn step(&mut self) {
        self.rose = false;
        self.before = self.phase;
        if self.control & 8 != 0 {
            // (Held in test, the noise fills up with ones in the end.)
            self.tested = self.tested.saturating_add(1);
            if self.tested == if self.newer { 0x95_0000 } else { 0x8000 } {
                self.noise = 0x7F_FFFF;
            }
        } else {
            self.phase = (self.before + self.freq as u32) & 0xFF_FFFF;
            let up = !self.before & self.phase;
            self.rose = up & 0x80_0000 != 0;
            if up & 0x08_0000 != 0 {
                self.shifting = 2;
            } else if self.shifting > 0 {
                self.shifting -= 1;
                if self.shifting == 0 {
                    self.noise = (self.noise << 1 | (self.noise >> 22 ^ self.noise >> 17) & 1) & 0x7F_FFFF;
                }
            }
        }

        self.seen = self.envelope;
        // Mostly the envelope's only counting.
        if self.slow_next | self.staging | self.stepping | self.slowing | self.again as u8 != 0 {
            self.step_envelope();
        }
        // It only looks for the number it wants: set lower than where it is, it has to go all the way round.
        if self.rate != self.period {
            self.rate += 1;
            if self.rate & 0x8000 != 0 {
                self.rate = 1;
            }
        } else {
            self.again = true;
        }
    }
    fn step_envelope(&mut self) {
        if self.slow_next > 0 {
            (self.slow, self.slow_next) = (self.slow_next, 0);
        }
        if self.staging > 0 {
            self.staging -= 1;
            if self.next_stage == ATTACK && self.staging == 0 {
                (self.stage, self.done) = (ATTACK, false);
                self.set_period();
            } else if self.next_stage == RELEASE && (self.stage == ATTACK && self.staging == 0 || self.stage == DECAY && self.staging == 1) {
                self.stage = RELEASE;
                self.set_period();
            }
        }
        let due = |n: &mut u8| {
            *n -= (*n > 0) as u8;
            *n == 0
        };
        if self.stepping > 0 && due(&mut self.stepping) {
            if !self.done {
                if self.stage == ATTACK {
                    self.envelope = self.envelope.wrapping_add(1);
                    if self.envelope == 0xFF {
                        self.stage = DECAY;
                        self.set_period();
                    }
                } else {
                    self.envelope = self.envelope.wrapping_sub(1);
                }
                match self.envelope {
                    0xFF => self.slow_next = 1,
                    0x5D => self.slow_next = 2,
                    0x36 => self.slow_next = 4,
                    0x1A => self.slow_next = 8,
                    0x0E => self.slow_next = 16,
                    0x06 => self.slow_next = 30,
                    0 => (self.slow_next, self.done) = (1, true),
                    _ => {}
                }
            }
        } else if self.stepping == 0 && self.slowing > 0 && due(&mut self.slowing) {
            self.exp = 0;
            if self.stage == DECAY && self.envelope != (self.sr >> 4) * 0x11 || self.stage == RELEASE {
                self.stepping = 1;
            }
        } else if self.stepping == 0 && self.slowing == 0 && self.again {
            (self.rate, self.again) = (0, false);
            if self.stage == ATTACK {
                self.exp = 0;
                self.stepping = 2;
            } else if !self.done {
                self.exp += 1;
                if self.exp == self.slow {
                    self.slowing = if self.slow == 1 { 1 } else { 2 };
                } else if self.exp > 30 {
                    self.exp = 0;
                }
            }
        }
    }

    /// Mixed with noise, a waveform's low bits get into what makes it.
    fn wear(&mut self) {
        for (bit, at) in [(20, 11), (18, 10), (14, 9), (11, 8), (9, 7), (5, 6), (2, 5), (0, 4)] {
            self.noise = self.noise & !(1 << bit) | (self.wave as u32 >> at & 1) << bit;
        }
    }

    fn noise_out(&self) -> u16 {
        let n = self.noise;
        ((n >> 20 & 1) << 11 | (n >> 18 & 1) << 10 | (n >> 14 & 1) << 9 | (n >> 11 & 1) << 8 | (n >> 9 & 1) << 7 | (n >> 5 & 1) << 6 | (n >> 2 & 1) << 5 | (n & 1) << 4) as u16
    }
}

#[derive(Clone, Copy, Default)]
struct Filter {
    low: f32,
    band: f32,
    high: f32,
}

pub struct Sid {
    pub voices: [Voice; 3],
    pub newer: bool,
    pub cutoff: u16,
    pub resonance: u8,
    pub volume: u8,
    filter: Filter,
    w0: f32,
    q: f32,
    ext: (f32, f32),
    /// The last byte written, which is what registers that can't be read give for a while.
    bus: u8,
    bus_for: u32,
    pub paddles: [u8; 2],
    /// Voices silenced from outside.
    pub muted: u8,
    pub hz: u32,
    // From a million samples a second to 44,100: a ring of what's gone, and where the next sample falls.
    ring: Vec<f32>,
    at: usize,
    place: u32,
    kernel: Vec<f32>,
    pub output: Vec<i16>,
    /// Sounds from elsewhere: the tape, and a drive's head.
    pub extra: f32,
    /// The loudest each voice has been since it was last asked.
    pub peaks: [f32; 3],
}

const TAPS: usize = 256;
const STEPS: usize = 32;

impl Sid {
    pub fn new(newer: bool, hz: u32) -> Sid {
        let mut s = Sid {
            voices: [Voice::new(newer); 3],
            newer, cutoff: 0, resonance: 0, volume: 0, filter: Filter::default(), w0: 0.0, q: 1.0, ext: (0.0, 0.0), bus: 0, bus_for: 0, paddles: [0xFF; 2], muted: 0, hz,
            ring: vec![0.0; TAPS * 2], at: 0, place: 0, kernel: vec![], output: Vec::with_capacity(4096), peaks: [0.0; 3], extra: 0.0,
        };
        // A windowed sinc, a little under half the rate, at 32 places between samples.
        let cut = 17_000.0 / hz as f64;
        for step in 0..=STEPS {
            let shift = step as f64 / STEPS as f64;
            let k: Vec<f64> = (0..TAPS)
                .map(|i| {
                    let t = i as f64 - TAPS as f64 / 2.0 + shift;
                    let x = 2.0 * std::f64::consts::PI * cut * t;
                    let sinc = if t.abs() < 1e-9 { 1.0 } else { x.sin() / x };
                    let w = std::f64::consts::PI * ((i as f64 + shift) / TAPS as f64);
                    sinc * w.sin().powi(2)
                })
                .collect();
            let sum: f64 = k.iter().sum();
            s.kernel.extend(k.iter().map(|v| (v / sum) as f32));
        }
        s.tune();
        s
    }

    fn tune(&mut self) {
        let f = if self.newer {
            30.0 + self.cutoff as f32 * 12_000.0 / 2047.0
        } else {
            // How a 6581's cutoff goes with the number it's given, as people have measured theirs.
            const POINTS: [(f32, f32); 15] = [(0.0, 220.0), (256.0, 250.0), (384.0, 300.0), (512.0, 420.0), (640.0, 780.0), (768.0, 1600.0), (896.0, 3200.0), (992.0, 4800.0), (1088.0, 6000.0), (1216.0, 8000.0), (1344.0, 10_800.0), (1472.0, 13_300.0), (1600.0, 15_400.0), (1792.0, 17_000.0), (2048.0, 18_000.0)];
            let c = self.cutoff as f32;
            let i = POINTS.iter().rposition(|p| p.0 <= c).unwrap_or(0).min(POINTS.len() - 2);
            let (a, b) = (POINTS[i], POINTS[i + 1]);
            a.1 + (b.1 - a.1) * (c - a.0) / (b.0 - a.0)
        };
        self.w0 = 2.0 * std::f32::consts::PI * f.min(16_000.0) / self.hz as f32;
        self.q = if self.newer { 1.0 / (0.707 + (self.resonance >> 4) as f32 / 9.0) } else { 1.0 / (0.707 + (self.resonance >> 4) as f32 / 15.0) };
    }

    pub fn write(&mut self, r: u16, v: u8) {
        let r = r as usize & 31;
        (self.bus, self.bus_for) = (v, if self.newer { 0xA2000 } else { 0x1D00 });
        match r {
            0..=20 => self.voices[r / 7].write(r % 7, v),
            21 => self.cutoff = self.cutoff & 0x7F8 | v as u16 & 7,
            22 => self.cutoff = self.cutoff & 7 | (v as u16) << 3,
            23 => self.resonance = v,
            24 => self.volume = v,
            _ => {}
        }
        if (21..=23).contains(&r) {
            self.tune();
        }
    }
    pub fn peek(&self, r: u16) -> u8 {
        match r & 31 {
            25 => self.paddles[0],
            26 => self.paddles[1],
            27 => (self.voices[2].wave >> 4) as u8,
            28 => self.voices[2].seen,
            _ => self.bus,
        }
    }

    /// The waveform a voice makes now. `ring` is the phase of the one it's modulated by, now and a cycle ago.
    #[inline(always)]
    fn waveform(v: &Voice, ring: (u32, u32)) -> Option<u16> {
        let (p, ring) = if v.newer { (v.before, ring.1) } else { (v.phase, ring.0) };
        let c = v.control;
        let triangle = || {
            let m = if c & 0x24 == 4 { p ^ !ring } else { p };
            ((if m & 0x80_0000 != 0 { !p } else { p }) >> 11) as u16 & 0xFFE
        };
        let saw = (p >> 12) as u16;
        let pulse = || if c & 8 != 0 || (v.before >> 12) as u16 >= v.pw { 0xFFF } else { 0 };
        Some(match c >> 4 {
            0 => return None,
            1 => triangle(),
            2 => saw,
            4 => pulse(),
            8 => v.noise_out(),
            k => {
                let mut w = 0xFFF;
                if k & 1 != 0 {
                    w &= triangle();
                }
                if k & 2 != 0 {
                    w &= saw;
                }
                if k & 4 != 0 {
                    w &= pulse();
                }
                if k & 8 != 0 {
                    return Some(w & v.noise_out());
                }
                pulled(w, k, v.newer)
            }
        })
    }

    /// Some cycles, all at once: nothing it does depends on anything but what it's told.
    pub fn run(&mut self, cycles: u32) {
        let gain = [0, 1, 2].map(|i| if self.muted >> i & 1 != 0 { 0.0 } else { 1.0 / (2048.0 * 255.0) });
        let through = [0, 1, 2].map(|i| self.resonance >> i & 1 != 0);
        let heard = [0, 1, 2].map(|i| (i != 2 || self.volume & 0x80 == 0 || through[2]) as u8 as f32);
        // Where silence is: well off the middle in a 6581, which is why its volume alone makes sound.
        let (middle, offset) = if self.newer { (2048.0, 0.0) } else { (896.0, 0.35) };
        let mode = self.volume >> 4;
        let on = [1, 2, 4].map(|b| if mode & b != 0 { 1.0f32 } else { 0.0 });
        let volume = (self.volume & 15) as f32 / 15.0;
        let syncs = self.voices.iter().any(|v| v.control & 2 != 0);
        let offsets = [0, 1].map(|f| (0..3).filter(|i| through[*i] == (f == 1)).map(|i| offset * heard[i]).sum::<f32>());
        let (mut f, mut ext) = (self.filter, self.ext);
        let mut sounds = [0.0f32; 3];
        for _ in 0..cycles {
            for v in &mut self.voices {
                v.step();
            }
            if syncs {
                self.sync_voices();
            }
            let mut to = offsets;
            for i in 0..3 {
                let v = &self.voices[i];
                if v.envelope == 0 && v.control < 0x90 && v.control > 0xF && (v.newer || v.control & 0x20 == 0 || v.control & 0xD0 == 0) {
                    sounds[i] = 0.0;
                    continue;
                }
                let envelope = v.envelope as f32;
                let sound = (self.shape(i) as f32 - middle) * envelope;
                sounds[i] = sound;
                to[through[i] as usize] += sound * gain[i] * heard[i];
            }
            let [straight, filtered] = to;
            f.high = f.band * self.q - f.low - filtered;
            f.band -= self.w0 * f.high;
            f.low -= self.w0 * f.band;
            // (The 6581's filter won't swing much past what it's given.)
            if !self.newer {
                f.band = f.band.clamp(-4.0, 4.0);
            }
            let out = (straight - f.low * on[0] - f.band * on[1] - f.high * on[2]) * volume;
            // The C64's own circuit after it: a little off the top, and nothing that stands still.
            ext.0 += 0.1 * (out - ext.0);
            ext.1 += 0.0001 * (ext.0 - ext.1);
            let out = ext.0 - ext.1 + self.extra;

            self.ring[self.at] = out;
            self.ring[self.at + TAPS] = out;
            self.at = (self.at + 1) % TAPS;
            self.place += RATE;
            if self.place >= self.hz {
                self.place -= self.hz;
                self.sample();
                for i in 0..3 {
                    self.peaks[i] = self.peaks[i].max(sounds[i].abs() / (2048.0 * 255.0));
                }
            }
        }
        (self.filter, self.ext) = (f, ext);
        for i in 0..3 {
            if self.voices[i].control > 0xF {
                self.shape(i);
            }
        }
        if self.bus_for > 0 {
            self.bus_for = self.bus_for.saturating_sub(cycles);
            if self.bus_for == 0 {
                self.bus = 0;
            }
        }
    }

    fn sync_voices(&mut self) {
        for i in 0..3 {
            let from = (i + 2) % 3;
            // (Unless what it follows is being reset by its own, at the same moment.)
            if self.voices[i].control & 2 != 0 && self.voices[from].rose && !(self.voices[from].control & 2 != 0 && self.voices[(from + 2) % 3].rose) {
                self.voices[i].phase = 0;
            }
        }
    }

    /// Works out what a voice's waveform is now.
    #[inline(always)]
    fn shape(&mut self, i: usize) -> u16 {
        let ring = &self.voices[if i == 0 { 2 } else { i - 1 }];
        let ring = (ring.phase, ring.before);
        let v = &mut self.voices[i];
        match Self::waveform(v, ring) {
            Some(w) => {
                (v.wave, v.faded) = (w, 0);
                // (Noise with another waveform wears itself away.)
                if v.control > 0x8F && v.control & 8 == 0 && v.shifting != 1 {
                    v.wear();
                }
                // In a 6581 a sawtooth's top bit can be pulled down with the rest.
                if !v.newer && v.control & 0x20 != 0 && v.control & 0xD0 != 0 {
                    v.phase &= (w as u32) << 12 | 0x7F_FFFF;
                }
            }
            // With no waveform it holds the last, and lets it go slowly.
            None => {
                v.faded = v.faded.saturating_add(1);
                if v.faded == 0x1D000 {
                    v.wave = 0;
                }
            }
        }
        v.wave
    }

    fn sample(&mut self) {
        let step = (self.place as usize * STEPS) / RATE as usize;
        let k = &self.kernel[step.min(STEPS) * TAPS..][..TAPS];
        let sum: f32 = k.iter().zip(&self.ring[self.at..self.at + TAPS]).map(|(a, b)| a * b).sum();
        self.output.push((sum * 10_500.0).clamp(-32_767.0, 32_767.0) as i16);
    }
}

/// Mixed waveforms share their wires: each bit that's low pulls at those near it, and a high one gives way if it's outnumbered.
fn pulled(w: u16, kind: u8, newer: bool) -> u16 {
    if w == 0 {
        return 0;
    }
    // (How hard they pull, from the older chip, where little's left, to the newer.)
    let limit = match (kind, newer) {
        (3, false) => 0.5,
        (3, true) => 0.75,
        (5, false) => 0.9,
        (5, true) => 1.3,
        (6, false) => 0.8,
        (6, true) => 1.3,
        (_, false) => 0.35,
        (_, true) => 0.7,
    };
    let mut out = 0;
    for bit in 0..12u32 {
        if w >> bit & 1 == 0 {
            continue;
        }
        let mut pull = 0.0f32;
        for d in 1..6u32 {
            let weight = 1.0 / (d * d) as f32;
            if bit >= d && w >> (bit - d) & 1 == 0 {
                pull += weight;
            }
            if bit + d < 12 && w >> (bit + d) & 1 == 0 {
                pull += weight * 0.6;
            }
        }
        if pull < limit {
            out |= 1 << bit;
        }
    }
    out
}

impl Sync for f32 {
    fn sync(&mut self, s: &mut State) {
        let mut b = self.to_bits();
        b.sync(s);
        *self = f32::from_bits(b);
    }
}
impl Sync for Sid {
    fn sync(&mut self, s: &mut State) {
        self.voices.sync(s);
        self.newer.sync(s);
        self.cutoff.sync(s);
        self.resonance.sync(s);
        self.volume.sync(s);
        for f in [&mut self.filter.low, &mut self.filter.band, &mut self.filter.high, &mut self.ext.0, &mut self.ext.1] {
            f.sync(s);
            if s.loading() && !f.is_finite() {
                *f = 0.0;
            }
        }
        self.bus.sync(s);
        self.bus_for.sync(s);
        self.paddles.sync(s);
        self.at.sync(s);
        self.place.sync(s);
        self.ring[..TAPS].iter_mut().for_each(|v| v.sync(s));
        if s.loading() {
            self.at %= TAPS;
            self.place = self.place.min(self.hz - 1);
            self.ring.copy_within(..TAPS, TAPS);
            self.tune();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crossings(s: &[i16]) -> usize {
        s.windows(2).filter(|w| w[0] < 0 && w[1] >= 0).count()
    }
    #[test]
    fn plays_a_note() {
        for newer in [false, true] {
            let mut s = Sid::new(newer, 985_248);
            // An A: 440 Hz is 7493.
            for (r, v) in [(24, 15), (5, 0x00), (6, 0xF0), (0, 0x45), (1, 0x1D), (4, 0x11)] {
                s.write(r, v);
            }
            for _ in 0..985_248 * 2 {
                s.run(1);
            }
            assert_eq!(s.output.len(), 88_200);
            let n = crossings(&s.output[44_100..]);
            assert!((439..=441).contains(&n), "{n}");
            assert!(s.output[44_100..].iter().any(|&v| v > 4000));
        }
    }
    #[test]
    fn the_envelope_takes_its_time() {
        let mut s = Sid::new(false, 985_248);
        for (r, v) in [(5, 0x5A), (6, 0x84), (4, 0x11)] {
            s.write(r, v);
        }
        let mut n = 0;
        while s.voices[0].envelope < 0xFF {
            s.run(1);
            n += 1;
        }
        // 56 ms for an attack of 5.
        assert!((56_000 - 1000..56_000 + 1000).contains(&n), "{n}");
        for _ in 0..3_000_000 {
            s.run(1);
        }
        assert_eq!(s.voices[0].envelope, 0x88);
        s.write(4, 0x10);
        for _ in 0..1_000_000 {
            s.run(1);
        }
        assert_eq!(s.voices[0].envelope, 0);
    }
    #[test]
    fn the_volume_alone_makes_a_sound() {
        let mut s = Sid::new(false, 985_248);
        for i in 0..200_000 {
            if i % 1000 == 0 {
                s.write(24, if i / 1000 & 1 == 0 { 15 } else { 0 });
            }
            s.run(1);
        }
        assert!(s.output[4000..].iter().any(|&v| v.abs() > 2000));
    }
}
