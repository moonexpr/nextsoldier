//! EventProbe's `Bind` (the `probe` feature): an act noting every hook it hears, a test kind
//! for any binary, registered by the engine as it opens.

use crate::debug::probe::{EventProbe, ProbePort};
use crate::memory::layout::LuaAction;
use crate::nb_intention::outcome::{Made, Reason};
use foundation::lua::{api, L, TTABLE};
use nextbot2_api::engine::lift::{self as engine, Bind};
use std::ffi::{c_int, CStr};

/// Registers EventProbe with the engine, its constructor set in the table at `table`.
///
/// # Safety
/// `l` is the engine's state, its interface adopted (`lift::adopt`); `table` an absolute index.
pub(crate) unsafe fn register(l: L, table: c_int) -> Result<(), String> {
    engine::register::<EventProbe>(l, table)
}

/// Notes each hook heard in its config's `heard`, a list, in order.
struct ProbeLua {
    this: *mut LuaAction,
}

impl ProbePort for ProbeLua {
    fn heard(&mut self, hook: &str) {
        // SAFETY: the port lives only within a hook, while the action is live.
        unsafe {
            engine::with_config(self.this, |l| {
                let api = api();
                (api.getfield)(l, -1, c"heard".as_ptr());
                if (api.type_of)(l, -1) != TTABLE {
                    return;
                }
                let next = (api.objlen)(l, -1) as c_int + 1;
                (api.pushlstring)(l, hook.as_ptr().cast(), hook.len());
                (api.rawseti)(l, -2, next);
            })
        }
    }
}

impl Bind for EventProbe {
    const NEEDS: &'static [(&'static CStr, c_int, &'static str)] = &[(
        c"heard",
        TTABLE,
        "EventProbe needs heard, the list it notes hooks in",
    )];

    unsafe fn with_port<R>(
        this: *mut LuaAction,
        _me: *mut u8,
        f: impl FnOnce(&mut Self::Port) -> R,
    ) -> R {
        f(&mut ProbeLua { this })
    }

    unsafe fn make(_: *mut LuaAction, what: std::convert::Infallible) -> Option<(Made, Reason)> {
        match what {}
    }
}
