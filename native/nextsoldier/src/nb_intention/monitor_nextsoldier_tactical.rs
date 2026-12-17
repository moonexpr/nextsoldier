//! CTFBotTacticalMonitor (tf_bot_tactical_monitor.cpp), native. It runs what the
//! scenario runs, and over all of that suspends for a retreat, for health when it is hurt and
//! ammo when it is low (TF2's upkeep: unless it is in a hurry, once a MAINTAIN), or for what a
//! command names, each made by a function of its config. Whether it is hurt or low its config
//! says; where the nearest health and the nearest ammo are, its mode's host does
//! (`nextsoldier.host`'s `NearestHealth` and `NearestAmmo`).
//!
//! Not built: the rest of TF2's Update. Sentries, teleporters and buff items wait on the
//! engineer's buildings (jaycemod #7), and the round's end on what the game says of it.
//!
//! A pure `Act`: the binding (`crate::engine::act_bind`, over `nextbot2_api::engine::lift`) reads its config and the engine for it.

use super::act::{Act, Answer, Decision, Hook, Pack, Response, Why};
use super::monitor_nextsoldier_scenario::first_wait;
use std::ffi::{CStr, CString};

/// The seconds between its looks to its upkeep (health, ammo): the middle of the 0.3 to 0.5 s
/// CTFBotTacticalMonitor draws for its m_maintainTimer. Monitors are spread over updates by
/// their first wait's phase instead of by a draw.
pub const MAINTAIN: f32 = 0.4;

/// The wait until the look after one due with `wait` left (none or less): a MAINTAIN after the
/// look was due, not after the update that made it, so its looks keep one MAINTAIN apart on
/// average whatever the updates' length and however the f32 seconds round, as TF2's draw of 0.3
/// to 0.5 s keeps them 0.4 s apart; a look missed in a long update is skipped, not made up.
fn next_maintain(wait: f32) -> f32 {
    MAINTAIN - (-wait) % MAINTAIN
}

/// What a tactical monitor reads of the world.
pub trait TacticalPort {
    /// The action's id, which phases its first look to its upkeep.
    fn id(&mut self) -> u32;
    /// Its config's rule that it never retreats: a mode's, as MvM's robots.
    fn never_retreats(&mut self) -> bool;
    /// What the intention answers to ShouldRetreat, from the innermost action out.
    fn should_retreat(&mut self) -> Answer;
    /// What the intention answers to ShouldHurry: one in a hurry stops for no upkeep.
    fn should_hurry(&mut self) -> Answer;
    /// Its config's `health.when(me)`: whether it is hurt enough to go for health (TF2: on
    /// fire, or under tf_bot_health_critical_ratio of its most).
    fn is_hurt(&mut self) -> bool;
    /// Whether its host knows of health it may take (CTFBotGetHealth::IsPossible).
    fn health_near(&mut self) -> bool;
    /// Its config's `ammo.when(me)`: whether it is low on ammo (CTFBot::IsAmmoLow).
    fn ammo_low(&mut self) -> bool;
    /// Whether its host knows of ammo it may take (CTFBotGetAmmo::IsPossible).
    fn ammo_near(&mut self) -> bool;
}

/// What a tactical monitor asks to have made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TacticalMake {
    /// Its config's `scenario`, what it runs inside it.
    Scenario,
    /// Its config's `retreat(me)`.
    Retreat,
    /// Its config's `health.action(me, where)`, `where` its host's nearest health.
    Health,
    /// Its config's `ammo.action(me, where)`, `where` its host's nearest ammo.
    Ammo,
    /// Its config's `commands[name](me)`.
    Command(CString),
}

/// A tactical monitor's memory.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tactical {
    /// Whether it never retreats, read once when it starts.
    pub never_retreats: bool,
    /// The seconds until it next looks to its upkeep; none left while it waits out a hurry.
    pub wait: f32,
}

impl Pack for Tactical {
    /// Its rule in the lowest bit, its wait's bits in the upper half.
    fn pack(self) -> u64 {
        self.never_retreats as u64 | (self.wait.to_bits() as u64) << 32
    }
    fn unpack(bits: u64) -> Self {
        Tactical {
            never_retreats: bits & 1 != 0,
            wait: f32::from_bits((bits >> 32) as u32),
        }
    }
}

