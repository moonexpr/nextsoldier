//! GMod's entry point where the engine binding cannot read the server: every
//! build but win64's, whose `engine` reads `server.dll`'s MSVC classes and
//! vtables. Linux's `server.so` lays NextBot out by another ABI (Itanium's
//! vtables and type info), which `memory::rtti::Itanium` reads but no binding binds yet. The module still loads,
//! as GMod's Linux server in a container loads it (srcds.py --runtime docker):
//! `nextbot2.engine` is published refused, saying why, as `engine` publishes
//! a binding a GMod update broke, and the native attention as on any server.

use foundation::lua::{api, push_str, L};
use std::ffi::c_int;

/// Why `nextbot2.engine` is not bound on this build: on Linux, the binding to `server.so` is the
/// work under way (`addons/nextsoldier/docs/nextbot2-linux-plan.md`), not one that cannot be.
#[cfg(target_os = "linux")]
pub const REFUSAL: &str = "nextbot2.engine binds only win64's server.dll so far: \
     the Linux binding is not built yet (server.so's Itanium classes are read, not bound)";
/// Why `nextbot2.engine` is not bound on this build.
#[cfg(not(target_os = "linux"))]
pub const REFUSAL: &str =
    "nextbot2.engine binds only win64's server.dll (its MSVC classes and vtables); \
     this build has no binding for the server it runs in";

/// GMod's entry point: `nextbot2.engine` refused, and
/// `nextbot2.body.attention`.
///
/// # Safety
/// Called by GMod with a live state.
#[no_mangle]
pub unsafe extern "C-unwind" fn gmod13_open(l: L) -> c_int {
    if foundation::lua::open_or_raise(l).is_none() {
        return 0;
    }
    let api = api();
    (api.createtable)(l, 0, 1);
    push_str(l, REFUSAL);
    (api.setfield)(l, -2, c"refused".as_ptr());
    foundation::module::provide(l, Some(c"nextbot2"), c"engine");
    crate::nb_attention::attention_bind::provide(l);
    crate::nb_locomotion::path_cost_bind::provide(l);
    0
}

/// GMod's exit point: nothing was bound, so nothing goes back.
///
/// # Safety
/// Called by GMod with a live state.
#[no_mangle]
pub unsafe extern "C-unwind" fn gmod13_close(_l: L) -> c_int {
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lua holds the refusal to naming win64 (`tests/nextbot2_native_open_test.lua`); on Linux it
    /// says the binding there is the work still to come, not that none can be.
    #[test]
    fn test_refusal_names_win64_and_on_linux_the_binding_not_built_yet() {
        assert!(REFUSAL.contains("win64"), "{REFUSAL}");
        assert_eq!(
            REFUSAL.contains("the Linux binding is not built yet"),
            cfg!(target_os = "linux"),
            "{REFUSAL}"
        );
    }
}
