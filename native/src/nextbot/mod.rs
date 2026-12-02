//! A CLuaNextBot's own components, in Rust: `CLuaNextBotVision` and `CLuaNextBotBody`, each
//! implementing the `component` trait of the engine's class it stands in for (`IVision`,
//! `IBody`), over plain values. What they ask of the world (a line traced, a PVS tested, the
//! entities to look at) is `world::World`'s: the binding makes one over the engine, and a test
//! a fake. What a class says (relations, a pinned threat, an urgency) it sets on them; they
//! never call into Lua.

pub mod bodies;
pub mod body;
pub mod known;
pub mod relations;
pub mod sight_host;
pub mod vision;
pub mod world;