/// nextsoldier.engine.TacticalMonitor(config)
///
/// Makes the action at the top of a soldier's main tree, as TF2's CTFBotTacticalMonitor does. It
/// runs the action its config names as `scenario`, and over that action it suspends for a
/// retreat, for a command, for health and for ammo.
///
/// About every 0.4 seconds, and never while its actions answer that they are in a hurry, it looks
/// to health first and to ammo second. It seeks health only where the config's `health.when(me)`
/// holds, and ammo only where `ammo.when(me)` holds, so a config with neither `health` nor `ammo`
/// seeks neither.
///
/// A soldier in need goes for health or ammo only where the host's `NearestHealth` or
/// `NearestAmmo` names a place.
///
/// @param config table The action's config: `scenario`, the action it runs (required);
/// `never_retreats`, true for a soldier that never retreats; `retreat(me)`, which makes the action
/// it suspends for to retreat; `commands`, functions of the soldier by command name, each making
/// the action it suspends for on that command; `health` and `ammo`, each `{ when, action }`, where
/// `when(me)` says whether the soldier is hurt or low on ammo and `action(me, where)` makes the
/// action that fetches it from `where`.
/// @return table config The config itself, marked as a TacticalMonitor's, for
/// `nextbot2.engine.Insert`. A config without a `scenario` table is refused with a Lua error.
pub struct TacticalMonitor;

impl TacticalMonitor {
    /// CTFBotTacticalMonitor's upkeep, on an update it is due: health for the hurt, then ammo
    /// for one low on it, each only where its host knows of some.
    fn upkeep(port: &mut dyn TacticalPort) -> Decision<TacticalMake> {
        if port.is_hurt() && port.health_near() {
            Decision::SuspendFor(TacticalMake::Health, Why::Text(c"Grabbing nearby health"))
        } else if port.ammo_low() && port.ammo_near() {
            Decision::SuspendFor(TacticalMake::Ammo, Why::Text(c"Grabbing nearby ammo"))
        } else {
            Decision::Continue
        }
    }
}

impl Act for TacticalMonitor {
    const NAME: &'static CStr = c"TacticalMonitor";
    const HOOKS: &'static [Hook] = &[Hook::InitialContained, Hook::Update, Hook::OnCommandString];
    type Port = dyn TacticalPort;
    type State = Tactical;
    type Make = TacticalMake;

    /// As CTFBotTacticalMonitor's `new CTFBotScenarioMonitor`.
    fn initial(port: &mut Self::Port) -> (Tactical, Option<TacticalMake>) {
        let state = Tactical {
            never_retreats: port.never_retreats(),
            wait: first_wait(port.id(), MAINTAIN),
        };
        (state, Some(TacticalMake::Scenario))
    }

    /// Asks the actions it runs whether to retreat; the question is asked even of a monitor
    /// that never retreats, as the engine's walk calls into the actions it runs. Then, once
    /// a MAINTAIN, its upkeep, unless it is in a hurry: it asks ShouldHurry only on an update
    /// its upkeep is due, and of one hurrying on each update after until it is not, as TF2's
    /// timer stays elapsed.
    fn update(
        state: Tactical,
        port: &mut Self::Port,
        interval: f32,
    ) -> (Tactical, Decision<TacticalMake>) {
        let wait = state.wait - interval;
        let waited = |wait: f32| Tactical { wait, ..state };
        if port.should_retreat() == Answer::Yes && !state.never_retreats {
            let retreat = Decision::SuspendFor(TacticalMake::Retreat, Why::Text(c"Backing off"));
            return (waited(wait), retreat);
        }
        if wait > 0.0 {
            return (waited(wait), Decision::Continue);
        }
        if port.should_hurry() == Answer::Yes {
            return (waited(0.0), Decision::Continue);
        }
        (waited(next_maintain(wait)), Self::upkeep(port))
    }

