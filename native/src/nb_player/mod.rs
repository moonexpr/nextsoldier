//! A bot player (NextBotPlayer<CGMOD_Player>): its INextBotPlayerInput (`input`), its virtual inputs
//! (VInputs) made as TF2's bots make theirs (`vinputs`), its body and its legs (`posture`, `locomotion`, by its
//! `measures`, a ladder's climb in `ladder`), the path the engine's follower walks it along
//! (`follow`) and its components answering from Lua (`component`, `component_slots`,
//! `override_bind`). Whether a player is one at all is read from its class (`kind`).

pub mod component;
pub mod component_slots;
pub mod follow;
#[cfg(engine_bound)]
pub(crate) mod follow_bind;
pub mod input;
pub mod kind;
pub mod ladder;
pub mod locomotion;
pub mod measures;
#[cfg(engine_bound)]
pub(crate) mod override_bind;
pub mod posture;
pub mod vinputs;
#[cfg(engine_bound)]
pub(crate) mod vinputs_bind;
