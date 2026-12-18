//! The lifting for every `Act` (`crate::nb_intention::act`), built into whichever binary defines the act: the
//! hooks an act lists answered in the engine's vtables (`register`), its `State` in the
//! action's tail, its `Port` over its Lua config and the engine, its `Make`s made into engine
//! actions and its answers written as the engine's results. An act holds none of this; what is
//! particular to one is its `Bind`: the fields its config must have, how its port reads, and
//! how what it names is made.
//!
//! Everything it asks of the engine goes through the engine's interface (`crate::engine::interface`),
//! which each binary finds once as it opens (`open`): the engine's own kinds and another
//! binary's are lifted alike.
//!
//! Every hook here is one of four shapes: an ActionResult (Action's own), an EventResult (an
//! event responder's), nothing (OnEnd) or a QueryResultType (a contextual query). Each runs
//! under `guarded`, so a panic answers as the engine's own Action would, and an action
//! `engine.End` has ended answers so too, as a Lua one does.

use crate::engine::interface::{self, Engine, Kind, SlotAnswer, NATIVE_KIND, REGISTERED};
use crate::memory::action::{Action, LuaAction, Tail, ANSWER_NO, ANSWER_UNDEFINED, ANSWER_YES};
use crate::memory::action_layout::{self, Slot};
use crate::nb_intention::act::{Act, Answer, Hook};
use crate::nb_intention::outcome::{Made, Reason};
use foundation::lua::{api, raise_where, L, TTABLE};
use std::any::Any;
use std::ffi::{c_int, CStr};
use std::fmt;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr::null;

/// The engine's interface, once this binary has found it (`open`).
static mut ENGINE: *const Engine = null();

/// Finds the engine's interface in the registry and keeps it for this binary's hooks; or why
/// it cannot be used.
///
/// # Safety
/// `l` is a live state, after `foundation::lua::open`.
pub unsafe fn open(l: L) -> Result<&'static Engine, String> {
    let api = api();
    (api.getfield)(l, interface::REGISTRY, interface::KEY.as_ptr());
    // the block holds the interface's address (`interface::KEY`); none when the key is absent
    let block = (api.touserdata)(l, -1).cast::<*const Engine>();
    let found = if block.is_null() { null() } else { *block };
    (api.settop)(l, -2);
    interface::check(found.as_ref())?;
    adopt(found);
    Ok(&*found)
}

/// Keeps `engine` as the interface this binary's hooks reach the engine by: the engine's own
/// binary hands its own, another finds it (`open`).
///
/// # Safety
/// `engine` is null, or an interface live until this binary closes.
pub unsafe fn adopt(engine: *const Engine) {
    *std::ptr::addr_of_mut!(ENGINE) = engine;
}

/// The engine's interface, if this binary has found it (`open`) or been handed it (`adopt`).
///
/// # Safety
/// Lua's one thread.
pub unsafe fn found() -> Option<&'static Engine> {
    (*std::ptr::addr_of!(ENGINE)).as_ref()
}

/// The engine's interface.
///
/// # Safety
/// Only within a hook or a call the engine makes, after `open` or `adopt`.
pub unsafe fn engine() -> &'static Engine {
    (*std::ptr::addr_of!(ENGINE))
        .as_ref()
        .expect("a hook runs only once its binary found the engine")
}

/// What binding one act takes beyond the shared lifting.
pub trait Bind: Act {
    /// The fields `engine.<NAME>{...}` refuses a config without: its name, its Lua type,
    /// and what the refusal says.
    const NEEDS: &'static [(&'static CStr, c_int, &'static str)];

    /// Runs `f` with the act's port over the action `this`, whose actor is at `me`.
    ///
    /// # Safety
    /// Within a hook, while the action is live.
    unsafe fn with_port<R>(
        this: *mut LuaAction,
        me: *mut u8,
        f: impl FnOnce(&mut Self::Port) -> R,
    ) -> R;

    /// What `what` names, made for this action's actor, and the reason it comes with
    /// (`Why::Given`); none when it cannot be made.
    ///
    /// # Safety
    /// Within a hook, while the action is live.
    unsafe fn make(this: *mut LuaAction, what: Self::Make) -> Option<(Made, Reason)>;
}

/// The slots `B` answers, by the hooks it lists, and what answers each.
pub fn slots<B: Bind>() -> Vec<SlotAnswer> {
    B::HOOKS
        .iter()
        .map(|hook| {
            let (query, at) = match action_layout::slot(*hook) {
                Slot::Primary(at) => (false, at),
                Slot::Query(at) => (true, at),
            };
            SlotAnswer {
                query,
                at,
                answer: hooks::answer::<B>(*hook),
            }
        })
        .collect()
}

