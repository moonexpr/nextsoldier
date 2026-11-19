//! The lifting for every `Act` (`crate::behavior::act`): an act's events as hooks in a copy
//! of Action<CLuaNextBot>'s vtable, its `State` in the action's tail, its `Port` over its
//! Lua config and the engine, its `Make`s made into engine actions and its `Decision`s
//! written as the engine's results. An act holds none of this; what is particular to one is
//! its `Bind`: the fields its config must have, how its port reads, and how what it names
//! is made.

use crate::behavior::act::{Act, Answer, Decision, Event, Pack, Why};
use crate::behavior::main_nextlegs::{LegsMake, NextLegs};
use crate::behavior::monitor_nextsoldier_scenario::{ScenarioMake, ScenarioMonitor, ScenarioPort};
use crate::behavior::monitor_nextsoldier_tactical::{TacticalMake, TacticalMonitor, TacticalPort};
use crate::engine::{self, Kind};
use crate::layout::*;
use crate::outcome::{Made, Outcome, Reason};
use foundation::lua::{api, raise_where, string_at, L, TFUNCTION, TNUMBER, TTABLE};
use std::ffi::{c_char, c_int, c_void, CStr};
use std::ptr::null_mut;

/// The engine's kind for each act.
pub(crate) const TACTICAL: Kind = kind::<TacticalMonitor>();
pub(crate) const SCENARIO: Kind = kind::<ScenarioMonitor>();
pub(crate) const LEGS: Kind = kind::<NextLegs>();

/// Where a panic in a hook is reported from: the act's name and the event.
pub(crate) struct Sites {
    initial: &'static str,
    update: &'static str,
    command: &'static str,
}

macro_rules! sites {
    ($name:literal) => {
        Sites {
            initial: concat!($name, " initial_contained"),
            update: concat!($name, " update"),
            command: concat!($name, " on_command_string"),
        }
    };
}

/// What binding one act takes beyond the shared lifting.
pub(crate) trait Bind: Act {
    const SITES: Sites;
    /// The fields `engine.<NAME>{...}` refuses a config without: its name, its Lua type,
    /// and what the refusal says.
    const NEEDS: &'static [(&'static CStr, c_int, &'static str)];

    /// Runs `f` with the act's port over the action `this`, handed the actor at `me`.
    unsafe fn with_port<R>(
        this: *mut LuaAction,
        me: *mut u8,
        f: impl FnOnce(&mut Self::Port) -> R,
    ) -> R;

    /// What `what` names, made for this action's soldier, and the reason it comes with
    /// (`Why::Given`); none when it cannot be made.
    unsafe fn make(this: *mut LuaAction, what: Self::Make) -> Option<(Made, Reason)>;
}

const fn kind<B: Bind>() -> Kind {
    Kind {
        name: B::NAME,
        slots: slots::<B>,
        constructor: constructor::<B>,
    }
}

/// The slots of the primary vtable the act answers, by the events it lists.
fn slots<B: Bind>() -> Vec<(usize, usize)> {
    B::EVENTS
        .iter()
        .map(|event| match event {
            Event::InitialContained => (
                INITIAL_CONTAINED,
                initial_contained::<B> as *const () as usize,
            ),
            Event::Update => (UPDATE, update::<B> as *const () as usize),
            Event::CommandString => (
                ON_COMMAND_STRING,
                on_command_string::<B> as *const () as usize,
            ),
        })
        .collect()
}

/// engine.<NAME>{ ... } -> the config, marked as the act's, once it has what it needs.
unsafe extern "C-unwind" fn constructor<B: Bind>(l: L) -> c_int {
    let api = api();
    (api.settop)(l, 1);
    (api.checktype)(l, 1, TTABLE);
    for (field, kind, refusal) in B::NEEDS {
        (api.getfield)(l, 1, field.as_ptr());
        if (api.type_of)(l, -1) != *kind {
            raise_where(l, (*refusal).into());
        }
        (api.settop)(l, 1);
    }
    engine::mark_config(l, B::NAME);
    1
}

