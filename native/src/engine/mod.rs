//! The binding to the engine and to Lua: what the engine is found as in the server's binary
//! (`server`: win64's server.dll, linux64's server.so) and what Lua calls (`binding`, re-exported
//! here), the interface it publishes (`nextbot2_api`'s),
//! its components as Lua objects (`actor_bind`, `nextbot_bind`), its own trace and PVS
//! (`world`, `trace`), the port its components ask the world through (`component_world`),
//! and where there is no binding (`unbound`).

#[cfg(any(
    all(windows, target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "x86_64")
))]
mod binding;
#[cfg(any(
    all(windows, target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "x86_64")
))]
pub(crate) use binding::*;

#[cfg(any(
    all(windows, target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "x86_64")
))]
pub(crate) mod actor_bind;
pub mod component_world;
#[cfg(any(
    all(windows, target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "x86_64")
))]
pub(crate) mod nextbot_bind;
pub mod server;
pub mod trace;
#[cfg(not(any(
    all(windows, target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "x86_64")
)))]
pub mod unbound;
#[cfg(any(
    all(windows, target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "x86_64")
))]
pub(crate) mod world;

pub use nextbot2_api::engine::{interface, lift};
