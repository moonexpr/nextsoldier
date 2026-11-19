//! The root of the tree a soldier runs beside its main one, as L4D2's survivors run their
//! legs: NextLegs. It runs what its config starts it on; how a group keeps apart
//! is the soldier's locomotion (`crate::locomotion`).
//!
//! A pure `Act`: the binding (`crate::act_bind`) makes what it names from its config.

use super::act::{Act, Event};
use std::ffi::CStr;

/// What NextLegs asks to have made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LegsMake {
    /// Its config's `initial`, the action it runs first.
    Initial,
}

/// NextLegs: it reads nothing of the world and keeps nothing.
pub struct NextLegs;

impl Act for NextLegs {
    const NAME: &'static CStr = c"NextLegs";
    const EVENTS: &'static [Event] = &[Event::InitialContained];
    type Port = ();
    type State = ();
    type Make = LegsMake;

    fn initial(_port: &mut ()) -> ((), Option<LegsMake>) {
        ((), Some(LegsMake::Initial))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_initial_runs_what_its_config_starts_it_on() {
        assert_eq!(NextLegs::initial(&mut ()), ((), Some(LegsMake::Initial)));
    }

    #[test]
    fn test_events_are_only_its_start() {
        assert_eq!(NextLegs::EVENTS, &[Event::InitialContained]);
    }
}
