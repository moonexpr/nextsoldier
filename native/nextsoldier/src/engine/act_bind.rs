//! The soldier's kinds' `Bind`s (`nextbot2_api::engine::lift`): the fields each config must have, how
//! its port reads its config and the engine, and how what it names is made. The lifting itself
//! (hooks in the vtables, the state in the action's tail, the outcomes) is the interface
//! crate's, which reaches NextBot2's engine only through its interface.

use crate::nb_intention::act::Answer;
use crate::nb_intention::main_nextlegs::{LegsMake, NextLegs};
use crate::nb_intention::monitor_nextsoldier_scenario::{
    ScenarioMake, ScenarioMonitor, ScenarioPort,
};
use crate::nb_intention::monitor_nextsoldier_tactical::{
    TacticalMake, TacticalMonitor, TacticalPort,
};
use foundation::lua::{api, string_at, CFunction, GLOBALSINDEX, L, TFUNCTION, TNUMBER, TTABLE};
use nextbot2_api::engine::lift::{self as engine, Bind};
use nextbot2_api::memory::action::{LuaAction, SHOULD_HURRY, SHOULD_RETREAT};
use nextbot2_api::nb_intention::outcome::{Made, Reason};
use std::ffi::{c_int, CStr};
use std::ptr::null_mut;

