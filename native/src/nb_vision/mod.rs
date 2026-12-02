//! IVision: a CLuaNextBot's own vision in Rust (`nextbot_vision`), what it knows of whom it
//! sees (`known`), the bodies it may look at (`bodies`), whom it is hostile to (`relations`),
//! a host's sight parsed once (`sight_host`), and the nearest known (`closest`). What it asks
//! of the world outside is `engine::component_world`'s; it never calls into Lua.

pub mod bodies;
pub mod closest;
pub mod known;
pub mod nextbot_vision;
pub mod relations;
pub mod sight_host;
