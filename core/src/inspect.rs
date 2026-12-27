//! What's inside the machine, for the debugger's windows and for agents: as JSON, and as the text on the screen.

use crate::cart::Cart;
use crate::disc::{self, Disc, KINDS};
use crate::machine::{Place, C64};
use crate::tape::Tape;
use crate::tune::Tune;
use crate::{basic, debug, keys, roms, vic};
use serde_json::{json, Value};
use std::collections::HashMap;

pub fn registers(c: &C64) -> Value {
    let z = &c.cpu;
    let flags: String = "NV-BDIZC".chars().enumerate().map(|(i, n)| if z.p & 0x80 >> i != 0 { n } else { '·' }).collect();
    json!({"pc": z.pc, "a": z.a, "x": z.x, "y": z.y, "sp": z.s, "p": z.p, "flags": flags, "port": c.bus.port, "ddr": c.bus.ddr, "jammed": z.jammed})
}

pub const COLOURS: [&str; 16] = ["Black", "White", "Red", "Cyan", "Purple", "Green", "Blue", "Yellow", "Orange", "Brown", "Light red", "Dark grey", "Grey", "Light green", "Light blue", "Light grey"];

pub fn colour(n: u8) -> Value {
    let n = n as usize & 15;
    json!({"number": n, "name": COLOURS[n], "rgb": vic::PALETTE[n].to_le_bytes()[..3].iter().fold(0u32, |v, b| v << 8 | *b as u32)})
}

const REGISTERS: [&str; 47] = [
    "Sprite 0 X", "Sprite 0 Y", "Sprite 1 X", "Sprite 1 Y", "Sprite 2 X", "Sprite 2 Y", "Sprite 3 X", "Sprite 3 Y", "Sprite 4 X", "Sprite 4 Y", "Sprite 5 X", "Sprite 5 Y", "Sprite 6 X", "Sprite 6 Y", "Sprite 7 X", "Sprite 7 Y",
    "Sprites’ X, high bits", "Control 1", "Raster line", "Light pen X", "Light pen Y", "Sprites on", "Control 2", "Sprites twice as tall", "Memory", "Interrupts", "Interrupts wanted", "Sprites behind", "Multicolour sprites", "Sprites twice as wide",
    "Sprites touching", "Sprites touching the picture", "Border", "Background 0", "Background 1", "Background 2", "Background 3", "Sprite multicolour 0", "Sprite multicolour 1",
    "Sprite 0 colour", "Sprite 1 colour", "Sprite 2 colour", "Sprite 3 colour", "Sprite 4 colour", "Sprite 5 colour", "Sprite 6 colour", "Sprite 7 colour",
];

/// Where the picture comes from, now.
pub struct Picture {
    pub bank: u16,
    pub screen: u16,
    pub characters: u16,
    pub bitmap: u16,
    pub mode: usize,
    /// The characters are the ROM's.
    pub rom: bool,
}
pub const MODES: [&str; 8] = ["Characters", "Multicolour characters", "Bitmap", "Multicolour bitmap", "Extended background", "Not a mode (black)", "Not a mode (black)", "Not a mode (black)"];
pub fn picture(c: &C64) -> Picture {
    let r = &c.bus.vic.regs;
    let bank = ((!c.bus.cia[1].port_a() & 3) as u16) << 14;
    let at = (r[0x18] as u16 & 14) << 10;
    Picture { bank, screen: bank | (r[0x18] as u16 & 0xF0) << 6, characters: bank | at, bitmap: bank | (r[0x18] as u16 & 8) << 10, mode: (r[0x11] >> 4 & 6 | r[0x16] >> 4 & 1) as usize, rom: at & 0x3000 == 0x1000 && bank & 0x4000 == 0 }
}

