//! The binary as it is laid out, and the FFI over it: the engine's objects' fields and slots
//! (`layout`, `action_layout` (an Action's field offsets, from gamedata), `area_layout`,
//! `actor_layout`, and the interface's `action`; its own `action_layout`, where each hook sits
//! in an Action's vtables, is read as `nextbot2_api::memory::action_layout`), the RTTI reader
//! (`image`: a PE's, and an ELF's as `elf` lays it out), the instructions looked for (`x86`),
//! and the hook kit every vtable of ours goes through (`hook`).

pub mod action_layout;
#[cfg(test)]
mod action_layout_binary;
pub mod actor_layout;
pub mod area_layout;
pub mod elf;
// only the win64 binding hooks the engine; other builds compile it for its tests
#[cfg_attr(not(engine_bound), allow(dead_code))]
pub(crate) mod hook;
pub mod image;
pub mod last_area;
pub mod layout;
pub mod physics_layout;
pub mod x86;

pub use nextbot2_api::memory::action;
