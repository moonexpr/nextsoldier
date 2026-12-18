//! A bot player's `ILocomotion`: NextBot2's `PlayerLocomotion`, after the SDK's
//! (`NextBotPlayerLocomotion.cpp`, which TF2's `CTFBotLocomotion` extends). GMod's bot player
//! has the base `ILocomotion` (no `PlayerLocomotion` in the binary, docs/gmod-player-bot.md),
//! which answers a run speed, a step, a jump and a drop of 0, no ground under it and no ground
//! normal: so its `PhysicsSimulate` never moves it by its own keys, and the engine's
//! `PathFollower` neither plans for its body nor moves it. Answered here:
//!
//! - what it is: `GetRunSpeed` (its gait's; a walk is a slower run, not `IN_WALK`),
//!   `GetWalkSpeed`, `GetDesiredSpeed`, `IsRunning`, `GetStepHeight`, `GetMaxJumpHeight`,
//!   `GetDeathDropHeight`, `IsAbleToClimb`, `IsAbleToJumpAcrossGaps` (its [`Measures`]),
//!   `IsOnGround` (the player's `FL_ONGROUND`, read once a tick) and `GetGroundNormal` (up);
//! - what it is told: `Approach` and `DriveTo` (where to go), `FaceTowards` (where to look),
//!   `Jump`, `JumpAcrossGap` and `ClimbUpToLedge`, kept as what it was [`Asked`] this tick, which
//!   its VInputs turn into keys (`vinputs_bind`): the SDK's presses the keys itself, relative to
//!   where the player looks, which is what the VInputs do with a target and a look;
//! - what it is doing: `IsClimbingOrJumping`, `IsClimbingUpToLedge`, `IsJumpingAcrossGap`, and
//!   the jump or climb under way, carried on each tick until it has left the ground and landed
//!   (the SDK's `Update`);
//! - ladders: `ClimbLadder` and `DescendLadder` (the ladder named, made a [`Climb`] by its VInputs,
//!   which reads it from the path followed: `nb_player::ladder`) and `IsUsingLadder` (from the
//!   moment it is asked until the climb is over), the climb's steps asked in its place each tick
//!   (the SDK's `TraverseLadder`).
//!
//! Left to the engine's plain `ILocomotion`, as the SDK's `PlayerLocomotion` leaves them to it:
//! the stuck monitor (`Approach` is passed on, so its move request timer runs; `IsStuck`,
//! `GetStuckDuration`, `ClearStuckStatus` and `OnStuck` are its own, by TF2's rule: no headway of
//! 100 units in the time a tenth of its desired speed would take), `GetFeet` (the player's
//! origin), `IsAreaTraversable`, `IsPotentiallyTraversable`, `HasPotentialGap`, `IsGap` and
//! `IsEntityTraversable` (each reads the answers above through the component).
//!
//! Not the SDK's: the gap jump's velocity set outright, and `IsClimbPossible`'s wait for a stuck
//! bot (a climb its path asks for is made).
//!
//! Re-entered (the engine asks one slot while another answers), every method reads and writes
//! whole values through `Cell`s: nothing is borrowed across a call out.

use crate::nb_player::component::{Call, Entity, Locomotion, Reply, Vector, Want};
use crate::nb_player::ladder::{Body, Climb, Way};
use crate::nb_player::measures::Measures;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

/// How long a jump is a jump whatever it stands on (the SDK's `m_jumpTimer`).
pub const JUMP_TIME: f64 = 0.5;
/// How far ahead it looks along a jump or a climb while in the air.
const FACE_AHEAD: f32 = 100.0;
/// A walk against a run (the SDK's 100 against 230 is a game's; half is TF2's bots').
const WALK_SHARE: f32 = 0.5;

/// Straight up: the ground under a player, as the SDK's `PlayerLocomotion` first had it.
static UP: Vector = Vector([0.0, 0.0, 1.0]);

