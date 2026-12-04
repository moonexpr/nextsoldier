//! GMod's entry and exit points. `gmod13_open` finds NextBot2's engine through its interface
//! (`lift::open`), holds the engine's binary loaded for as long as this one is (`pin`, on
//! Windows and Linux), registers the soldier's kinds and publishes their constructors at
//! `nextsoldier.engine`; where there is no engine to find (none bound, another version, or
//! `nextbot2` not required first, or a platform that cannot hold the engine's binary loaded)
//! the table is published refused, saying why.
//!
//! `gmod13_close` unbinds the engine (`Engine::close`) while this binary's hooks are still
//! loaded, then lets the engine's binary go: whichever binary GMod closes first, the engine
//! unbinds while both binaries' code is there, and the second close finds nothing to do.

use crate::engine::act_bind;
use foundation::lua::{api, push_str, L};
use nextbot2_api::engine::lift;
use std::ffi::c_int;

/// Holds the engine's binary loaded while this one is (`pin`), where the platform can.
#[cfg(any(windows, target_os = "linux"))]
unsafe fn hold(engine: &nextbot2_api::engine::interface::Engine) -> Result<(), String> {
    crate::engine::pin::pin(engine)
}

/// No platform call holds the engine's binary here: refused, so no close of ours runs into a
/// binary GMod unloaded first.
#[cfg(not(any(windows, target_os = "linux")))]
unsafe fn hold(_: &nextbot2_api::engine::interface::Engine) -> Result<(), String> {
    Err(
        "nextsoldier.engine is not bound here: NextBot2's engine binary cannot be held loaded \
         on this platform"
            .to_owned(),
    )
}

/// Finds the engine and registers the soldier's kinds in the table at `table`; or why not.
///
/// # Safety
/// `l` is a live state, after `foundation::lua::open`; `table` an absolute index.
unsafe fn bind(l: L, table: c_int) -> Result<(), String> {
    let engine = lift::open(l)?;
    if let Err(why) = hold(engine) {
        // found, but not to be held: let it go, so `gmod13_close` closes nothing
        lift::adopt(std::ptr::null());
        return Err(why);
    }
    act_bind::register_all(l, table)
}

/// GMod's entry point: `nextsoldier.engine`, its kinds' constructors or why there are none.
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
    if let Err(why) = bind(l, (api.gettop)(l)) {
        push_str(l, &why);
        (api.setfield)(l, -2, c"refused".as_ptr());
    }
    foundation::module::provide(l, Some(c"nextsoldier"), c"engine");
    0
}

/// GMod's exit point: the engine unbound while the soldier's hooks are loaded, then its binary
/// let go.
///
/// # Safety
/// Called by GMod with a live state.
#[no_mangle]
pub unsafe extern "C-unwind" fn gmod13_close(_l: L) -> c_int {
    if let Some(engine) = lift::found() {
        (engine.close)();
        lift::adopt(std::ptr::null());
    }
    #[cfg(any(windows, target_os = "linux"))]
    crate::engine::pin::unpin();
    0
}
