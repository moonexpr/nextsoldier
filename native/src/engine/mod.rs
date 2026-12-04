//! The binding to the engine and to Lua: what the engine is found as in server.dll and what
//! Lua calls (`binding`, re-exported here), the interface it publishes (`nextbot2_api`'s),
//! its components as Lua objects (`actor_bind`, `nextbot_bind`), its own trace and PVS
//! (`world`, `trace`), the port its components ask the world through (`component_world`),
//! and where there is no binding (`unbound`).

#[cfg(all(windows, target_arch = "x86_64"))]
mod binding;
#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) use binding::*;

#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) mod actor_bind;
pub mod component_world;
#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) mod flight_bind;
#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) mod nextbot_bind;
#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) mod physics;
pub mod trace;
#[cfg(not(all(windows, target_arch = "x86_64")))]
pub mod unbound;
#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) mod world;

pub use nextbot2_api::engine::{interface, lift};