/// The slots it answers: every other is the plain `ILocomotion`'s.
const OWN: [&str; 23] = [
    "Approach",
    "DriveTo",
    "ClimbUpToLedge",
    "ClimbLadder",
    "DescendLadder",
    "IsUsingLadder",
    "JumpAcrossGap",
    "Jump",
    "IsClimbingOrJumping",
    "IsClimbingUpToLedge",
    "IsJumpingAcrossGap",
    "IsRunning",
    "GetDesiredSpeed",
    "IsOnGround",
    "GetGroundNormal",
    "FaceTowards",
    "IsAbleToJumpAcrossGaps",
    "IsAbleToClimb",
    "GetStepHeight",
    "GetMaxJumpHeight",
    "GetDeathDropHeight",
    "GetRunSpeed",
    "GetWalkSpeed",
];

/// What it was asked since its tick began.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Asked {
    /// Where `Approach` sent it, or nowhere: nothing moved it.
    pub goal: Option<Vector>,
    /// Where it was turned to face.
    pub face: Option<Vector>,
    /// Whether that facing is a jump's or a climb's, which nothing else it looks at outranks.
    pub face_matters: bool,
    /// Whether it was told to jump.
    pub jump: bool,
    /// Whether its facing is the point itself, up or down (a ladder's), not only that way across
    /// the ground.
    pub pitched: bool,
    /// Whether it lets go of the ladder it is on: its jump key, held.
    pub let_go: bool,
    /// Whether it crouches: a climb up into a crouch area.
    pub crouch: bool,
}

/// A jump across a gap or up to a ledge, under way.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Leap {
    across_gap: bool,
    landing: Vector,
    left_ground: bool,
}

/// A bot player's locomotion: see the module.
#[derive(Debug)]
pub struct PlayerLocomotion {
    measures: Cell<Measures>,
    run_speed: Cell<f32>,
    on_ground: Cell<bool>,
    now: Cell<f64>,
    asked: Cell<Asked>,
    /// When its jump stops being one whatever it stands on; none while it is not jumping.
    jump_until: Cell<Option<f64>>,
    leap: Cell<Option<Leap>>,
    /// Whether the game holds it on a ladder this tick (`MOVETYPE_LADDER`).
    on_ladder: Cell<bool>,
    /// The ladder `ClimbLadder` or `DescendLadder` named, by its address, not yet made a climb.
    ladder_asked: Cell<Option<(usize, Way)>>,
    /// The climb under way.
    climb: Cell<Option<Climb>>,
    /// How often each slot was called, where it is audited: then it takes every slot.
    audit: Option<RefCell<BTreeMap<&'static str, u64>>>,
}

fn toward(from: Vector, to: Vector) -> Option<[f32; 2]> {
    let (x, y) = (to.0[0] - from.0[0], to.0[1] - from.0[1]);
    let length = x.hypot(y);
    (length > f32::EPSILON).then(|| [x / length, y / length])
}

impl PlayerLocomotion {
    /// A locomotion that runs at `speed`, of these measures, standing, asked nothing.
    pub fn new(speed: f32, measures: Measures) -> PlayerLocomotion {
        PlayerLocomotion {
            measures: Cell::new(measures),
            run_speed: Cell::new(speed.max(0.0)),
            on_ground: Cell::new(true),
            now: Cell::new(0.0),
            asked: Cell::new(Asked::default()),
            jump_until: Cell::new(None),
            leap: Cell::new(None),
            on_ladder: Cell::new(false),
            ladder_asked: Cell::new(None),
            climb: Cell::new(None),
            audit: None,
        }
    }

    /// The same, taking every slot an override may take and counting each call ([`counts`]): what
    /// shows which slots the engine asks, answered here or left to the plain `ILocomotion`.
    ///
    /// [`counts`]: PlayerLocomotion::counts
    pub fn audited(speed: f32, measures: Measures) -> PlayerLocomotion {
        PlayerLocomotion {
            audit: Some(RefCell::new(BTreeMap::new())),
            ..PlayerLocomotion::new(speed, measures)
        }
    }

