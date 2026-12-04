//! A bot player (NextBotPlayer<CGMOD_Player>): its INextBotPlayerInput (`input`), its keys
//! driven as TF2's bots drive theirs (`drive`), its posture and run speed (`posture`,
//! `locomotion`), and its components answering from Lua (`component`, `actors`).

pub mod actors;
#[cfg(any(
    all(windows, target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "x86_64")
))]
pub(crate) mod actors_bind;
pub mod component;
pub mod drive;
#[cfg(any(
    all(windows, target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "x86_64")
))]
pub(crate) mod drive_bind;
pub mod input;
pub mod locomotion;
pub mod posture;
