//! A CLuaNextBot's `ILocomotion` for a body its physics object moves: HL2's physics flyers
//! (`CAI_BasePhysicsFlyingBot`, `MOVETYPE_VPHYSICS`), as `nextbot_cscanner` is. The engine's own
//! locomotion (`NextBotGroundLocomotion`) moves the body each `Update`: gravity, the ground, its
//! collisions, its position set. A flyer's motion controller moves it instead, so in its place
//! this moves nothing and is never on the ground. What would steer the body is kept as the
//! flyer's steering, for the class's own flight to fly by: `Approach`'s goals (a weighted mean
//! of those given since the last `Update`, as `NextBotGroundLocomotion` accumulates them),
//! `DriveTo`'s point (held exactly, over any approach) and `FaceTowards`' target. Each `Update`
//! hands what was asked since the one before over as the flyer's steering (`steering`), and the
//! next tick's asking begins again; a tick nobody steered leaves none, so the flight keeps to
//! its class's own orders. A flyer crosses gaps (nothing under it holds it up) and climbs
//! nothing; every other slot stays the class's own.

use crate::nb_player::component::{Locomotion, Vector};
use std::cell::Cell;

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

/// What the engine (a `PathFollower`, a Lua `loco:Approach`) asked of the flyer over one tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Asked {
    /// `Approach`'s goals, summed by weight, and their weights summed.
    sum: [f32; 3],
    weight: f32,
    /// `DriveTo`'s point, the last given.
    drive: Option<Vector>,
    /// `FaceTowards`' target, the last given.
    face: Option<Vector>,
}

impl Asked {
    fn steering(&self) -> Steering {
        let approach = (self.weight > 0.0).then(|| {
            let [x, y, z] = self.sum;
            Vector([x / self.weight, y / self.weight, z / self.weight])
        });
        Steering {
            toward: self.drive.or(approach),
            face: self.face,
        }
    }
}

/// The flyer's steering, as the last `Update` handed it over: where it was asked to fly
/// toward and where to face, each none when nobody asked.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Steering {
    pub toward: Option<Vector>,
    pub face: Option<Vector>,
}

/// A locomotion that leaves the body to its physics object, keeping what steers it.
#[derive(Debug, Default)]
pub struct CLuaNextBotFlight {
    asked: Cell<Asked>,
    steering: Cell<Steering>,
}

impl CLuaNextBotFlight {
    /// What the last `Update` handed over.
    pub fn steering(&self) -> Steering {
        self.steering.get()
    }

    fn ask(&self, change: impl FnOnce(&mut Asked)) {
        let mut asked = self.asked.get();
        change(&mut asked);
        self.asked.set(asked);
    }
}

