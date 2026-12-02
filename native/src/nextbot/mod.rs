//! A CLuaNextBot's own components, in Rust: `CLuaNextBotVision` and `CLuaNextBotBody`, each
//! implementing the `component` trait of the engine's class it stands in for (`IVision`,
//! `IBody`), over plain values. What they ask of the world (a line traced, a PVS tested, the
//! entities to look at) is `world::World`'s, and what they think of others is `world::Opinion`'s:
//! the binding makes those, and a test makes fakes.

pub mod bodies;
pub mod body;
pub mod known;
pub mod relations;
pub mod sight_host;
pub mod vision;
pub mod world;
