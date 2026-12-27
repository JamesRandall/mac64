//! The ROM that comes with Mac64 is what its source says it is: the BASIC and the KERNAL’s changes here, assembled
//! by the core’s own assembler, over Open ROMs’ KERNAL and characters. MAC64_WRITE_ROM=1 makes it again.

use c64_core::asm;
use std::path::Path;

struct Nothing;
impl c64_core::expr::Scope for Nothing {
    fn name(&self, _: &str) -> Option<i64> {
        None
    }
    fn read(&self, _: u32, _: u32) -> u32 {
        0
    }
}

#[test]
fn the_rom_is_its_source() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../resources/roms");
    let p = asm::assemble_file(&dir.join("basic.asm"), &Nothing).unwrap();
    let open = std::fs::read(dir.join("open-roms.bin")).unwrap();
    let mut rom = vec![0u8; 0x2000];
    rom.extend(&open);
    assert_eq!(rom.len(), 0x5000);
    let mut used = vec![false; 0x5000];
    for l in &p.lines {
        for (i, b) in l.bytes.iter().enumerate() {
            let a = l.address as usize + i;
            let at = match a {
                0xA000..=0xBFFF => a - 0xA000,
                0xE000..=0xE4D2 => a - 0xC000,
                _ => panic!("{a:X} isn’t BASIC’s: {}", l.source),
            };
            assert!(!std::mem::replace(&mut used[at], true), "two things at {a:X}: {}", l.source);
            rom[at] = *b;
        }
    }
    // (There's no # among its capitals, though there is in the other set.)
    let hash = rom[0x4000 + 0x123 * 8..][..8].to_vec();
    rom[0x4000 + 0x23 * 8..][..8].copy_from_slice(&hash);
    let p = asm::assemble_file(&dir.join("kernal.asm"), &Nothing).unwrap();
    for l in &p.lines {
        for (i, b) in l.bytes.iter().enumerate() {
            let a = l.address as usize + i;
            assert!(a >= 0xE4C4, "{a:X} isn’t the KERNAL’s: {}", l.source);
            assert!(!std::mem::replace(&mut used[a - 0xC000], true), "two things at {a:X}: {}", l.source);
            // (The free space, what’s been replaced, and no more than those.)
            assert!((0xF6F9..0xF7B4).contains(&a) || (0xE6BA..0xE701).contains(&a) || (0xFE7A..0xFE99).contains(&a) || (0xFF61..0xFF80).contains(&a) || (0xEA53..0xEA7E).contains(&a) || (0xF281..0xF291).contains(&a) || (0xE5A0..0xE5C6).contains(&a) || a < 0xE4D3 || l.bytes.len() < 4 && !(0xF7B4..0xF800).contains(&a), "{a:X} is taken: {}", l.source);
            rom[a - 0xC000] = *b;
        }
    }
    if std::env::var("MAC64_WRITE_ROM").is_ok() {
        std::fs::write(dir.join("c64.rom"), &rom).unwrap();
    }
    assert!(std::fs::read(dir.join("c64.rom")).unwrap() == rom);
}
