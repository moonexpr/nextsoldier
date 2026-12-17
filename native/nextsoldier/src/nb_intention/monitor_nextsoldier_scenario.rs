//! CTFBotScenarioMonitor (tf_bot_scenario_monitor.cpp), native, on a plain chooser its
//! config gives: `choose(me)`, a place (a whole number) or nil, and `monitors[place]`, the
//! name of the behaviour that place runs. It runs what the chosen place names, starting over
//! when another place is chosen (no choice keeps what it runs), and suspends all of that for
//! its interrupts: TF2's "I've picked
//! up the flag". What it chooses by, runs and is interrupted by stay Lua; no scenario
//! registry is NextSoldier's (wartactics.scenarios is the war's, and answers as a chooser).
//!
//! The choice (its `choose(me)`, Lua) is made again
//! only every `rechoose` seconds (PERFORMANCE §3.1 #3), its first wait phased by the action's
//! id so a wave does not choose on one tick; its interrupts are asked on every update that
//! does not start it over, as a flag picked up must be heard at once.
//!
//! A pure `Act`: the binding (`crate::engine::act_bind`, over `nextbot2_api::engine::lift`) reads its config and calls its Lua for it.

use super::act::{Act, Decision, Hook, Pack, Why};
use std::ffi::CStr;

/// What its Update does, in TF2's order.
#[derive(Debug, PartialEq)]
pub enum Step {
    /// The scenario chosen is no longer the one it started with.
    StartOver,
    /// Go on to its interrupts.
    Interrupts,
}

/// `was` and `now`: places in the compiled structure. No choice now (nothing active)
/// keeps what it runs.
pub fn step(was: Option<u32>, now: Option<u32>) -> Step {
    if now.is_some() && now != was {
        Step::StartOver
    } else {
        Step::Interrupts
    }
}

/// Seconds between choices when its config names none.
pub const RECHOOSE: f32 = 1.0;
/// How many phases a first wait is spread over.
const PHASES: u32 = 8;

/// What the action's state holds: the place it chose (none: 0), in its low half, and the
/// seconds until it chooses again, an `f32`, in its high half.
pub fn encode(place: Option<u32>, wait: f32) -> u64 {
    let place = place.map_or(0, |p| p as u64 + 1) & 0xFFFF_FFFF;
    place | (wait.to_bits() as u64) << 32
}

/// The place and the wait an action's state holds.
pub fn decode(state: u64) -> (Option<u32>, f32) {
    let place = (state & 0xFFFF_FFFF).checked_sub(1).map(|p| p as u32);
    (place, f32::from_bits((state >> 32) as u32))
}

/// After an update `interval` long: whether it chooses now, and its wait after.
pub fn due(wait: f32, interval: f32, rechoose: f32) -> (bool, f32) {
    let left = wait - interval;
    if left <= 0.0 {
        (true, rechoose)
    } else {
        (false, left)
    }
}

/// The first wait of the monitor with action id `id`: a whole wait and a phase of one, so
/// monitors started together choose on different updates.
pub fn first_wait(id: u32, rechoose: f32) -> f32 {
    rechoose * (1.0 + (id % PHASES) as f32 / PHASES as f32)
}

/// What a scenario monitor reads of the world.
pub trait ScenarioPort {
    /// The action's id, which phases its first wait.
    fn id(&mut self) -> u32;
    /// Its config's `rechoose`, when it is a number.
    fn rechoose(&mut self) -> Option<f32>;
    /// Its config's `choose(me)`: the place chosen now; nil and a failure alike are none.
    fn choose(&mut self) -> Option<u32>;
    /// Whether its config's `monitors[place]` names a behaviour.
    fn names_behavior(&mut self, place: u32) -> bool;
    /// Whether the interrupt at `index` (from 0, in its config's order) holds now: its
    /// `when(me)`, a failure false; none past the list's end.
    fn interrupt_holds(&mut self, index: u32) -> Option<bool>;
}