pub fn hardware(c: &C64) -> Value {
    let b = &c.bus;
    let (v, p, s) = (&b.vic, picture(c), &b.sid);
    let r = &v.regs;
    let on = |reg: usize, i: usize| r[reg] >> i & 1 != 0;
    let kinds = |f: u8| ["raster", "sprite and picture", "sprites", "light pen"].iter().enumerate().filter(|(i, _)| f >> i & 1 != 0).map(|x| *x.1).collect::<Vec<_>>();
    let hz = b.hz() as f64;
    let filter: Vec<&str> = [(16, "low"), (32, "band"), (64, "high")].iter().filter(|f| s.volume & f.0 != 0).map(|f| f.1).collect();
    json!({
        "vic": {
            "model": if v.ntsc { "6567" } else { "6569" }, "registers": (0..47).map(|i| json!({"address": 0xD000 + i, "name": REGISTERS[i as usize], "value": v.peek(i)})).collect::<Vec<_>>(),
            "line": v.line, "cycle": v.cycle, "lines": v.lines(), "cyclesPerLine": v.cycles(), "badLine": v.bad, "idle": v.idle, "row": v.rc, "counter": v.vc, "raster": r[0x12] as u16 | (r[0x11] as u16 & 0x80) << 1,
            "mode": MODES[p.mode], "modeNumber": p.mode, "shown": r[0x11] & 0x10 != 0, "rows": if r[0x11] & 8 != 0 { 25 } else { 24 }, "columns": if r[0x16] & 8 != 0 { 40 } else { 38 }, "scrollX": r[0x16] & 7, "scrollY": r[0x11] & 7,
            "bank": p.bank, "screen": p.screen, "characters": p.characters, "charactersInROM": p.rom, "bitmap": p.bitmap, "border": colour(r[0x20]), "background": (0x21..0x25).map(|i| colour(r[i])).collect::<Vec<_>>(),
            "interrupt": v.irq, "interrupts": kinds(r[0x19]), "interruptsWanted": kinds(r[0x1A]), "spriteColours": [colour(r[0x25]), colour(r[0x26])],
            "sprites": (0..8).map(|i| {
                let pointer = b.ram[p.screen as usize + 0x3F8 + i];
                json!({"on": on(0x15, i), "x": r[i * 2] as u16 | (on(0x10, i) as u16) << 8, "y": r[i * 2 + 1], "colour": colour(r[0x27 + i]), "multicolour": on(0x1C, i), "wide": on(0x1D, i), "tall": on(0x17, i), "behind": on(0x1B, i), "pointer": pointer, "address": p.bank | (pointer as u16) << 6,
                    "touching": on(0x1E, i), "touchingPicture": on(0x1F, i)})
            }).collect::<Vec<_>>(),
        },
        "sid": {
            "model": if s.newer { "8580" } else { "6581" }, "volume": s.volume & 15, "cutoff": s.cutoff, "resonance": s.resonance >> 4,
            "filter": filter, "voice3Off": s.volume & 128 != 0,
            "voices": s.voices.iter().enumerate().map(|(i, v)| json!({
                "frequency": v.freq, "hertz": v.freq as f64 * hz / 16_777_216.0, "pulseWidth": v.pw, "control": v.control, "waveform": waveform(v.control), "gate": v.control & 1 != 0, "sync": v.control & 2 != 0, "ring": v.control & 4 != 0, "test": v.control & 8 != 0,
                "attack": v.ad >> 4, "decay": v.ad & 15, "sustain": v.sr >> 4, "release": v.sr & 15, "envelope": v.envelope, "filtered": s.resonance >> i & 1 != 0,
            })).collect::<Vec<_>>(),
        },
        "cia": b.cia.iter().enumerate().map(|(i, x)| {
            let timer = |n: u16, latch: u16, control: u8| json!({"value": n, "latch": latch, "running": control & 1 != 0, "once": control & 8 != 0});
            let t = x.tod;
            json!({"timerA": timer(x.ta, x.latch_a, x.cra), "timerB": timer(x.tb, x.latch_b, x.crb), "time": format!("{:X}:{:02X}:{:02X}.{:X} {}", t[3] & 0x1F, t[2], t[1], t[0], if t[3] & 0x80 != 0 { "pm" } else { "am" }), "mask": x.mask, "interrupt": x.irq,
                "portA": x.port_a(), "portB": x.port_b(), "directionA": x.ddra, "directionB": x.ddrb, "interrupts": if i == 0 { "IRQ" } else { "NMI" }})
        }).collect::<Vec<_>>(),
        "memory": (0..16u16).map(|i| place_name(b.place(i << 12))).collect::<Vec<_>>(), "port": b.port, "direction": b.ddr,
        "cartridge": b.cart.as_ref().map(cartridge),
        "reu": b.reu.as_ref().map(|r| json!({"size": r.ram.len() >> 10, "status": r.status, "command": r.command, "c64": r.c64, "address": r.at, "length": r.length})),
        "keyboard": &b.keys[..8], "joysticks": [b.keys[8], b.keys[9]], "mutedChannels": s.muted,
        "tape": tape_deck(c),
        "drives": (0..2).map(|i| drive(c, i)).collect::<Vec<_>>(),
        "machine": machine(c),
    })
}