    /// Its gait's speed from now on: a run's or a walk's, never below none.
    pub fn set_run_speed(&self, speed: f32) {
        self.run_speed.set(speed.max(0.0));
    }

    /// How high it jumps, by its measures.
    pub fn max_jump_height(&self) -> f32 {
        self.measures.get().max_jump_height()
    }

    /// Its measures from now on.
    pub fn set_measures(&self, measures: Measures) {
        self.measures.set(measures);
    }

    /// A tick begins at `now`: whether the player stands on something and whether the game holds
    /// it on a ladder, and nothing asked yet.
    pub fn begin_tick(&self, now: f64, on_ground: bool, on_ladder: bool) {
        self.now.set(now);
        self.on_ground.set(on_ground);
        self.on_ladder.set(on_ladder);
        self.asked.set(Asked::default());
    }

    /// The ladder `ClimbLadder` or `DescendLadder` named since, by its address, and which way:
    /// taken, for its VInputs to make a climb of ([`start_climb`]).
    ///
    /// [`start_climb`]: PlayerLocomotion::start_climb
    pub fn take_ladder_asked(&self) -> Option<(usize, Way)> {
        self.ladder_asked.take()
    }

    /// Climbs as `climb` says from now on, or uses no ladder (none: the ladder asked could not be
    /// read).
    pub fn start_climb(&self, climb: Option<Climb>) {
        self.climb.set(climb);
    }

    /// Whether it uses a ladder: asked to, or climbing (the SDK's `IsUsingLadder`).
    pub fn using_ladder(&self) -> bool {
        self.ladder_asked.get().is_some() || self.climb.get().is_some()
    }

    /// The tick's end, the player's feet at `feet` and its eyes at `eye`: a jump or a climb
    /// under way is carried on (the SDK's `Update`), and what it was asked this tick is handed
    /// over, the next beginning from nothing.
    pub fn end_tick(&self, feet: Vector, eye: Vector) -> Asked {
        if let Some(mut climb) = self.climb.get() {
            let measures = self.measures.get();
            let body = Body {
                feet,
                eye,
                on_ladder: self.on_ladder.get(),
                step_height: measures.step_height(),
                max_jump_height: measures.max_jump_height(),
            };
            let step = climb.step(self.now.get(), &body);
            self.climb.set(step.map(|_| climb));
            if let Some(step) = step {
                // the follower waits on a ladder used: what the climb asks is all it is asked
                self.asked.set(Asked {
                    goal: step.goal,
                    face: step.face,
                    face_matters: step.face.is_some(),
                    jump: false,
                    pitched: step.pitched,
                    let_go: step.jump,
                    crouch: step.crouch,
                });
                return self.asked.take();
            }
        }
        if let Some(mut leap) = self.leap.get() {
            if leap.left_ground {
                // in the air: it faces into the jump, and back on the ground it is over
                if let Some([x, y]) = toward(feet, leap.landing) {
                    let ahead = [
                        eye.0[0] + FACE_AHEAD * x,
                        eye.0[1] + FACE_AHEAD * y,
                        eye.0[2],
                    ];
                    self.ask(|asked| {
                        asked.face = Some(Vector(ahead));
                        asked.face_matters = true;
                    });
                }
                self.leap.set((!self.on_ground.get()).then_some(leap));
            } else {
                // it has not left the ground yet: a jump that came to nothing is made again
                if !self.jumping() {
                    self.start_jump();
                }
                leap.left_ground = !self.on_ground.get();
                self.leap.set(Some(leap));
            }
            self.ask(|asked| asked.goal = Some(leap.landing));
        }
        self.asked.take()
    }

    /// How often each slot was called, by its name, in name order; empty unless audited.
    pub fn counts(&self) -> Vec<(&'static str, u64)> {
        self.audit
            .as_ref()
            .map(|counts| counts.borrow().iter().map(|(k, v)| (*k, *v)).collect())
            .unwrap_or_default()
    }

