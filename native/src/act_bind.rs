//! The lifting for every `Act` (`crate::behavior::act`): the hooks an act lists installed in
//! copies of Action<CLuaNextBot>'s vtables (`act_layout`), its `State` in the action's tail,
//! its `Port` over its Lua config and the engine, its `Make`s made into engine actions and its
//! answers written as the engine's results. An act holds none of this; what is particular to
//! one is its `Bind`: the fields its config must have, how its port reads, and how what it
//! names is made.
//!
//! Every hook here is one of four shapes: an ActionResult (Action's own), an EventResult (an
//! event responder's), nothing (OnEnd) or a QueryResultType (a contextual query). Each runs
//! under `engine::guarded`, so a panic answers as the engine's own Action would, and an action
//! `engine.End` has ended answers so too, as a Lua one does.

use crate::act_layout::{self, Slot};
use crate::behavior::act::{
    Act, Answer, Decision, Hook, MoveFailure, Pack, Priority, Response, Why,
};
use crate::behavior::main_nextlegs::{LegsMake, NextLegs};
use crate::behavior::main_sandbox::{MainMake, MainPort, SandboxMainAction};
use crate::behavior::monitor_nextsoldier_scenario::{ScenarioMake, ScenarioMonitor, ScenarioPort};
use crate::behavior::monitor_nextsoldier_tactical::{TacticalMake, TacticalMonitor, TacticalPort};
use crate::behavior::monitor_sandbox_mission::{MissionMake, MissionMonitor, MissionPort};
use crate::behavior::sandbox_build::{Build, BuildMake, BuildPort, Defend, GoToSite};
use crate::behavior::sandbox_wander::{GoToHidingSpot, Hide, Movement, WanderMake, WanderPort};
use crate::engine::{self, binding, Kind};
use crate::layout::*;
use crate::outcome::{Made, Outcome, Reason};
use crate::types::{ActionRef, Entity, Vector};
use foundation::lua::{api, raise_where, string_at, L, TFUNCTION, TNUMBER, TTABLE};
use std::ffi::{c_char, c_int, c_void, CStr};
use std::fmt;
use std::ptr::null_mut;

/// The engine's kind for each act.
pub(crate) const TACTICAL: Kind = kind::<TacticalMonitor>();
pub(crate) const SCENARIO: Kind = kind::<ScenarioMonitor>();
pub(crate) const LEGS: Kind = kind::<NextLegs>();
pub(crate) const SANDBOX_MAIN: Kind = kind::<SandboxMainAction>();
pub(crate) const MISSION: Kind = kind::<MissionMonitor>();
pub(crate) const GO_TO_HIDING_SPOT: Kind = kind::<GoToHidingSpot>();
pub(crate) const HIDE: Kind = kind::<Hide>();
pub(crate) const GO_TO_SITE: Kind = kind::<GoToSite>();
pub(crate) const BUILD: Kind = kind::<Build>();
pub(crate) const DEFEND: Kind = kind::<Defend>();
#[cfg(feature = "probe")]
pub(crate) const PROBE: Kind = kind::<crate::behavior::probe::EventProbe>();

/// Where a panic in a hook is reported from: the act's name and the hook's; formatted only
/// when one is.
struct Site(&'static CStr, &'static str);

impl fmt::Display for Site {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.0.to_string_lossy(), self.1)
    }
}

/// What binding one act takes beyond the shared lifting.
pub(crate) trait Bind: Act {
    /// The fields `engine.<NAME>{...}` refuses a config without: its name, its Lua type,
    /// and what the refusal says.
    const NEEDS: &'static [(&'static CStr, c_int, &'static str)];

