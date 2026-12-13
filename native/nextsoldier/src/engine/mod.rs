//! The soldier's kinds bound to NextBot2's engine: their `Bind`s (`act_bind`), GMod's entry
//! and exit points (`open`), the engine's DLL held loaded while this one is (`pin`), and a
//! strategy's walker registered as a pricer of NextBot2's paths (`path_walker_bind`).

pub mod act_bind;
pub mod open;
pub mod path_walker_bind;
#[cfg(windows)]
mod pin;
