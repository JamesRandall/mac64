//! A Commodore 64, in cycles.
//!
//! No UI, no clocks and no threads: the same inputs give the same result,
//! which is what makes going back in time and save states exact.

#![recursion_limit = "256"]

pub mod asm;
pub mod basic;
pub mod cart;
pub mod cia;
pub mod cpu;
pub mod disasm;
pub mod disc;
pub mod debug;
pub mod dos;
pub mod drive1541;
pub mod expr;
pub mod gcr;
pub mod iec;
pub mod inspect;
pub mod keys;
pub mod machine;
pub mod png;
pub mod reu;
pub mod rewind;
pub mod roms;
pub mod session;
pub mod sid;
pub mod state;
pub mod symbols;
pub mod tape;
pub mod tune;
pub mod vic;
pub mod zip;

pub use machine::Stop;
