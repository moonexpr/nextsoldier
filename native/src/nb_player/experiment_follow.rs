//! An experiment, not the product: a bot player's `ILocomotion` as the engine's `PathFollower`
//! needs it answered to walk the player along a path, and a count of every slot the follower
//! (and the rest of the engine) asked of it. It answers the question of
//! `.workbench/experiments/bot-player-pathfollower` and nothing ships on it: only
//! `engine.ExperimentFollowPath` makes one.
//!
//! It keeps what `Approach` and `FaceTowards` were last told, which the bot's upkeep hands its
//! drive as its orders' target and look (`experiment_follow_bind`), and answers what the
//! follower reads before it will move a bot at all: that it stands on something, how fast it
//! goes, how high it steps and jumps. Every other slot it only counts and leaves to the plain
//! `ILocomotion`, so `Approach` still starts the move request the engine's stuck monitor reads.

use crate::nb_player::component::{Call, Locomotion, Reply, Vector, Want};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

/// How a followed bot player moves: its speed and what a path may ask its legs to do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gait {
    run_speed: f32,
    step_height: f32,
    max_jump_height: f32,
    death_drop_height: f32,
}

impl Gait {
    /// A gait of these measures, each a length or a speed above nothing; none for any other.
    pub fn new(
        run_speed: f32,
        step_height: f32,
        max_jump_height: f32,
        death_drop_height: f32,
    ) -> Option<Gait> {
        [run_speed, step_height, max_jump_height, death_drop_height]
            .iter()
            .all(|measure| measure.is_finite() && *measure > 0.0)
            .then_some(Gait {
                run_speed,
                step_height,
                max_jump_height,
                death_drop_height,
            })
    }

    /// How fast it runs.
    pub fn run_speed(&self) -> f32 {
        self.run_speed
    }
}

/// What the follower asked of the bot since its orders were last taken.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Asked {
    /// Where `Approach` sent it, or nowhere: the follower did not move it.
    pub goal: Option<Vector>,
    /// Where `FaceTowards` turned it.
    pub face: Option<Vector>,
    /// Whether `Jump` was called.
    pub jump: bool,
}

/// A followed bot player's locomotion: see the module.
#[derive(Debug)]
pub struct FollowLocomotion {
    gait: Gait,
    asked: Cell<Asked>,
    on_ground: Cell<bool>,
    counts: RefCell<BTreeMap<&'static str, u64>>,
}

impl FollowLocomotion {
    /// A locomotion of this gait, standing, asked nothing yet.
    pub fn new(gait: Gait) -> FollowLocomotion {
        FollowLocomotion {
            gait,
            asked: Cell::new(Asked::default()),
            on_ground: Cell::new(true),
            counts: RefCell::new(BTreeMap::new()),
        }
    }

    /// Whether the player stands on something, as read this tick.
    pub fn set_on_ground(&self, on_ground: bool) {
        self.on_ground.set(on_ground);
    }

    /// What it was asked since the last call, which begins again from nothing.
    pub fn take_asked(&self) -> Asked {
        self.asked.take()
    }

    /// How often each slot was called, by its name, in name order.
    pub fn counts(&self) -> Vec<(&'static str, u64)> {
        self.counts.borrow().iter().map(|(k, v)| (*k, *v)).collect()
    }

    /// The count is borrowed only here, never across a call out: a slot called while another
    /// answers counts too.
    fn count(&self, name: &'static str) {
        *self.counts.borrow_mut().entry(name).or_insert(0) += 1;
    }

    fn ask(&self, change: impl FnOnce(&mut Asked)) {
        let mut asked = self.asked.get();
        change(&mut asked);
        self.asked.set(asked);
    }
}

impl Locomotion for FollowLocomotion {
    /// Every slot an actor may take, so each is counted.
    fn answers(&self, _: &str) -> bool {
        true
    }

    fn any(&self, name: &'static str, _: Call<'_>, _: Want) -> Option<Reply> {
        self.count(name);
        None
    }

    /// Kept, and left to the plain `ILocomotion` too: its move request timer.
    fn approach(&self, goal: Vector, _: f32) -> Option<()> {
        self.count("Approach");
        self.ask(|asked| asked.goal = Some(goal));
        None
    }

    fn drive_to(&self, pos: Vector) -> Option<()> {
        self.count("DriveTo");
        self.ask(|asked| asked.goal = Some(pos));
        None
    }

    fn face_towards(&self, target: Vector) -> Option<()> {
        self.count("FaceTowards");
        self.ask(|asked| asked.face = Some(target));
        Some(())
    }

    fn jump(&self) -> Option<()> {
        self.count("Jump");
        self.ask(|asked| asked.jump = true);
        Some(())
    }

