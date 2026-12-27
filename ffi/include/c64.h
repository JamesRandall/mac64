// The emulator core (Rust) as C: see ffi/src/lib.rs.
#pragma once
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

/// A C64 with its debugger and rewind. Use it from one thread at a time.
typedef struct C64Session C64Session;

#define C64_WIDTH 384
#define C64_HEIGHT 272
#define C64_THUMB_WIDTH 96
#define C64_THUMB_HEIGHT 68

/// `roms` is BASIC, the KERNAL and the characters: 20K. NULL if they aren't right, with why in `error` (free it with c64_string_free).
C64Session *c64_new(const uint8_t *roms, size_t length, char **error);
void c64_free(C64Session *s);
void c64_string_free(char *s);
void c64_bytes_free(uint8_t *p, size_t length);

/// Runs for at most `cycles`: 0 it did, 1 a frame ended, 2 the debugger stopped it.
int32_t c64_run(C64Session *s, uint64_t cycles);
uint64_t c64_now(const C64Session *s);
/// Cycles a second, and in a frame: they're different for PAL and NTSC.
uint32_t c64_hz(const C64Session *s);
uint32_t c64_frame_cycles(const C64Session *s);
/// The last whole frame: 384 x 272, RGBA, until it next runs. (In NTSC the bottom's black.) Pixels aren't quite square.
const uint32_t *c64_frame(const C64Session *s, uint64_t *number);
/// Takes the sound made since last time: 44.1 kHz, left and right (the same). Says how many numbers.
size_t c64_audio(C64Session *s, int16_t *out, size_t max);
/// How loud each of the three voices has been since last time, 0 to 1.
void c64_levels(C64Session *s, float *out);

/// What's held down, in 16 bytes: the keyboard's eight lines, joysticks 1 and 2, RESTORE (a bit set is a key down), a spare,
/// then paddles X and Y in port 1, and in port 2 (0xFF if there aren't any; a mouse is a pair of them).
void c64_keys(C64Session *s, const uint8_t *keys);
/// Bits: 0 tape running, 1 recording, 2 drive 8 busy, 3 drive 9, 4 writing, 5 typing, 6 a drive's motor, 7 loading.
uint32_t c64_lights(const C64Session *s);
/// Goes up whenever the disc in drive 0 or 1 is written to, or for 2 the cartridge.
uint64_t c64_disc_writes(const C64Session *s, uint32_t drive);
/// How many characters have ever been printed.
uint64_t c64_printed(const C64Session *s);

/// Everything else, as JSON: {"ok": …} or {"error": "…"}. With no session, the few that don't need one.
char *c64_command(C64Session *s, const char *name, const char *arguments);
void c64_peek(const C64Session *s, uint32_t address, uint8_t *out, size_t length);
bool c64_poke(C64Session *s, uint32_t address, const uint8_t *data, size_t length);

uint8_t *c64_save_state(C64Session *s, size_t *length);
/// NULL if it worked, or why not.
char *c64_load_state(C64Session *s, const uint8_t *data, size_t length);

/// A rewind snapshot's picture, and when it was.
uint64_t c64_thumbnail(const C64Session *s, size_t index, uint32_t *out);
char *c64_screen_text(const C64Session *s);
