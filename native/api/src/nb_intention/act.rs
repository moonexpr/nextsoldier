//! The interface a behaviour is written to: what an Action decides, with none of how the
//! engine is reached. An `Act` is plain Rust over plain values. It reads the world only
//! through its own `Port`, a trait it declares, keeps its memory in its own `State`, and
//! answers what the engine asks of an Action (NextBotBehavior.h's `Action<Actor>`): its
//! lifecycle, every event an `INextBotEventResponder` hears, and the contextual queries the
//! binding holds to the binary. It names what to make (its own `Make`), never an action.
//!
//! The lifting (`crate::engine::lift`, built into whichever binary defines the act) does it for
//! every `Act` at once: it has the engine install the hooks the act lists in a copy of
//! Action<CLuaNextBot>'s vtables, keeps its `State` in the
//! action's tail, builds its `Port` over the action's Lua config and the engine, turns each
//! `Make` into an engine action and each answer into the engine's result. Nothing here
//! touches a pointer, a vtable, a Lua stack or a target's layout, so an act compiles and is
//! tested on any platform with a fake port.
//!
//! ```text
//! engine ──calls──▶ lift (vtable slot, Lua, State in the tail)
//!                     │ builds Port, unpacks State
//!                     ▼
//!                   Act::on_sight(state, port, subject) ──▶ (State, Response<Make>)
//!                     │ makes Make, packs State
//!                     ▼
//!                   ActionResult / EventResult / QueryResultType
//! ```
//!
//! Every method has a default that answers as the engine's own Action does (continue, no
//! opinion, nothing contained), and the binding installs only the hooks in `HOOKS`: a method
//! overridden but not listed is never called, and a hook listed but not overridden answers
//! as the engine's own would.

use crate::utils::types::{ActionRef, Entity, Vector};
use std::ffi::CStr;

/// What of Action<CLuaNextBot> an act answers itself; for anything else the engine's own
/// Action answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hook {
    // Action's own
    /// InitialContainedAction: the action it runs inside it, before it starts.
    InitialContained,
    OnStart,
    /// Update, each time the Behavior updates it.
    Update,
    OnEnd,
    OnSuspend,
    OnResume,
    // INextBotEventResponder's, in the SDK's order
    OnLeaveGround,
    OnLandOnGround,
    OnContact,
    OnMoveToSuccess,
    OnMoveToFailure,
    OnStuck,
    OnUnStuck,
    OnIgnite,
    OnInjured,
    OnKilled,
    OnOtherKilled,
    OnSight,
    OnLostSight,
    OnSound,
    OnWeaponFired,
    OnNavAreaChanged,
    OnPickUp,
    OnDrop,
    OnCommandString,
    // IContextualQuery's, those whose slots the binding holds to the binary
    ShouldHurry,
    ShouldRetreat,
    IsHindrance,
}

/// An IContextualQuery's answer (QueryResultType).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    No,
    Yes,
    /// No opinion: the next one asked speaks.
    Undefined,
}

/// Why a path could not be followed (MoveToFailureType).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveFailure {
    NoPathExists,
    Stuck,
    FellOff,
    /// A kind the SDK does not name, as the engine sent it.
    Other(i32),
}

impl MoveFailure {
    /// MoveToFailureType as the engine sends it.
    pub fn of(raw: i32) -> Self {
        match raw {
            0 => MoveFailure::NoPathExists,
            1 => MoveFailure::Stuck,
            2 => MoveFailure::FellOff,
            other => MoveFailure::Other(other),
        }
    }
}

/// Why an act decided as it did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// A fixed reason.
    Text(&'static CStr),
    /// The reason that comes with what was made: a command's name, an interrupt's reason.
    Given,
}

/// What an act answers: NextBotBehavior.h's ActionResultType, holding what to make (`M`, the
/// act's `Make`) rather than an action. A decision whose action cannot be made continues.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision<M> {
    Continue,
    ChangeTo(M, Why),
    SuspendFor(M, Why),
    Done(Why),
}

/// How hard an event's answer presses against what is pending (EventResultPriorityType): a
/// pending answer gives way only to one of a higher priority.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    Try,
    Important,
    Critical,
}

/// What an act answers an event: a decision, and its priority (EventDesiredResult).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Response<M> {
    pub decision: Decision<M>,
    pub priority: Priority,
}

impl<M> Response<M> {
    /// Nothing to change: it continues, at the lowest priority.
    pub fn sustain() -> Self {
        Decision::Continue.into()
    }
}

impl<M> From<Decision<M>> for Response<M> {
    /// A decision at `Priority::Try`, the SDK's usual.
    fn from(decision: Decision<M>) -> Self {
        Response {
            decision,
            priority: Priority::Try,
        }
    }
}

