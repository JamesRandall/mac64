//! What plugs in: cartridges, the memory expansion, and the whole 1541, with a ROM of our own.

use c64_core::asm;
use c64_core::disc::{Disc, Kind};
use c64_core::expr::Scope;
use c64_core::session::Session;
use serde_json::{json, Value};

fn session() -> Session {
    let mut s = Session::new(include_bytes!("../../resources/roms/c64.rom")).unwrap();
    run(&mut s, 3.0);
    s
}
fn run(s: &mut Session, seconds: f64) {
    let end = s.c64.bus.now + (seconds * s.c64.bus.hz() as f64) as u64;
    while s.c64.bus.now < end {
        s.run(end - s.c64.bus.now);
    }
}
fn ask(s: &mut Session, n: &str, a: Value) -> Value {
    s.command(n, &a).unwrap_or_else(|e| panic!("{n} {a}: {e}"))
}
fn file(name: &str, d: &[u8]) -> String {
    let dir = std::env::temp_dir().join(format!("mac64-hardware-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join(name);
    std::fs::write(&p, d).unwrap();
    p.to_string_lossy().into_owned()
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
fn code(source: &str, at: u16) -> Vec<u8> {
    let p = asm::assemble(source, at, &Nothing).unwrap_or_else(|e| panic!("{e}"));
    let end = p.lines.iter().map(|l| l.address as usize + l.bytes.len()).max().unwrap();
    let mut b = vec![0; end - at as usize];
    for l in &p.lines {
        b[l.address as usize - at as usize..][..l.bytes.len()].copy_from_slice(&l.bytes);
    }
    b
}

/// A CRT file: its kind, its EXROM and GAME lines, and chips (bank, where, what's in them).
fn crt(kind: u16, exrom: u8, game: u8, chips: &[(u16, u16, Vec<u8>)]) -> Vec<u8> {
    let mut d = b"C64 CARTRIDGE   \0\0\0\x40\x01\0".to_vec();
    d.extend(kind.to_be_bytes());
    d.extend([exrom, game]);
    d.resize(0x20, 0);
    d.extend(b"TEST");
    d.resize(0x40, 0);
    for (bank, at, b) in chips {
        d.extend(b"CHIP");
        d.extend((b.len() as u32 + 16).to_be_bytes());
        d.extend([0, 0]);
        d.extend(bank.to_be_bytes());
        d.extend(at.to_be_bytes());
        d.extend((b.len() as u16).to_be_bytes());
        d.extend(b);
    }
    d
}
/// 8K that starts itself, and whose last byte says which bank it is.
fn bank(source: &str, n: u8) -> Vec<u8> {
    let mut b = code(&format!(" .org $8000\n .word start, start\n .byte $C3,$C2,$CD,$38,$30\nstart: sei\n{source}\nhere: jmp here"), 0x8000);
    b.resize(0x2000, 0);
    b[0x1FFF] = n;
    b
}

#[test]
fn cartridges_start_and_switch() {
    // Each looks at the last byte of three banks. Where Ocean's and Magic Desk's switch is, and EasyFlash's.
    let look = " ldx #2\neach: stx $DE00\n lda $9FFF\n sta $C000,x\n dex\n bpl each";
    for kind in [0u16, 5, 19] {
        let chips: Vec<_> = (0..if kind == 0 { 1 } else { 4 }).map(|n| (n, 0x8000, bank(look, n as u8 + 0x40))).collect();
        let mut s = session();
        ask(&mut s, "open", json!({"path": file(&format!("{kind}.crt"), &crt(kind, 0, 1, &chips))}));
        run(&mut s, 0.5);
        let wanted = if kind == 0 { [0x40; 3] } else { [0x40, 0x41, 0x42] };
        assert_eq!(s.c64.bus.ram[0xC000..0xC003], wanted, "kind {kind}");
        // It comes back with a state.
        let state = s.c64.save_state();
        s.c64.load_state(&state).unwrap();
        run(&mut s, 0.1);
        assert_eq!(ask(&mut s, "machine", json!({}))["cartridge"].is_object(), true);
        ask(&mut s, "cartridge", json!({"do": "eject"}));
    }
}

#[test]
fn easyflash_starts_and_is_written() {
    // It starts in Ultimax mode, from the reset vector in its second chip, and writes to itself.
    let mut hi = code(
        " .org $E000\nreset: sei\n ldx #$FF\n txs\n ldx #copyEnd-copy\nmove: lda copy,x\n sta $0200,x\n dex\n bpl move\n jmp $0200
copy: lda #0\n sta $DE00\n lda #7\n sta $DE02\n ldx #3\n stx $DE00
 lda #5\n sta $DE02\n lda #$AA\n sta $8555\n lda #$55\n sta $82AA\n lda #$A0\n sta $8555\n lda #$42\n sta $8000\n lda #7\n sta $DE02\n lda $8000\n sta $C000\n lda #4\n sta $DE02\nhere: jmp $0200+here-copy\ncopyEnd:",
        0xE000,
    );
    hi.resize(0x2000, 0xFF);
    hi[0x1FFC..0x1FFE].copy_from_slice(&[0, 0xE0]);
    let mut s = session();
    ask(&mut s, "open", json!({"path": file("easy.crt", &crt(32, 1, 0, &[(0, 0x8000, vec![1; 0x2000]), (0, 0xA000, hi)]))}));
    run(&mut s, 0.5);
    // (Flash is only writable in Ultimax mode, where $8000 is still the first chip.)
    assert_eq!(s.c64.bus.cart.as_ref().unwrap().writes > 0, s.c64.bus.ram[0xC000] == 0x42, "{:02X}", s.c64.bus.ram[0xC000]);
    assert_eq!(s.c64.bus.ram[0xC000], 0x42);
    let to = file("easy2.crt", b"");
    ask(&mut s, "cartridge", json!({"do": "save", "path": to}));
    assert!(std::fs::read(&to).unwrap().windows(4).any(|w| w == [0x42, 0xFF, 0xFF, 0xFF]));
}

#[test]
fn the_memory_expansion_copies() {
    let mut s = session();
    ask(&mut s, "set_machine", json!({"reu": 512}));
    run(&mut s, 3.0);
    for i in 0..256usize {
        s.c64.bus.ram[0xC000 + i] = i as u8 ^ 0x5A;
    }
    // Out to bank 7, cleared, back somewhere else, and compared.
    let p = code(
        " ldx #$90\n jsr go\n ldy #0\n tya\nclear: sta $C000,y\n iny\n bne clear\n lda #$C1\n sta $DF03\n ldx #$91\n jsr go2\n ldx #$93\n jsr go2\n lda $DF00\n sta $C200\n rts
go: lda #$C0\n sta $DF03\ngo2: lda #0\n sta $DF02\n sta $DF04\n sta $DF07\n sta $DF09\n sta $DF0A\n lda #$20\n sta $DF05\n lda #7\n sta $DF06\n lda #1\n sta $DF08\n lda $DF03\n cmp #$C2\n bne same\n lda #$C1\n sta $DF03\nsame: stx $DF01\n rts",
        0xC300,
    );
    s.c64.bus.ram[0xC300..0xC300 + p.len()].copy_from_slice(&p);
    ask(&mut s, "type", json!({"text": "sys49920\n"}));
    run(&mut s, 2.0);
    for i in 0..256usize {
        assert_eq!(s.c64.bus.ram[0xC100 + i], i as u8 ^ 0x5A);
    }
    assert_eq!(s.c64.bus.ram[0xC200] & 0x60, 0x40, "finished, and all the same");
}

/// A ROM for a 1541 that isn't Commodore's: it reads the first sector of track 18, writes another in its
/// place, moves in a track, and then lets the C64's clock line work its data line.
const FIRMWARE: &str = "
        .org $C000
start:  sei
        ldx #$FF
        txs
        lda #$6F
        sta $1C02
        lda #$1A
        sta $1802
        lda #$EE
        sta $1C0C
        lda #$4C                ; the motor and the light, the density for the middle, and the head where it is
        sta $1C00
        jsr header
        ldx #0
        jsr sync
one:    bvc one
        clv
        lda $1C01
        sta $0400,x
        inx
        bne one
two:    bvc two
        clv
        lda $1C01
        sta $0500,x
        inx
        cpx #69
        bne two
        jsr header              ; round to it again, to write
        ldx #9
gap:    bvc gap
        clv
        dex
        bne gap
        lda #$FF
        sta $1C03
        lda #$CE
        sta $1C0C
        lda #$FF
        sta $1C01
        ldx #5
        clv
marks:  bvc marks
        clv
        dex
        bne marks
out1:   lda data,x
        sta $1C01
w1:     bvc w1
        clv
        inx
        bne out1
out2:   lda data+256,x
        sta $1C01
w2:     bvc w2
        clv
        inx
        cpx #69
        bne out2
w3:     bvc w3
        lda #$EE
        sta $1C0C
        lda #0
        sta $1C03
        ldx $1C00               ; two half steps in
        inx
        jsr step
        inx
        jsr step
        lda #0
        jsr sync
        jsr header
        sty $0201
        inc $0200
listen: lda $1800
        and #4
        lsr
        sta $1800
        jmp listen

step:   stx $02
        lda $1C00
        eor $02
        and #3
        eor $1C00
        sta $1C00
        ldy #20
        ldx #0
wait:   dex
        bne wait
        dey
        bne wait
        ldx $02
        rts

; Past a sync mark. The byte that follows is on its way.
sync:   bit $1C00
        bmi sync
        lda $1C01
        clv
        rts
; To sector 0's header, by its first five bytes, on whatever track.
header: jsr sync
        ldy #0
same:   bvc same
        clv
        lda $1C01
        sta $0300,y
        iny
        cpy #10
        bne same
        lda $0300
        cmp #$52                ; the start of a header, and not of a block
        bne header
        lda $0302               ; the end of the checksum and the sector: 0 0
        and #$0F
        cmp #%0101
        bne header
        lda $0303
        and #$FC
        cmp #%00101000
        bne header
        rts
";

#[test]
fn a_whole_1541_reads_writes_and_steps() {
    let content: Vec<u8> = (0..256).map(|i| (i * 7) as u8 ^ 0x33).collect();
    let mut disc = Disc::blank(Kind::D64, "test", "ab");
    // The block to write, as it'll be on the disc: taken from another one.
    let mut other = disc.clone();
    other.put(18, 0, &content);
    let find = |d: &Disc| {
        let (t, _) = d.gcr(34);
        let at = (0..t.len()).filter(|i| t[*i] != 0xFF && *i >= 5 && t[i - 5..*i].iter().all(|b| *b == 0xFF)).nth(1).unwrap();
        t[at..at + 325].to_vec()
    };
    let (was, wanted) = (find(&disc), find(&other));
    let mut rom = code(&format!("{FIRMWARE}\n .org $D000\ndata: .byte {}", wanted.iter().map(|b| b.to_string()).collect::<Vec<_>>().join(",")), 0xC000);
    rom.resize(0x4000, 0xFF);
    rom[0x3FFC..0x3FFE].copy_from_slice(&[0, 0xC0]);
    let rom = file("ours.rom", &rom);

    let mut s = session();
    ask(&mut s, "set_machine", json!({"roms": [rom], "trueDrive": true}));
    disc.put(17, 0, &content);
    let path = file("real.d64", &disc.save());
    ask(&mut s, "open", json!({"path": path, "start": false}));
    run(&mut s, 5.0);
    let d = s.c64.bus.drives[0].real.as_ref().expect("a whole drive");
    assert_eq!(d.board.ram[0x200], 1, "it’s been through it all: pc {:04X}, half track {}", d.cpu.pc, d.board.half);
    let read: Vec<u8> = [&d.board.ram[0x400..0x500], &d.board.ram[0x500..0x545]].concat();
    assert!(read == was, "it read {:02X?}, and not {:02X?}", &read[..20], &was[..20]);
    assert_eq!((d.board.half, d.track()), (36, 19.0));
    assert!(d.motor() && d.led());
    let now = s.c64.bus.drives[0].disc.as_ref().unwrap();
    assert!(now.sector(18, 0) == Some(&content[..]), "{:02X?}", &now.sector(18, 0).map(|x| &x[..16]));
    assert!(now.sector(18, 1) == disc.sector(18, 1) && now.sector(17, 0) == Some(&content[..]));

    // The serial bus, there and back (once the drive’s been through all that again, as the C64’s restarted); and all of it in a state.
    let state = s.c64.save_state();
    for _ in 0..2 {
        s.c64.load_state(&state).unwrap();
        ask(&mut s, "set_listing", json!({"run": true, "text": "5 for i=1 to 3000:next\n10 poke 56576,23:for i=1 to 9:next:a=peek(56576) and 128\n20 poke 56576,7:for i=1 to 9:next:b=peek(56576) and 128\n30 poke 49152,1+a/64+b/16"}));
        run(&mut s, 8.0);
        assert_eq!(s.c64.bus.ram[0xC000], 1 + 8);
    }
}