impl Locomotion for CLuaNextBotFlight {
    fn answers(&self, name: &str) -> bool {
        TAKEN.contains(&name)
    }
    fn update(&self, _interval: f32) -> Option<()> {
        self.steering.set(self.asked.take().steering());
        Some(())
    }
    /// A goal of no weight, or less, steers nothing.
    fn approach(&self, goal: Vector, weight: f32) -> Option<()> {
        if weight > 0.0 {
            self.ask(|asked| {
                for (sum, at) in asked.sum.iter_mut().zip(goal.0) {
                    *sum += at * weight;
                }
                asked.weight += weight;
            });
        }
        Some(())
    }
    fn drive_to(&self, pos: Vector) -> Option<()> {
        self.ask(|asked| asked.drive = Some(pos));
        Some(())
    }
    fn face_towards(&self, target: Vector) -> Option<()> {
        self.ask(|asked| asked.face = Some(target));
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
        Some(true)
    }
    fn step_height(&self) -> Option<f32> {
        Some(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nb_player::component::{Call, Implementation, Reply};
    use crate::nb_player::component_slots::{find, Kind};
    use std::rc::Rc;

    fn slot(name: &str) -> usize {
        (0..Kind::Locomotion.slots())
            .find(|&index| find(Kind::Locomotion, index).is_some_and(|s| s.name == name))
            .unwrap_or_else(|| panic!("no locomotion slot {name}"))
    }

    /// A flight and the implementation the engine calls it through.
    fn flight() -> (Rc<CLuaNextBotFlight>, Implementation) {
        let flight = Rc::new(CLuaNextBotFlight::default());
        let implementation = Implementation::Locomotion(flight.clone());
        (flight, implementation)
    }

    fn update(implementation: &Implementation) {
        assert_eq!(
            implementation.dispatch(slot("Update"), Call::Float(0.015)),
            Some(Reply::Handled)
        );
    }

    #[test]
    fn test_taken_every_name_is_a_slot_an_override_may_take() {
        for name in TAKEN {
            assert!(slot(name) < Kind::Locomotion.slots(), "{name}");
        }
    }

    #[test]
    fn test_answers_only_what_it_takes() {
        let flight = CLuaNextBotFlight::default();
        assert!(flight.answers("Update"));
        assert!(
            !flight.answers("SetDesiredSpeed"),
            "the class's own: its speed is its own to keep"
        );
        assert!(!flight.answers("Reset"));
    }

    #[test]
    fn test_steering_none_until_asked() {
        let (flight, implementation) = flight();
        update(&implementation);
        assert_eq!(flight.steering(), Steering::default());
    }

    #[test]
    fn test_approach_handed_over_at_the_next_update() {
        let (flight, implementation) = flight();
        let goal = Vector([100.0, 0.0, 72.0]);
        assert_eq!(
            implementation.dispatch(slot("Approach"), Call::VectorFloat(goal, 1.0)),
            Some(Reply::Handled)
        );
        assert_eq!(flight.steering().toward, None, "asked, not yet handed over");
        update(&implementation);
        assert_eq!(flight.steering().toward, Some(goal));
    }

    #[test]
    fn test_approach_goals_meet_at_their_weighted_mean() {
        let (flight, implementation) = flight();
        implementation.dispatch(
            slot("Approach"),
            Call::VectorFloat(Vector([0.0, 0.0, 0.0]), 1.0),
        );
        implementation.dispatch(
            slot("Approach"),
            Call::VectorFloat(Vector([90.0, 30.0, 0.0]), 2.0),
        );
        update(&implementation);
        assert_eq!(flight.steering().toward, Some(Vector([60.0, 20.0, 0.0])));
    }

    #[test]
    fn test_approach_of_no_weight_steers_nothing() {
        let (flight, implementation) = flight();
        implementation.dispatch(
            slot("Approach"),
            Call::VectorFloat(Vector([50.0, 0.0, 0.0]), 0.0),
        );
        implementation.dispatch(
            slot("Approach"),
            Call::VectorFloat(Vector([50.0, 0.0, 0.0]), -1.0),
        );
        update(&implementation);
        assert_eq!(flight.steering().toward, None);
    }

    #[test]
    fn test_drive_to_holds_over_any_approach() {
        let (flight, implementation) = flight();
        let exact = Vector([10.0, 20.0, 30.0]);
        implementation.dispatch(slot("DriveTo"), Call::Vector(exact));
        implementation.dispatch(
            slot("Approach"),
            Call::VectorFloat(Vector([500.0, 0.0, 0.0]), 1.0),
        );
        update(&implementation);
        assert_eq!(flight.steering().toward, Some(exact));
    }

    #[test]
    fn test_face_towards_the_last_given() {
        let (flight, implementation) = flight();
        implementation.dispatch(slot("FaceTowards"), Call::Vector(Vector([1.0, 0.0, 0.0])));
        implementation.dispatch(slot("FaceTowards"), Call::Vector(Vector([0.0, 1.0, 0.0])));
        update(&implementation);
        assert_eq!(flight.steering().face, Some(Vector([0.0, 1.0, 0.0])));
        assert_eq!(flight.steering().toward, None, "faced, not steered");
    }

    #[test]
    fn test_a_tick_nobody_steers_leaves_none() {
        let (flight, implementation) = flight();
        implementation.dispatch(
            slot("Approach"),
            Call::VectorFloat(Vector([50.0, 0.0, 0.0]), 1.0),
        );
        implementation.dispatch(slot("FaceTowards"), Call::Vector(Vector([50.0, 0.0, 0.0])));
        update(&implementation);
        update(&implementation);
        assert_eq!(flight.steering(), Steering::default());
    }

    #[test]
    fn test_is_on_ground_never() {
        let (_, implementation) = flight();
        assert_eq!(
            implementation.dispatch(slot("IsOnGround"), Call::Nothing),
            Some(Reply::Bool(false))
        );
    }

    #[test]
    fn test_is_able_to_jump_across_gaps_a_flyer_crosses_them() {
        let (_, implementation) = flight();
        assert_eq!(
            implementation.dispatch(slot("IsAbleToJumpAcrossGaps"), Call::Nothing),
            Some(Reply::Bool(true))
        );
    }

    #[test]
    fn test_jump_is_taken_and_does_nothing() {
        let (flight, implementation) = flight();
        assert_eq!(
            implementation.dispatch(slot("Jump"), Call::Nothing),
            Some(Reply::Handled)
        );
        update(&implementation);
        assert_eq!(flight.steering(), Steering::default());
    }

    #[test]
    fn test_step_height_none() {
        let (_, implementation) = flight();
        assert_eq!(
            implementation.dispatch(slot("GetStepHeight"), Call::Nothing),
            Some(Reply::Float(0.0))
        );
    }
}
