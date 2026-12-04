//! What only win64's binding binds yet: the engine's own trace as `util.TraceLine` (its clip is
//! read on Linux alone), a path's native cost and compute, read from server.dll beside the core
//! (`read`) and published with it (`publish`). Linux publishes each refused instead (`linux`); a
//! slice of `docs/nextbot2-linux-plan.md` that binds one there moves it from here to the core.

use super::*;
use crate::memory::image::Image;
use crate::nb_body::reach::Reach;

/// The running server's image: server.dll as mapped, its sections where its headers say.
pub(super) unsafe fn server_image() -> Result<Image<'static>, String> {
    let module = crate::sys::windows::loaded(c"server.dll").map_err(|e| e.to_string())?;
    crate::memory::pe::parse(module.bytes, Some(module.base)).map_err(|e| format!("{e:?}"))
}

/// win64's reach, its addresses absolute in the running server: the Lua methods' calls (`reach`);
/// or why not (`ReachRefused`).
pub(super) fn read(image: &Image) -> Result<Reach<usize>, String> {
    let base = image.base as usize;
    crate::nb_body::reach::read(image).map(|reach| Reach {
        set_eye_angles: base + reach.set_eye_angles,
        ..reach.moved(base)
    })
}

/// The components' classes, held to their code (`actor_layout::read`): CLuaNextBotVision's
/// vtable, absolute; or why not, which refuses engine.Components (`componentsRefused`).
pub(super) fn components(image: &Image) -> Result<usize, String> {
    crate::memory::actor_layout::read(image).map(|c| image.base as usize + c.lua_vision)
}

/// A path's native cost and compute, read where their layouts are as read (slice 6 on Linux).
pub(super) unsafe fn read_paths(image: &Image) {
    let base = image.base as usize;
    // a path's native cost reads the engine's areas directly where their layout is as read
    crate::nb_locomotion::path_cost_bind::set_direct(base, crate::memory::area_layout::read(image));
    crate::nb_locomotion::path_compute_bind::set_layout(
        base,
        crate::nb_locomotion::path_compute::read(image),
    );
}

/// How many functions `publish` sets, for the engine table's size.
pub(super) const PUBLISHED: usize = FUNCTIONS.len() + 2;

/// The parts' functions on the engine table at the top of the stack: each unset, with
/// `<Part>Refused` saying why, where its part did not read.
pub(super) unsafe fn publish(l: L) {
    for (name, function) in FUNCTIONS {
        set_function(l, name, *function);
    }
    if let Err(why) = &crate::engine::binding().reach {
        push_str(l, why);
        (api().setfield)(l, -2, c"ReachRefused".as_ptr());
    }
    crate::nb_locomotion::path_compute_bind::provide(l);
}

/// What only win64 binds yet, beside the core's `FUNCTIONS`.
const FUNCTIONS: &[(&CStr, CFunction)] = &[(c"TraceLine", crate::engine::nextbot_bind::trace_line)];
