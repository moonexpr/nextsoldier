//! The path pricers' registration over Lua (`nextbot2_api`'s `PathPricers`): the table a binary
//! finds in the registry (`publish`, on every build, with `nextbot2.locomotion.path_cost`), and
//! the handle it gets back, a userdata holding the pricer's name in the registry
//! (`path_pricers::Handle`), which a path spec carries as `spec.pricer`. Lua collecting a handle
//! releases its pricer; so does the pricer's binary as it closes, and NextBot2 as it does
//! (`close`), each pricer freed by whichever comes first and by none after.

use crate::nb_locomotion::path_pricers::{self, Handle};
use foundation::lua::{set_function, L, TUSERDATA};
use nextbot2_api::engine::interface::REGISTRY;
use nextbot2_api::nb_locomotion::path_pricer::{PathPricer, PathPricers, Release, KEY, VERSION};
use std::ffi::{c_int, CStr};

/// The handles' metatable, by its name in the registry.
const HANDLE: &CStr = c"nextbot2.PathPricer";

/// What a spec's `pricer` must be, for the errors that refuse another value.
pub(crate) const WANTED: &str =
    "a path pricer's handle, which the binary registering the pricer gives";

/// Why a spec's `pricer` cannot price: `{}` is what was asked to.
pub(crate) const RELEASED: &str =
    "{}: spec.pricer has been released (the binary that registered it closed): make another";

static INTERFACE: PathPricers = PathPricers {
    version: VERSION,
    size: std::mem::size_of::<PathPricers>() as u32,
    push_pricer,
    release_pricers,
};

/// Frees each pricer taken out of the registry.
fn free(pricers: impl IntoIterator<Item = PathPricer>) {
    for pricer in pricers {
        // SAFETY: the registry held the pricer alone and has just let it go; its binary is
        // loaded, having not yet released it itself.
        unsafe { pricer.release() };
    }
}

/// A handle's `__gc`: its pricer released, where it has not been already.
unsafe extern "C-unwind" fn collect(l: L) -> c_int {
    // SAFETY: __gc runs on a userdata `push_pricer` wrote a Handle into.
    let handle = *l.touserdata(1).cast::<Handle>();
    free(path_pricers::release(handle));
    0
}

/// `PathPricers::push_pricer`.
unsafe extern "C-unwind" fn push_pricer(l: L, pricer: *const PathPricer) {
    let handle = path_pricers::register(*pricer);
    let block = l
        .newuserdata(std::mem::size_of::<Handle>())
        .cast::<Handle>();
    // SAFETY: a fresh userdata of Handle's size; Lua aligns it for any number, as two u32 need.
    block.write(handle);
    if l.newmetatable(HANDLE) != 0 {
        set_function(l, c"__gc", collect);
    }
    l.setmetatable(-2);
}

/// `PathPricers::release_pricers`.
unsafe extern "C-unwind" fn release_pricers(release: Release) {
    free(path_pricers::release_by(release));
}

/// The handle at `index`, None for any other value.
///
/// # Safety
/// `l` is a live state; `index` an absolute index.
pub(crate) unsafe fn handle_at(l: L, index: c_int) -> Option<Handle> {
    if l.type_of(index) != TUSERDATA || l.getmetatable(index) == 0 {
        return None;
    }
    l.getfield(REGISTRY, HANDLE);
    let ours = l.rawequal(-1, -2) != 0;
    l.settop(-3);
    // SAFETY: a userdata under the handles' metatable is one `push_pricer` wrote.
    ours.then(|| *l.touserdata(index).cast::<Handle>())
}

/// Puts the registration in the registry under `KEY`, for the binaries that price paths.
///
/// # Safety
/// `l` is a live state, after `lua::open`.
pub(crate) unsafe fn publish(l: L) {
    // a userdata holding the pointer: foundation's Lua API has no lua_pushlightuserdata
    let block = l
        .newuserdata(std::mem::size_of::<*const PathPricers>())
        .cast::<*const PathPricers>();
    block.write(&INTERFACE);
    l.setfield(REGISTRY, KEY);
}

/// NextBot2 closing: the registration taken out of the registry, and every pricer still
/// registered released while its binary is loaded. The handles left price nothing. Nothing to
/// do where the module never opened Lua's API.
///
/// # Safety
/// `l` is the live state GMod closes the module with.
pub(crate) unsafe fn close(l: L) {
    if foundation::lua::open().is_err() {
        return;
    }
    l.pushnil();
    l.setfield(REGISTRY, KEY);
    free(path_pricers::release_all());
}
