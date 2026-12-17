//! GMod's entry and exit points. `gmod13_open` finds NextBot2's engine through its interface
//! (`lift::open`), holds the engine's binary loaded for as long as this one is (`pin`), registers the soldier's kinds and publishes their constructors at
//! `nextsoldier.engine`; where there is no engine to find (none bound, another version, or
//! `nextbot2` not required first) the table is published refused, saying why. Apart from the
//! engine, which only a server it binds has, it registers nothing but offers
//! `CreatePathWalker` (`path_walker_bind`) wherever NextBot2's path pricers are found, on every
//! build; where they are not, `CreatePathWalkerRefused` says why. `CreateSearchWalker` is the
//! same for foundation's pricers (`CreateSearchWalkerRefused`).
//!
//! `gmod13_close` unbinds the engine (`Engine::close`) while this binary's hooks are still
//! loaded, then lets the engine's binary go: whichever binary GMod closes first, the engine
//! unbinds while both binaries' code is there, and the second close finds nothing to do. Its
//! walkers go the same way: released through NextBot2 while this binary's code is loaded.

use crate::engine::{act_bind, path_walker_bind};
use foundation::lua::{api, push_str, L};
use nextbot2_api::engine::lift;
use std::ffi::c_int;

/// Finds the engine and registers the soldier's kinds in the table at `table`; or why not.
///
/// # Safety
/// `l` is a live state, after `foundation::lua::open`; `table` an absolute index.
unsafe fn bind(l: L, table: c_int) -> Result<(), String> {
    let engine = lift::open(l)?;
    crate::engine::pin::pin(engine)?;
    act_bind::register_all(l, table)
}

/// GMod's entry point: `nextsoldier.engine`, its kinds' constructors or why there are none, and
/// `CreatePathWalker` or why there is none.
///
/// # Safety
/// Called by GMod with a live state.
#[no_mangle]
pub unsafe extern "C-unwind" fn gmod13_open(l: L) -> c_int {
    if foundation::lua::open_or_raise(l).is_none() {
        return 0;
    }
    let api = api();
    (api.createtable)(l, 0, 4);
    let table = (api.gettop)(l);
    // Why the soldier's kinds could not be registered: NextBot2's engine was not found (none
    // bound, another version, or `nextbot2` not required first), its binary could not be held
    // loaded (`pin`), or the engine refused a kind.
    // Where it is set, some or all of TacticalMonitor, ScenarioMonitor and NextLegs are missing.
    if let Err(why) = bind(l, table) {
        push_str(l, &why);
        (api.setfield)(l, table, c"refused".as_ptr());
    }
    // Why CreatePathWalker is missing: NextBot2's path pricers were not found in Lua's registry.
    if let Err(why) = path_walker_bind::provide(l, table) {
        push_str(l, &why);
        (api.setfield)(l, table, c"CreatePathWalkerRefused".as_ptr());
    }
    // Why CreateSearchWalker is missing: foundation's pricers were not found in Lua's registry.
    if let Err(why) = path_walker_bind::provide_search(l, table) {
        push_str(l, &why);
        (api.setfield)(l, table, c"CreateSearchWalkerRefused".as_ptr());
    }
    foundation::module::provide(l, Some(c"nextsoldier"), c"engine");
    0
}

/// GMod's exit point: its walkers released and the engine unbound while this binary's code is
/// loaded, then the engine's binary let go.
///
/// # Safety
/// Called by GMod with a live state.
#[no_mangle]
pub unsafe extern "C-unwind" fn gmod13_close(l: L) -> c_int {
    path_walker_bind::close(l);
    if let Some(engine) = lift::found() {
        (engine.close)();
        lift::adopt(std::ptr::null());
    }
    crate::engine::pin::unpin();
    0
}