/// What a scenario monitor asks to have made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScenarioMake {
    /// `behaviors[monitors[place]](me)`.
    Named(u32),
    /// `sides(me)`, for a place naming no behaviour.
    Sides,
    /// Another of itself, with its config: starting over.
    Again,
    /// `interrupts[index].action(me)`, its reason the interrupt's.
    Interrupt(u32),
}

/// What it keeps between updates: the place it chose, and the seconds until it chooses
/// again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chosen {
    pub place: Option<u32>,
    pub wait: f32,
}

impl Pack for Chosen {
    fn pack(self) -> u64 {
        encode(self.place, self.wait)
    }
    fn unpack(bits: u64) -> Self {
        let (place, wait) = decode(bits);
        Chosen { place, wait }
    }
}

/// Its seconds between choices: its config's when positive, else RECHOOSE.
fn rechoose(port: &mut dyn ScenarioPort) -> f32 {
    port.rechoose()
        .filter(|given| *given > 0.0)
        .unwrap_or(RECHOOSE)
}

/// The first interrupt that holds, in order.
fn interrupted(port: &mut dyn ScenarioPort) -> Option<u32> {
    (0..)
        .map_while(|index| port.interrupt_holds(index).map(|holds| (index, holds)))
        .find_map(|(index, holds)| holds.then_some(index))
}

/// nextsoldier.engine.ScenarioMonitor(config)
///
/// Makes the action that runs the behaviour of the scenario a soldier plays, as TF2's
/// CTFBotScenarioMonitor does. Every `rechoose` seconds it asks `choose(me)` for a place. When
/// that place differs from the one it started with, it starts over with the behaviour the new
/// place names, or with `sides(me)` where the new place names none; when `choose(me)` answers
/// nil, it keeps what it runs.
///
/// On every update that does not start it over, it asks its interrupts in their order and
/// suspends for the first that holds, so that an event such as a flag picked up is heard at once.
///
/// @param config table The action's config: `choose(me)`, which answers the place chosen, a whole
/// number, or nil (required); `monitors`, the name of the behaviour each place runs; `behaviors`,
/// functions of the soldier by behaviour name, each making that behaviour; `sides(me)`, which
/// makes what it runs for a place that names no behaviour, and at its start when `choose(me)`
/// answers nil; `interrupts`, a list of `{ when(me), action(me), reason }`; `rechoose`, the
/// seconds between its choices (one second where none is given or the value given is not
/// positive).
/// @return table config The config itself, marked as a ScenarioMonitor's, for `scenario` in a
/// TacticalMonitor's config. A config without a `choose` function is refused with a Lua error.
pub struct ScenarioMonitor;

impl Act for ScenarioMonitor {
    const NAME: &'static CStr = c"ScenarioMonitor";
    const HOOKS: &'static [Hook] = &[Hook::InitialContained, Hook::Update];
    type Port = dyn ScenarioPort;
    type State = Chosen;
    type Make = ScenarioMake;

    /// Chooses, and runs the behaviour the chosen place names, else the sides.
    fn initial(port: &mut Self::Port) -> (Chosen, Option<ScenarioMake>) {
        let place = port.choose();
        let wait = first_wait(port.id(), rechoose(port));
        let make = match place {
            Some(place) if port.names_behavior(place) => ScenarioMake::Named(place),
            _ => ScenarioMake::Sides,
        };
        (Chosen { place, wait }, Some(make))
    }

