//! A CLuaNextBot's `ILocomotion` for a body its physics object moves: HL2's physics flyers
//! (`CAI_BasePhysicsFlyingBot`, `MOVETYPE_VPHYSICS`), as `nextbot_cscanner` is. The engine's own
//! locomotion (`NextBotGroundLocomotion`) moves the body each `Update`: gravity, the ground, its
//! collisions, its position set. A flyer's motion controller moves it instead, so in its place
//! this moves nothing and is never on the ground; what would steer or lift the body (`Approach`,
//! `DriveTo`, `FaceTowards`, `Jump`) is taken and does nothing, the class's own flight answering
//! for all of it. Every other slot stays the class's own.

use crate::nb_player::component::{Locomotion, Vector};

/// The slots it takes, by their names in `component`'s table.
pub const TAKEN: [&str; 12] = [
    "Update",
    "Approach",
    "DriveTo",
    "FaceTowards",
    "Jump",
    "IsOnGround",
    "IsClimbingOrJumping",
    "IsScrambling",
    "IsUsingLadder",
    "IsAbleToClimb",
    "IsAbleToJumpAcrossGaps",
    "GetStepHeight",
];

/// A locomotion that leaves the body to its physics object.
#[derive(Debug, Default)]
pub struct CLuaNextBotFlight;

impl Locomotion for CLuaNextBotFlight {
    fn answers(&self, name: &str) -> bool {
        TAKEN.contains(&name)
    }
    fn update(&self, _interval: f32) -> Option<()> {
        Some(())
    }
    fn approach(&self, _goal: Vector, _weight: f32) -> Option<()> {
        Some(())
    }
    fn drive_to(&self, _pos: Vector) -> Option<()> {
        Some(())
    }
    fn face_towards(&self, _target: Vector) -> Option<()> {
        Some(())
    }
    fn jump(&self) -> Option<()> {
        Some(())
    }
    fn is_on_ground(&self) -> Option<bool> {
        Some(false)
    }
    fn is_climbing_or_jumping(&self) -> Option<bool> {
        Some(false)
    }
    fn is_scrambling(&self) -> Option<bool> {
        Some(false)
    }
    fn is_using_ladder(&self) -> Option<bool> {
        Some(false)
    }
    fn is_able_to_climb(&self) -> Option<bool> {
        Some(false)
    }
    fn is_able_to_jump_across_gaps(&self) -> Option<bool> {
        Some(false)
    }
    fn step_height(&self) -> Option<f32> {
        Some(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nb_player::actors::{find, Kind};
    use crate::nb_player::component::{Actor, Call, Reply};
    use std::rc::Rc;

    fn actor() -> Actor {
        Actor::Locomotion(Rc::new(CLuaNextBotFlight))
    }

    fn slot(name: &str) -> usize {
        (0..Kind::Locomotion.slots())
            .find(|&index| find(Kind::Locomotion, index).is_some_and(|s| s.name == name))
            .unwrap_or_else(|| panic!("no locomotion slot {name}"))
    }

    #[test]
    fn test_taken_every_name_is_a_slot_an_actor_may_take() {
        for name in TAKEN {
            assert!(slot(name) < Kind::Locomotion.slots(), "{name}");
        }
    }

    #[test]
    fn test_answers_only_what_it_takes() {
        let flight = CLuaNextBotFlight;
        assert!(flight.answers("Update"));
        assert!(
            !flight.answers("SetDesiredSpeed"),
            "the class's own: its speed is its own to keep"
        );
        assert!(!flight.answers("Reset"));
    }

    #[test]
    fn test_update_moves_nothing_and_is_handled() {
        assert_eq!(
            actor().dispatch(slot("Update"), Call::Float(0.015)),
            Some(Reply::Handled)
        );
    }

    #[test]
    fn test_is_on_ground_never() {
        assert_eq!(
            actor().dispatch(slot("IsOnGround"), Call::Nothing),
            Some(Reply::Bool(false))
        );
    }

    #[test]
    fn test_steering_is_taken_and_does_nothing() {
        let goal = Vector([100.0, 0.0, 72.0]);
        assert_eq!(
            actor().dispatch(slot("Approach"), Call::VectorFloat(goal, 1.0)),
            Some(Reply::Handled)
        );
        assert_eq!(
            actor().dispatch(slot("FaceTowards"), Call::Vector(goal)),
            Some(Reply::Handled)
        );
        assert_eq!(
            actor().dispatch(slot("Jump"), Call::Nothing),
            Some(Reply::Handled)
        );
    }

    #[test]
    fn test_step_height_none() {
        assert_eq!(
            actor().dispatch(slot("GetStepHeight"), Call::Nothing),
            Some(Reply::Float(0.0))
        );
    }
}