/// Registers the soldier's kinds with NextBot2's engine, each constructor set in the table at
/// `table` (`nextsoldier.engine.TacticalMonitor{...}` and the rest); or why one was refused.
///
/// # Safety
/// `l` is the engine's state, its interface adopted (`lift::adopt`); `table` an absolute index.
pub unsafe fn register_all(l: L, table: c_int) -> Result<(), String> {
    engine::register::<TacticalMonitor>(l, table)?;
    engine::register::<ScenarioMonitor>(l, table)?;
    engine::register::<NextLegs>(l, table)?;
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

/// Leaves where the soldier's host says the nearest is on the stack, or nil for none:
/// `nextsoldier.host.Soldier ():<method> (me)`, `me` at index 2. A mode whose host is no
/// soldier's is refused there, by Lua's error.
unsafe fn push_nearest(l: L, method: &CStr) {
    let api = api();
    (api.getfield)(l, GLOBALSINDEX, c"nextsoldier".as_ptr());
    (api.getfield)(l, -1, c"host".as_ptr());
    (api.getfield)(l, -1, c"Soldier".as_ptr());
    (api.call)(l, 0, 1);
    (api.getfield)(l, -1, method.as_ptr());
    (api.pushvalue)(l, -2);
    (api.pushvalue)(l, 2);
    (api.call)(l, 2, 1);
}

/// Leaves `config.<field>.action (me, where)` on the stack, `where` the host's nearest by
/// `method`; or nil where the host knows of none. The config at index 1, `me` at 2.
unsafe fn push_fetch(l: L, field: &CStr, method: &CStr) {
    let api = api();
    (api.settop)(l, 2);
    push_nearest(l, method);
    let place = (api.gettop)(l);
    if (api.toboolean)(l, place) == 0 {
        (api.pushnil)(l);
        return;
    }
    (api.getfield)(l, 1, field.as_ptr());
    (api.getfield)(l, -1, c"action".as_ptr());
    (api.pushvalue)(l, 2);
    (api.pushvalue)(l, place);
    (api.call)(l, 2, 1);
}

/// nearest_health(config, me) -> where the host's nearest health is, or nil: a C function,
/// so that what it calls of Lua runs protected. The three after it are the same.
unsafe extern "C-unwind" fn nearest_health(l: L) -> c_int {
    (api().settop)(l, 2);
    push_nearest(l, c"NearestHealth");
    1
}

/// nearest_ammo(config, me) -> where the host's nearest ammo is, or nil.
unsafe extern "C-unwind" fn nearest_ammo(l: L) -> c_int {
    (api().settop)(l, 2);
    push_nearest(l, c"NearestAmmo");
    1
}

/// fetch_health(config, me) -> config.health.action(me, where), or nil with no health near.
unsafe extern "C-unwind" fn fetch_health(l: L) -> c_int {
    push_fetch(l, c"health", c"NearestHealth");
    1
}

/// fetch_ammo(config, me) -> config.ammo.action(me, where), or nil with no ammo near.
unsafe extern "C-unwind" fn fetch_ammo(l: L) -> c_int {
    push_fetch(l, c"ammo", c"NearestAmmo");
    1
}

/// Runs `then` with the result of `function (config, me)` at the top of the stack, or none
/// where it failed (reported).
unsafe fn with_called<R>(
    this: *mut LuaAction,
    function: CFunction,
    then: impl FnOnce(L) -> R,
) -> Option<R> {
    engine::with_config(this, |l| {
        let api = api();
        let config = (api.gettop)(l);
        (api.pushcclosure)(l, function, 0);
        engine::call_with_config(l, this, config).then(|| then(l))
    })
}

/// Whether the config's `field` (`health`, `ammo`) is a table whose `when(me)` holds.
unsafe fn in_need(this: *mut LuaAction, field: &CStr) -> bool {
    engine::with_config(this, |l| {
        let api = api();
        (api.getfield)(l, -1, field.as_ptr());
        if (api.type_of)(l, -1) != TTABLE {
            return false;
        }
        (api.getfield)(l, -1, c"when".as_ptr());
        engine::call_with_me(l, this) && (api.toboolean)(l, -1) != 0
    })
}

/// Whether the host answers a place to `nearest` (`nearest_health`, `nearest_ammo`).
unsafe fn is_near(this: *mut LuaAction, nearest: CFunction) -> bool {
    with_called(this, nearest, |l| (api().toboolean)(l, -1) != 0).unwrap_or(false)
}

/// The action `fetch` (`fetch_health`, `fetch_ammo`) makes for this action's soldier.
unsafe fn fetched(this: *mut LuaAction, fetch: CFunction) -> Option<Made> {
    Made::new(with_called(this, fetch, |l| {
        engine::action_from_top(l, this)
    })?)
}

impl TacticalPort for TacticalLua {
    fn id(&mut self) -> u32 {
        // SAFETY: the port lives only within a hook, while the action is live.
        unsafe { engine::tail(self.this).id }
    }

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

    fn should_hurry(&mut self) -> Answer {
        // SAFETY: as `should_retreat`.
        engine::answer(unsafe { engine::intention_answer(self.me, SHOULD_HURRY) })
    }

    fn is_hurt(&mut self) -> bool {
        // SAFETY: as `never_retreats`.
        unsafe { in_need(self.this, c"health") }
    }

    fn health_near(&mut self) -> bool {
        // SAFETY: as `never_retreats`.
        unsafe { is_near(self.this, nearest_health) }
    }

    fn ammo_low(&mut self) -> bool {
        // SAFETY: as `never_retreats`.
        unsafe { in_need(self.this, c"ammo") }
    }

    fn ammo_near(&mut self) -> bool {
        // SAFETY: as `never_retreats`.
        unsafe { is_near(self.this, nearest_ammo) }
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

    /// engine.TacticalMonitor{ scenario, never_retreats, retreat, health, ammo, commands }:
    /// `scenario` the action it runs, `retreat` and each of `commands` a function of the
    /// soldier making what it suspends for; `health` and `ammo` each { when(me), action(me,
    /// where) }: `when` whether the soldier is hurt, or low on ammo, and `action` what it
    /// suspends for to fetch it from `where`, the place its mode's host answered
    /// (nextsoldier.host's NearestHealth, NearestAmmo). A config with neither seeks neither.
    unsafe fn make(this: *mut LuaAction, what: TacticalMake) -> Option<(Made, Reason)> {
        match what {
            TacticalMake::Scenario => action_at_field(this, c"scenario").map(|m| (m, Reason::NONE)),
            TacticalMake::Retreat => made_by_field(this, c"retreat").map(|m| (m, Reason::NONE)),
            TacticalMake::Health => fetched(this, fetch_health).map(|m| (m, Reason::NONE)),
            TacticalMake::Ammo => fetched(this, fetch_ammo).map(|m| (m, Reason::NONE)),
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
