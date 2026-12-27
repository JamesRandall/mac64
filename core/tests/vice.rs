//! VICE's own test programs, which it shares with other emulators' authors. They aren't in here: fetch
//! https://svn.code.sf.net/p/vice-emu/code/testprogs, then
//!   MAC64_VICE_TESTS=<its folder> cargo test --release --test vice -- --nocapture
//! MAC64_VICE_ONLY=text picks out some, MAC64_VICE_SHOW=1 prints the screens of the ones that fail,
//! and MAC64_VICE_OUT=folder keeps pictures of the ones that differ.
//! The programs report by writing to $D7FF, or are judged by what they've drawn.

use c64_core::cart::Cart;
use c64_core::disc::Disc;
use c64_core::machine::*;
use c64_core::reu::Reu;
use c64_core::{png, vic};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

const LETTERS: &str = "only its letters differ";

struct Case {
    folder: String,
    program: String,
    picture: bool,
    limit: u64,
    options: Vec<String>,
}

fn normal(p: &str) -> String {
    let mut out: Vec<&str> = vec![];
    for x in p.split('/') {
        match x {
            "" | "." => {}
            ".." => { out.pop(); }
            _ => out.push(x),
        }
    }
    out.join("/")
}

/// Only what these pictures need of PNG: 8 bits, not interlaced.
fn picture(d: &[u8]) -> Option<(usize, Vec<[u8; 3]>)> {
    let (mut at, mut data, mut pal) = (8, vec![], vec![]);
    let (mut w, mut kind) = (0, 0);
    while at + 8 <= d.len() {
        let n = u32::from_be_bytes(d[at..at + 4].try_into().ok()?) as usize;
        let body = d.get(at + 8..at + 8 + n)?;
        match &d[at + 4..at + 8] {
            b"IHDR" => {
                w = u32::from_be_bytes(body[..4].try_into().ok()?) as usize;
                kind = body[9];
                if body[8] != 8 { return None; }
            }
            b"PLTE" => pal = body.to_vec(),
            b"IDAT" => data.extend(body),
            _ => {}
        }
        at += n + 12;
    }
    let mut raw = vec![];
    flate2::read::ZlibDecoder::new(&data[..]).read_to_end(&mut raw).ok()?;
    let n = match kind { 2 => 3, 6 => 4, 0 | 3 => 1, _ => return None };
    let (mut last, mut out) = (vec![0u8; w * n], vec![]);
    for row in raw.chunks_exact(w * n + 1) {
        let mut line = row[1..].to_vec();
        for i in 0..line.len() {
            let (a, b, c) = (if i >= n { line[i - n] } else { 0 }, last[i], if i >= n { last[i - n] } else { 0 });
            line[i] = line[i].wrapping_add(match row[0] {
                0 => 0,
                1 => a,
                2 => b,
                3 => ((a as u16 + b as u16) / 2) as u8,
                _ => {
                    let p = a as i32 + b as i32 - c as i32;
                    let (x, y, z) = ((p - a as i32).abs(), (p - b as i32).abs(), (p - c as i32).abs());
                    if x <= y && x <= z { a } else if y <= z { b } else { c }
                }
            });
        }
        for p in line.chunks_exact(n) {
            out.push(match kind { 0 => [p[0]; 3], 3 => [0, 1, 2].map(|i| pal[p[0] as usize * 3 + i]), _ => [p[0], p[1], p[2]] });
        }
        last = line;
    }
    Some((w, out))
}

/// The colours VICE has drawn with over the years.
const PALETTES: [[u32; 16]; 3] = [
    [0x000000, 0xFFFFFF, 0x68372B, 0x70A4B2, 0x6F3D86, 0x588D43, 0x352879, 0xB8C76F, 0x6F4F25, 0x433900, 0x9A6759, 0x444444, 0x6C6C6C, 0x9AD284, 0x6C5EB5, 0x959595],
    [0x000000, 0xFFFFFF, 0x7C352B, 0x5AA6B1, 0x694185, 0x5D8643, 0x212E78, 0xCFBE6F, 0x894A26, 0x5B3300, 0xAF6459, 0x434343, 0x6B6B6B, 0xA0CB84, 0x5665B3, 0x959595],
    [0x000000, 0xFFFFFF, 0x813338, 0x75CEC8, 0x8E3C97, 0x56AC4D, 0x2E2C9B, 0xEDF171, 0x8E5029, 0x553800, 0xC46C71, 0x4A4A4A, 0x7B7B7B, 0xA9FF9F, 0x706DEB, 0xB2B2B2],
];
fn colours(px: &[[u8; 3]]) -> Vec<u8> {
    let mut seen: BTreeMap<[u8; 3], [(u32, u8); 3]> = BTreeMap::new();
    for p in px {
        seen.entry(*p).or_insert_with(|| {
            PALETTES.map(|pal| {
                pal.iter().enumerate().map(|(i, c)| {
                    let d = |s: u32, v: u8| ((c >> s & 255) as i32 - v as i32).pow(2) as u32;
                    (d(16, p[0]) + d(8, p[1]) + d(0, p[2]), i as u8)
                }).min().unwrap()
            })
        });
    }
    let best = (0..3).min_by_key(|i| seen.values().map(|v| v[*i].0).sum::<u32>()).unwrap();
    px.iter().map(|p| seen[p][best].1).collect()
}

