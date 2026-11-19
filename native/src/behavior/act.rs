//! The interface a behaviour is written to: what an Action decides, with none of how the
//! engine is reached. An `Act` is plain Rust over plain values. It reads the world only
//! through its own `Port`, a trait it declares, keeps its memory in its own `State`, and
//! answers each event it handles with a `Decision` naming what to make (its own `Make`),
//! never an action itself.
//!
//! The binding (`crate::act_bind`) does the lifting for every `Act` at once: it installs
//! the act's events in a copy of Action<CLuaNextBot>'s vtable, keeps its `State` in the
//! action's tail, builds its `Port` over the action's Lua config and the engine, turns
//! each `Make` into an engine action and each `Decision` into the engine's result. Nothing
//! here touches a pointer, a vtable, a Lua stack or a target's layout, so an act compiles
//! and is tested on any platform with a fake port.
//!
//! ```text
//! engine ──calls──▶ act_bind (vtable slot, Lua, State in the tail)
//!                     │ builds Port, unpacks State
//!                     ▼
//!                   Act::update(state, port, interval) ──▶ (State, Decision<Make>)
//!                     │ makes Make, packs State
//!                     ▼
//!                   ActionResult / EventResult
//! ```

use std::ffi::CStr;

/// An event of Action<CLuaNextBot> an act answers itself; for any other the engine's own
/// Action answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// InitialContainedAction: the action it runs inside it, when it starts.
    InitialContained,
    /// Update, each time the Behavior updates it.
    Update,
    /// OnCommandString: a command sent to the bot.
    CommandString,
}

/// An IContextualQuery's answer (QueryResultType).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    No,
    Yes,
    /// No opinion: the next one asked speaks.
    Undefined,
}

/// Why an act decided as it did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// A fixed reason.
    Text(&'static CStr),
    /// The reason that comes with what was made: a command's name, an interrupt's reason.
    Given,
}

/// What an act answers an event with: NextBotBehavior.h's ActionResultType, holding what
/// to make (`M`, the act's `Make`) rather than an action. A decision whose action cannot be
/// made continues.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision<M> {
    Continue,
    ChangeTo(M, Why),
    SuspendFor(M, Why),
    Done(Why),
}

/// An act's memory between events, kept by the binding in 64 bits. Every bit pattern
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

/// A behaviour: an Action's decisions, as functions of its state and what its port reads.
/// An act answers only the events in `EVENTS`; the binding installs those and no others, so
/// a method left at its default is never called for an event not listed.
pub trait Act {
    /// The engine's name for it (Action::GetName), and its constructor's in `engine`.
    const NAME: &'static CStr;
    /// The events it answers.
    const EVENTS: &'static [Event];
    /// What it reads of the world: a trait of its own, which the binding implements over
    /// the engine and Lua and a test implements over plain values.
    type Port: ?Sized;
    /// Its memory between events.
    type State: Pack;
    /// What it may ask to have made: names, not actions.
    type Make;

    /// When it starts: its state, and what it runs inside it (none: nothing).
    fn initial(port: &mut Self::Port) -> (Self::State, Option<Self::Make>) {
        let _ = port;
        (Self::State::unpack(0), None)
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

    /// A command sent to the bot.
    fn command(state: Self::State, port: &mut Self::Port, command: &CStr) -> Decision<Self::Make> {
        let _ = (state, port, command);
        Decision::Continue
    }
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
        const EVENTS: &'static [Event] = &[];
        type Port = ();
        type State = bool;
        type Make = ();
    }

    #[test]
    fn test_act_defaults_start_fresh_and_continue() {
        assert_eq!(Quiet::initial(&mut ()), (false, None));
        assert_eq!(
            Quiet::update(true, &mut (), 0.1),
            (true, Decision::Continue)
        );
        assert_eq!(Quiet::command(true, &mut (), c"go"), Decision::Continue);
    }
}