    fn is_on_ground(&self) -> Option<bool> {
        self.count("IsOnGround");
        Some(self.on_ground.get())
    }

    fn is_running(&self) -> Option<bool> {
        self.count("IsRunning");
        Some(true)
    }

    fn desired_speed(&self) -> Option<f32> {
        self.count("GetDesiredSpeed");
        Some(self.gait.run_speed)
    }

    fn run_speed(&self) -> Option<f32> {
        self.count("GetRunSpeed");
        Some(self.gait.run_speed)
    }

    fn step_height(&self) -> Option<f32> {
        self.count("GetStepHeight");
        Some(self.gait.step_height)
    }

    fn max_jump_height(&self) -> Option<f32> {
        self.count("GetMaxJumpHeight");
        Some(self.gait.max_jump_height)
    }

    fn death_drop_height(&self) -> Option<f32> {
        self.count("GetDeathDropHeight");
        Some(self.gait.death_drop_height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nb_player::actors::{plan, Kind};
    use crate::nb_player::component::Actor;
    use std::rc::Rc;

    const APPROACH: usize = 46;
    const JUMP: usize = 50;
    const IS_ON_GROUND: usize = 63;
    const FACE_TOWARDS: usize = 73;
    const IS_STUCK: usize = 95;

    fn gait() -> Gait {
        Gait::new(320.0, 18.0, 58.0, 200.0).expect("a gait of positive measures")
    }

    #[test]
    fn test_gait_new_refuses_a_measure_that_is_nothing_or_no_number() {
        assert!(Gait::new(0.0, 18.0, 58.0, 200.0).is_none());
        assert!(Gait::new(320.0, -1.0, 58.0, 200.0).is_none());
        assert!(Gait::new(320.0, 18.0, f32::NAN, 200.0).is_none());
        assert!(Gait::new(320.0, 18.0, 58.0, f32::INFINITY).is_none());
    }

    #[test]
    fn test_answers_takes_every_locomotion_slot() {
        let loco = FollowLocomotion::new(gait());
        let all = plan(Kind::Locomotion, |_| true).len();
        assert_eq!(plan(Kind::Locomotion, |name| loco.answers(name)).len(), all);
    }

    #[test]
    fn test_approach_keeps_the_goal_and_leaves_the_call_to_the_component() {
        let loco = Rc::new(FollowLocomotion::new(gait()));
        let actor = Actor::Locomotion(loco.clone());
        let goal = Vector([10.0, 20.0, 30.0]);
        assert_eq!(actor.dispatch(APPROACH, Call::VectorFloat(goal, 1.0)), None);
        assert_eq!(loco.take_asked().goal, Some(goal));
    }

    #[test]
    fn test_take_asked_begins_again_from_nothing() {
        let loco = Rc::new(FollowLocomotion::new(gait()));
        let actor = Actor::Locomotion(loco.clone());
        let at = Vector([1.0, 2.0, 3.0]);
        actor.dispatch(APPROACH, Call::VectorFloat(at, 1.0));
        assert_eq!(
            actor.dispatch(FACE_TOWARDS, Call::Vector(at)),
            Some(Reply::Handled)
        );
        assert_eq!(actor.dispatch(JUMP, Call::Nothing), Some(Reply::Handled));
        assert_eq!(
            loco.take_asked(),
            Asked {
                goal: Some(at),
                face: Some(at),
                jump: true
            }
        );
        assert_eq!(loco.take_asked(), Asked::default());
    }

    #[test]
    fn test_is_on_ground_answers_the_tick_s_reading() {
        let loco = Rc::new(FollowLocomotion::new(gait()));
        let actor = Actor::Locomotion(loco.clone());
        assert_eq!(
            actor.dispatch(IS_ON_GROUND, Call::Nothing),
            Some(Reply::Bool(true))
        );
        loco.set_on_ground(false);
        assert_eq!(
            actor.dispatch(IS_ON_GROUND, Call::Nothing),
            Some(Reply::Bool(false))
        );
    }

    #[test]
    fn test_counts_every_call_answered_or_left_to_the_component() {
        let loco = Rc::new(FollowLocomotion::new(gait()));
        let actor = Actor::Locomotion(loco.clone());
        for _ in 0..3 {
            assert_eq!(actor.dispatch(IS_STUCK, Call::Nothing), None);
        }
        actor.dispatch(IS_ON_GROUND, Call::Nothing);
        actor.dispatch(APPROACH, Call::VectorFloat(Vector([0.0; 3]), 1.0));
        assert_eq!(
            loco.counts(),
            vec![("Approach", 1), ("IsOnGround", 1), ("IsStuck", 3)]
        );
    }
}
