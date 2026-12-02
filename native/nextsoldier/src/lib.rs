//! `gmsv_nextsoldier`: NextSoldier's kinds of action (`TacticalMonitor`, `ScenarioMonitor`,
//! `NextLegs`) on NextBot2's engine (`gmsv_nextbot2`), which it reaches only through the
//! interface the engine puts in Lua's registry (`nextbot2_api::interface`). It holds no engine
//! state: Lua requires `nextbot2` first, then this, which finds the interface, registers its
//! kinds and publishes their constructors at `nextsoldier.engine` (`open`).

pub mod act_bind;
pub mod behavior;
pub mod open;
#[cfg(windows)]
mod pin;
