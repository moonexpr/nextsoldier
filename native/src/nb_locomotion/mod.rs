//! ILocomotion: a path's cost (`path_cost`) and computing (`path_compute`) natively, the pricers
//! other binaries register for it (`path_pricers`), how a
//! group keeps apart (`group`), and a physics flyer whole: a CLuaNextBot's locomotion for a body
//! its physics moves (`nextbot_flight`), HL2's flight model (`flight`), its movement each think
//! and tick (`flyer`), and its routes over a map's AI nodes (`node_routes`: aerial; naval
//! refused for now). Where a PathFollower's `Update` is in its vtable (`path_follow`), for the
//! engine's follower walking a bot player (`nb_player::follow_bind`); a computed path laid where
//! its body fits (`path_fit`, over `path_segments`). Whether a hull fits the areas and crosses the
//! links a search prices, measured ahead of it and kept (`clearance`). A walk over the mesh that
//! lays no path, priced as a path's search prices (`travel`), for the queries a behaviour asks.
//! The area a bot player's search starts from, where its last known one is stale (`path_start`).

pub mod clearance;
#[cfg(engine_bound)]
pub(crate) mod clearance_bind;
pub mod flight;
pub mod flyer;
pub mod group;
pub mod nextbot_flight;
pub mod node_routes;
#[cfg(not(engine = "linux64"))]
pub mod path_compute;
#[cfg(engine = "linux64")]
#[path = "path_compute_linux64.rs"]
pub mod path_compute;
#[cfg(engine_bound)]
pub(crate) mod path_compute_bind;
pub mod path_cost;
pub(crate) mod path_cost_bind;
pub mod path_fit;
#[cfg(engine_bound)]
pub(crate) mod path_fit_bind;
#[cfg(not(engine = "linux64"))]
pub mod path_follow;
#[cfg(engine = "linux64")]
#[path = "path_follow_linux64.rs"]
pub mod path_follow;
pub(crate) mod path_pricer_bind;
pub mod path_pricers;
pub mod path_segments;
pub mod path_start;
pub mod travel;