    /// The count is borrowed only here, never across a call out.
    fn count(&self, name: &'static str) {
        if let Some(counts) = &self.audit {
            *counts.borrow_mut().entry(name).or_insert(0) += 1;
        }
    }

    fn ask(&self, change: impl FnOnce(&mut Asked)) {
        let mut asked = self.asked.get();
        change(&mut asked);
        self.asked.set(asked);
    }

    fn start_jump(&self) {
        self.jump_until.set(Some(self.now.get() + JUMP_TIME));
        self.ask(|asked| asked.jump = true);
    }

    /// The SDK's `IsClimbingOrJumping`: a jump is one until its time is up and it stands again.
    fn jumping(&self) -> bool {
        let Some(until) = self.jump_until.get() else {
            return false;
        };
        if self.now.get() >= until && self.on_ground.get() {
            self.jump_until.set(None);
            return false;
        }
        true
    }
}

impl Locomotion for PlayerLocomotion {
    fn answers(&self, name: &str) -> bool {
        self.audit.is_some() || OWN.contains(&name)
    }

    fn any(&self, name: &'static str, _: Call<'_>, _: Want) -> Option<Reply> {
        self.count(name);
        None
    }

    /// Kept, and left to the plain `ILocomotion` too: its move request timer, which its stuck
    /// monitor reads.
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

    fn climb_up_to_ledge(&self, landing: Vector, _: Vector, _: Option<Entity>) -> Option<bool> {
        self.count("ClimbUpToLedge");
        if !self.measures.get().climbs() {
            return Some(false);
        }
        self.start_jump();
        self.leap.set(Some(Leap {
            across_gap: false,
            landing,
            left_ground: false,
        }));
        Some(true)
    }

    fn jump_across_gap(&self, landing: Vector, _: Vector) -> Option<()> {
        self.count("JumpAcrossGap");
        self.start_jump();
        self.ask(|asked| {
            asked.face = Some(landing);
            asked.face_matters = true;
        });
        self.leap.set(Some(Leap {
            across_gap: true,
            landing,
            left_ground: false,
        }));
        Some(())
    }

    fn climb_ladder(&self, ladder: usize, _: usize) -> Option<()> {
        self.count("ClimbLadder");
        self.ladder_asked.set(Some((ladder, Way::Up)));
        Some(())
    }

    fn descend_ladder(&self, ladder: usize, _: usize) -> Option<()> {
        self.count("DescendLadder");
        self.ladder_asked.set(Some((ladder, Way::Down)));
        Some(())
    }

    fn is_using_ladder(&self) -> Option<bool> {
        self.count("IsUsingLadder");
        Some(self.using_ladder())
    }

    fn jump(&self) -> Option<()> {
        self.count("Jump");
        self.start_jump();
        Some(())
    }

    fn is_climbing_or_jumping(&self) -> Option<bool> {
        self.count("IsClimbingOrJumping");
        Some(self.jumping())
    }

    fn is_climbing_up_to_ledge(&self) -> Option<bool> {
        self.count("IsClimbingUpToLedge");
        Some(self.leap.get().is_some_and(|leap| !leap.across_gap))
    }

    fn is_jumping_across_gap(&self) -> Option<bool> {
        self.count("IsJumpingAcrossGap");
        Some(self.leap.get().is_some_and(|leap| leap.across_gap))
    }

    fn is_running(&self) -> Option<bool> {
        self.count("IsRunning");
        Some(true)
    }

    fn desired_speed(&self) -> Option<f32> {
        self.count("GetDesiredSpeed");
        Some(self.run_speed.get())
    }

    fn is_on_ground(&self) -> Option<bool> {
        self.count("IsOnGround");
        Some(self.on_ground.get())
    }

