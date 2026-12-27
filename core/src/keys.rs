//! The keyboard, and the C64's own character codes.

/// Each key as the line of port A it's on (high digit) and of port B (low), then the joysticks and RESTORE.
pub const KEYS: [(&str, u8); 75] = [
    ("del", 0x00), ("return", 0x01), ("cursor right", 0x02), ("f7", 0x03), ("f1", 0x04), ("f3", 0x05), ("f5", 0x06), ("cursor down", 0x07),
    ("3", 0x10), ("w", 0x11), ("a", 0x12), ("4", 0x13), ("z", 0x14), ("s", 0x15), ("e", 0x16), ("shift", 0x17),
    ("5", 0x20), ("r", 0x21), ("d", 0x22), ("6", 0x23), ("c", 0x24), ("f", 0x25), ("t", 0x26), ("x", 0x27),
    ("7", 0x30), ("y", 0x31), ("g", 0x32), ("8", 0x33), ("b", 0x34), ("h", 0x35), ("u", 0x36), ("v", 0x37),
    ("9", 0x40), ("i", 0x41), ("j", 0x42), ("0", 0x43), ("m", 0x44), ("k", 0x45), ("o", 0x46), ("n", 0x47),
    ("+", 0x50), ("p", 0x51), ("l", 0x52), ("-", 0x53), (".", 0x54), (":", 0x55), ("@", 0x56), (",", 0x57),
    ("£", 0x60), ("*", 0x61), (";", 0x62), ("home", 0x63), ("right shift", 0x64), ("=", 0x65), ("up arrow", 0x66), ("/", 0x67),
    ("1", 0x70), ("left arrow", 0x71), ("control", 0x72), ("2", 0x73), ("space", 0x74), ("commodore", 0x75), ("q", 0x76), ("run/stop", 0x77),
    ("joy 1 up", 0x80), ("joy 1 down", 0x81), ("joy 1 left", 0x82), ("joy 1 right", 0x83), ("joy 1 fire", 0x84),
    ("joy 2 up", 0x90), ("joy 2 down", 0x91), ("joy 2 left", 0x92), ("joy 2 right", 0x93), ("joy 2 fire", 0x94),
    ("restore", 0xA0),
];

/// What the host sets: the matrix's eight lines, the two joysticks, RESTORE (a bit set is a key down),
/// one spare, then the four paddles, or the mouse, as the SID reads them.
pub type Keys = [u8; 16];
pub const NO_KEYS: Keys = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF];

/// A key by its name, forgivingly.
pub fn named(n: &str) -> Option<u8> {
    let l = n.trim().to_lowercase();
    let l = match l.as_str() {
        "" if n == " " => "space",
        "" if n.contains('\n') => "return",
        "spacebar" => "space",
        "enter" => "return",
        "ctrl" => "control",
        "delete" | "backspace" | "inst/del" => "del",
        "c=" | "cbm" | "logo" => "commodore",
        "left shift" | "lshift" => "shift",
        "rshift" => "right shift",
        "stop" | "runstop" | "run stop" | "esc" | "escape" => "run/stop",
        "clr" | "clr/home" => "home",
        "right" => "cursor right",
        "down" => "cursor down",
        "^" | "↑" | "arrow up" => "up arrow",
        "_" | "←" | "arrow left" => "left arrow",
        "joy up" | "joystick up" => "joy 2 up",
        "joy down" | "joystick down" => "joy 2 down",
        "joy left" | "joystick left" => "joy 2 left",
        "joy right" | "joystick right" => "joy 2 right",
        "joy fire" | "joystick fire" | "fire" => "joy 2 fire",
        s => s,
    };
    KEYS.iter().find(|k| k.0 == l).map(|k| k.1)
}