/// A decision as the engine's outcome: what it names made, else it continues.
unsafe fn outcome<B: Bind>(this: *mut LuaAction, decision: Decision<B::Make>) -> Outcome {
    let reason = |why: Why, given: Reason| match why {
        Why::Text(text) => Reason::of(text),
        Why::Given => given,
    };
    match decision {
        Decision::Continue => Outcome::Continue,
        Decision::ChangeTo(what, why) => B::make(this, what)
            .map_or(Outcome::Continue, |(made, given)| {
                Outcome::ChangeTo(made, reason(why, given))
            }),
        Decision::SuspendFor(what, why) => B::make(this, what)
            .map_or(Outcome::Continue, |(made, given)| {
                Outcome::SuspendFor(made, reason(why, given))
            }),
        Decision::Done(why) => Outcome::Done(reason(why, Reason::NONE)),
    }
}

unsafe fn state<B: Bind>(this: *mut LuaAction) -> B::State {
    B::State::unpack(engine::tail(this).state)
}

unsafe fn keep<B: Bind>(this: *mut LuaAction, state: B::State) {
    engine::tail(this).state = state.pack();
}

unsafe extern "win64" fn initial_contained<B: Bind>(
    this: *mut LuaAction,
    me: *mut c_void,
) -> *mut Action {
    engine::guarded(
        B::SITES.initial,
        || {
            let (state, what) = B::with_port(this, me.cast(), |port| B::initial(port));
            keep::<B>(this, state);
            what.and_then(|what| B::make(this, what))
                .map_or(null_mut(), |(made, _)| made.as_ptr())
        },
        null_mut,
    )
}

unsafe extern "win64" fn update<B: Bind>(
    this: *mut LuaAction,
    ret: *mut ActionResult,
    me: *mut u8,
    interval: f32,
) -> *mut ActionResult {
    engine::guarded(
        B::SITES.update,
        || {
            let was = state::<B>(this);
            let (now, decision) = B::with_port(this, me, |port| B::update(was, port, interval));
            keep::<B>(this, now);
            ret.write(outcome::<B>(this, decision).action_result());
            ret
        },
        || {
            ret.write(Outcome::Continue.action_result());
            ret
        },
    )
}

unsafe extern "win64" fn on_command_string<B: Bind>(
    this: *mut LuaAction,
    ret: *mut EventResult,
    me: *mut c_void,
    command: *const c_char,
) -> *mut EventResult {
    engine::guarded(
        B::SITES.command,
        || {
            let (state, command) = (state::<B>(this), CStr::from_ptr(command));
            let decision = B::with_port(this, me.cast(), |port| B::command(state, port, command));
            ret.write(outcome::<B>(this, decision).event_result(RESULT_TRY));
            ret
        },
        || {
            ret.write(Outcome::Continue.event_result(RESULT_TRY));
            ret
        },
    )
}

/// QueryResultType as an `Answer`; what the engine has no meaning for is no opinion.
fn answer(raw: i32) -> Answer {
    match raw {
        ANSWER_YES => Answer::Yes,
        ANSWER_NO => Answer::No,
        _ => Answer::Undefined,
    }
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
        answer(unsafe { engine::intention_answer(self.me, SHOULD_RETREAT) })
    }
}

impl Bind for TacticalMonitor {
    const SITES: Sites = sites!("TacticalMonitor");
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
                Some(engine::call_with_me(l, self.this, |_| 0) && (api.toboolean)(l, -1) != 0)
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
    const SITES: Sites = sites!("ScenarioMonitor");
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
                let reason = string_at(l, -1).map_or(Reason::NONE, engine::interned);
                Some((made, reason))
            }),
        }
    }
}

// NextLegs -----------------------------------------------------------------------------

impl Bind for NextLegs {
    const SITES: Sites = sites!("NextLegs");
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
