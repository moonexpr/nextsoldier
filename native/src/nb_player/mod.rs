//! A bot player (NextBotPlayer<CGMOD_Player>): its INextBotPlayerInput (`input`), its keys
//! driven as TF2's bots drive theirs (`drive`), its posture and run speed (`posture`,
//! `locomotion`), and its components answering from Lua (`component`, `actors`).

pub mod actors;
#[cfg(engine_bound)]
pub(crate) mod actors_bind;
pub mod component;
pub mod drive;
#[cfg(engine_bound)]
pub(crate) mod drive_bind;
pub mod experiment_follow;
#[cfg(engine_bound)]
pub(crate) mod experiment_follow_bind;
pub mod input;
pub mod locomotion;
pub mod posture;
