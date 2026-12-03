//! `gmsv_nextbot2_win64.dll`: NextBot2 on the engine's own NextBot system (other builds load
//! without the binding: `engine::unbound`).
//! A CLuaNextBot already runs IIntention > Behavior > Action, with one Action on
//! it, CLuaBehaviour, which only calls Lua. This binary builds more Action objects,
//! whose hooks are Lua tables' methods, and links them under it: the engine then
//! starts, updates, suspends, ends and deletes them. A bot player has no statechart
//! of its own, so `player.CreateNextBot2` gives it one. A NextBot may instead adopt a root
//! of ours in CLuaBehaviour's place (`engine.Adopt`, `nb_intention::root`): base_nextbot2's way.
//! Kinds of action implemented natively register at runtime (`nb_intention::kinds`), this
//! binary's and another's (`gmsv_nextsoldier`'s), through the interface it publishes
//! (`nextbot2_api::engine::interface`).
//!
//! Its modules, by what they are about:
//!
//! ```text
//! nb_intention   IIntention > Behavior > Action: the stacks, the root, the kinds, the acts
//! nb_attention   IAttention: which of the things a bot notices it looks at (ours; Valve's unwired)
//! nb_body        IBody: where a head looks and what it reaches, a CLuaNextBot's body
//! nb_locomotion  ILocomotion: paths (cost, compute) and a group's spacing
//! nb_vision      IVision: what a bot sees and knows, whom it is hostile to
//! nb_player      a bot player: INextBotPlayerInput, its keys driven, its components from Lua
//! memory         the binary as laid out: layouts, RTTI, x86, vtable swaps
//! engine         the binding to server.dll and Lua: what Lua calls, the engine's world
//! utils          library values: the roster, the handles the engine passes
//! debug          the probe
//! sys            the platform's calls: a loaded module's bytes and exports
//! ```

pub mod debug;
pub mod engine;
pub mod memory;
pub mod nb_attention;
pub mod nb_body;
pub mod nb_intention;
pub mod nb_locomotion;
pub mod nb_player;
pub mod nb_vision;
pub mod sys;
pub mod utils;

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
    nb_attention::attention_bind::provide(l);
    nb_locomotion::path_cost_bind::provide(l);
    1
}