/// Registers `B` with the engine and sets its constructor, `engine.<NAME>{...}`, in the table
/// at `table`; or why the engine refused it.
///
/// # Safety
/// `l` is the engine's state, after `open` or `adopt`; `table` an absolute index.
pub unsafe fn register<B: Bind>(l: L, table: c_int) -> Result<(), String> {
    let slots = slots::<B>();
    let kind = Kind {
        name: B::NAME.as_ptr(),
        slots: slots.as_ptr(),
        slot_count: slots.len(),
    };
    match (engine().register_kind)(&kind) {
        REGISTERED => {
            (api().pushcclosure)(l, constructor::<B>, 0);
            (api().setfield)(l, table, B::NAME.as_ptr());
            Ok(())
        }
        refused => Err(format!(
            "the engine refused {} ({refused})",
            B::NAME.to_string_lossy()
        )),
    }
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
    mark_config(l, B::NAME);
    1
}

/// Marks the table at 1 as a config of `kind`.
unsafe fn mark_config(l: L, kind: &CStr) {
    let api = api();
    (api.pushlstring)(l, kind.as_ptr(), kind.to_bytes().len());
    (api.setfield)(l, 1, c"name".as_ptr());
    (api.pushlstring)(l, kind.as_ptr(), kind.to_bytes().len());
    (api.setfield)(l, 1, NATIVE_KIND.as_ptr());
}

// What a native action has of the engine ----------------------------------------------

/// What the engine keeps on an action of ours, after its own fields.
///
/// # Safety
/// `action` is an action of ours, live.
pub unsafe fn tail<'a>(action: *mut LuaAction) -> &'a mut Tail {
    &mut *action.cast::<u8>().add(engine().action.tail).cast::<Tail>()
}

/// Runs `f` with the action's config table at the top of the stack, then puts the stack back.
///
/// # Safety
/// Within a hook, while the action is live.
pub unsafe fn with_config<R>(this: *mut LuaAction, f: impl FnOnce(L) -> R) -> R {
    let engine = engine();
    let l = engine.lua;
    let top = (api().gettop)(l);
    (engine.push_config)(l, this);
    let result = f(l);
    (api().settop)(l, top);
    result
}

/// A new action of the table at the top of the stack, for this action's actor; nil or any
/// other value makes none.
///
/// # Safety
/// Within a hook, while the action is live.
pub unsafe fn action_from_top(l: L, this: *mut LuaAction) -> *mut Action {
    (engine().action_from_top)(l, this)
}

/// Calls the function at the top of the stack with this action's actor, protected; its
/// result is left on the stack, or false (a failure is reported).
///
/// # Safety
/// Within a hook, while the action is live.
pub unsafe fn call_with_me(l: L, this: *mut LuaAction) -> bool {
    (engine().call_with_me)(l, this)
}

/// As `call_with_me`, with the config at `config` first: a native C function's arguments.
///
/// # Safety
/// Within a hook, while the action is live.
pub unsafe fn call_with_config(l: L, this: *mut LuaAction, config: c_int) -> bool {
    (engine().call_with_config)(l, this, config)
}

/// The action the function at the top of the stack makes for this action's actor.
///
/// # Safety
/// Within a hook, while the action is live.
pub unsafe fn made_by(l: L, this: *mut LuaAction) -> *mut Action {
    if call_with_me(l, this) {
        action_from_top(l, this)
    } else {
        std::ptr::null_mut()
    }
}

/// A new action of the kind and config this one has: a monitor starting over.
///
/// # Safety
/// Within a hook, while the action is live.
pub unsafe fn same_again(this: *mut LuaAction) -> *mut Action {
    with_config(this, |l| action_from_top(l, this))
}

/// The intention's answer to the query at `slot` (IContextualQuery's) for the actor at `me`.
///
/// # Safety
/// `me` is the actor the engine handed a hook.
pub unsafe fn intention_answer(me: *mut u8, slot: usize) -> i32 {
    (engine().intention_answer)(me, slot)
}

/// A reason the engine keeps for good, which it holds by pointer.
///
/// # Safety
/// After `open` or `adopt`.
pub unsafe fn interned(bytes: &[u8]) -> Reason {
    Reason::from_raw((engine().intern)(bytes.as_ptr(), bytes.len()))
}

/// QueryResultType as an `Answer`; what the engine has no meaning for is no opinion.
pub fn answer(raw: i32) -> Answer {
    match raw {
        ANSWER_YES => Answer::Yes,
        ANSWER_NO => Answer::No,
        _ => Answer::Undefined,
    }
}

/// An `Answer` as QueryResultType.
pub fn raw_answer(answer: Answer) -> i32 {
    match answer {
        Answer::Yes => ANSWER_YES,
        Answer::No => ANSWER_NO,
        Answer::Undefined => ANSWER_UNDEFINED,
    }
}

