//! `gmsv_nextbot2_win64.dll`: NextBot2 on the engine's own NextBot system (other builds load
//! without the binding: `unbound`).
//! A CLuaNextBot already runs IIntention > Behavior > Action, with one Action on
//! it, CLuaBehaviour, which only calls Lua. This binary builds more Action objects,
//! whose hooks are Lua tables' methods, and links them under it: the engine then
//! starts, updates, suspends, ends and deletes them. A bot player has no statechart
//! of its own, so `player.CreateNextBot2` gives it one. A NextBot may instead adopt a root
//! of ours in CLuaBehaviour's place (`engine.Adopt`, `root`): base_nextbot2's way.
//! Kinds of action implemented natively register at runtime (`kinds`), this binary's and
//! another's (`gmsv_nextsoldier`'s), through the interface it publishes
//! (`nextbot2_api::interface`).

#[cfg(test)]
mod act_layout_binary;
pub mod action_layout;
pub mod actor;
pub mod area_layout;
pub mod behavior;
pub mod body;
pub mod component;
// only the win64 binding hooks the engine; other builds compile it for its tests
pub mod actors;
#[cfg_attr(not(all(windows, target_arch = "x86_64")), allow(dead_code))]
pub(crate) mod hook;
pub mod image;
pub mod kinds;
pub mod layout;
pub mod locomotion;
pub mod nextbot;
pub mod path_compute;
pub mod path_cost;
pub(crate) mod path_cost_bind;
pub mod player_input;
pub mod player_locomotion;
pub mod player_posture;
pub mod root;
pub mod roster;
pub mod trace;
pub mod vision;
pub mod x86;

// what the engine shares with the binaries that add kinds to it, at their old paths
pub use nextbot2_api::{act_layout, outcome, types};

#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) mod engine;

#[cfg(all(windows, target_arch = "x86_64", feature = "probe"))]
pub(crate) mod probe_bind;

#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) mod actor_bind;

#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) mod engine_world;

#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) mod nextbot_bind;

#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) mod actors_bind;

#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) mod path_compute_bind;

#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) mod drive_bind;

#[cfg(not(all(windows, target_arch = "x86_64")))]
pub mod unbound;

/// Stock Lua's entry point (`package.loadlib`), for the LuaJIT tests: the module's
/// table laid out as the globals, installing nothing.
///
/// # Safety
/// Called by Lua with a live state.
#[no_mangle]
pub unsafe extern "C-unwind" fn luaopen_nextbot2(l: foundation::lua::L) -> std::ffi::c_int {
    if foundation::lua::open_or_raise(l).is_none() {
        return 0;
    }
    let api = foundation::lua::api();
    (api.createtable)(l, 0, 1);
    // nextbot2.body.attention and nextbot2.locomotion.path_cost, at their globals, as a
    // server has them
    body::attention_bind::provide(l);
    path_cost_bind::provide(l);
    1
}
