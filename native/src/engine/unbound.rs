//! GMod's entry point where the engine binding cannot read the server: every build but the two
//! bound ones, win64's (`server.dll`'s MSVC classes and vtables) and linux64's (`server.so`'s
//! Itanium ones). The module still loads: `nextbot2.engine` is published refused, saying why, as
//! `engine` publishes a binding a GMod update broke, and the native attention as on any server.
//! On the two bound builds a GMod update is caught offline too: jaycemod's
//! `.workbench/bin/nextbot_layout.py check` holds linux64's `server.so` alone to
//! `layout/linux64.json` (`docs/ARCHITECTURE.md` §2.1).

use foundation::lua::{api, push_str, L};
use std::ffi::c_int;

/// Why `nextbot2.engine` is not bound on this build.
pub const REFUSAL: &str =
    "nextbot2.engine binds only win64's server.dll and linux64's server.so (their classes and \
     vtables); this build has no binding for the server it runs in";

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

    /// Lua holds the refusal to naming win64 (`tests/nextbot2_native_open_test.lua`).
    #[test]
    fn test_refusal_names_the_bound_builds() {
        assert!(REFUSAL.contains("win64"), "{REFUSAL}");
        assert!(REFUSAL.contains("linux64"), "{REFUSAL}");
    }
}