    /// Runs `f` with the act's port over the action `this`, whose actor is at `me`.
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

/// The slots the act answers, by the hooks it lists, and what answers each.
fn slots<B: Bind>() -> Vec<(Slot, usize)> {
    B::HOOKS
        .iter()
        .map(|hook| (act_layout::slot(*hook), hook_for::<B>(*hook)))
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

/// EventResultPriorityType's value for a priority.
fn priority(priority: Priority) -> i32 {
    match priority {
        Priority::Try => RESULT_TRY,
        Priority::Important => RESULT_IMPORTANT,
        Priority::Critical => RESULT_CRITICAL,
    }
}

/// QueryResultType as an `Answer`; what the engine has no meaning for is no opinion.
fn answer(raw: i32) -> Answer {
    match raw {
        ANSWER_YES => Answer::Yes,
        ANSWER_NO => Answer::No,
        _ => Answer::Undefined,
    }
}

/// An `Answer` as QueryResultType.
fn raw_answer(answer: Answer) -> i32 {
    match answer {
        Answer::Yes => ANSWER_YES,
        Answer::No => ANSWER_NO,
        Answer::Undefined => ANSWER_UNDEFINED,
    }
}

unsafe fn state<B: Bind>(this: *mut LuaAction) -> B::State {
    B::State::unpack(engine::tail(this).state)
}

unsafe fn keep<B: Bind>(this: *mut LuaAction, state: B::State) {
    engine::tail(this).state = state.pack();
}

/// Whether `engine.End` has ended it: it answers nothing more of its own.
unsafe fn ended(this: *mut LuaAction) -> bool {
    engine::tail(this).ended
}

// The four shapes ---------------------------------------------------------------------

/// An ActionResult hook: the act's decision over its state, written to `ret`.
unsafe fn act_result<B: Bind>(
    this: *mut LuaAction,
    ret: *mut ActionResult,
    me: *mut u8,
    hook: &'static str,
    f: impl FnOnce(B::State, &mut B::Port) -> (B::State, Decision<B::Make>),
) -> *mut ActionResult {
    let result = engine::guarded(
        Site(B::NAME, hook),
        || {
            if ended(this) {
                return Outcome::Continue.action_result();
            }
            let was = state::<B>(this);
            let (now, decision) = B::with_port(this, me, |port| f(was, port));
            keep::<B>(this, now);
            outcome::<B>(this, decision).action_result()
        },
        || Outcome::Continue.action_result(),
    );
    ret.write(result);
    ret
}

/// An EventResult hook: the act's response over its state, written to `ret`.
unsafe fn event_result<B: Bind>(
    this: *mut LuaAction,
    ret: *mut EventResult,
    me: *mut c_void,
    hook: &'static str,
    f: impl FnOnce(B::State, &mut B::Port) -> (B::State, Response<B::Make>),
) -> *mut EventResult {
    let result = engine::guarded(
        Site(B::NAME, hook),
        || {
            if ended(this) {
                return Outcome::Continue.event_result(RESULT_TRY);
            }
            let was = state::<B>(this);
            let (now, response) = B::with_port(this, me.cast(), |port| f(was, port));
            keep::<B>(this, now);
            outcome::<B>(this, response.decision).event_result(priority(response.priority))
        },
        || Outcome::Continue.event_result(RESULT_TRY),
    );
    ret.write(result);
    ret
}

/// The action an IContextualQuery's `this` (the action's query subobject) belongs to, and its
/// actor: a query is handed the INextBot, not the actor the act's port is built over.
unsafe fn queried(this: *mut u8) -> (*mut LuaAction, *mut u8) {
    let layout = &binding().action;
    let action = this.sub(layout.query);
    (action.cast(), *action.add(layout.actor).cast::<*mut u8>())
}

/// A QueryResultType hook: the act's answer over its state, which a query does not change.
unsafe fn query<B: Bind>(
    this: *mut u8,
    hook: &'static str,
    f: impl FnOnce(B::State, &mut B::Port) -> Answer,
) -> i32 {
    engine::guarded(
        Site(B::NAME, hook),
        || {
            let (action, me) = queried(this);
            if ended(action) {
                return ANSWER_UNDEFINED;
            }
            let state = state::<B>(action);
            raw_answer(B::with_port(action, me, |port| f(state, port)))
        },
        || ANSWER_UNDEFINED,
    )
}

// Action's own ------------------------------------------------------------------------

unsafe extern "win64" fn initial_contained<B: Bind>(
    this: *mut LuaAction,
    me: *mut c_void,
) -> *mut Action {
    engine::guarded(
        Site(B::NAME, "InitialContainedAction"),
        || {
            let (state, what) = B::with_port(this, me.cast(), |port| B::initial(port));
            keep::<B>(this, state);
            what.and_then(|what| B::make(this, what))
                .map_or(null_mut(), |(made, _)| made.as_ptr())
        },
        null_mut,
    )
}

unsafe extern "win64" fn on_start<B: Bind>(
    this: *mut LuaAction,
    ret: *mut ActionResult,
    me: *mut u8,
    prior: *mut Action,
) -> *mut ActionResult {
    let prior = ActionRef::from_raw(prior as usize);
    act_result::<B>(this, ret, me, "OnStart", |s, p| B::on_start(s, p, prior))
}

unsafe extern "win64" fn update<B: Bind>(
    this: *mut LuaAction,
    ret: *mut ActionResult,
    me: *mut u8,
    interval: f32,
) -> *mut ActionResult {
    act_result::<B>(this, ret, me, "Update", |s, p| B::update(s, p, interval))
}

unsafe extern "win64" fn on_suspend<B: Bind>(
    this: *mut LuaAction,
    ret: *mut ActionResult,
    me: *mut u8,
    interrupting: *mut Action,
) -> *mut ActionResult {
    let other = ActionRef::from_raw(interrupting as usize);
    act_result::<B>(this, ret, me, "OnSuspend", |s, p| {
        B::on_suspend(s, p, other)
    })
}

unsafe extern "win64" fn on_resume<B: Bind>(
    this: *mut LuaAction,
    ret: *mut ActionResult,
    me: *mut u8,
    interrupting: *mut Action,
) -> *mut ActionResult {
    let other = ActionRef::from_raw(interrupting as usize);
    act_result::<B>(this, ret, me, "OnResume", |s, p| B::on_resume(s, p, other))
}

/// OnEnd, once: `engine.End` runs it through this slot early and marks the action ended, so
/// the engine's own later call finds nothing to do.
unsafe extern "win64" fn on_end<B: Bind>(this: *mut LuaAction, me: *mut u8, next: *mut Action) {
    if ended(this) {
        return;
    }
    let next = ActionRef::from_raw(next as usize);
    engine::guarded(
        Site(B::NAME, "OnEnd"),
        || B::with_port(this, me, |port| B::on_end(state::<B>(this), port, next)),
        || (),
    )
}

// INextBotEventResponder's ------------------------------------------------------------

/// Each event responder's hook: its name, the act's method, what the engine passes after
/// `me`, and what the act is told of it.
macro_rules! responders {
    ($( $hook:ident $name:literal ( $($raw:ident : $rty:ty),* ) => [ $($arg:expr),* ]; )*) => {$(
        // an argument the act is not told (a Path, a CTakeDamageInfo, a nav area) is unused
        #[allow(unused_variables)]
        unsafe extern "win64" fn $hook<B: Bind>(
            this: *mut LuaAction,
            ret: *mut EventResult,
            me: *mut c_void,
            $($raw: $rty),*
        ) -> *mut EventResult {
            event_result::<B>(this, ret, me, $name, |s, p| B::$hook(s, p, $($arg),*))
        }
    )*};
}

responders! {
    on_leave_ground "OnLeaveGround" (ground: usize) => [Entity::from_raw(ground)];
    on_land_on_ground "OnLandOnGround" (ground: usize) => [Entity::from_raw(ground)];
    on_contact "OnContact" (other: usize, trace: usize) => [Entity::from_raw(other)];
    on_move_to_success "OnMoveToSuccess" (path: usize) => [];
    on_move_to_failure "OnMoveToFailure" (path: usize, reason: i32) => [MoveFailure::of(reason)];
    on_stuck "OnStuck" () => [];
    on_un_stuck "OnUnStuck" () => [];
    on_ignite "OnIgnite" () => [];
    on_injured "OnInjured" (info: usize) => [];
    on_killed "OnKilled" (info: usize) => [];
    on_other_killed "OnOtherKilled" (victim: usize, info: usize) => [Entity::from_raw(victim)];
    on_sight "OnSight" (subject: usize) => [Entity::from_raw(subject)];
    on_lost_sight "OnLostSight" (subject: usize) => [Entity::from_raw(subject)];
    on_sound "OnSound" (source: usize, at: *const [f32; 3], keys: usize)
        => [Entity::from_raw(source), Vector(*at)];
    on_weapon_fired "OnWeaponFired" (shooter: usize, weapon: usize)
        => [Entity::from_raw(shooter), Entity::from_raw(weapon)];
    on_nav_area_changed "OnNavAreaChanged" (new_area: usize, old_area: usize) => [];
    on_pick_up "OnPickUp" (item: usize, giver: usize)
        => [Entity::from_raw(item), Entity::from_raw(giver)];
    on_drop "OnDrop" (item: usize) => [Entity::from_raw(item)];
}

/// A command sent to the bot. What `engine.Event` sends this way (a Lua event, its arguments
/// on Lua's stack) is no command: an act is not told of it.
unsafe extern "win64" fn on_command_string<B: Bind>(
    this: *mut LuaAction,
    ret: *mut EventResult,
    me: *mut c_void,
    command: *const c_char,
) -> *mut EventResult {
    let command = CStr::from_ptr(command);
    if engine::is_event_mark(command) {
        ret.write(Outcome::Continue.event_result(RESULT_TRY));
        return ret;
    }
    event_result::<B>(this, ret, me, "OnCommandString", |s, p| {
        B::on_command_string(s, p, command)
    })
}

// IContextualQuery's ------------------------------------------------------------------

unsafe extern "win64" fn should_hurry<B: Bind>(this: *mut u8, _me: *const c_void) -> i32 {
    query::<B>(this, "ShouldHurry", B::should_hurry)
}

unsafe extern "win64" fn should_retreat<B: Bind>(this: *mut u8, _me: *const c_void) -> i32 {
    query::<B>(this, "ShouldRetreat", B::should_retreat)
}

/// The hook answering `hook` for the act.
fn hook_for<B: Bind>(hook: Hook) -> usize {
    match hook {
        Hook::InitialContained => initial_contained::<B> as *const () as usize,
        Hook::OnStart => on_start::<B> as *const () as usize,
        Hook::Update => update::<B> as *const () as usize,
        Hook::OnEnd => on_end::<B> as *const () as usize,
        Hook::OnSuspend => on_suspend::<B> as *const () as usize,
        Hook::OnResume => on_resume::<B> as *const () as usize,
        Hook::OnLeaveGround => on_leave_ground::<B> as *const () as usize,
        Hook::OnLandOnGround => on_land_on_ground::<B> as *const () as usize,
        Hook::OnContact => on_contact::<B> as *const () as usize,
        Hook::OnMoveToSuccess => on_move_to_success::<B> as *const () as usize,
        Hook::OnMoveToFailure => on_move_to_failure::<B> as *const () as usize,
        Hook::OnStuck => on_stuck::<B> as *const () as usize,
        Hook::OnUnStuck => on_un_stuck::<B> as *const () as usize,
        Hook::OnIgnite => on_ignite::<B> as *const () as usize,
        Hook::OnInjured => on_injured::<B> as *const () as usize,
        Hook::OnKilled => on_killed::<B> as *const () as usize,
        Hook::OnOtherKilled => on_other_killed::<B> as *const () as usize,
        Hook::OnSight => on_sight::<B> as *const () as usize,
        Hook::OnLostSight => on_lost_sight::<B> as *const () as usize,
        Hook::OnSound => on_sound::<B> as *const () as usize,
        Hook::OnWeaponFired => on_weapon_fired::<B> as *const () as usize,
        Hook::OnNavAreaChanged => on_nav_area_changed::<B> as *const () as usize,
        Hook::OnPickUp => on_pick_up::<B> as *const () as usize,
        Hook::OnDrop => on_drop::<B> as *const () as usize,
        Hook::OnCommandString => on_command_string::<B> as *const () as usize,
        Hook::ShouldHurry => should_hurry::<B> as *const () as usize,
        Hook::ShouldRetreat => should_retreat::<B> as *const () as usize,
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

// The soldier's own methods, for the ports that read the bot ------------------------------

/// A port over the soldier an action runs for: each read a method of it, `me:Method(...)`,
/// called protected; a method missing or failing answers as `read` finds nothing.
struct SoldierLua {
    this: *mut LuaAction,
}

impl SoldierLua {
    /// `me:method(args)`, then `read` of its result; the stack as it was after.
    fn ask<R>(
        &self,
        method: &CStr,
        args: impl FnOnce(L) -> c_int,
        read: impl FnOnce(L) -> R,
    ) -> Option<R> {
        // SAFETY: the port lives only within a hook, while the action is live, on Lua's thread.
        unsafe {
            let l = binding().lua;
            let top = (api().gettop)(l);
            let answer = engine::call_me_method(l, self.this, method, args).then(|| read(l));
            (api().settop)(l, top);
            answer
        }
    }

    /// `me:method(args)`, its result unread.
    fn tell(&self, method: &CStr, args: impl FnOnce(L) -> c_int) {
        self.ask(method, args, |_| ());
    }

    fn number(&self, method: &CStr, args: impl FnOnce(L) -> c_int) -> Option<f64> {
        self.ask(method, args, |l| {
            // SAFETY: as `ask`, its result at the top.
            unsafe { ((api().type_of)(l, -1) == TNUMBER).then(|| (api().tonumber)(l, -1)) }
        })
        .flatten()
    }

    fn truth(&self, method: &CStr, args: impl FnOnce(L) -> c_int) -> bool {
        self.ask(method, args, |l| {
            // SAFETY: as `ask`.
            unsafe { (api().toboolean)(l, -1) != 0 }
        })
        .unwrap_or(false)
    }

    /// `me[table][field]`, a number: a profile's value.
    fn profile(&self, table: &CStr, field: &CStr) -> Option<f64> {
        // SAFETY: as `ask`.
        unsafe {
            let l = binding().lua;
            let api = api();
            let top = (api.gettop)(l);
            engine::push_soldier(l, self.this);
            (api.getfield)(l, -1, table.as_ptr());
            let value = if (api.type_of)(l, -1) == TTABLE {
                (api.getfield)(l, -1, field.as_ptr());
                ((api.type_of)(l, -1) == TNUMBER).then(|| (api.tonumber)(l, -1))
            } else {
                None
            };
            (api.settop)(l, top);
            value
        }
    }
}

/// Pushes a whole number: a Lua-side spot is its Rust place plus one.
fn push_number(l: L, n: f64) -> c_int {
    // SAFETY: on Lua's thread, within a port's call.
    unsafe { (api().pushnumber)(l, n) };
    1
}

// SandboxMainAction ---------------------------------------------------------------------

impl MainPort for SoldierLua {
    fn alive(&mut self) -> bool {
        self.truth(c"IsAlive", |_| 0)
    }
    fn desired_speed(&mut self) -> f32 {
        self.number(c"CalcDesiredSpeed", |_| 0).unwrap_or(0.0) as f32
    }
    fn walk_speed(&mut self) -> f32 {
        self.profile(c"LocomotionDefaults", c"WalkSpeed")
            .unwrap_or(0.0) as f32
    }
    fn exhausted(&mut self) -> bool {
        self.truth(c"IsExhausted", |_| 0)
    }
    fn spend_sprint(&mut self, seconds: f32) {
        self.tell(c"SpendBattery", |l| {
            // SAFETY: on Lua's thread, within the call.
            unsafe { (api().pushlstring)(l, c"SprintCost".as_ptr(), 10) };
            1 + push_number(l, seconds as f64)
        });
    }
    fn set_pace(&mut self, speed: f32) {
        self.tell(c"SetPace", |l| push_number(l, speed as f64));
    }
}

impl Bind for SandboxMainAction {
    const NEEDS: &'static [(&'static CStr, c_int, &'static str)] = &[(
        c"tactical",
        TTABLE,
        "SandboxMainAction needs the tactical monitor it runs",
    )];

    unsafe fn with_port<R>(
        this: *mut LuaAction,
        _me: *mut u8,
        f: impl FnOnce(&mut Self::Port) -> R,
    ) -> R {
        f(&mut SoldierLua { this })
    }

    /// engine.SandboxMainAction{ tactical }: `tactical` the action it runs (a TacticalMonitor's
    /// config, its scenario a MissionMonitor's).
    unsafe fn make(this: *mut LuaAction, what: MainMake) -> Option<(Made, Reason)> {
        match what {
            MainMake::Tactical => action_at_field(this, c"tactical").map(|m| (m, Reason::NONE)),
        }
    }
}

// MissionMonitor -------------------------------------------------------------------------

struct MissionLua {
    this: *mut LuaAction,
}

impl MissionPort for MissionLua {
    fn choose(&mut self) -> Option<u32> {
        // SAFETY: the port lives only within a hook, while the action is live.
        unsafe {
            engine::with_config(self.this, |l| {
                let api = api();
                (api.getfield)(l, -1, c"choose".as_ptr());
                let called = engine::call_with_me(l, self.this, |_| 0);
                (called && (api.type_of)(l, -1) == TNUMBER).then(|| (api.tonumber)(l, -1) as u32)
            })
        }
    }
}

impl Bind for MissionMonitor {
    const NEEDS: &'static [(&'static CStr, c_int, &'static str)] = &[
        (
            c"choose",
            TFUNCTION,
            "MissionMonitor needs choose(me), the place of the mission it is on",
        ),
        (
            c"missions",
            TTABLE,
            "MissionMonitor needs missions, place -> what makes a mission's first action",
        ),
    ];

    unsafe fn with_port<R>(
        this: *mut LuaAction,
        _me: *mut u8,
        f: impl FnOnce(&mut Self::Port) -> R,
    ) -> R {
        f(&mut MissionLua { this })
    }

    /// engine.MissionMonitor{ choose, missions }: `choose(me)` the place (a whole number) of the
    /// mission it is on, or nil for none; `missions[place](me)` makes that mission's first action.
    unsafe fn make(this: *mut LuaAction, what: MissionMake) -> Option<(Made, Reason)> {
        match what {
            MissionMake::Mission(place) => Made::new(engine::with_config(this, |l| {
                let api = api();
                (api.getfield)(l, -1, c"missions".as_ptr());
                if (api.type_of)(l, -1) != TTABLE {
                    return null_mut();
                }
                (api.rawgeti)(l, -1, place as c_int);
                engine::made_by(l, this)
            }))
            .map(|made| (made, Reason::NONE)),
            MissionMake::Again => Made::new(engine::same_again(this)).map(|m| (m, Reason::NONE)),
        }
    }
}

// The wander mission ------------------------------------------------------------------

impl WanderPort for SoldierLua {
    fn spot_count(&mut self) -> u32 {
        self.number(c"HidingSpotCount", |_| 0).unwrap_or(0.0) as u32
    }
    fn last_spot(&mut self) -> Option<u32> {
        let spot = self.number(c"LastSpot", |_| 0)?;
        (spot >= 1.0).then(|| spot as u32 - 1)
    }
    fn set_last_spot(&mut self, spot: u32) {
        self.tell(c"SetLastSpot", |l| push_number(l, spot as f64 + 1.0));
    }
    fn avoided(&mut self, spot: u32) -> bool {
        self.truth(c"Avoided", |l| push_number(l, spot as f64 + 1.0))
    }
    fn avoid(&mut self, spot: u32) {
        self.tell(c"Avoid", |l| push_number(l, spot as f64 + 1.0));
    }
    fn forget_avoided(&mut self) {
        self.tell(c"ForgetAvoided", |_| 0);
    }
    fn random(&mut self, low: u32, high: u32) -> u32 {
        let drawn = self.number(c"Random", |l| {
            push_number(l, low as f64) + push_number(l, high as f64)
        });
        (drawn.unwrap_or(low as f64) as u32).clamp(low, high)
    }
    fn move_to_spot(&mut self, spot: u32) -> bool {
        self.truth(c"MoveToSpot", |l| push_number(l, spot as f64 + 1.0))
    }
    fn movement(&mut self) -> Movement {
        self.walk()
    }
    fn stop(&mut self) {
        self.tell(c"StopMoving", |_| 0);
    }
    fn crouch(&mut self, on: bool) {
        self.tell(c"Crouch", |l| {
            // SAFETY: on Lua's thread, within the call.
            unsafe { (api().pushboolean)(l, on as c_int) };
            1
        });
    }
    fn hide_range(&mut self) -> (u32, u32) {
        let least = self.profile(c"SandboxDefaults", c"HideMin").unwrap_or(0.0) as u32;
        let most = self
            .profile(c"SandboxDefaults", c"HideMax")
            .unwrap_or(least as f64) as u32;
        (least, most)
    }
}

/// What a wander act names, made from its config: `hide(me)` its hiding, `go(me)` its going on.
unsafe fn make_wander(this: *mut LuaAction, what: WanderMake) -> Option<(Made, Reason)> {
    let field = match what {
        WanderMake::Hide => c"hide",
        WanderMake::GoTo => c"go",
    };
    made_by_field(this, field).map(|m| (m, Reason::NONE))
}

impl Bind for GoToHidingSpot {
    const NEEDS: &'static [(&'static CStr, c_int, &'static str)] = &[(
        c"hide",
        TFUNCTION,
        "SandboxGoToHidingSpot needs hide(me), what it does at the spot",
    )];

    unsafe fn with_port<R>(
        this: *mut LuaAction,
        _me: *mut u8,
        f: impl FnOnce(&mut Self::Port) -> R,
    ) -> R {
        f(&mut SoldierLua { this })
    }

    /// engine.SandboxGoToHidingSpot{ hide }: `hide(me)` makes its hiding, once there.
    unsafe fn make(this: *mut LuaAction, what: WanderMake) -> Option<(Made, Reason)> {
        make_wander(this, what)
    }
}

