//! ILocomotion: a path's cost (`path_cost`) and computing (`path_compute`) natively, how a
//! group keeps apart (`group`), and a CLuaNextBot's locomotion for a body its physics moves
//! (`nextbot_flight`).

pub mod group;
pub mod nextbot_flight;
pub mod path_compute;
#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) mod path_compute_bind;
pub mod path_cost;
pub(crate) mod path_cost_bind;
