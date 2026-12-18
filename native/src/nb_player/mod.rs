//! A bot player (NextBotPlayer<CGMOD_Player>): its INextBotPlayerInput (`input`), its keys
//! driven as TF2's bots drive theirs (`drive`), its body and its legs (`posture`, `locomotion`,
//! by its `measures`, a ladder's climb in `ladder`), the path the engine's follower walks it along (`follow`) and its
//! components answering from Lua (`component`, `actors`). Whether a player is one at all is
//! read from its class (`kind`).

pub mod actors;
#[cfg(engine_bound)]
pub(crate) mod actors_bind;
pub mod component;
pub mod drive;
#[cfg(engine_bound)]
pub(crate) mod drive_bind;
pub mod follow;
#[cfg(engine_bound)]
pub(crate) mod follow_bind;
pub mod input;
pub mod kind;
pub mod ladder;
pub mod locomotion;
pub mod measures;
pub mod posture;