    /// Between choices what it chose stands, and only its interrupts are asked; its
    /// rechoose is read only on the update that chooses.
    fn update(
        state: Chosen,
        port: &mut Self::Port,
        interval: f32,
    ) -> (Chosen, Decision<ScenarioMake>) {
        let was = state.place;
        let every = if state.wait - interval <= 0.0 {
            rechoose(port)
        } else {
            RECHOOSE
        };
        let (choose, wait) = due(state.wait, interval, every);
        let now = if choose { port.choose() } else { was };
        let decision = match step(was, now) {
            Step::StartOver => {
                Decision::ChangeTo(ScenarioMake::Again, Why::Text(c"scenario changed"))
            }
            Step::Interrupts => interrupted(port).map_or(Decision::Continue, |index| {
                Decision::SuspendFor(ScenarioMake::Interrupt(index), Why::Given)
            }),
        };
        (Chosen { place: was, wait }, decision)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_choice_changing_starts_it_over() {
        assert_eq!(step(Some(1), Some(2)), Step::StartOver);
        assert_eq!(
            step(None, Some(0)),
            Step::StartOver,
            "nothing chosen before"
        );
    }

    #[test]
    fn the_same_choice_goes_on_to_its_interrupts() {
        assert_eq!(step(Some(2), Some(2)), Step::Interrupts);
    }

    #[test]
    fn nothing_chosen_now_keeps_what_it_runs() {
        assert_eq!(step(Some(2), None), Step::Interrupts);
        assert_eq!(step(None, None), Step::Interrupts);
    }

    #[test]
    fn a_place_survives_the_state_it_is_kept_in() {
        assert_eq!(decode(encode(Some(0), 0.0)).0, Some(0));
        assert_eq!(decode(encode(Some(7), 0.0)).0, Some(7));
        assert_eq!(decode(encode(None, 0.0)).0, None);
    }

    #[test]
    fn test_encode_keeps_the_wait_beside_the_place() {
        assert_eq!(decode(encode(Some(3), 0.75)), (Some(3), 0.75));
        assert_eq!(decode(encode(None, 1.5)), (None, 1.5));
        assert_eq!(
            decode(0),
            (None, 0.0),
            "a fresh action's state chooses at once"
        );
    }

    #[test]
    fn test_due_chooses_once_its_wait_is_out() {
        assert_eq!(due(1.0, 0.1, 1.0), (false, 0.9));
        assert_eq!(due(0.1, 0.1, 1.0), (true, 1.0), "out exactly");
        assert_eq!(
            due(0.05, 0.1, 2.0),
            (true, 2.0),
            "a wait passed starts again whole"
        );
    }

    #[test]
    fn test_due_at_the_engines_rate_chooses_about_once_a_rechoose() {
        let (mut wait, mut chose) = (RECHOOSE, 0);
        for _ in 0..90 {
            let (now, left) = due(wait, 0.1, RECHOOSE);
            wait = left;
            chose += now as u32;
        }
        assert!(
            (8..=9).contains(&chose),
            "9 s at 0.1 s updates: {chose} choices, was 90"
        );
    }

    #[test]
    fn test_first_wait_spreads_a_wave_over_its_phases() {
        let waits: Vec<f32> = (0..8).map(|id| first_wait(id, 1.0)).collect();
        assert_eq!(waits[0], 1.0);
        assert!(waits.windows(2).all(|w| w[0] < w[1]), "{waits:?}");
        assert_eq!(first_wait(8, 1.0), 1.0, "the phases come round");
    }
    /// A world of plain values: what it chooses, its config, and its interrupts' answers.
    #[derive(Default)]
    struct Fake {
        id: u32,
        rechoose: Option<f32>,
        choice: Option<u32>,
        named: Vec<u32>,
        holds: Vec<bool>,
        chose: u32,
        read_rechoose: u32,
        asked: Vec<u32>,
    }

    impl ScenarioPort for Fake {
        fn id(&mut self) -> u32 {
            self.id
        }
        fn rechoose(&mut self) -> Option<f32> {
            self.read_rechoose += 1;
            self.rechoose
        }
        fn choose(&mut self) -> Option<u32> {
            self.chose += 1;
            self.choice
        }
        fn names_behavior(&mut self, place: u32) -> bool {
            self.named.contains(&place)
        }
        fn interrupt_holds(&mut self, index: u32) -> Option<bool> {
            self.asked.push(index);
            self.holds.get(index as usize).copied()
        }
    }

    fn chosen(place: Option<u32>, wait: f32) -> Chosen {
        Chosen { place, wait }
    }

    #[test]
    fn test_chosen_survives_its_bits() {
        let state = chosen(Some(4), 0.25);
        assert_eq!(Chosen::unpack(state.pack()), state);
        assert_eq!(Chosen::unpack(0), chosen(None, 0.0));
    }

    #[test]
    fn test_initial_runs_the_behaviour_its_place_names() {
        let mut port = Fake {
            choice: Some(2),
            named: vec![2],
            ..Fake::default()
        };
        let (state, make) = ScenarioMonitor::initial(&mut port);
        assert_eq!(make, Some(ScenarioMake::Named(2)));
        assert_eq!(state, chosen(Some(2), first_wait(0, RECHOOSE)));
    }

    #[test]
    fn test_initial_a_place_naming_nothing_runs_the_sides() {
        let mut port = Fake {
            choice: Some(2),
            ..Fake::default()
        };
        assert_eq!(
            ScenarioMonitor::initial(&mut port).1,
            Some(ScenarioMake::Sides)
        );
        let mut port = Fake::default();
        assert_eq!(
            ScenarioMonitor::initial(&mut port).1,
            Some(ScenarioMake::Sides),
            "no choice"
        );
    }

    #[test]
    fn test_initial_phases_its_first_wait_by_its_id_and_rechoose() {
        let mut port = Fake {
            id: 3,
            rechoose: Some(2.0),
            ..Fake::default()
        };
        assert_eq!(
            ScenarioMonitor::initial(&mut port).0.wait,
            first_wait(3, 2.0)
        );
    }

    #[test]
    fn test_initial_a_rechoose_not_positive_is_none() {
        for given in [Some(0.0), Some(-1.0), None] {
            let mut port = Fake {
                rechoose: given,
                ..Fake::default()
            };
            assert_eq!(
                ScenarioMonitor::initial(&mut port).0.wait,
                first_wait(0, RECHOOSE),
                "{given:?}"
            );
        }
    }

    #[test]
    fn test_update_between_choices_asks_only_its_interrupts() {
        let mut port = Fake {
            choice: Some(9),
            ..Fake::default()
        };
        let (state, decision) = ScenarioMonitor::update(chosen(Some(1), 1.0), &mut port, 0.1);
        assert_eq!((port.chose, port.read_rechoose), (0, 0));
        assert_eq!(state, chosen(Some(1), 0.9));
        assert_eq!(decision, Decision::Continue);
    }

    #[test]
    fn test_update_a_changed_choice_starts_it_over() {
        let mut port = Fake {
            choice: Some(2),
            rechoose: Some(3.0),
            ..Fake::default()
        };
        let (state, decision) = ScenarioMonitor::update(chosen(Some(1), 0.1), &mut port, 0.1);
        assert_eq!(
            decision,
            Decision::ChangeTo(ScenarioMake::Again, Why::Text(c"scenario changed"))
        );
        assert_eq!(
            state,
            chosen(Some(1), 3.0),
            "the place it started with, a whole wait"
        );
        assert_eq!(
            port.asked,
            Vec::<u32>::new(),
            "starting over asks no interrupt"
        );
    }

    #[test]
    fn test_update_the_same_choice_suspends_for_the_first_interrupt_that_holds() {
        let mut port = Fake {
            choice: Some(1),
            holds: vec![false, true, true],
            ..Fake::default()
        };
        let (_, decision) = ScenarioMonitor::update(chosen(Some(1), 0.0), &mut port, 0.1);
        assert_eq!(
            decision,
            Decision::SuspendFor(ScenarioMake::Interrupt(1), Why::Given)
        );
        assert_eq!(port.asked, vec![0, 1], "none asked after one holds");
    }

    #[test]
    fn test_update_no_interrupt_holding_continues() {
        let mut port = Fake {
            holds: vec![false, false],
            ..Fake::default()
        };
        let (_, decision) = ScenarioMonitor::update(chosen(None, 1.0), &mut port, 0.1);
        assert_eq!(decision, Decision::Continue);
        assert_eq!(port.asked, vec![0, 1, 2], "to the list's end");
    }
}
