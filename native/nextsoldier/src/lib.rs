//! `gmsv_nextsoldier`: NextSoldier's kinds of action (`TacticalMonitor`, `ScenarioMonitor`,
//! `NextLegs`) on NextBot2's engine (`gmsv_nextbot2`), which it reaches only through the
//! interface the engine puts in Lua's registry (`nextbot2_api::engine::interface`). It holds
//! no engine state: Lua requires `nextbot2` first, then this, which finds the interface,
//! registers its kinds and publishes their constructors at `nextsoldier.engine`
//! (`engine::open`). Its modules, by what they are about:
//!
//! ```text
//! nb_intention  the soldier's acts: its monitors and NextLegs
//! nb_locomotion a strategy's walker as a pricer of NextBot2's paths
//! engine        their Binds, GMod's entry and exit points, the engine's DLL held loaded
//! ```

pub mod engine;
pub mod nb_intention;
pub mod nb_locomotion;

/// The values the Source SDK 2013's headers name (vendor/), read at build
/// time under their Source names, by header: `source::nav::<name>`.
pub mod source {
    include!(concat!(env!("OUT_DIR"), "/source.rs"));
}

#[cfg(test)]
#[path = "../build/headers.rs"]
mod headers;