/// A panic's message, as the standard hook would print it.
fn message(payload: &(dyn Any + Send)) -> String {
    if let Some(text) = payload.downcast_ref::<&str>() {
        (*text).to_owned()
    } else if let Some(text) = payload.downcast_ref::<String>() {
        text.clone()
    } else {
        "a panic with no message".to_owned()
    }
}

/// Runs a hook's body under `catch_unwind`, putting Lua's stack back as it was on a panic: a
/// panic must not unwind into the engine's frames (that aborts srcds). One caught is kept by
/// the engine (`engine.DrainPanicPool()`, with `site`, formatted only then) and `fallback` answers.
///
/// # Safety
/// After `open` or `adopt`.
pub unsafe fn guarded<R>(
    site: impl fmt::Display,
    body: impl FnOnce() -> R,
    fallback: impl FnOnce() -> R,
) -> R {
    let engine = engine();
    let top = (api().gettop)(engine.lua);
    match catch_unwind(AssertUnwindSafe(body)) {
        Ok(value) => value,
        Err(payload) => {
            let line = format!("{site}: {}", message(payload.as_ref()));
            (engine.keep_panic)(line.as_ptr(), line.len());
            (api().settop)(engine.lua, top);
            fallback()
        }
    }
}

/// The hooks themselves: functions the engine calls through a vtable, so only the win64
/// binding has them; other builds take `answer` as no function.
#[cfg(engine_bound)]
mod hooks {
    use super::*;
    use crate::memory::action::{
        ActionResult, EventResult, RESULT_CRITICAL, RESULT_IMPORTANT, RESULT_TRY,
    };
    use crate::nb_intention::act::{Decision, MoveFailure, Pack, Priority, Response, Why};
    use crate::nb_intention::outcome::Outcome;
    use crate::utils::types::{ActionRef, Entity, Vector};
    use std::ffi::{c_char, c_void};
    use std::ptr::null_mut;

    /// Where a panic in a hook is reported from: the act's name and the hook's.
    struct Site(&'static CStr, &'static str);

