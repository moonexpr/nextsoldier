//! `engine.FreePathClocks([on]) -> readings`: the path timers (`timers`) read from Lua and begun
//! afresh, each span a table `{ calls, ms, worst }`. The call returns the readings it frees, so a
//! second reader sees only what came after. `on` (a boolean) keeps counts from now on, or stops.
//! A debug run's: nothing is counted until one turns it on.

use crate::debug::timers::{Span, TIMERS};
use foundation::lua::{api, L, TBOOLEAN};
use std::ffi::{c_int, CStr};

const NANOS_PER_MS: f64 = 1e6;

unsafe fn set_number(l: L, name: &CStr, value: f64) {
    let api = api();
    (api.pushnumber)(l, value);
    (api.setfield)(l, -2, name.as_ptr());
}

/// engine.FreePathClocks([on])
///
/// Gives the timings of the binary's path work and frees them, so that counting begins afresh and a
/// second reader sees only what came after. Nothing is counted until it is turned on.
///
/// @param on boolean True to count from now on, false to stop; where none is given, counting stays as it is.
/// @return table readings Each span's reading by its name, `{ calls, ms, worst }`.
unsafe extern "C-unwind" fn path_timers(l: L) -> c_int {
    let api = api();
    if (api.type_of)(l, 1) == TBOOLEAN {
        TIMERS.collect((api.toboolean)(l, 1) != 0);
    }
    let readings = TIMERS.take();
    (api.createtable)(l, 0, Span::ALL.len() as c_int);
    for (span, reading) in Span::ALL.into_iter().zip(readings) {
        (api.createtable)(l, 0, 3);
        set_number(l, c"calls", reading.calls as f64);
        set_number(l, c"ms", reading.nanos as f64 / NANOS_PER_MS);
        set_number(l, c"worst", reading.worst as f64 / NANOS_PER_MS);
        (api.setfield)(l, -2, span.name().as_ptr());
    }
    1
}

/// Puts `FreePathClocks` on the engine table at the top.
///
/// # Safety
/// `l` is a live state, the engine table at its top.
pub(crate) unsafe fn provide(l: L) {
    foundation::lua::set_function(l, c"FreePathClocks", path_timers);
}