fn go(root: &Path, c: &Case, roms: &[u8]) -> Result<(), String> {
    let has = |o: &str| c.options.iter().any(|x| x == o);
    let mount = |k: &str| c.options.iter().find_map(|x| x.strip_prefix(k)).map(|f| root.join(normal(&format!("{}/{f}", c.folder))));
    let read = |p: &PathBuf| std::fs::read(p).map_err(|_| "missing".to_string());
    let mut m = C64::new(roms)?;
    let ntsc = has("vicii-ntsc");
    let h = Hardware { ntsc, sid8580: has("sid-new"), ..Hardware::default() };
    let r = m.bus.roms.clone();
    m.set_hardware(h, r);
    let new_cia = has("cia-new");
    m.bus.cia.iter_mut().for_each(|c| c.newer = new_cia);
    m.bus.reu = [128, 256, 512].iter().find(|k| has(&format!("reu{k}k"))).map(|k| Reu::new(*k));
    if let Some(p) = mount("mountcrt:") {
        m.insert_cart(Some(Cart::open(&read(&p)?)?));
        m.bus.cia.iter_mut().for_each(|c| c.newer = new_cia);
    }
    if let Some(p) = mount("mountd64:").or(mount("mountg64:")).or(mount("mountd81:")) {
        m.insert_disc(0, Some(Arc::new(Disc::open(&read(&p)?)?)));
    }
    let mut marks = vec![0; 0x10000];
    marks[0xD7FF] = WATCH_WRITE;
    m.bus.watch = Some(Box::new(Watch { marks, hits: vec![] }));
    if !c.program.is_empty() {
        let d = read(&root.join(&c.folder).join(&c.program))?;
        m.run(3_000_000, false);
        let at = u16::from_le_bytes([d[0], d[1]]) as usize;
        let end = (at + d.len() - 2).min(0x10000);
        m.bus.ram[at..end].copy_from_slice(&d[2..2 + end - at]);
        for z in [0x2D, 0x2F, 0x31, 0xAE] {
            m.bus.ram[z..z + 2].copy_from_slice(&(end as u16).to_le_bytes());
        }
        // (Some look at which drive they came from, and at what loading leaves behind.)
        m.bus.ram[0xBA] = 8;
        m.bus.type_text("run\n");
    }
    let until = m.bus.now + c.limit;
    let mut code = None;
    while m.bus.now < until && code.is_none() {
        m.run(until, true);
        code = m.bus.watch.as_ref().unwrap().hits.first().map(|h| h.value);
        m.bus.sid.output.clear();
        if m.cpu.jammed && !c.picture {
            break;
        }
    }
    if std::env::var("MAC64_VICE_SHOW").is_ok() && code != Some(0) {
        println!("--- {} {}\n{}", c.program, c.options.join(" "), c64_core::inspect::screen_text(&m).join("\n"));
    }
    if !c.picture {
        return match code {
            Some(0) => Ok(()),
            Some(v) => Err(format!("said {v:02X}")),
            None => Err(format!("timed out{}", if m.cpu.jammed { ", jammed" } else { "" })),
        };
    }
    let name = if c.program.is_empty() { c.options.iter().find_map(|x| x.strip_prefix("mountcrt:").or(x.strip_prefix("mountd64:"))).unwrap_or("").to_string() } else { c.program.clone() };
    let p = root.join(&c.folder).join("references").join(format!("{name}.png"));
    let (w, px) = picture(&read(&p)?).ok_or("unreadable picture")?;
    m.run(m.bus.now + 40_000, true);
    let theirs = colours(&px);
    // (VICE's NTSC pictures start further down.)
    let frame = &m.bus.vic.frame[if ntsc && theirs.len() / w <= vic::HEIGHT - 12 { 12 * vic::WIDTH } else { 0 }..];
    let ours: Vec<u8> = frame.iter().map(|p| vic::PALETTE.iter().position(|c| c == p).unwrap() as u8).collect();
    // Letters aren't the same shape in the free characters. If the only difference is inside places for characters
    // that have the same two colours in both, it's that.
    let (mut wrong, mut letters) = (0, 0);
    for y in 0..theirs.len() / w {
        for x in 0..w.min(vic::WIDTH) {
            if theirs[y * w + x] != ours[y * vic::WIDTH + x] {
                let top = if theirs.len() / w < 272 { 1 } else { 5 };
                let (cx, cy) = (x & !7, (y + top) / 8 * 8);
                let look = |p: &[u8], w: usize| {
                    let mut v: Vec<u8> = (cy.saturating_sub(top)..(cy + 8 - top).min(p.len() / w)).flat_map(|y| (cx..cx + 8).map(move |x| (y, x))).map(|(y, x)| p[y * w + x]).collect();
                    v.sort();
                    v.dedup();
                    v
                };
                let (a, b) = (look(&theirs, w), look(&ours, vic::WIDTH));
                if a.len() == 2 && a == b { letters += 1 } else { wrong += 1 }
            }
        }
    }
    if wrong == 0 {
        return if letters == 0 { Ok(()) } else { Err(LETTERS.into()) };
    }
    if let Ok(out) = std::env::var("MAC64_VICE_OUT") {
        let mut both = vec![];
        for y in 0..theirs.len() / w {
            both.extend((0..w).map(|x| vic::PALETTE[theirs[y * w + x] as usize]));
            both.extend((0..w).map(|x| frame[y * vic::WIDTH + x]));
            both.extend((0..w).map(|x| if theirs[y * w + x] == ours[y * vic::WIDTH + x] { vic::PALETTE[0] } else { vic::PALETTE[1] }));
        }
        let _ = std::fs::write(Path::new(&out).join(format!("{}-{name}.png", c.folder.replace('/', "_"))), png::encode(&both, w * 3, 1, 1));
    }
    Err(format!("{wrong} pixels differ"))
}

