//! A sandbox player's MissionMonitor (`main_sandbox`'s stack, under CTFBot's tactical monitor,
//! where CTFBot runs its scenario monitor): the mission it is on, the one its config's
//! `choose(me)` names as it starts, and, once that names another, it begins again on that one.
//! A mission is its config's `missions[place](me)`, what makes the mission's first action.
//!
//! A pure `Act`: the binding (`crate::act_bind`) calls `choose` and makes the missions.

use super::act::{Act, Decision, Hook, Pack, Why};
use std::ffi::CStr;

/// What the mission monitor reads.
pub trait MissionPort {
    /// The place of the mission it should be on (`missions`'), or none for none.
    fn choose(&mut self) -> Option<u32>;
}

/// What the mission monitor asks to have made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MissionMake {
    /// Its config's `missions[place](me)`: the mission's first action.
    Mission(u32),
    /// Itself again, its config's: a new mission chosen.
    Again,
}

/// The mission it chose as it started: none, or its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chosen(pub Option<u32>);

impl Pack for Chosen {
    fn pack(self) -> u64 {
        self.0.map_or(0, |place| place as u64 + 1)
    }
    fn unpack(bits: u64) -> Self {
        Chosen(bits.checked_sub(1).map(|place| place as u32))
    }
}

/// MissionMonitor.
pub struct MissionMonitor;

impl Act for MissionMonitor {
    const NAME: &'static CStr = c"MissionMonitor";
    const HOOKS: &'static [Hook] = &[Hook::InitialContained, Hook::Update];
    type Port = dyn MissionPort;
    type State = Chosen;
    type Make = MissionMake;

    fn initial(port: &mut Self::Port) -> (Chosen, Option<MissionMake>) {
        let chosen = port.choose();
        (Chosen(chosen), chosen.map(MissionMake::Mission))
    }

    fn update(
        chosen: Chosen,
        port: &mut Self::Port,
        _interval: f32,
    ) -> (Chosen, Decision<MissionMake>) {
        if port.choose() == chosen.0 {
            (chosen, Decision::Continue)
        } else {
            (
                chosen,
                Decision::ChangeTo(MissionMake::Again, Why::Text(c"Another mission")),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake(Option<u32>);

    impl MissionPort for Fake {
        fn choose(&mut self) -> Option<u32> {
            self.0
        }
    }

    #[test]
    fn test_chosen_survives_its_bits_and_a_fresh_one_is_none() {
        for chosen in [Chosen(None), Chosen(Some(0)), Chosen(Some(7))] {
            assert_eq!(Chosen::unpack(chosen.pack()), chosen);
        }
        assert_eq!(Chosen::unpack(0), Chosen(None));
    }

    #[test]
    fn test_initial_runs_the_mission_it_chooses() {
        assert_eq!(
            MissionMonitor::initial(&mut Fake(Some(2))),
            (Chosen(Some(2)), Some(MissionMake::Mission(2)))
        );
    }

    #[test]
    fn test_initial_choosing_none_runs_nothing() {
        assert_eq!(
            MissionMonitor::initial(&mut Fake(None)),
            (Chosen(None), None)
        );
    }

    #[test]
    fn test_update_keeps_its_mission_while_it_is_chosen() {
        let (_, decision) = MissionMonitor::update(Chosen(Some(1)), &mut Fake(Some(1)), 0.1);
        assert_eq!(decision, Decision::Continue);
    }

    #[test]
    fn test_update_begins_again_when_another_is_chosen() {
        let again = Decision::ChangeTo(MissionMake::Again, Why::Text(c"Another mission"));
        assert_eq!(
            MissionMonitor::update(Chosen(Some(1)), &mut Fake(Some(2)), 0.1).1,
            again
        );
        assert_eq!(
            MissionMonitor::update(Chosen(Some(1)), &mut Fake(None), 0.1).1,
            again
        );
        assert_eq!(
            MissionMonitor::update(Chosen(None), &mut Fake(Some(0)), 0.1).1,
            again
        );
    }
}
