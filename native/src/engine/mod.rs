//! The binding to the engine and to Lua: what the engine is found as in server.dll and what
//! Lua calls (`binding`, re-exported here), the interface it publishes (`nextbot2_api`'s),
//! its components as Lua objects (`actor_bind`, `nextbot_bind`), what `nb_debug` asks of it
//! (`nextbot_debug_bind`), its own trace and PVS
//! (`world`, `trace`), where the engine's libraries are in the process (`module`), the port
//! its components ask the world through (`component_world`),
//! and where there is no binding (`unbound`).

#[cfg(engine_bound)]
mod binding;
#[cfg(engine_bound)]
pub(crate) use binding::*;

#[cfg(engine_bound)]
pub(crate) mod actor_bind;
pub mod component_world;
pub mod components;
#[cfg(engine_bound)]
pub(crate) mod components_bind;
#[cfg(engine_bound)]
pub(crate) mod flight_bind;
#[cfg(engine_bound)]
pub(crate) mod module;
#[cfg(engine_bound)]
pub(crate) mod nextbot_bind;
#[cfg(engine_bound)]
pub(crate) mod nextbot_debug_bind;
#[cfg(engine_bound)]
pub(crate) mod physics;
pub mod trace;
#[cfg(not(engine_bound))]
pub mod unbound;
#[cfg(engine_bound)]
pub(crate) mod world;

pub use nextbot2_api::engine::{interface, lift};
