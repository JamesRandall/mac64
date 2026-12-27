//! The C API: see include/c64.h.
//!
//! A session isn't thread-safe: whoever has it uses it from one thread at a time.

use c64_core::rewind::THUMB;
use c64_core::session::{lone_command, Session};
use c64_core::vic::{HEIGHT, WIDTH};
use c64_core::{inspect, Stop};
use serde_json::{json, Value};
use std::ffi::{c_char, CStr, CString};
use std::slice;

fn string(s: String) -> *mut c_char {
    CString::new(s.replace('\0', "")).unwrap().into_raw()
}

unsafe fn bytes<'a>(p: *const u8, n: usize) -> &'a [u8] {
    if p.is_null() || n == 0 { &[] } else { unsafe { slice::from_raw_parts(p, n) } }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn c64_new(roms: *const u8, length: usize, error: *mut *mut c_char) -> *mut Session {
    match Session::new(unsafe { bytes(roms, length) }) {
        Ok(s) => Box::into_raw(Box::new(s)),
        Err(e) => {
            if !error.is_null() {
                unsafe { *error = string(e) };
            }
            std::ptr::null_mut()
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn c64_free(s: *mut Session) {
    if !s.is_null() {
        drop(unsafe { Box::from_raw(s) });
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn c64_string_free(s: *mut c_char) {
    if !s.is_null() {
        drop(unsafe { CString::from_raw(s) });
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn c64_run(s: &mut Session, cycles: u64) -> i32 {
    match s.run(cycles) {
        Stop::Done => 0,
        Stop::Frame => 1,
        Stop::Debugger => 2,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn c64_now(s: &Session) -> u64 {
    s.c64.bus.now
}

#[unsafe(no_mangle)]
pub extern "C" fn c64_hz(s: &Session) -> u32 {
    s.c64.bus.hz()
}

#[unsafe(no_mangle)]
pub extern "C" fn c64_frame_cycles(s: &Session) -> u32 {
    s.c64.bus.vic.lines() as u32 * s.c64.bus.vic.cycles() as u32
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn c64_frame(s: &Session, number: *mut u64) -> *const u32 {
    const { assert!(WIDTH == 384 && HEIGHT == 272) };
    unsafe { *number = s.c64.bus.vic.frames as u64 };
    s.c64.bus.vic.frame.as_ptr()
}

/// (There's one sound, so it's the same on both sides.)
#[unsafe(no_mangle)]
pub unsafe extern "C" fn c64_audio(s: &mut Session, out: *mut i16, max: usize) -> usize {
    s.c64.bus.catch_up();
    let o = &mut s.c64.bus.sid.output;
    let n = o.len().min(max / 2);
    let out = unsafe { slice::from_raw_parts_mut(out, n * 2) };
    for (to, v) in out.chunks_exact_mut(2).zip(o.iter()) {
        to.fill(*v);
    }
    o.clear();
    n * 2
}

/// How loud each voice has been since last asked, 0 to 1.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn c64_levels(s: &mut Session, out: *mut f32) {
    let l = std::mem::take(&mut s.c64.bus.sid.peaks);
    unsafe { std::ptr::copy_nonoverlapping(l.as_ptr(), out, 3) };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn c64_keys(s: &mut Session, keys: *const u8) {
    if let Ok(k) = unsafe { bytes(keys, 16) }.try_into() {
        s.input(k);
    }
}

/// Bits: 0 the tape's running, 1 it's recording, 2 drive 8, 3 drive 9, 4 a drive's writing, 5 typing, 6 a drive's motor, 7 something's loading.
#[unsafe(no_mangle)]
pub extern "C" fn c64_lights(s: &Session) -> u32 {
    let (c, b) = (&s.c64, &s.c64.bus);
    let d = [0, 1].map(|i| inspect::drive_lights(c, i));
    b.tape.running() as u32
        | ((b.tape.recording && b.tape.motor) as u32) << 1
        | (d[0].0 as u32) << 2
        | (d[1].0 as u32) << 3
        | ((d[0].2 || d[1].2) as u32) << 4
        | (b.is_typing() as u32) << 5
        | ((d[0].1 || d[1].1) as u32) << 6
        | (c.is_loading() as u32) << 7
}

#[unsafe(no_mangle)]
pub extern "C" fn c64_disc_writes(s: &Session, drive: u32) -> u64 {
    if drive == 2 {
        return s.c64.bus.cart.as_ref().map_or(0, |c| c.writes as u64);
    }
    s.c64.bus.drives.get(drive as usize).and_then(|d| d.disc.as_ref()).map_or(0, |d| d.writes)
}

#[unsafe(no_mangle)]
pub extern "C" fn c64_printed(s: &Session) -> u64 {
    s.c64.bus.printed_total
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn c64_command(s: *mut Session, name: *const c_char, arguments: *const c_char) -> *mut c_char {
    let word = |p: *const c_char| if p.is_null() { String::new() } else { unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned() };
    let a: Value = serde_json::from_str(&word(arguments)).unwrap_or(Value::Null);
    let r = match unsafe { s.as_mut() } {
        Some(s) => s.command(&word(name), &a),
        None => lone_command(&word(name), &a),
    };
    string(match r {
        Ok(v) => json!({"ok": v}).to_string(),
        Err(e) => json!({"error": e}).to_string(),
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn c64_peek(s: &Session, address: u32, out: *mut u8, length: usize) {
    s.peek(address, unsafe { slice::from_raw_parts_mut(out, length) });
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn c64_poke(s: &mut Session, address: u32, data: *const u8, length: usize) -> bool {
    s.write(address, unsafe { bytes(data, length) })
}

fn give(v: Vec<u8>, length: &mut usize) -> *mut u8 {
    *length = v.len();
    Box::into_raw(v.into_boxed_slice()) as *mut u8
}

#[unsafe(no_mangle)]
pub extern "C" fn c64_save_state(s: &mut Session, length: &mut usize) -> *mut u8 {
    give(s.c64.save_state(), length)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn c64_bytes_free(p: *mut u8, length: usize) {
    if !p.is_null() {
        drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(p, length)) });
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn c64_load_state(s: &mut Session, data: *const u8, length: usize) -> *mut c_char {
    match s.load_state(unsafe { bytes(data, length) }) {
        Ok(()) => std::ptr::null_mut(),
        Err(e) => string(e),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn c64_thumbnail(s: &Session, index: usize, out: *mut u32) -> u64 {
    match s.rewind.snapshots.get(index) {
        Some(p) => {
            unsafe { std::ptr::copy_nonoverlapping(p.thumbnail.as_ptr(), out, THUMB.0 * THUMB.1) };
            p.at
        }
        None => 0,
    }
}

/// The screen as text. Free it with c64_string_free.
#[unsafe(no_mangle)]
pub extern "C" fn c64_screen_text(s: &Session) -> *mut c_char {
    string(inspect::screen_text(&s.c64).join("\n"))
}