fn waveform(control: u8) -> String {
    let w: Vec<&str> = [(16, "triangle"), (32, "sawtooth"), (64, "pulse"), (128, "noise")].iter().filter(|w| control & w.0 != 0).map(|w| w.1).collect();
    if w.is_empty() { "none".into() } else { w.join(" and ") }
}

pub fn place_name(p: Place) -> &'static str {
    match p {
        Place::Ram => "RAM",
        Place::Basic => "BASIC",
        Place::Kernal => "KERNAL",
        Place::Characters => "Characters",
        Place::Io => "I/O",
        Place::CartLow | Place::CartHigh => "Cartridge",
        Place::Nothing => "Nothing",
    }
}

/// Whether a drive's light is on, its motor's going, and it's writing.
pub fn drive_lights(c: &C64, i: usize) -> (bool, bool, bool) {
    let d = &c.bus.drives[i];
    match &d.real {
        Some(r) => (r.led(), r.motor(), r.writing()),
        None => {
            let busy = c.bus.now < c.bus.busy_until && d.dos.busy();
            (busy, busy, busy && d.dos.writing())
        }
    }
}

fn drive(c: &C64, i: usize) -> Value {
    let d = &c.bus.drives[i];
    let (led, motor, _) = drive_lights(c, i);
    json!({"number": 8 + i, "on": c.bus.hardware.drives[i], "real": d.real.is_some(), "track": d.real.as_ref().map(|r| r.track()), "motor": motor, "light": led, "status": if d.real.is_none() { json!(d.dos.status()) } else { Value::Null }, "disc": d.disc.as_ref().map(|x| disc::text(&x.title().0)), "writes": d.disc.as_ref().map(|d| d.writes)})
}

pub fn machine(c: &C64) -> Value {
    let (h, b) = (&c.bus.hardware, &c.bus);
    let own = b.own.marks();
    let one = |i: usize, d: &[u8]| {
        let r = roms::identify(d);
        json!({"name": if roms::crc(d) == own[i] { "Mac64’s own" } else { &r.name }, "bundled": roms::crc(d) == own[i], "known": r.known, "crc": r.crc})
    };
    json!({
        "standard": if h.ntsc { "NTSC" } else { "PAL" }, "hz": b.hz(), "sid": if h.sid8580 { "8580" } else { "6581" }, "reu": h.reu, "drives": h.drives, "trueDrive": h.true_drive, "printer": h.printer,
        "roms": {"basic": one(0, &b.roms.basic), "kernal": one(1, &b.roms.kernal), "characters": one(2, &b.roms.characters), "drive": b.roms.drive.as_ref().map(|d| one(3, d))},
        "cartridge": b.cart.as_ref().map(cartridge),
    })
}

pub fn cartridge(c: &Cart) -> Value {
    json!({"kind": "cartridge", "name": c.name, "type": c.kind_name(), "size": c.size() >> 10, "banks": c.banks(), "bank": c.bank, "button": c.has_button(), "writes": c.writes, "exrom": c.exrom, "game": c.game})
}

pub fn tape_deck(c: &C64) -> Value {
    let d = &c.bus.tape;
    let hz = crate::tape::HZ as f64;
    json!({
        "tape": d.tape.is_some(), "motor": d.motor, "playing": d.playing, "recording": d.recording, "seconds": d.at as f64 / hz,
        "length": d.tape.as_ref().map_or(0.0, |t| t.length as f64 / hz), "recorded": d.recorded_time() as f64 / hz,
        "block": d.tape.as_ref().map(|t| t.blocks.iter().rposition(|b| b.at <= d.at)),
    })
}

