//! CTFBotTacticalMonitor (tf_bot_tactical_monitor.cpp), native. It runs what the
//! scenario runs, and over all of that suspends for a retreat, or for what a command
//! names, each made by a function of its config. The rest of TF2's Update (the round's
//! end, buff items, health and ammo, sentries, teleporters) waits on what it needs from
//! the game.
//!
//! A pure `Act`: the binding (`crate::engine::act_bind`, over `nextbot2_api::engine::lift`) reads its config and the engine for it.

use super::act::{Act, Answer, Decision, Hook, Response, Why};
use std::ffi::{CStr, CString};

/// What a tactical monitor reads of the world.
pub trait TacticalPort {
    /// Its config's rule that it never retreats: a mode's, as MvM's robots.
    fn never_retreats(&mut self) -> bool;
    /// What the intention answers to ShouldRetreat, from the innermost action out.
    fn should_retreat(&mut self) -> Answer;
}

/// What a tactical monitor asks to have made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TacticalMake {
    /// Its config's `scenario`, what it runs inside it.
    Scenario,
    /// Its config's `retreat(me)`.
    Retreat,
    /// Its config's `commands[name](me)`.
    Command(CString),
}

/// The tactical monitor. Its state: whether it never retreats, read once when it starts.
pub struct TacticalMonitor;

impl Act for TacticalMonitor {
    const NAME: &'static CStr = c"TacticalMonitor";
    const HOOKS: &'static [Hook] = &[Hook::InitialContained, Hook::Update, Hook::OnCommandString];
    type Port = dyn TacticalPort;
    type State = bool;
    type Make = TacticalMake;

    /// As CTFBotTacticalMonitor's `new CTFBotScenarioMonitor`.
    fn initial(port: &mut Self::Port) -> (bool, Option<TacticalMake>) {
        (port.never_retreats(), Some(TacticalMake::Scenario))
    }

    /// Asks the actions it runs whether to retreat; the question is asked even of a monitor
    /// that never retreats, as the engine's walk calls into the actions it runs.
    fn update(
        never_retreats: bool,
        port: &mut Self::Port,
        _interval: f32,
    ) -> (bool, Decision<TacticalMake>) {
        let decision = if port.should_retreat() == Answer::Yes && !never_retreats {
            Decision::SuspendFor(TacticalMake::Retreat, Why::Text(c"Backing off"))
        } else {
            Decision::Continue
        };
        (never_retreats, decision)
    }

    /// The command its config names, suspended for over everything it runs.
    fn on_command_string(
        never_retreats: bool,
        _port: &mut Self::Port,
        command: &CStr,
    ) -> (bool, Response<TacticalMake>) {
        let decision = Decision::SuspendFor(TacticalMake::Command(command.to_owned()), Why::Given);
        (never_retreats, decision.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake {
        never_retreats: bool,
        answer: Answer,
        asked: u32,
    }

    impl Fake {
        fn new(never_retreats: bool, answer: Answer) -> Self {
            Fake {
                never_retreats,
                answer,
                asked: 0,
            }
        }
    }

    impl TacticalPort for Fake {
        fn never_retreats(&mut self) -> bool {
            self.never_retreats
        }
        fn should_retreat(&mut self) -> Answer {
            self.asked += 1;
            self.answer
        }
    }

    fn update(never_retreats: bool, answer: Answer) -> Decision<TacticalMake> {
        let mut port = Fake::new(never_retreats, answer);
        TacticalMonitor::update(never_retreats, &mut port, 0.1).1
    }

    #[test]
    fn test_update_retreats_when_the_actions_it_runs_say_so() {
        assert_eq!(
            update(false, Answer::Yes),
            Decision::SuspendFor(TacticalMake::Retreat, Why::Text(c"Backing off"))
        );
    }

    #[test]
    fn test_update_a_robot_never_retreats_whatever_they_say() {
        assert_eq!(update(true, Answer::Yes), Decision::Continue);
    }

    #[test]
    fn test_update_no_answer_and_no_are_the_same() {
        assert_eq!(update(false, Answer::No), Decision::Continue);
        assert_eq!(update(false, Answer::Undefined), Decision::Continue);
    }

    #[test]
    fn test_update_asks_even_a_robot() {
        let mut port = Fake::new(true, Answer::Yes);
        TacticalMonitor::update(true, &mut port, 0.1);
        assert_eq!(port.asked, 1);
    }

    #[test]
    fn test_update_keeps_its_state() {
        let mut port = Fake::new(true, Answer::No);
        assert!(TacticalMonitor::update(true, &mut port, 0.1).0);
    }

    #[test]
    fn test_initial_reads_its_rule_and_runs_the_scenario() {
        let mut port = Fake::new(true, Answer::No);
        assert_eq!(
            TacticalMonitor::initial(&mut port),
            (true, Some(TacticalMake::Scenario))
        );
    }

    #[test]
    fn test_on_command_string_suspends_for_what_it_names_with_its_name_as_reason() {
        let mut port = Fake::new(false, Answer::No);
        assert_eq!(
            TacticalMonitor::on_command_string(true, &mut port, c"hold"),
            (
                true,
                Decision::SuspendFor(TacticalMake::Command(c"hold".to_owned()), Why::Given).into()
            )
        );
    }
}