impl Bind for Hide {
    const NEEDS: &'static [(&'static CStr, c_int, &'static str)] = &[(
        c"go",
        TFUNCTION,
        "SandboxHide needs go(me), where it goes once its time is up",
    )];

    unsafe fn with_port<R>(
        this: *mut LuaAction,
        _me: *mut u8,
        f: impl FnOnce(&mut Self::Port) -> R,
    ) -> R {
        f(&mut SoldierLua { this })
    }

    /// engine.SandboxHide{ go }: `go(me)` makes its going on, once its time is up.
    unsafe fn make(this: *mut LuaAction, what: WanderMake) -> Option<(Made, Reason)> {
        make_wander(this, what)
    }
}

// The build mission ---------------------------------------------------------------------

impl SoldierLua {
    /// How its walk goes, as its locomotion says (`Movement()`).
    fn walk(&self) -> Movement {
        let said = self.ask(
            c"Movement",
            |_| 0,
            |l| {
                // SAFETY: as `ask`, its result at the top.
                unsafe { string_at(l, -1).map(<[u8]>::to_vec) }
            },
        );
        match said.flatten().as_deref() {
            Some(b"moving") => Movement::Moving,
            Some(b"arrived") => Movement::Arrived,
            Some(b"stalled") => Movement::Stalled,
            _ => Movement::Idle,
        }
    }
}