    fn ground_normal(&self) -> Option<&'static Vector> {
        self.count("GetGroundNormal");
        Some(&UP)
    }

    /// Kept: a point at the height of its eyes is its VInputs' to make of it.
    fn face_towards(&self, target: Vector) -> Option<()> {
        self.count("FaceTowards");
        self.ask(|asked| {
            if !asked.face_matters {
                asked.face = Some(target);
            }
        });
        Some(())
    }

    fn is_able_to_jump_across_gaps(&self) -> Option<bool> {
        self.count("IsAbleToJumpAcrossGaps");
        Some(self.measures.get().jumps_gaps())
    }

    fn is_able_to_climb(&self) -> Option<bool> {
        self.count("IsAbleToClimb");
        Some(self.measures.get().climbs())
    }

    fn step_height(&self) -> Option<f32> {
        self.count("GetStepHeight");
        Some(self.measures.get().step_height())
    }

    fn max_jump_height(&self) -> Option<f32> {
        self.count("GetMaxJumpHeight");
        Some(self.measures.get().max_jump_height())
    }

    fn death_drop_height(&self) -> Option<f32> {
        self.count("GetDeathDropHeight");
        Some(self.measures.get().death_drop_height())
    }

    fn run_speed(&self) -> Option<f32> {
        self.count("GetRunSpeed");
        Some(self.run_speed.get())
    }

    fn walk_speed(&self) -> Option<f32> {
        self.count("GetWalkSpeed");
        Some(self.run_speed.get() * WALK_SHARE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nb_player::component::Implementation;
    use crate::nb_player::component_slots::{plan, Kind};
    use crate::nb_player::ladder::Ladder;
    use crate::nb_player::measures::RawMeasures;
    use std::rc::Rc;

    const APPROACH: usize = 46;
    const CLIMB_UP_TO_LEDGE: usize = 48;
    const JUMP_ACROSS_GAP: usize = 49;
    const JUMP: usize = 50;
    const IS_CLIMBING_OR_JUMPING: usize = 51;
    const IS_ON_GROUND: usize = 63;
    const GET_GROUND_NORMAL: usize = 65;
    const FACE_TOWARDS: usize = 73;
    const GET_RUN_SPEED: usize = 82;
    const GET_WALK_SPEED: usize = 83;
    const CLIMB_LADDER: usize = 68;
    const DESCEND_LADDER: usize = 69;
    const IS_USING_LADDER: usize = 70;
    const IS_STUCK: usize = 95;

    const FEET: Vector = Vector([0.0, 0.0, 0.0]);
    const EYE: Vector = Vector([0.0, 0.0, 64.0]);
    const LEDGE: Vector = Vector([40.0, 0.0, 50.0]);
    const AHEAD: Vector = Vector([1.0, 0.0, 0.0]);

    fn legs() -> (Rc<PlayerLocomotion>, Implementation) {
        let loco = Rc::new(PlayerLocomotion::new(300.0, Measures::PLAYER));
        (loco.clone(), Implementation::Locomotion(loco))
    }

    fn jumping(implementation: &Implementation) -> Option<Reply> {
        implementation.dispatch(IS_CLIMBING_OR_JUMPING, Call::Nothing)
    }

    #[test]
    fn test_answers_its_own_slots_and_leaves_the_stuck_monitor_to_the_engine() {
        let (loco, _) = legs();
        let taken: Vec<_> = plan(Kind::Locomotion, |name| loco.answers(name))
            .iter()
            .map(|slot| slot.name)
            .collect();
        assert_eq!(taken.len(), OWN.len());
        for name in OWN {
            assert!(taken.contains(&name), "{name}");
        }
        for name in [
            "IsStuck",
            "GetStuckDuration",
            "Update",
            "IsEntityTraversable",
        ] {
            assert!(!loco.answers(name), "{name} is the plain ILocomotion's");
        }
    }

    #[test]
    fn test_audited_takes_every_slot_and_counts_each_call() {
        let loco = Rc::new(PlayerLocomotion::audited(300.0, Measures::PLAYER));
        let all = plan(Kind::Locomotion, |_| true).len();
        assert_eq!(plan(Kind::Locomotion, |name| loco.answers(name)).len(), all);
        let implementation = Implementation::Locomotion(loco.clone());
        for _ in 0..3 {
            assert_eq!(implementation.dispatch(IS_STUCK, Call::Nothing), None);
        }
        implementation.dispatch(IS_ON_GROUND, Call::Nothing);
        implementation.dispatch(APPROACH, Call::VectorFloat(FEET, 1.0));
        assert_eq!(
            loco.counts(),
            vec![("Approach", 1), ("IsOnGround", 1), ("IsStuck", 3)]
        );
        assert!(
            legs().0.counts().is_empty(),
            "one not audited counts nothing"
        );
    }

    #[test]
    fn test_approach_keeps_the_goal_and_leaves_the_call_to_the_component() {
        let (loco, implementation) = legs();
        let goal = Vector([10.0, 20.0, 30.0]);
        assert_eq!(
            implementation.dispatch(APPROACH, Call::VectorFloat(goal, 1.0)),
            None
        );
        assert_eq!(loco.end_tick(FEET, EYE).goal, Some(goal));
    }

    #[test]
    fn test_end_tick_hands_over_what_was_asked_and_the_next_begins_from_nothing() {
        let (loco, implementation) = legs();
        let at = Vector([1.0, 2.0, 3.0]);
        implementation.dispatch(APPROACH, Call::VectorFloat(at, 1.0));
        assert_eq!(
            implementation.dispatch(FACE_TOWARDS, Call::Vector(at)),
            Some(Reply::Handled)
        );
        assert_eq!(
            implementation.dispatch(JUMP, Call::Nothing),
            Some(Reply::Handled)
        );
        let asked = Asked {
            goal: Some(at),
            face: Some(at),
            face_matters: false,
            jump: true,
            ..Asked::default()
        };
        assert_eq!(loco.end_tick(FEET, EYE), asked);
        loco.begin_tick(0.1, true, false);
        assert_eq!(loco.end_tick(FEET, EYE), Asked::default());
    }

    #[test]
    fn test_is_on_ground_answers_the_ticks_reading() {
        let (loco, implementation) = legs();
        let asked = || implementation.dispatch(IS_ON_GROUND, Call::Nothing);
        assert_eq!(asked(), Some(Reply::Bool(true)));
        loco.begin_tick(0.0, false, false);
        assert_eq!(asked(), Some(Reply::Bool(false)));
    }

    #[test]
    fn test_ground_normal_is_straight_up() {
        let (_, implementation) = legs();
        assert_eq!(
            implementation.dispatch(GET_GROUND_NORMAL, Call::Nothing),
            Some(Reply::Fixed(&UP))
        );
    }

    #[test]
    fn test_set_run_speed_a_walk_is_a_slower_run_and_never_below_none() {
        let (loco, implementation) = legs();
        let speed = |slot| implementation.dispatch(slot, Call::Nothing);
        assert_eq!(speed(GET_RUN_SPEED), Some(Reply::Float(300.0)));
        assert_eq!(speed(GET_WALK_SPEED), Some(Reply::Float(150.0)));
        loco.set_run_speed(-5.0);
        assert_eq!(speed(GET_RUN_SPEED), Some(Reply::Float(0.0)));
    }

    #[test]
    fn test_jump_is_one_for_its_time_and_until_it_lands() {
        let (loco, implementation) = legs();
        loco.begin_tick(10.0, true, false);
        assert_eq!(jumping(&implementation), Some(Reply::Bool(false)));
        implementation.dispatch(JUMP, Call::Nothing);
        assert_eq!(jumping(&implementation), Some(Reply::Bool(true)));
        loco.begin_tick(10.0 + JUMP_TIME - 0.1, true, false);
        assert_eq!(
            jumping(&implementation),
            Some(Reply::Bool(true)),
            "on the ground still, its time not up: it has not left yet"
        );
        loco.begin_tick(10.0 + JUMP_TIME + 0.1, false, false);
        assert_eq!(
            jumping(&implementation),
            Some(Reply::Bool(true)),
            "in the air"
        );
        loco.begin_tick(10.0 + JUMP_TIME + 0.2, true, false);
        assert_eq!(jumping(&implementation), Some(Reply::Bool(false)), "landed");
    }

    #[test]
    fn test_climb_up_to_ledge_is_refused_by_legs_that_do_not_climb() {
        let raw = RawMeasures {
            step_height: 18.0,
            max_jump_height: 57.0,
            death_drop_height: 200.0,
            hull_width: 32.0,
            stand_height: 72.0,
            crouch_height: 36.0,
            solid_mask: 1,
            climbs: false,
            jumps_gaps: true,
        };
        let measures = Measures::new(raw).expect("measures of lengths");
        let loco = Rc::new(PlayerLocomotion::new(300.0, measures));
        let implementation = Implementation::Locomotion(loco.clone());
        let call = Call::VectorVectorEntity(LEDGE, AHEAD, None);
        assert_eq!(
            implementation.dispatch(CLIMB_UP_TO_LEDGE, call),
            Some(Reply::Bool(false))
        );
        assert!(!loco.end_tick(FEET, EYE).jump);
    }

    #[test]
    fn test_climb_up_to_ledge_jumps_and_makes_for_the_landing_until_it_has_landed() {
        let (loco, implementation) = legs();
        loco.begin_tick(0.0, true, false);
        let call = Call::VectorVectorEntity(LEDGE, AHEAD, None);
        assert_eq!(
            implementation.dispatch(CLIMB_UP_TO_LEDGE, call),
            Some(Reply::Bool(true))
        );
        let asked = loco.end_tick(FEET, EYE);
        assert!(asked.jump, "it jumps");
        assert_eq!(asked.goal, Some(LEDGE), "toward the landing");

        // in the air: it faces along the climb, whatever else it would look at
        loco.begin_tick(0.2, false, false);
        let asked = loco.end_tick(FEET, EYE);
        assert_eq!(asked.goal, Some(LEDGE));
        assert_eq!(asked.face, None, "it has only now left the ground");
        loco.begin_tick(0.3, false, false);
        let asked = loco.end_tick(FEET, EYE);
        assert_eq!(asked.face, Some(Vector([100.0, 0.0, 64.0])));
        assert!(asked.face_matters);

        // landed: the climb is over, and nothing more is asked of it
        loco.begin_tick(0.9, true, false);
        loco.end_tick(LEDGE, EYE);
        loco.begin_tick(1.0, true, false);
        assert_eq!(loco.end_tick(LEDGE, EYE), Asked::default());
    }

    #[test]
    fn test_a_leap_that_never_left_the_ground_jumps_again_once_its_jump_is_over() {
        let (loco, implementation) = legs();
        loco.begin_tick(0.0, true, false);
        implementation.dispatch(JUMP_ACROSS_GAP, Call::VectorVector(LEDGE, AHEAD));
        let asked = loco.end_tick(FEET, EYE);
        assert!(asked.jump && asked.face_matters);
        assert_eq!(asked.face, Some(LEDGE), "it looks where it lands");
        loco.begin_tick(0.1, true, false);
        assert!(!loco.end_tick(FEET, EYE).jump, "its jump is under way");
        loco.begin_tick(JUMP_TIME + 0.1, true, false);
        assert!(loco.end_tick(FEET, EYE).jump, "still standing: again");
    }

    #[test]
    fn test_face_towards_does_not_turn_it_from_a_jumps_landing() {
        let (loco, implementation) = legs();
        loco.begin_tick(0.0, true, false);
        implementation.dispatch(JUMP_ACROSS_GAP, Call::VectorVector(LEDGE, AHEAD));
        implementation.dispatch(FACE_TOWARDS, Call::Vector(Vector([0.0, 9.0, 0.0])));
        assert_eq!(loco.end_tick(FEET, EYE).face, Some(LEDGE));
    }

    fn ladder() -> Ladder {
        Ladder {
            top: Vector([0.0, 0.0, 80.0]),
            bottom: Vector([0.0, 0.0, 0.0]),
            normal: [0.0, -1.0],
            dismount: Vector([0.0, 20.0, 80.0]),
            crouch_top: false,
        }
    }

    #[test]
    fn test_climb_ladder_uses_a_ladder_from_the_moment_it_is_asked() {
        let (loco, implementation) = legs();
        let using = || implementation.dispatch(IS_USING_LADDER, Call::Nothing);
        assert_eq!(using(), Some(Reply::Bool(false)));
        assert_eq!(
            implementation.dispatch(CLIMB_LADDER, Call::Ladder(0x1000, 0x2000)),
            Some(Reply::Handled)
        );
        assert_eq!(
            using(),
            Some(Reply::Bool(true)),
            "asked: the follower waits on it"
        );
        assert_eq!(loco.take_ladder_asked(), Some((0x1000, Way::Up)));
        loco.start_climb(None);
        assert_eq!(
            using(),
            Some(Reply::Bool(false)),
            "a ladder that could not be read"
        );
        implementation.dispatch(DESCEND_LADDER, Call::Ladder(0x1000, 0x2000));
        assert_eq!(loco.take_ladder_asked(), Some((0x1000, Way::Down)));
    }

    #[test]
    fn test_end_tick_on_a_climb_asks_what_the_climb_asks_and_nothing_else() {
        let (loco, implementation) = legs();
        loco.start_climb(Some(Climb::new(ladder(), Way::Up)));
        loco.begin_tick(0.0, false, true);
        implementation.dispatch(APPROACH, Call::VectorFloat(LEDGE, 1.0));
        implementation.dispatch(JUMP, Call::Nothing);
        loco.end_tick(Vector([0.0, -18.0, 0.0]), Vector([0.0, -18.0, 64.0]));
        loco.begin_tick(0.1, false, true);
        let asked = loco.end_tick(Vector([0.0, -18.0, 30.0]), Vector([0.0, -18.0, 94.0]));
        let up = Vector([0.0, 82.0, 230.0]);
        assert_eq!(
            asked,
            Asked {
                goal: Some(up),
                face: Some(up),
                face_matters: true,
                jump: false,
                pitched: true,
                let_go: false,
                crouch: false
            }
        );
        assert!(loco.using_ladder());
    }

    #[test]
    fn test_end_tick_on_a_climb_into_a_crouch_area_asks_it_to_crouch() {
        let (loco, _) = legs();
        let crouching = Ladder {
            crouch_top: true,
            ..ladder()
        };
        loco.start_climb(Some(Climb::new(crouching, Way::Up)));
        loco.begin_tick(0.0, false, true);
        loco.end_tick(Vector([0.0, -18.0, 0.0]), Vector([0.0, -18.0, 64.0]));
        loco.begin_tick(0.1, false, true);
        assert!(
            loco.end_tick(Vector([0.0, -18.0, 30.0]), Vector([0.0, -18.0, 94.0]))
                .crouch
        );
    }

    #[test]
    fn test_end_tick_a_climb_over_uses_no_ladder_and_asks_as_before() {
        let (loco, _) = legs();
        loco.start_climb(Some(Climb::new(ladder(), Way::Up)));
        loco.begin_tick(0.0, false, true);
        loco.end_tick(Vector([0.0, -18.0, 0.0]), EYE);
        loco.begin_tick(0.1, false, false);
        assert_eq!(
            loco.end_tick(Vector([0.0, -18.0, 30.0]), EYE),
            Asked::default(),
            "slipped off"
        );
        assert!(!loco.using_ladder());
    }

    #[test]
    fn test_toward_is_none_for_a_point_straight_above() {
        assert_eq!(toward(FEET, EYE), None);
        assert_eq!(toward(FEET, LEDGE), Some([1.0, 0.0]));
    }
}
