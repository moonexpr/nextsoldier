//! GMod's entry point where the engine binding cannot read the server: every
//! build but win64's, whose `engine` reads `server.dll`'s MSVC classes and
//! vtables. Linux's `server.so` lays NextBot out by another ABI (Itanium's
//! vtables and type info), which no binding reads yet. The module still loads,
//! as GMod's Linux server in a container loads it (srcds.py --runtime docker):
//! `nextbot2.engine` is published refused, saying why, as `engine` publishes
//! a binding a GMod update broke, and the native attention as on any server.

use foundation::lua::{api, push_str, L};
use std::ffi::c_int;

/// Why `nextbot2.engine` is not bound on this build.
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

/// GMod's exit point: nothing was bound, so nothing goes back but the path pricers other
/// binaries registered, released while those binaries are loaded.
///
/// # Safety
/// Called by GMod with a live state.
#[no_mangle]
pub unsafe extern "C-unwind" fn gmod13_close(l: L) -> c_int {
    crate::nb_locomotion::path_pricer_bind::close(l);
    0
}