impl BuildPort for SoldierLua {
    fn claim_site(&mut self) -> bool {
        self.truth(c"ClaimSite", |_| 0)
    }
    fn forget_site(&mut self) {
        self.tell(c"ForgetSite", |_| 0);
    }
    fn movement(&mut self) -> Movement {
        self.walk()
    }
    fn stop(&mut self) {
        self.tell(c"StopMoving", |_| 0);
    }
    fn crouch(&mut self, on: bool) {
        self.tell(c"Crouch", |l| {
            // SAFETY: on Lua's thread, within the call.
            unsafe { (api().pushboolean)(l, on as c_int) };
            1
        });
    }
    fn block_count(&mut self) -> u32 {
        self.number(c"BlockCount", |_| 0).unwrap_or(0.0) as u32
    }
    fn block_standing(&mut self, block: u32) -> bool {
        self.truth(c"BlockStanding", |l| push_number(l, block as f64 + 1.0))
    }
    fn place_block(&mut self, block: u32) -> bool {
        self.truth(c"PlaceBlock", |l| push_number(l, block as f64 + 1.0))
    }
    fn build_interval(&mut self) -> f32 {
        self.profile(c"SandboxDefaults", c"BuildInterval")
            .unwrap_or(1.0) as f32
    }
    fn hold(&mut self) {
        self.tell(c"HoldBase", |_| 0);
    }
}