/// An act's memory between hooks, kept by the binding in 64 bits. Every bit pattern
/// unpacks: a fresh action's is 0.
pub trait Pack: Copy {
    fn pack(self) -> u64;
    fn unpack(bits: u64) -> Self;
}

impl Pack for () {
    fn pack(self) -> u64 {
        0
    }
    fn unpack(_: u64) -> Self {}
}

impl Pack for bool {
    fn pack(self) -> u64 {
        self as u64
    }
    fn unpack(bits: u64) -> Self {
        bits != 0
    }
}

/// The event responders' defaults, each as the engine's own Action answers: continue.
macro_rules! responders {
    ($( $(#[$doc:meta])* fn $method:ident ( $($arg:ident : $ty:ty),* ); )*) => {$(
        $(#[$doc])*
        fn $method(
            state: Self::State,
            port: &mut Self::Port,
            $($arg: $ty),*
        ) -> (Self::State, Response<Self::Make>) {
            let _ = (port, $($arg),*);
            (state, Response::sustain())
        }
    )*};
}

/// A behaviour: an Action's decisions, as functions of its state and what its port reads.
pub trait Act {
    /// The engine's name for it (Action::GetName), and its constructor's in `engine`.
    const NAME: &'static CStr;
    /// The hooks it answers; only these are installed.
    const HOOKS: &'static [Hook];
    /// What it reads of the world: a trait of its own, which the binding implements over
    /// the engine and Lua and a test implements over plain values.
    type Port: ?Sized;
    /// Its memory between hooks.
    type State: Pack;
    /// What it may ask to have made: names, not actions.
    type Make;

    // Action's own -----------------------------------------------------------------------

    /// When it starts, before OnStart: its state, and what it runs inside it (none: nothing).
    fn initial(port: &mut Self::Port) -> (Self::State, Option<Self::Make>) {
        let _ = port;
        (Self::State::unpack(0), None)
    }

    /// It starts, after `prior` (none: it is the first).
    fn on_start(
        state: Self::State,
        port: &mut Self::Port,
        prior: Option<ActionRef>,
    ) -> (Self::State, Decision<Self::Make>) {
        let _ = (port, prior);
        (state, Decision::Continue)
    }

    /// Each update, `interval` seconds after the last: its state after, and its decision.
    fn update(
        state: Self::State,
        port: &mut Self::Port,
        interval: f32,
    ) -> (Self::State, Decision<Self::Make>) {
        let _ = (port, interval);
        (state, Decision::Continue)
    }

    /// It ends, `next` taking its place (none: nothing does). Its state goes with it.
    fn on_end(state: Self::State, port: &mut Self::Port, next: Option<ActionRef>) {
        let _ = (state, port, next);
    }

    /// `interrupting` is put over it. It may continue (wait under it) or be done.
    fn on_suspend(
        state: Self::State,
        port: &mut Self::Port,
        interrupting: Option<ActionRef>,
    ) -> (Self::State, Decision<Self::Make>) {
        let _ = (port, interrupting);
        (state, Decision::Continue)
    }

    /// `interrupting`, over it, is done, and it runs again.
    fn on_resume(
        state: Self::State,
        port: &mut Self::Port,
        interrupting: Option<ActionRef>,
    ) -> (Self::State, Decision<Self::Make>) {
        let _ = (port, interrupting);
        (state, Decision::Continue)
    }

    // INextBotEventResponder's -------------------------------------------------------------
    //
    // These are the engine's events as it sends them. The mode's own (an ENT hook's
    // npc:Event, the war's vision: OnContact as an enemy settled on), which `engine.Event`
    // carries through OnCommandString with Lua arguments, do not reach an act.

    responders! {
        /// Its feet left `ground`.
        fn on_leave_ground(ground: Option<Entity>);
        /// Its feet landed on `ground`.
        fn on_land_on_ground(ground: Option<Entity>);
        /// It touched `other`.
        fn on_contact(other: Option<Entity>);
        /// The path it followed reached its goal.
        fn on_move_to_success();
        /// The path it followed failed.
        fn on_move_to_failure(reason: MoveFailure);
        fn on_stuck();
        fn on_un_stuck();
        fn on_ignite();
        /// It was hurt; the damage is not told (CTakeDamageInfo's layout is held by no check).
        fn on_injured();
        /// It was killed; the damage is not told.
        fn on_killed();
        /// `victim`, another, was killed.
        fn on_other_killed(victim: Option<Entity>);
        /// It began to see `subject`.
        fn on_sight(subject: Option<Entity>);
        /// It lost sight of `subject`.
        fn on_lost_sight(subject: Option<Entity>);
        /// It heard `source` at `at`. GMod's server never sends this (its NextBotManager's
        /// OnSound has no caller): the slot is held to the binary, but nothing raises it.
        fn on_sound(source: Option<Entity>, at: Vector);
        /// `shooter` fired `weapon`. As `on_sound`, GMod's server never sends it.
        fn on_weapon_fired(shooter: Option<Entity>, weapon: Option<Entity>);
        /// It walked onto another nav area; which is not told.
        fn on_nav_area_changed();
        /// It picked up `item`, given by `giver`.
        fn on_pick_up(item: Option<Entity>, giver: Option<Entity>);
        /// It dropped `item`.
        fn on_drop(item: Option<Entity>);
        /// A command sent to the bot.
        fn on_command_string(command: &CStr);
    }

    // IContextualQuery's -------------------------------------------------------------------

    /// Whether it should hurry; the Behavior asks the innermost action first.
    fn should_hurry(state: Self::State, port: &mut Self::Port) -> Answer {
        let _ = (state, port);
        Answer::Undefined
    }

    /// Whether it should retreat.
    fn should_retreat(state: Self::State, port: &mut Self::Port) -> Answer {
        let _ = (state, port);
        Answer::Undefined
    }

    /// Whether it should wait for `blocker`, across its path up ahead (the path follower asks
    /// first whether any hindrance is possible at all, then of each entity in its way).
    fn is_hindrance(state: Self::State, port: &mut Self::Port, blocker: Hindrance) -> Answer {
        let _ = (state, port, blocker);
        Answer::Undefined
    }
}

/// What IsHindrance is asked about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hindrance {
    /// Whether any hindrance is possible at all (IS_ANY_HINDRANCE_POSSIBLE).
    Any,
    /// The entity across the path, none for one the engine's list does not hold.
    Blocker(Option<Entity>),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pack_unit_and_bool_survive_their_bits() {
        <()>::unpack(().pack());
        assert!(bool::unpack(true.pack()));
        assert!(!bool::unpack(false.pack()));
        assert!(!bool::unpack(0), "a fresh action's state");
    }

    struct Quiet;
    impl Act for Quiet {
        const NAME: &'static CStr = c"Quiet";
        const HOOKS: &'static [Hook] = &[];
        type Port = ();
        type State = bool;
        type Make = ();
    }

    #[test]
    fn test_act_defaults_answer_as_the_engines_own_action() {
        let p = &mut ();
        assert_eq!(Quiet::initial(p), (false, None));
        assert_eq!(Quiet::on_start(true, p, None), (true, Decision::Continue));
        assert_eq!(Quiet::update(true, p, 0.1), (true, Decision::Continue));
        assert_eq!(Quiet::on_suspend(true, p, None), (true, Decision::Continue));
        assert_eq!(Quiet::on_resume(true, p, None), (true, Decision::Continue));
        Quiet::on_end(true, p, None);
        assert_eq!(Quiet::should_hurry(true, p), Answer::Undefined);
        assert_eq!(Quiet::should_retreat(true, p), Answer::Undefined);
    }

    #[test]
    fn test_act_default_responders_keep_their_state_and_sustain() {
        let p = &mut ();
        let sustain = (true, Response::sustain());
        assert_eq!(Quiet::on_stuck(true, p), sustain);
        assert_eq!(Quiet::on_sight(true, p, None), sustain);
        assert_eq!(Quiet::on_sound(true, p, None, Vector([0.0; 3])), sustain);
        assert_eq!(
            Quiet::on_move_to_failure(true, p, MoveFailure::Stuck),
            sustain
        );
        assert_eq!(Quiet::on_command_string(true, p, c"go"), sustain);
    }

    #[test]
    fn test_response_from_a_decision_is_tried() {
        let response: Response<()> = Decision::Done(Why::Text(c"x")).into();
        assert_eq!(response.priority, Priority::Try);
        assert_eq!(Response::<()>::sustain().decision, Decision::Continue);
    }

    #[test]
    fn test_priority_orders_as_the_engine_weighs_it() {
        assert!(Priority::Try < Priority::Important);
        assert!(Priority::Important < Priority::Critical);
    }

    #[test]
    fn test_move_failure_of_names_the_sdks_kinds() {
        assert_eq!(MoveFailure::of(0), MoveFailure::NoPathExists);
        assert_eq!(MoveFailure::of(1), MoveFailure::Stuck);
        assert_eq!(MoveFailure::of(2), MoveFailure::FellOff);
        assert_eq!(MoveFailure::of(9), MoveFailure::Other(9));
    }
}
