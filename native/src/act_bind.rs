//! Each native kind's `Bind` (`nextbot2_api::lift`): the fields its config must have, how its
//! port reads its config and the engine, and how what it names is made. The lifting itself
//! (hooks in the vtables, the state in the action's tail, the outcomes) is the interface
//! crate's, which reaches the engine only through its interface, so each `Bind` here would
//! move to another binary unchanged (`use nextbot2_api::lift as engine`).

use crate::behavior::act::Answer;
use crate::behavior::main_nextlegs::{LegsMake, NextLegs};
use crate::behavior::monitor_nextsoldier_scenario::{ScenarioMake, ScenarioMonitor, ScenarioPort};
use crate::behavior::monitor_nextsoldier_tactical::{TacticalMake, TacticalMonitor, TacticalPort};
use crate::layout::{LuaAction, SHOULD_RETREAT};
use crate::outcome::{Made, Reason};
use foundation::lua::{api, string_at, L, TFUNCTION, TNUMBER, TTABLE};
use nextbot2_api::lift::{self as engine, Bind};
use std::ffi::{c_int, CStr};
use std::ptr::null_mut;

/// Registers every kind this binary implements with the engine, each constructor set in the
/// table at `table` (`engine.TacticalMonitor{...}` and the rest); or why one was refused.
///
/// # Safety
/// `l` is the engine's state, its interface adopted (`lift::adopt`); `table` an absolute index.
pub(crate) unsafe fn register_all(l: L, table: c_int) -> Result<(), String> {
    engine::register::<TacticalMonitor>(l, table)?;
    engine::register::<ScenarioMonitor>(l, table)?;
    engine::register::<NextLegs>(l, table)?;
    #[cfg(feature = "probe")]
    engine::register::<crate::behavior::probe::EventProbe>(l, table)?;
    Ok(())
}

/// The action the function at `field` of the config makes for this action's soldier.
unsafe fn made_by_field(this: *mut LuaAction, field: &CStr) -> Option<Made> {
    Made::new(engine::with_config(this, |l| {
        (api().getfield)(l, -1, field.as_ptr());
        engine::made_by(l, this)
    }))
}

/// The action of the table at `field` of the config, for this action's soldier.
unsafe fn action_at_field(this: *mut LuaAction, field: &CStr) -> Option<Made> {
    Made::new(engine::with_config(this, |l| {
        (api().getfield)(l, -1, field.as_ptr());
        engine::action_from_top(l, this)
    }))
}

// TacticalMonitor ----------------------------------------------------------------------

struct TacticalLua {
    this: *mut LuaAction,
    me: *mut u8,
}

impl TacticalPort for TacticalLua {
    fn never_retreats(&mut self) -> bool {
        // SAFETY: the port lives only within a hook, while the action is live.
        unsafe {
            engine::with_config(self.this, |l| {
                (api().getfield)(l, -1, c"never_retreats".as_ptr());
                (api().toboolean)(l, -1) != 0
            })
        }
    }

    fn should_retreat(&mut self) -> Answer {
        // the intention's, so its legs answer where its main tree has no opinion (§6.2)
        // SAFETY: `me` is the actor the engine handed this hook.
        engine::answer(unsafe { engine::intention_answer(self.me, SHOULD_RETREAT) })
    }
}

impl Bind for TacticalMonitor {
    const NEEDS: &'static [(&'static CStr, c_int, &'static str)] = &[(
        c"scenario",
        TTABLE,
        "TacticalMonitor needs the scenario action it runs",
    )];

    unsafe fn with_port<R>(
        this: *mut LuaAction,
        me: *mut u8,
        f: impl FnOnce(&mut Self::Port) -> R,
    ) -> R {
        f(&mut TacticalLua { this, me })
    }

    /// engine.TacticalMonitor{ scenario, never_retreats, retreat, commands }: `scenario`
    /// the action it runs, `retreat` and each of `commands` a function of the soldier making
    /// what it suspends for.
    unsafe fn make(this: *mut LuaAction, what: TacticalMake) -> Option<(Made, Reason)> {
        match what {
            TacticalMake::Scenario => action_at_field(this, c"scenario").map(|m| (m, Reason::NONE)),
            TacticalMake::Retreat => made_by_field(this, c"retreat").map(|m| (m, Reason::NONE)),
            TacticalMake::Command(command) => {
                let made = Made::new(engine::with_config(this, |l| {
                    (api().getfield)(l, -1, c"commands".as_ptr());
                    if (api().type_of)(l, -1) != TTABLE {
                        return null_mut();
                    }
                    (api().getfield)(l, -1, command.as_ptr());
                    engine::made_by(l, this)
                }))?;
                Some((made, engine::interned(command.to_bytes())))
            }
        }
    }
}

// ScenarioMonitor ----------------------------------------------------------------------

struct ScenarioLua {
    this: *mut LuaAction,
}

/// choose(config, me) -> config.choose(me): a C function, so that what it calls of Lua
/// runs protected.
unsafe extern "C-unwind" fn choose(l: L) -> c_int {
    let api = api();
    (api.settop)(l, 2);
    (api.getfield)(l, 1, c"choose".as_ptr());
    (api.pushvalue)(l, 2);
    (api.call)(l, 1, 1);
    1
}

impl ScenarioPort for ScenarioLua {
    fn id(&mut self) -> u32 {
        // SAFETY: the port lives only within a hook, while the action is live.
        unsafe { engine::tail(self.this).id }
    }

    fn rechoose(&mut self) -> Option<f32> {
        // SAFETY: as `id`.
        unsafe {
            engine::with_config(self.this, |l| {
                let api = api();
                (api.getfield)(l, -1, c"rechoose".as_ptr());
                ((api.type_of)(l, -1) == TNUMBER).then(|| (api.tonumber)(l, -1) as f32)
            })
        }
    }

