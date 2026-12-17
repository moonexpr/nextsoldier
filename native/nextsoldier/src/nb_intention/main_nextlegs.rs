//! The root of the tree a soldier runs beside its main one, as L4D2's survivors run their
//! legs: NextLegs. It runs what its config starts it on; how a group keeps apart is NextBot2's
//! engine's (`engine.GroupPush`, `engine.Separation`), which runs any second tree it is given.
//!
//! A pure `Act`: the binding (`crate::engine::act_bind`, over `nextbot2_api::engine::lift`) makes what it names
//! from its config.

use super::act::{Act, Hook};
use std::ffi::CStr;

/// What NextLegs asks to have made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LegsMake {
    /// Its config's `initial`, the action it runs first.
    Initial,
}

/// nextsoldier.engine.NextLegs(config)
///
/// Makes the root of the legs tree, which a soldier runs beside its main one as L4D2's survivors
/// run their legs. It runs the action its config names as `initial`, reads nothing of the world
/// and keeps nothing; how a group keeps apart is the engine's own work.
///
/// @param config table The action's config: `initial`, the action it runs first (required).
/// @return table config The config itself, marked as NextLegs', for
/// `nextbot2.engine.InsertGroup`. A config without an `initial` table is refused with a Lua error.
pub struct NextLegs;

impl Act for NextLegs {
    const NAME: &'static CStr = c"NextLegs";
    const HOOKS: &'static [Hook] = &[Hook::InitialContained];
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
    fn test_hooks_are_only_its_start() {
        assert_eq!(NextLegs::HOOKS, &[Hook::InitialContained]);
    }
}
