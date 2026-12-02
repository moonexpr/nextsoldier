//! A bot player's `ILocomotion`, as far as a driven soldier needs it: its run speed. GMod's bot
//! player has the base `ILocomotion` (no `PlayerLocomotion` in the binary,
//! docs/gmod-player-bot.md), whose `GetRunSpeed` answers 0, and the player's
//! `PhysicsSimulate` moves it at that speed times its input's button scale: so with the base's
//! a bot player never moves by its own keys. Answered here, it moves at its gait's speed, a
//! walk being no `IN_WALK` but a slower run speed.

use crate::nb_player::component::Locomotion;
use std::cell::Cell;

/// What a driven soldier's locomotion answers: `GetRunSpeed`, the speed its gait asks.
#[derive(Debug, Default)]
pub struct PlayerLocomotion {
    run_speed: Cell<f32>,
}

impl PlayerLocomotion {
    /// A locomotion that runs at `speed`.
    pub fn new(speed: f32) -> PlayerLocomotion {
        PlayerLocomotion {
            run_speed: Cell::new(speed),
        }
    }

    /// Its gait's speed from now on: a run's or a walk's, never below none.
    pub fn set_run_speed(&self, speed: f32) {
        self.run_speed.set(speed.max(0.0));
    }
}

impl Locomotion for PlayerLocomotion {
    fn answers(&self, name: &str) -> bool {
        name == "GetRunSpeed"
    }

    fn run_speed(&self) -> Option<f32> {
        Some(self.run_speed.get())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nb_player::component::{Actor, Call, Reply};
    use std::rc::Rc;

    /// ILocomotion's slot of GetRunSpeed, as the binary's PhysicsSimulate calls it.
    const GET_RUN_SPEED: usize = 82;

    #[test]
    fn test_player_locomotion_answers_its_run_speed_and_nothing_else() {
        let loco = Rc::new(PlayerLocomotion::new(300.0));
        let actor = Actor::Locomotion(loco.clone());
        assert!(actor.answers("GetRunSpeed"));
        assert!(!actor.answers("Approach") && !actor.answers("GetWalkSpeed"));
        assert_eq!(
            actor.dispatch(GET_RUN_SPEED, Call::Nothing),
            Some(Reply::Float(300.0))
        );
    }

    #[test]
    fn test_set_run_speed_a_walk_is_a_slower_run_and_never_below_none() {
        let loco = PlayerLocomotion::new(300.0);
        loco.set_run_speed(150.0);
        assert_eq!(loco.run_speed(), Some(150.0));
        loco.set_run_speed(-5.0);
        assert_eq!(loco.run_speed(), Some(0.0));
    }
}