#[test]
fn vices_test_programs() {
    let Ok(root) = std::env::var("MAC64_VICE_TESTS") else { return };
    let root = PathBuf::from(root);
    let only = std::env::var("MAC64_VICE_ONLY").unwrap_or_default();
    let list = std::fs::read(root.join("testbench/c64-testlist.in")).unwrap();
    let (mut cases, mut left) = (vec![], BTreeMap::new());
    for l in String::from_utf8_lossy(&list).lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let p: Vec<&str> = l.split(',').collect();
        let folder = normal(&format!("testbench/{}", p[0]));
        // What there's nothing here to try it on: other hardware, or people to judge it.
        let odd = ["vicii-ntscold", "vicii-drean", "geo512k", "plus60k", "plus256k", "dqbb", "ramcart128k", "isepic", "reu1m", "reu2m", "reu4m", "reu8m", "reu16m"];
        let why = if !matches!(p[2], "exitcode" | "screenshot") {
            Some("needs a person")
        } else if folder.starts_with("drive/") || p.iter().any(|x| x.starts_with("mountp64")) {
            Some("needs the 1541's ROM")
        } else if p.iter().any(|x| odd.contains(x)) {
            Some("needs hardware there isn't")
        } else if p.iter().any(|x| x.starts_with("expect:")) {
            Some("is meant to fail")
        } else {
            None
        };
        if let Some(w) = why {
            *left.entry(w).or_insert(0) += 1;
            continue;
        }
        if l.contains(&only) {
            cases.push(Case { folder, program: p[1].into(), picture: p[2] == "screenshot", limit: p[3].parse().unwrap(), options: p[4..].iter().map(|s| s.to_string()).collect() });
        }
    }
    let roms = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../resources/roms/c64.rom")).unwrap();
    let (next, results) = (AtomicUsize::new(0), Mutex::new(BTreeMap::new()));
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(c) = cases.get(i) else { break };
                let r = std::panic::catch_unwind(|| go(&root, c, &roms)).unwrap_or(Err("panicked".into()));
                results.lock().unwrap().insert(i, r);
            });
        }
    });
    let results = results.into_inner().unwrap();
    let mut groups: BTreeMap<String, (u32, u32)> = BTreeMap::new();
    for (i, r) in &results {
        let c = &cases[*i];
        let g = groups.entry(c.folder.split('/').take(2).collect::<Vec<_>>().join("/")).or_default();
        g.1 += 1;
        match r {
            Ok(()) => g.0 += 1,
            Err(e) => println!("  {}/{} {}: {e}", c.folder, c.program, c.options.join(" ")),
        }
    }
    for (g, (ok, of)) in &groups {
        println!("{ok:4} of {of:4}  {g}");
    }
    let ok = results.values().filter(|r| r.is_ok()).count();
    let letters = results.values().filter(|r| r.as_ref().is_err_and(|e| e == LETTERS)).count();
    println!("{ok} of {} passed, and {letters} more but for the shapes of the free letters; not tried: {left:?}", results.len());
    // Losing ground is a failure. The README says what's known to be wrong.
    if only.is_empty() {
        assert!(ok >= KNOWN, "it used to be {KNOWN}");
    }
}
const KNOWN: usize = 816;