/// What a build act names, made from its config's `go(me)`, `build(me)` or `defend(me)`.
unsafe fn make_build(this: *mut LuaAction, what: BuildMake) -> Option<(Made, Reason)> {
    let field = match what {
        BuildMake::GoTo => c"go",
        BuildMake::Build => c"build",
        BuildMake::Defend => c"defend",
    };
    made_by_field(this, field).map(|m| (m, Reason::NONE))
}

impl Bind for GoToSite {
    const NEEDS: &'static [(&'static CStr, c_int, &'static str)] = &[(
        c"build",
        TFUNCTION,
        "SandboxGoToSite needs build(me), what it does at the site",
    )];

    unsafe fn with_port<R>(
        this: *mut LuaAction,
        _me: *mut u8,
        f: impl FnOnce(&mut Self::Port) -> R,
    ) -> R {
        f(&mut SoldierLua { this })
    }

    /// engine.SandboxGoToSite{ build }: `build(me)` makes its building, once there.
    unsafe fn make(this: *mut LuaAction, what: BuildMake) -> Option<(Made, Reason)> {
        make_build(this, what)
    }
}

impl Bind for Build {
    const NEEDS: &'static [(&'static CStr, c_int, &'static str)] = &[
        (
            c"go",
            TFUNCTION,
            "SandboxBuild needs go(me), where it goes with no base",
        ),
        (
            c"defend",
            TFUNCTION,
            "SandboxBuild needs defend(me), what it does once its base is built",
        ),
    ];

    unsafe fn with_port<R>(
        this: *mut LuaAction,
        _me: *mut u8,
        f: impl FnOnce(&mut Self::Port) -> R,
    ) -> R {
        f(&mut SoldierLua { this })
    }

    /// engine.SandboxBuild{ go, defend }: `defend(me)` once built, `go(me)` with no base.
    unsafe fn make(this: *mut LuaAction, what: BuildMake) -> Option<(Made, Reason)> {
        make_build(this, what)
    }
}

impl Bind for Defend {
    const NEEDS: &'static [(&'static CStr, c_int, &'static str)] = &[
        (
            c"go",
            TFUNCTION,
            "SandboxDefend needs go(me), where it goes with no base",
        ),
        (
            c"build",
            TFUNCTION,
            "SandboxDefend needs build(me), its repairs",
        ),
    ];

    unsafe fn with_port<R>(
        this: *mut LuaAction,
        _me: *mut u8,
        f: impl FnOnce(&mut Self::Port) -> R,
    ) -> R {
        f(&mut SoldierLua { this })
    }

    /// engine.SandboxDefend{ go, build }: `build(me)` for repairs, `go(me)` with no base.
    unsafe fn make(this: *mut LuaAction, what: BuildMake) -> Option<(Made, Reason)> {
        make_build(this, what)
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