    fn choose(&mut self) -> Option<u32> {
        // SAFETY: as `id`.
        unsafe {
            engine::with_config(self.this, |l| {
                let api = api();
                let config = (api.gettop)(l);
                (api.pushcclosure)(l, choose, 0);
                let called = engine::call_with_config(l, self.this, config);
                (called && (api.type_of)(l, -1) == TNUMBER).then(|| (api.tonumber)(l, -1) as u32)
            })
        }
    }

    fn names_behavior(&mut self, place: u32) -> bool {
        // SAFETY: as `id`.
        unsafe {
            engine::with_config(self.this, |l| {
                let api = api();
                (api.getfield)(l, -1, c"monitors".as_ptr());
                if (api.type_of)(l, -1) != TTABLE {
                    return false;
                }
                (api.rawgeti)(l, -1, place as c_int);
                string_at(l, -1).is_some()
            })
        }
    }

    fn interrupt_holds(&mut self, index: u32) -> Option<bool> {
        // SAFETY: as `id`.
        unsafe {
            engine::with_config(self.this, |l| {
                let api = api();
                let interrupt = push_interrupt(l, index)?;
                (api.getfield)(l, interrupt, c"when".as_ptr());
                Some(engine::call_with_me(l, self.this) && (api.toboolean)(l, -1) != 0)
            })
        }
    }
}

/// Pushes the interrupt at `index` (from 0) of the config at the top, and its index on the
/// stack; none, and nothing to rely on pushed, when there is no such interrupt.
unsafe fn push_interrupt(l: L, index: u32) -> Option<c_int> {
    let api = api();
    (api.getfield)(l, -1, c"interrupts".as_ptr());
    if (api.type_of)(l, -1) != TTABLE {
        return None;
    }
    (api.rawgeti)(l, -1, index as c_int + 1);
    ((api.type_of)(l, -1) == TTABLE).then(|| (api.gettop)(l))
}

impl Bind for ScenarioMonitor {
    const NEEDS: &'static [(&'static CStr, c_int, &'static str)] = &[(
        c"choose",
        TFUNCTION,
        "ScenarioMonitor needs choose(me), the place it runs",
    )];

    unsafe fn with_port<R>(
        this: *mut LuaAction,
        _me: *mut u8,
        f: impl FnOnce(&mut Self::Port) -> R,
    ) -> R {
        f(&mut ScenarioLua { this })
    }

    /// engine.ScenarioMonitor{ choose, monitors, behaviors, sides, interrupts, rechoose }:
    /// `choose(me)` the place chosen (a whole number) or nil, `monitors` place -> the name of
    /// the behaviour it runs, `behaviors` name -> a function of the soldier making it,
    /// `sides(me)` what it runs for a place naming none, `interrupts` a list, in order, of
    /// { when(me), action(me), reason }, and `rechoose` the seconds between its choices
    /// (RECHOOSE when none).
    unsafe fn make(this: *mut LuaAction, what: ScenarioMake) -> Option<(Made, Reason)> {
        match what {
            ScenarioMake::Named(place) => Made::new(engine::with_config(this, |l| {
                let api = api();
                let config = (api.gettop)(l);
                (api.getfield)(l, config, c"monitors".as_ptr());
                if (api.type_of)(l, -1) != TTABLE {
                    return null_mut();
                }
                (api.rawgeti)(l, -1, place as c_int);
                let name = (api.gettop)(l);
                (api.getfield)(l, config, c"behaviors".as_ptr());
                if (api.type_of)(l, -1) != TTABLE {
                    return null_mut();
                }
                (api.pushvalue)(l, name);
                (api.rawget)(l, -2);
                engine::made_by(l, this)
            }))
            .map(|made| (made, Reason::NONE)),
            ScenarioMake::Sides => made_by_field(this, c"sides").map(|m| (m, Reason::NONE)),
            ScenarioMake::Again => Made::new(engine::same_again(this)).map(|m| (m, Reason::NONE)),
            ScenarioMake::Interrupt(index) => engine::with_config(this, |l| {
                let api = api();
                let interrupt = push_interrupt(l, index)?;
                (api.getfield)(l, interrupt, c"action".as_ptr());
                let made = Made::new(engine::made_by(l, this))?;
                (api.getfield)(l, interrupt, c"reason".as_ptr());
                let reason = string_at(l, -1).map_or(Reason::NONE, |text| engine::interned(text));
                Some((made, reason))
            }),
        }
    }
}

// NextLegs -----------------------------------------------------------------------------

impl Bind for NextLegs {
    const NEEDS: &'static [(&'static CStr, c_int, &'static str)] = &[(
        c"initial",
        TTABLE,
        "NextLegs needs the action it runs first",
    )];

    unsafe fn with_port<R>(_this: *mut LuaAction, _me: *mut u8, f: impl FnOnce(&mut ()) -> R) -> R {
        f(&mut ())
    }

    /// engine.NextLegs{ initial } -> the root, for engine.InsertGroup: `initial` the action
    /// it runs first.
    unsafe fn make(this: *mut LuaAction, what: LegsMake) -> Option<(Made, Reason)> {
        match what {
            LegsMake::Initial => action_at_field(this, c"initial").map(|m| (m, Reason::NONE)),
        }
    }
}

// EventProbe (the `probe` feature) ----------------------------------------------------

/// Notes each hook heard in its config's `heard`, a list, in order.
#[cfg(feature = "probe")]
struct ProbeLua {
    this: *mut LuaAction,
}

#[cfg(feature = "probe")]
impl crate::behavior::probe::ProbePort for ProbeLua {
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

#[cfg(feature = "probe")]
impl Bind for crate::behavior::probe::EventProbe {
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
