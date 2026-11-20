//! A sandbox player's behaviour stack, as CTFBot's (CTFBotMainAction > CTFBotTacticalMonitor >
//! CTFBotScenarioMonitor): `SandboxMainAction` at its root, over the tactical monitor
//! (`monitor_nextsoldier_tactical`, CTFBot's, reused), over the mission it is on
//! (`monitor_sandbox_mission`), over the mission's own (`sandbox_wander`, ...). The root
//! sets its pace each update, as the player base's NextBotPlayer did: the pace the bot wants,
//! held to its walk while its battery is spent, a sprint above its walk paid for by the second;
//! a spent battery would rather retreat.
//!
//! A pure `Act`: the binding (`crate::act_bind`) builds its port over the bot's Lua methods
//! and makes its config's `tactical`.

use super::act::{Act, Answer, Decision, Hook};
use std::ffi::CStr;

/// What the root reads of the bot, and the pace it sets.
pub trait MainPort {
    /// Whether it lives: a dead bot keeps the pace it had.
    fn alive(&mut self) -> bool;
    /// The pace it wants now (its class's CalcDesiredSpeed).
    fn desired_speed(&mut self) -> f32;
    /// Its walk: the pace a spent battery holds it to, and above which it sprints.
    fn walk_speed(&mut self) -> f32;
    /// Whether its battery is spent and not yet recovered.
    fn exhausted(&mut self) -> bool;
    /// A sprint of `seconds` drawn from its battery.
    fn spend_sprint(&mut self, seconds: f32);
    /// The pace its locomotion moves it at.
    fn set_pace(&mut self, speed: f32);
}

/// What the root asks to have made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MainMake {
    /// Its config's `tactical`, what it runs inside it.
    Tactical,
}

/// The pace a bot wanting `desired` moves at, and whether it sprints: held to `walk` while
/// `exhausted`, a sprint above it.
pub fn pace(desired: f32, walk: f32, exhausted: bool) -> (f32, bool) {
    let speed = if exhausted {
        desired.min(walk)
    } else {
        desired
    };
    (speed, speed > walk)
}

/// SandboxMainAction: it keeps nothing.
pub struct SandboxMainAction;

impl Act for SandboxMainAction {
    const NAME: &'static CStr = c"SandboxMainAction";
    const HOOKS: &'static [Hook] = &[Hook::InitialContained, Hook::Update, Hook::ShouldRetreat];
    type Port = dyn MainPort;
    type State = ();
    type Make = MainMake;

    fn initial(_port: &mut Self::Port) -> ((), Option<MainMake>) {
        ((), Some(MainMake::Tactical))
    }

    fn update(_: (), port: &mut Self::Port, interval: f32) -> ((), Decision<MainMake>) {
        if port.alive() {
            let (speed, sprinting) =
                pace(port.desired_speed(), port.walk_speed(), port.exhausted());
            if sprinting {
                port.spend_sprint(interval);
            }
            port.set_pace(speed);
        }
        ((), Decision::Continue)
    }

    /// Spent, it would rather retreat; asked last, so what it runs answers first.
    fn should_retreat(_: (), port: &mut Self::Port) -> Answer {
        if port.exhausted() {
            Answer::Yes
        } else {
            Answer::Undefined
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Fake {
        dead: bool,
        desired: f32,
        walk: f32,
        exhausted: bool,
        spent: f32,
        pace: Option<f32>,
    }

    impl MainPort for Fake {
        fn alive(&mut self) -> bool {
            !self.dead
        }
        fn desired_speed(&mut self) -> f32 {
            self.desired
        }
        fn walk_speed(&mut self) -> f32 {
            self.walk
        }
        fn exhausted(&mut self) -> bool {
            self.exhausted
        }
        fn spend_sprint(&mut self, seconds: f32) {
            self.spent += seconds;
        }
        fn set_pace(&mut self, speed: f32) {
            self.pace = Some(speed);
        }
    }

    fn fake(desired: f32, walk: f32, exhausted: bool) -> Fake {
        Fake {
            desired,
            walk,
            exhausted,
            ..Fake::default()
        }
    }

    #[test]
    fn test_initial_runs_its_tactical_monitor() {
        assert_eq!(
            SandboxMainAction::initial(&mut Fake::default()),
            ((), Some(MainMake::Tactical))
        );
    }

    #[test]
    fn test_pace_is_what_it_wants_held_to_its_walk_when_spent() {
        assert_eq!(pace(400.0, 200.0, false), (400.0, true));
        assert_eq!(pace(400.0, 200.0, true), (200.0, false));
        assert_eq!(pace(150.0, 200.0, true), (150.0, false));
        assert_eq!(
            pace(200.0, 200.0, false),
            (200.0, false),
            "its walk is no sprint"
        );
    }

    #[test]
    fn test_update_sets_its_pace_and_pays_for_a_sprint() {
        let mut port = fake(400.0, 200.0, false);
        let (_, decision) = SandboxMainAction::update((), &mut port, 0.5);
        assert_eq!(decision, Decision::Continue);
        assert_eq!(port.pace, Some(400.0));
        assert_eq!(port.spent, 0.5);
    }

    #[test]
    fn test_update_spent_it_walks_and_pays_nothing() {
        let mut port = fake(400.0, 200.0, true);
        SandboxMainAction::update((), &mut port, 0.5);
        assert_eq!(port.pace, Some(200.0));
        assert_eq!(port.spent, 0.0);
    }

    #[test]
    fn test_update_dead_it_sets_nothing() {
        let mut port = fake(400.0, 200.0, false);
        port.dead = true;
        SandboxMainAction::update((), &mut port, 0.5);
        assert_eq!(port.pace, None);
        assert_eq!(port.spent, 0.0);
    }

    #[test]
    fn test_should_retreat_only_when_spent() {
        assert_eq!(
            SandboxMainAction::should_retreat((), &mut fake(0.0, 0.0, true)),
            Answer::Yes
        );
        assert_eq!(
            SandboxMainAction::should_retreat((), &mut fake(0.0, 0.0, false)),
            Answer::Undefined
        );
    }
}