    impl fmt::Display for Site {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "{} {}", self.0.to_string_lossy(), self.1)
        }
    }

    unsafe fn state<B: Bind>(this: *mut LuaAction) -> B::State {
        B::State::unpack(tail(this).state)
    }

    unsafe fn keep<B: Bind>(this: *mut LuaAction, state: B::State) {
        tail(this).state = state.pack();
    }

    /// Whether `engine.End` has ended it: it answers nothing more of its own.
    unsafe fn ended(this: *mut LuaAction) -> bool {
        tail(this).ended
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

    // The four shapes -----------------------------------------------------------------

    /// An ActionResult hook: the act's decision over its state, written to `ret`.
    unsafe fn act_result<B: Bind>(
        this: *mut LuaAction,
        ret: *mut ActionResult,
        me: *mut u8,
        hook: &'static str,
        f: impl FnOnce(B::State, &mut B::Port) -> (B::State, Decision<B::Make>),
    ) -> *mut ActionResult {
        let result = guarded(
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
        let result = guarded(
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

    /// The action an IContextualQuery's `this` (the action's query subobject) belongs to, and
    /// its actor: a query is handed the INextBot, not the actor the act's port is built over.
    unsafe fn queried(this: *mut u8) -> (*mut LuaAction, *mut u8) {
        let fields = engine().action;
        let action = this.sub(fields.query);
        (action.cast(), *action.add(fields.actor).cast::<*mut u8>())
    }

    /// A QueryResultType hook: the act's answer over its state, which a query does not change.
    unsafe fn query<B: Bind>(
        this: *mut u8,
        hook: &'static str,
        f: impl FnOnce(B::State, &mut B::Port) -> Answer,
    ) -> i32 {
        guarded(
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

    // Action's own --------------------------------------------------------------------

    unsafe extern "C" fn initial_contained<B: Bind>(
        this: *mut LuaAction,
        me: *mut c_void,
    ) -> *mut Action {
        guarded(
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

    crate::sret! {
        unsafe fn on_start<B: Bind>(
            this: *mut LuaAction,
            ret: *mut ActionResult,
            me: *mut u8,
            prior: *mut Action,
        ) -> *mut ActionResult {
            let prior = ActionRef::from_raw(prior as usize);
            act_result::<B>(this, ret, me, "OnStart", |s, p| B::on_start(s, p, prior))
        }
    }

    crate::sret! {
        unsafe fn update<B: Bind>(
            this: *mut LuaAction,
            ret: *mut ActionResult,
            me: *mut u8,
            interval: f32,
        ) -> *mut ActionResult {
            act_result::<B>(this, ret, me, "Update", |s, p| B::update(s, p, interval))
        }
    }

    crate::sret! {
        unsafe fn on_suspend<B: Bind>(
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
    }

    crate::sret! {
        unsafe fn on_resume<B: Bind>(
            this: *mut LuaAction,
            ret: *mut ActionResult,
            me: *mut u8,
            interrupting: *mut Action,
        ) -> *mut ActionResult {
            let other = ActionRef::from_raw(interrupting as usize);
            act_result::<B>(this, ret, me, "OnResume", |s, p| B::on_resume(s, p, other))
        }
    }

    /// OnEnd, once: `engine.End` runs it through this slot early and marks the action ended,
    /// so the engine's own later call finds nothing to do.
    unsafe extern "C" fn on_end<B: Bind>(this: *mut LuaAction, me: *mut u8, next: *mut Action) {
        if ended(this) {
            return;
        }
        let next = ActionRef::from_raw(next as usize);
        guarded(
            Site(B::NAME, "OnEnd"),
            || B::with_port(this, me, |port| B::on_end(state::<B>(this), port, next)),
            || (),
        )
    }

    // INextBotEventResponder's --------------------------------------------------------

    /// Each event responder's hook: its name, the act's method, what the engine passes after
    /// `me`, and what the act is told of it.
    macro_rules! responders {
        ($( $hook:ident $name:literal ( $($raw:ident : $rty:ty),* ) => [ $($arg:expr),* ]; )*) => {$(
            crate::sret! {
                // an argument the act is not told (a Path, a CTakeDamageInfo, a nav area) is unused
                #[allow(unused_variables)]
                unsafe fn $hook<B: Bind>(
                    this: *mut LuaAction,
                    ret: *mut EventResult,
                    me: *mut c_void,
                    $($raw: $rty),*
                ) -> *mut EventResult {
                    event_result::<B>(this, ret, me, $name, |s, p| B::$hook(s, p, $($arg),*))
                }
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

    crate::sret! {
        /// A command sent to the bot. What `engine.Event` sends this way (a Lua event, its
        /// arguments on Lua's stack) is no command: an act is not told of it.
        unsafe fn on_command_string<B: Bind>(
            this: *mut LuaAction,
            ret: *mut EventResult,
            me: *mut c_void,
            command: *const c_char,
        ) -> *mut EventResult {
            let command = CStr::from_ptr(command);
            if command == interface::EVENT_MARK {
                ret.write(Outcome::Continue.event_result(RESULT_TRY));
                return ret;
            }
            event_result::<B>(this, ret, me, "OnCommandString", |s, p| {
                B::on_command_string(s, p, command)
            })
        }
    }

    // IContextualQuery's --------------------------------------------------------------

    unsafe extern "C" fn should_hurry<B: Bind>(this: *mut u8, _me: *const c_void) -> i32 {
        query::<B>(this, "ShouldHurry", B::should_hurry)
    }

    unsafe extern "C" fn should_retreat<B: Bind>(this: *mut u8, _me: *const c_void) -> i32 {
        query::<B>(this, "ShouldRetreat", B::should_retreat)
    }

    /// IsHindrance(me, blocker): `blocker` is IS_ANY_HINDRANCE_POSSIBLE when the engine asks
    /// whether any hindrance is possible at all, else the entity across the path.
    unsafe extern "C" fn is_hindrance<B: Bind>(
        this: *mut u8,
        _me: *const c_void,
        blocker: usize,
    ) -> i32 {
        use crate::memory::action::ANY_HINDRANCE_POSSIBLE;
        use crate::nb_intention::act::Hindrance;
        use crate::utils::types::Entity;
        let hindrance = if blocker == ANY_HINDRANCE_POSSIBLE {
            Hindrance::Any
        } else {
            Hindrance::Blocker(Entity::from_raw(blocker))
        };
        query::<B>(this, "IsHindrance", |state, port| {
            B::is_hindrance(state, port, hindrance)
        })
    }

    /// The hook answering `hook` for the act.
    pub(super) fn answer<B: Bind>(hook: Hook) -> usize {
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
            Hook::IsHindrance => is_hindrance::<B> as *const () as usize,
        }
    }
}

/// Other builds have no engine to call a hook: no function answers.
#[cfg(not(engine_bound))]
mod hooks {
    use super::*;

    // the win64 twin's signature, which names a hook of `B`'s
    #[allow(clippy::extra_unused_type_parameters)]
    pub(super) fn answer<B: Bind>(_hook: Hook) -> usize {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_answer_and_raw_answer_round_trip() {
        for answer_ in [Answer::Yes, Answer::No, Answer::Undefined] {
            assert_eq!(answer(raw_answer(answer_)), answer_);
        }
        assert_eq!(answer(42), Answer::Undefined, "no meaning: no opinion");
    }

    #[test]
    fn test_message_reads_both_panic_payloads() {
        assert_eq!(message(&"text"), "text");
        assert_eq!(message(&String::from("owned")), "owned");
        assert_eq!(message(&7_u8), "a panic with no message");
    }
}