pub fn tape(t: &Tape) -> Value {
    let hz = crate::tape::HZ as f64;
    let files = if t.programs.is_empty() { t.files() } else { t.programs.clone() };
    json!({
        "kind": "tape", "seconds": t.length as f64 / hz,
        "blocks": t.blocks.iter().map(|b| json!({"name": b.name, "seconds": b.at as f64 / hz, "bytes": b.data.len()})).collect::<Vec<_>>(),
        "files": files.iter().map(|f| json!({"name": f.name, "kind": f.kind_name(), "load": f.load, "length": f.data.len(), "seconds": f.at as f64 / hz})).collect::<Vec<_>>(),
    })
}

pub fn disc(d: &Disc) -> Value {
    let (title, id) = d.title();
    let files = d.files();
    json!({
        "kind": "disc", "format": format!("{:?}", d.kind), "title": disc::text(&title), "id": disc::text(&id), "free": d.free(), "tracks": d.tracks, "protected": d.protected, "start": start_command(d),
        "files": files.iter().map(|f| {
            let b = d.read(f);
            let program = f.kind == 2 && b.len() >= 2;
            json!({"name": f.text(), "kind": KINDS[f.kind as usize % 5], "blocks": f.blocks, "size": b.len(), "readOnly": f.locked, "open": f.open, "load": program.then(|| u16::from_le_bytes([b[0], b[1]]))})
        }).collect::<Vec<_>>(),
    })
}

/// What to type to start a disc: nothing, if it hasn't a program on.
pub fn start_command(d: &Disc) -> Option<String> {
    d.files().iter().any(|f| f.kind == 2).then(|| "LOAD\"*\",8,1\nRUN".into())
}

pub fn tune(t: &Tune) -> Value {
    json!({"kind": "tune", "title": t.title, "author": t.author, "released": t.released, "songs": t.songs, "song": t.first, "load": t.load, "length": t.data.len(), "sid": if t.newer { "8580" } else { "6581" }})
}

/// The characters on the screen: by their codes, or in a bitmap by looking for the shapes the ROM has for them.
pub fn screen_text(c: &C64) -> Vec<String> {
    let (b, p) = (&c.bus, picture(c));
    let small = p.rom && b.vic.regs[0x18] & 2 != 0;
    let one = |code: u8| if code == 0xA0 { '█' } else { keys::shown(code & 0x7F, small) };
    let bitmap = p.mode & 2 != 0;
    let mut shapes: HashMap<&[u8], char> = HashMap::new();
    if bitmap {
        for set in [1, 0] {
            for i in (0..128usize).rev() {
                shapes.insert(&b.roms.characters[set * 0x800 + i * 8..][..8], keys::shown(i as u8, set == 1));
            }
        }
    }
    (0..25).map(|y| {
        (0..40).map(|x| {
            let i = y * 40 + x;
            if !bitmap {
                return one(b.ram[p.screen as usize + i] & if p.mode == 4 { 0x3F } else { 0xFF });
            }
            let g = &b.ram[p.bitmap as usize + i * 8..][..8];
            let turned: Vec<u8> = g.iter().map(|b| !b).collect();
            match shapes.get(g).or(shapes.get(&turned[..])) {
                Some(ch) => *ch,
                None => '▒',
            }
        }).collect::<String>().trim_end().to_string()
    }).collect()
}

/// BASIC's program, wherever it's been put.
pub fn program(c: &C64) -> (u16, Vec<basic::Line>) {
    let at = u16::from_le_bytes([c.bus.ram[basic::START as usize], c.bus.ram[basic::START as usize + 1]]);
    // (Before BASIC's started, that's nothing.)
    let at = if (0x300..0xD000).contains(&at) { at } else { basic::PROGRAM };
    (at, basic::list(&c.bus.ram[at as usize..0xD000]))
}

pub fn listing(c: &C64) -> Value {
    let (at, lines) = program(c);
    json!({"lines": lines.iter().map(|l| json!({"number": l.number, "address": at as usize + l.at, "text": l.text})).collect::<Vec<_>>(), "current": debug::basic_line(c)})
}
