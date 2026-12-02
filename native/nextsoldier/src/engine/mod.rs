//! The soldier's kinds bound to NextBot2's engine: their `Bind`s (`act_bind`), GMod's entry
//! and exit points (`open`), and the engine's DLL held loaded while this one is (`pin`).

pub mod act_bind;
pub mod open;
#[cfg(windows)]
mod pin;