    /// The command its config names, suspended for over everything it runs.
    fn on_command_string(
        state: Tactical,
        _port: &mut Self::Port,
        command: &CStr,
    ) -> (Tactical, Response<TacticalMake>) {
        let decision = Decision::SuspendFor(TacticalMake::Command(command.to_owned()), Why::Given);
        (state, decision.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake {
        id: u32,
        never_retreats: bool,
        retreat: Answer,
        hurry: Answer,
        hurt: bool,
        health_near: bool,
        ammo_low: bool,
        ammo_near: bool,
        asked: Vec<&'static str>,
    }

    impl Fake {
        fn new(never_retreats: bool, retreat: Answer) -> Self {
            Fake {
                id: 0,
                never_retreats,
                retreat,
                hurry: Answer::Undefined,
                hurt: false,
                health_near: false,
                ammo_low: false,
                ammo_near: false,
                asked: Vec::new(),
            }
        }

        /// A soldier with no cause to retreat, in the state given.
        fn needing(hurt: bool, health_near: bool, ammo_low: bool, ammo_near: bool) -> Self {
            Fake {
                hurt,
                health_near,
                ammo_low,
                ammo_near,
                ..Fake::new(false, Answer::Undefined)
            }
        }

        fn count(&self, what: &str) -> usize {
            self.asked.iter().filter(|asked| **asked == what).count()
        }
    }

    impl TacticalPort for Fake {
        fn id(&mut self) -> u32 {
            self.id
        }
        fn never_retreats(&mut self) -> bool {
            self.never_retreats
        }
        fn should_retreat(&mut self) -> Answer {
            self.asked.push("retreat");
            self.retreat
        }
        fn should_hurry(&mut self) -> Answer {
            self.asked.push("hurry");
            self.hurry
        }
        fn is_hurt(&mut self) -> bool {
            self.asked.push("hurt");
            self.hurt
        }
        fn health_near(&mut self) -> bool {
            self.asked.push("health");
            self.health_near
        }
        fn ammo_low(&mut self) -> bool {
            self.asked.push("low");
            self.ammo_low
        }
        fn ammo_near(&mut self) -> bool {
            self.asked.push("ammo");
            self.ammo_near
        }
    }

    /// A monitor whose upkeep is not yet due.
    fn waiting(never_retreats: bool) -> Tactical {
        Tactical {
            never_retreats,
            wait: MAINTAIN,
        }
    }

    /// A monitor whose upkeep is due on its next update.
    fn due() -> Tactical {
        Tactical {
            never_retreats: false,
            wait: 0.05,
        }
    }

    fn update(never_retreats: bool, answer: Answer) -> Decision<TacticalMake> {
        let mut port = Fake::new(never_retreats, answer);
        TacticalMonitor::update(waiting(never_retreats), &mut port, 0.1).1
    }

    fn health() -> Decision<TacticalMake> {
        Decision::SuspendFor(TacticalMake::Health, Why::Text(c"Grabbing nearby health"))
    }

    fn ammo() -> Decision<TacticalMake> {
        Decision::SuspendFor(TacticalMake::Ammo, Why::Text(c"Grabbing nearby ammo"))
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
        TacticalMonitor::update(waiting(true), &mut port, 0.1);
        assert_eq!(port.count("retreat"), 1);
    }

    #[test]
    fn test_update_keeps_its_rule() {
        let mut port = Fake::new(true, Answer::No);
        assert!(
            TacticalMonitor::update(waiting(true), &mut port, 0.1)
                .0
                .never_retreats
        );
    }

    #[test]
    fn test_update_seeks_health_when_hurt_and_some_is_near() {
        let mut port = Fake::needing(true, true, false, false);
        assert_eq!(TacticalMonitor::update(due(), &mut port, 0.1).1, health());
    }

    #[test]
    fn test_update_seeks_ammo_when_low_and_some_is_near() {
        let mut port = Fake::needing(false, false, true, true);
        assert_eq!(TacticalMonitor::update(due(), &mut port, 0.1).1, ammo());
    }

    #[test]
    fn test_update_health_comes_before_ammo() {
        let mut port = Fake::needing(true, true, true, true);
        assert_eq!(TacticalMonitor::update(due(), &mut port, 0.1).1, health());
    }

    #[test]
    fn test_update_hurt_with_no_health_near_still_seeks_ammo() {
        let mut port = Fake::needing(true, false, true, true);
        assert_eq!(TacticalMonitor::update(due(), &mut port, 0.1).1, ammo());
    }

    #[test]
    fn test_update_whole_or_with_nothing_near_carries_on() {
        for (hurt, health_near, ammo_low, ammo_near) in [
            (false, true, false, true),
            (true, false, true, false),
            (false, false, false, false),
        ] {
            let mut port = Fake::needing(hurt, health_near, ammo_low, ammo_near);
            assert_eq!(
                TacticalMonitor::update(due(), &mut port, 0.1).1,
                Decision::Continue
            );
        }
    }

    #[test]
    fn test_update_asks_where_only_of_a_soldier_in_need() {
        let mut port = Fake::needing(false, true, false, true);
        TacticalMonitor::update(due(), &mut port, 0.1);
        assert_eq!((port.count("health"), port.count("ammo")), (0, 0));
    }

    #[test]
    fn test_update_a_retreat_comes_before_health() {
        let mut port = Fake::needing(true, true, true, true);
        port.retreat = Answer::Yes;
        assert_eq!(
            TacticalMonitor::update(due(), &mut port, 0.1).1,
            Decision::SuspendFor(TacticalMake::Retreat, Why::Text(c"Backing off"))
        );
    }

    #[test]
    fn test_update_a_robot_that_never_retreats_still_seeks_health() {
        let mut port = Fake::needing(true, true, false, false);
        port.retreat = Answer::Yes;
        let state = Tactical {
            never_retreats: true,
            ..due()
        };
        assert_eq!(TacticalMonitor::update(state, &mut port, 0.1).1, health());
    }

    #[test]
    fn test_update_in_a_hurry_it_seeks_neither_and_looks_again_at_once() {
        let mut port = Fake::needing(true, true, true, true);
        port.hurry = Answer::Yes;
        let (state, decision) = TacticalMonitor::update(due(), &mut port, 0.1);
        assert_eq!(decision, Decision::Continue);
        assert_eq!((port.count("hurt"), port.count("low")), (0, 0));
        // no longer hurrying, it need not wait out a whole MAINTAIN
        port.hurry = Answer::No;
        assert_eq!(TacticalMonitor::update(state, &mut port, 0.1).1, health());
    }

    #[test]
    fn test_update_looks_to_its_upkeep_once_a_maintain_not_every_update() {
        let mut port = Fake::needing(true, false, true, false);
        let mut state = due();
        // the engine's 0.1 s updates over four seconds
        for _ in 0..40 {
            state = TacticalMonitor::update(state, &mut port, 0.1).0;
        }
        assert_eq!(port.count("retreat"), 40);
        assert_eq!(port.count("hurt"), port.count("hurry"));
        assert!(
            (9..=11).contains(&port.count("hurt")),
            "asked {} times",
            port.count("hurt")
        );
    }

    #[test]
    fn test_update_a_long_update_skips_the_looks_it_missed() {
        let mut port = Fake::needing(true, false, true, false);
        // a hitch: two seconds in one update, four MAINTAINs missed
        let mut state = TacticalMonitor::update(due(), &mut port, 2.0).0;
        assert_eq!(port.count("hurt"), 1);
        for _ in 0..4 {
            state = TacticalMonitor::update(state, &mut port, 0.1).0;
        }
        assert_eq!(
            port.count("hurt"),
            2,
            "one look the MAINTAIN after, none made up"
        );
    }

    #[test]
    fn test_initial_reads_its_rule_and_runs_the_scenario() {
        let mut port = Fake::new(true, Answer::No);
        let (state, make) = TacticalMonitor::initial(&mut port);
        assert!(state.never_retreats);
        assert_eq!(make, Some(TacticalMake::Scenario));
    }

    #[test]
    fn test_initial_phases_its_first_upkeep_by_its_id() {
        let wait = |id: u32| {
            let mut port = Fake::new(false, Answer::No);
            port.id = id;
            TacticalMonitor::initial(&mut port).0.wait
        };
        assert_eq!(wait(0), first_wait(0, MAINTAIN));
        assert_eq!(wait(3), first_wait(3, MAINTAIN));
        assert_ne!(wait(0), wait(3));
    }

    #[test]
    fn test_on_command_string_suspends_for_what_it_names_with_its_name_as_reason() {
        let mut port = Fake::new(false, Answer::No);
        let (state, response) =
            TacticalMonitor::on_command_string(waiting(true), &mut port, c"hold");
        assert_eq!(state, waiting(true));
        assert_eq!(
            response,
            Decision::SuspendFor(TacticalMake::Command(c"hold".to_owned()), Why::Given).into()
        );
    }

    #[test]
    fn test_pack_keeps_its_rule_and_its_wait() {
        for state in [waiting(true), waiting(false), due()] {
            assert_eq!(Tactical::unpack(state.pack()), state);
        }
    }

    #[test]
    fn test_unpack_a_fresh_actions_zero_is_a_monitor_that_retreats_and_is_due() {
        assert_eq!(
            Tactical::unpack(0),
            Tactical {
                never_retreats: false,
                wait: 0.0
            }
        );
    }
}