/// The key that types a character, and the one to hold with it, if any.
pub fn for_character(c: char) -> Option<(u8, Option<u8>)> {
    const SHIFT: u8 = 0x17;
    let plain = |s: &str| KEYS.iter().find(|k| k.0 == s).map(|k| (k.1, None));
    let shifted = |s: &str| KEYS.iter().find(|k| k.0 == s).map(|k| (k.1, Some(SHIFT)));
    match c {
        '\n' | '\r' => plain("return"),
        ' ' | '\t' => plain("space"),
        '\u{8}' | '\u{7f}' => plain("del"),
        '\u{1b}' | '\u{3}' => plain("run/stop"),
        'A'..='Z' => shifted(&c.to_ascii_lowercase().to_string()),
        '!' => shifted("1"),
        '"' | '“' | '”' => shifted("2"),
        '#' => shifted("3"),
        '$' => shifted("4"),
        '%' => shifted("5"),
        '&' => shifted("6"),
        '\'' | '‘' | '’' => shifted("7"),
        '(' => shifted("8"),
        ')' => shifted("9"),
        '<' => shifted(","),
        '>' => shifted("."),
        '?' => shifted("/"),
        '[' => shifted(":"),
        ']' => shifted(";"),
        'π' | '~' => shifted("up arrow"),
        '^' | '↑' => plain("up arrow"),
        '_' | '←' => plain("left arrow"),
        _ => plain(&c.to_string()),
    }
}

/// The C64's code for a character: small letters are the ones without SHIFT, which it first shows as capitals.
pub fn petscii(c: char) -> Option<u8> {
    Some(match c {
        ' '..='@' | '[' | ']' => c as u8,
        'a'..='z' => c as u8 - 32,
        'A'..='Z' => c as u8 + 128,
        '£' => 0x5C,
        '^' | '↑' => 0x5E,
        '_' | '←' => 0x5F,
        'π' | '~' => 0xFF,
        '\n' | '\r' => 13,
        '\u{a0}' => 0xA0,
        _ => return None,
    })
}

/// How a printed character is kept in screen memory.
pub fn screen_code(p: u8) -> u8 {
    match p {
        0x00..=0x1F => p + 0x80,
        0x20..=0x3F => p,
        0x40..=0x5F => p - 0x40,
        0x60..=0x7F => p - 0x20,
        0x80..=0x9F => p + 0x40,
        0xA0..=0xBF => p - 0x40,
        0xFF => 0x5E,
        _ => p - 0x80,
    }
}

/// The graphics on the keys, as near as Unicode has them.
const GRAPHICS: &str = "─♠│─▔🭶▁⎢⎥╮╰╯└╲╱┌┐●▂♥▏╭╳○♣▕♦┼⡆│π◥ ▌▄▔▁▏▒▕⣤◤▐├▗└┐▂┌┴┬┤▎▍🮇🮂▀▃🭿▖▝┘▘▚";

/// A character on the screen, in the set with capitals and graphics or the one with small letters.
pub fn shown(code: u8, small: bool) -> char {
    match code & 0x7F {
        0 => '@',
        c @ 1..=26 => (c + if small { 96 } else { 64 }) as char,
        27 => '[',
        28 => '£',
        29 => ']',
        30 => '↑',
        31 => '←',
        c @ 32..=63 => c as char,
        c @ 0x41..=0x5A if small => c as char,
        c => GRAPHICS.chars().nth(c as usize - 64).unwrap_or('?'),
    }
}

/// The same for a printed character: nothing for one that only does something.
pub fn printed(p: u8, small: bool) -> Option<char> {
    match p {
        13 => Some('\n'),
        0..=31 | 128..=159 => None,
        _ => Some(shown(screen_code(p), small)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn characters() {
        assert_eq!(GRAPHICS.chars().count(), 64);
        assert_eq!((screen_code(b'A'), petscii('a'), petscii('A')), (1, Some(0x41), Some(0xC1)));
        assert_eq!((for_character('"'), named("Run/Stop"), named(" ")), (Some((0x73, Some(0x17))), Some(0x77), Some(0x74)));
        assert_eq!((shown(1, false), shown(0x81, true), printed(0xC1, true), shown(0x53, false)), ('A', 'a', Some('A'), '♥'));
    }
}
