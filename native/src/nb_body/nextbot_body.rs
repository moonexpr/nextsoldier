//! A CLuaNextBot's `IBody`, in Rust: `CLuaNextBotBody` holds its hull and posture, picks what
//! its animation plays each tick, and keeps what its head is asked to look at. It is
//! `base_nextbot2`'s `sv_body.lua` moved here, with what touches the entity asked through
//! [`Anatomy`] and what a class has its say over asked through [`Style`].
//!
//! Its head is turned by the clients (`nextsoldier.body.gaze`): the body only decides where it
//! looks, as `body::attention` does for a bot player, so it cannot tell whether the head has
//! arrived and leaves `IsHeadAimingOnTarget`, `IsHeadSteady` and `GetHeadSteadyDuration` to the
//! engine's own.

use crate::debug::nextbot_debug::{self, Debugger, Request, NEXTBOT_LOOK_AT};
use crate::nb_attention::attention::{Attention, Lifetime, Point, Significance};
use crate::nb_body::look::Aimed;
use crate::nb_player::component::{Body, Entity, Vector};
use std::cell::{Cell, RefCell};
use std::ffi::CStr;
use std::rc::Rc;

/// IBody's `PostureType`.
pub const STAND: i32 = 0;
/// See [`STAND`].
pub const CROUCH: i32 = 1;
/// How fast its head turns, in degrees a second (`nextsoldier.body.gaze`'s `TURN_RATE`).
pub const HEAD_TURN_RATE: f32 = 130.0;
/// How high a crouching player's hull is, which a bot's is unless its class says otherwise.
pub const CROUCH_HEIGHT: f32 = 36.0;
/// How long off the ground its feet count as a jump, and how long of that it plays the jump's
/// start before the fall.
pub const AIRBORNE: f64 = 0.1;
/// See [`AIRBORNE`].
pub const JUMP_START_TIME: f64 = 0.2;
/// The key a head's request to look at a place is kept under, apart from every entity's.
pub const PLACE: u32 = 0;
/// The SDK's `ACT_INVALID`: the activity of a body that has started none.
pub const ACT_INVALID: i32 = -1;

/// A phase of a jump, as its acts are named.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JumpPhase {
    /// Leaving the ground.
    Start,
    /// Falling.
    Float,
}

/// An act and how fast to play it; none for the sequence's own pace.
pub type Animation = (i32, Option<f32>);

/// A motion under way that moves it while its path waits (a ledge climbed, a gap jumped).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Climb {
    /// What its body plays, when it plays anything of its own for it.
    pub animation: Option<Animation>,
    /// Whether it plays its jump.
    pub jumps: bool,
    /// When it began.
    pub began: f64,
}

/// What the body does to its entity and asks of it.
pub trait Anatomy {
    /// Game time, in seconds.
    fn now(&self) -> f64;
    /// Whether its feet are on the ground.
    fn on_ground(&self) -> bool;
    /// Whether it is moving across the ground.
    fn moving(&self) -> bool;
    /// Plays `activity`.
    fn start_activity(&self, activity: i32);
    /// Plays its animation at `rate` times its own pace.
    fn set_playback_rate(&self, rate: f32);
    /// Advances its animation a frame.
    fn frame_advance(&self);
    /// Moves its animation's feet to its speed.
    fn body_move_xy(&self);
    /// Sets its hull.
    fn set_collision_bounds(&self, mins: Vector, maxs: Vector);
    /// The key `entity`'s request to look at it is kept under.
    fn key_of(&self, entity: Entity) -> u32;
    /// What `nb_debug` writes through, and whose body this is; none where nothing is debugged.
    fn debugger(&self) -> Option<(&dyn Debugger, Entity)> {
        None
    }
    /// Where its eyes are, asked only for `nb_debug`'s drawing.
    fn eyes(&self) -> Option<Vector> {
        None
    }
}

/// What a class has its say over in a body.
pub trait Style {
    /// The climb under way, if one is.
    fn climb(&self) -> Option<Climb>;
    /// Whether it plays out a death sequence and nothing else.
    fn dying(&self) -> bool;
    /// What it reads of its model is read again, if the model has changed.
    fn refresh(&self);
    /// Where its upper body aims, each tick before its animation.
    fn aim(&self, now: f64);
    /// Whether its feet off the ground are a jump.
    fn plays_jump(&self) -> bool;
    /// The act its model plays for `phase` of a jump, holding what it holds.
    fn jump_act(&self, phase: JumpPhase) -> Option<i32>;
    /// The animation its class asks for now, if it does.
    fn class_animation(&self) -> Option<Animation>;
    /// Its own animation: its profile's, else a player model's acts for its hold type.
    fn default_animation(&self) -> Animation;
}

/// Why a body could not be made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// A hull is wider than nothing, and taller standing than crouching, which is taller than
    /// nothing.
    Hull,
    /// A solid mask is not negative.
    Mask,
}

/// How its body stands: a hull and what it collides with, which no other value can be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    mins: Vector,
    maxs: Vector,
    crouch: f32,
    solid_mask: i32,
}

impl Frame {
    /// A hull from `mins` to `maxs`, `crouch` high crouching (more than nothing and less than
    /// standing; wider than nothing), and the mask of what it collides with.
    pub fn new(mins: Vector, maxs: Vector, crouch: f32, solid_mask: i32) -> Result<Frame, Refused> {
        let wide = maxs.0[0] > mins.0[0] && maxs.0[1] > mins.0[1];
        if !(wide && crouch > 0.0 && crouch < maxs.0[2]) {
            return Err(Refused::Hull);
        }
        if solid_mask < 0 {
            return Err(Refused::Mask);
        }
        Ok(Frame {
            mins,
            maxs,
            crouch,
            solid_mask,
        })
    }

    fn width(&self) -> f32 {
        self.maxs.0[0] - self.mins.0[0]
    }

    fn height(&self, crouching: bool) -> f32 {
        if crouching {
            self.crouch
        } else {
            self.maxs.0[2]
        }
    }
}

/// A CLuaNextBot's `IBody`.
pub struct CLuaNextBotBody {
    anatomy: Rc<dyn Anatomy>,
    style: Rc<dyn Style>,
    frame: Frame,
    crouching: Cell<bool>,
    arousal: Cell<i32>,
    /// When its feet left the ground, none on it.
    air_since: Cell<Option<f64>>,
    /// When it last ticked: it ticks once a game time, however many ask (the engine's update
    /// and its entity's `BodyUpdate` may both).
    ticked: Cell<Option<f64>>,
    /// The activity it last started (`ACT_INVALID`, none): what the engine's `GetActivity`
    /// answers. On a NextBot that is this body's, so it is never asked of the anatomy, whose
    /// `GetActivity` (GMod's) comes straight back here.
    activity: Cell<i32>,
    /// What its head is asked to look at, shared with its vision (`share_attention`).
    attention: Rc<RefCell<Attention>>,
}

impl CLuaNextBotBody {
    /// A body of `frame`, its hull set standing.
    pub fn new(anatomy: Rc<dyn Anatomy>, style: Rc<dyn Style>, frame: Frame) -> CLuaNextBotBody {
        anatomy.set_collision_bounds(frame.mins, frame.maxs);
        CLuaNextBotBody {
            anatomy,
            style,
            frame,
            crouching: Cell::new(false),
            activity: Cell::new(ACT_INVALID),
            arousal: Cell::new(0),
            air_since: Cell::new(None),
            ticked: Cell::new(None),
            attention: Rc::new(RefCell::new(Attention::new())),
        }
    }

    /// Whether its hull is a crouching player's.
    pub fn is_crouching(&self) -> bool {
        self.crouching.get()
    }

    /// Crouches or stands, its hull with it.
    pub fn set_crouching(&self, crouching: bool) {
        if crouching == self.crouching.get() {
            return;
        }
        self.crouching.set(crouching);
        let mut maxs = self.frame.maxs;
        maxs.0[2] = self.frame.height(crouching);
        self.anatomy.set_collision_bounds(self.frame.mins, maxs);
    }

    /// Its attention, for its vision to share.
    pub fn attention(&self) -> Rc<RefCell<Attention>> {
        Rc::clone(&self.attention)
    }

    /// Asks its head to look at `point`, kept under `key`, at `priority`, for `seconds` more
    /// than none. A lifetime that is not more than none is no request.
    pub fn attend(&self, key: u32, point: Point, priority: i32, seconds: f64) {
        self.attend_for(key, point, priority, seconds, "");
    }

    /// [`CLuaNextBotBody::attend`] for `reason`, which `nb_debug LOOK_AT` writes as
    /// PlayerBody::AimHeadTowards does a request it takes (its attention takes every one: a
    /// lesser one waits its turn), and nothing of one that renews the point it has under `key`.
    fn attend_for(&self, key: u32, point: Point, priority: i32, seconds: f64, reason: &str) {
        let Some(lifetime) = Lifetime::new(seconds) else {
            return;
        };
        let now = self.anatomy.now();
        let was = self.attention.borrow().asked(now, key);
        self.attention
            .borrow_mut()
            .track(now, key, point, priority, lifetime);
        let Some((debug, me)) = self.anatomy.debugger() else {
            return;
        };
        if !debug.is_debugging(me, NEXTBOT_LOOK_AT) {
            return;
        }
        let renewed = was.is_some_and(|was| {
            let apart = (0..3).map(|i| (was[i] - point[i]).powi(2)).sum::<f64>();
            apart < 1.0
        });
        let at = Vector(point.map(|axis| axis as f32));
        nextbot_debug::aim_head(
            debug,
            now,
            me,
            Request::Point(at),
            if renewed {
                Aimed::Renewed
            } else {
                Aimed::Taken
            },
            Significance::of_priority(priority).look_priority(),
            seconds as f32,
            reason,
        );
    }

    /// What PlayerBody::Upkeep draws of a head under `nb_debug LOOK_AT`, of what this body
    /// knows of its head: an arrow from its eyes to its focus (green for an entity's). Its head
    /// is turned by the clients, so it draws no way ahead, no steady circle and no SIGHTED IN.
    fn debug_head(&self, now: f64, interval: f32) {
        let Some((debug, me)) = self.anatomy.debugger() else {
            return;
        };
        if !debug.is_debugging(me, NEXTBOT_LOOK_AT) {
            return;
        }
        let (Some(eye), Some((key, point, _))) = (
            self.anatomy.eyes(),
            self.attention.borrow_mut().focus_request(now),
        ) else {
            return;
        };
        let head = nextbot_debug::Head {
            eye,
            forward: None,
            steady_for: None,
            target: Some(Vector(point.map(|axis| axis as f32))),
            subject: key != PLACE,
            sighted_in: false,
            newly_sighted_in: false,
            // the engine's own IsHeadSteady, which this body leaves it, is always so
            steady: true,
        };
        nextbot_debug::head_upkeep(debug, now, me, interval, &head);
    }

    /// What its head looks at now, by its key and the point; none while it looks at nothing.
    pub fn focus(&self) -> Option<(u32, Point)> {
        let now = self.anatomy.now();
        self.attention.borrow_mut().focus(now)
    }

    /// Forgets what is kept under `key` (an entity removed).
    pub fn forget(&self, key: u32) {
        self.attention.borrow_mut().forget(key);
    }

    /// What it plays in the air: its jump's start at first, then the fall, off the ground
    /// [`AIRBORNE`] or more (a step's bump is no jump), or in a climb that jumps.
    fn air_animation(&self, climb: Option<Climb>, now: f64) -> Option<i32> {
        let since = match climb {
            Some(climb) if !climb.jumps => return None,
            Some(climb) => climb.began,
            None if self.anatomy.on_ground() || !self.style.plays_jump() => {
                self.air_since.set(None);
                return None;
            }
            None => {
                let since = self.air_since.get().unwrap_or(now);
                self.air_since.set(Some(since));
                if now - since < AIRBORNE {
                    return None;
                }
                since
            }
        };
        let phase = if now - since < JUMP_START_TIME {
            JumpPhase::Start
        } else {
            JumpPhase::Float
        };
        self.style.jump_act(phase)
    }

    /// What it plays now: a climb's own, its jump in the air, its class's, else its own.
    fn animation(&self, now: f64) -> Animation {
        let climb = self.style.climb();
        if let Some(animation) = climb.and_then(|s| s.animation) {
            return animation;
        }
        if let Some(act) = self.air_animation(climb, now) {
            return (act, Some(1.0));
        }
        self.style
            .class_animation()
            .unwrap_or_else(|| self.style.default_animation())
    }

    /// Plays `activity`, and keeps it as the one it plays.
    fn play(&self, activity: i32) {
        self.anatomy.start_activity(activity);
        self.activity.set(activity);
    }

    /// Each tick: a climb's animation, its jump in the air, its class's, else its own;
    /// moving, its feet keep to its speed. A death sequence plays out alone.
    pub fn tick(&self) {
        let now = self.anatomy.now();
        let last = self.ticked.replace(Some(now));
        if last == Some(now) {
            return;
        }
        self.style.refresh();
        if self.style.dying() {
            self.anatomy.frame_advance();
            return;
        }
        self.style.aim(now);
        // a first tick's shapes last as a tenth of a second's would
        self.debug_head(now, last.map_or(0.1, |last| (now - last) as f32));
        let (activity, rate) = self.animation(now);
        if self.activity.get() != activity {
            self.play(activity);
        }
        if let Some(rate) = rate {
            self.anatomy.set_playback_rate(rate);
        }
        if self.anatomy.moving() {
            self.anatomy.body_move_xy();
        } else {
            self.anatomy.frame_advance();
        }
    }
}

impl Body for CLuaNextBotBody {
    fn answers(&self, name: &str) -> bool {
        matches!(
            name,
            "Reset"
                | "Update"
                | "AimHeadTowardsEntity"
                | "AimHeadTowards"
                | "GetMaxHeadAngularVelocity"
                | "StartActivity"
                | "GetActivity"
                | "SetDesiredPosture"
                | "GetDesiredPosture"
                | "GetActualPosture"
                | "IsPostureMobile"
                | "IsPostureChanging"
                | "SetArousal"
                | "GetArousal"
                | "GetHullWidth"
                | "GetHullHeight"
                | "GetStandHullHeight"
                | "GetCrouchHullHeight"
                | "GetSolidMask"
        )
    }

    fn reset(&self) -> Option<()> {
        self.set_crouching(false);
        self.arousal.set(0);
        self.air_since.set(None);
        self.ticked.set(None);
        self.activity.set(ACT_INVALID);
        *self.attention.borrow_mut() = Attention::new();
        Some(())
    }

    fn update(&self, _interval: f32) -> Option<()> {
        self.tick();
        Some(())
    }

    fn aim_head_towards_entity(
        &self,
        subject: Option<Entity>,
        priority: i32,
        duration: f32,
        _reason: Option<&CStr>,
    ) -> Option<()> {
        let _ = (subject, priority, duration);
        // the entity's eyes are the entity's to say (`Anatomy` has none of them): the binding
        // asks this body to `attend` them
        None
    }

    fn aim_head_towards(
        &self,
        at: Vector,
        priority: i32,
        duration: f32,
        reason: Option<&CStr>,
    ) -> Option<()> {
        let point = [at.0[0] as f64, at.0[1] as f64, at.0[2] as f64];
        let reason = reason.map(CStr::to_string_lossy).unwrap_or_default();
        self.attend_for(PLACE, point, priority, duration as f64, &reason);
        Some(())
    }

    fn max_head_angular_velocity(&self) -> Option<f32> {
        Some(HEAD_TURN_RATE)
    }

    fn start_activity(&self, activity: i32, _flags: u32) -> Option<bool> {
        self.play(activity);
        Some(true)
    }

    fn activity(&self) -> Option<i32> {
        Some(self.activity.get())
    }

    /// It stands or crouches, at once; it sits and lies no more than its model does.
    fn set_desired_posture(&self, posture: i32) -> Option<()> {
        match posture {
            STAND => self.set_crouching(false),
            CROUCH => self.set_crouching(true),
            _ => return None,
        }
        Some(())
    }

    fn desired_posture(&self) -> Option<i32> {
        Some(if self.crouching.get() { CROUCH } else { STAND })
    }

    fn actual_posture(&self) -> Option<i32> {
        self.desired_posture()
    }

    fn is_posture_mobile(&self) -> Option<bool> {
        Some(true)
    }

    fn is_posture_changing(&self) -> Option<bool> {
        Some(false)
    }

    fn set_arousal(&self, arousal: i32) -> Option<()> {
        self.arousal.set(arousal);
        Some(())
    }

    fn arousal(&self) -> Option<i32> {
        Some(self.arousal.get())
    }

    fn hull_width(&self) -> Option<f32> {
        Some(self.frame.width())
    }

    fn hull_height(&self) -> Option<f32> {
        Some(self.frame.height(self.crouching.get()))
    }

    fn stand_hull_height(&self) -> Option<f32> {
        Some(self.frame.height(false))
    }

    fn crouch_hull_height(&self) -> Option<f32> {
        Some(self.frame.crouch)
    }

    fn solid_mask(&self) -> Option<i32> {
        Some(self.frame.solid_mask)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STANDING: i32 = 100;
    const WALKING: i32 = 101;
    const JUMP_START: i32 = 200;
    const JUMP_FLOAT: i32 = 201;
    const CLIMB: i32 = 300;
    const CLASSY: i32 = 400;

    #[derive(Default)]
    struct Scene {
        now: Cell<f64>,
        on_ground: Cell<bool>,
        moving: Cell<bool>,
        started: RefCell<Vec<i32>>,
        rates: RefCell<Vec<f32>>,
        advanced: Cell<u32>,
        moved: Cell<u32>,
        bounds: RefCell<Vec<(Vector, Vector)>>,
        climb: Cell<Option<Climb>>,
        dying: Cell<bool>,
        plays_jump: Cell<bool>,
        class: Cell<Option<Animation>>,
        refreshed: Cell<u32>,
        aimed: RefCell<Vec<f64>>,
    }

    impl Anatomy for Scene {
        fn now(&self) -> f64 {
            self.now.get()
        }
        fn on_ground(&self) -> bool {
            self.on_ground.get()
        }
        fn moving(&self) -> bool {
            self.moving.get()
        }
        fn start_activity(&self, activity: i32) {
            self.started.borrow_mut().push(activity);
        }
        fn set_playback_rate(&self, rate: f32) {
            self.rates.borrow_mut().push(rate);
        }
        fn frame_advance(&self) {
            self.advanced.set(self.advanced.get() + 1);
        }
        fn body_move_xy(&self) {
            self.moved.set(self.moved.get() + 1);
        }
        fn set_collision_bounds(&self, mins: Vector, maxs: Vector) {
            self.bounds.borrow_mut().push((mins, maxs));
        }
        fn key_of(&self, entity: Entity) -> u32 {
            entity.raw() as u32
        }
    }

    impl Style for Scene {
        fn climb(&self) -> Option<Climb> {
            self.climb.get()
        }
        fn dying(&self) -> bool {
            self.dying.get()
        }
        fn refresh(&self) {
            self.refreshed.set(self.refreshed.get() + 1);
        }
        fn aim(&self, now: f64) {
            self.aimed.borrow_mut().push(now);
        }
        fn plays_jump(&self) -> bool {
            self.plays_jump.get()
        }
        fn jump_act(&self, phase: JumpPhase) -> Option<i32> {
            Some(match phase {
                JumpPhase::Start => JUMP_START,
                JumpPhase::Float => JUMP_FLOAT,
            })
        }
        fn class_animation(&self) -> Option<Animation> {
            self.class.get()
        }
        fn default_animation(&self) -> Animation {
            (
                if self.moving.get() { WALKING } else { STANDING },
                Some(1.0),
            )
        }
    }

    fn frame() -> Frame {
        Frame::new(
            Vector([-10.0, -10.0, 0.0]),
            Vector([10.0, 10.0, 72.0]),
            CROUCH_HEIGHT,
            33636363,
        )
        .expect("a hull")
    }

    fn body() -> (Rc<Scene>, CLuaNextBotBody) {
        let scene = Rc::new(Scene::default());
        scene.on_ground.set(true);
        scene.plays_jump.set(true);
        let body = CLuaNextBotBody::new(scene.clone(), scene.clone(), frame());
        (scene, body)
    }

    #[test]
    fn test_frame_refuses_what_is_no_hull_or_no_mask() {
        let (lo, hi) = (Vector([-10.0, -10.0, 0.0]), Vector([10.0, 10.0, 72.0]));
        assert_eq!(Frame::new(hi, lo, 36.0, 1), Err(Refused::Hull));
        assert_eq!(
            Frame::new(lo, Vector([10.0, 10.0, 20.0]), 36.0, 1),
            Err(Refused::Hull),
            "crouching as tall as it stands"
        );
        assert_eq!(
            Frame::new(lo, hi, 0.0, 1),
            Err(Refused::Hull),
            "crouching to nothing"
        );
        assert_eq!(
            Frame::new(lo, hi, 80.0, 1),
            Err(Refused::Hull),
            "taller crouching"
        );
        assert_eq!(Frame::new(lo, hi, 36.0, -1), Err(Refused::Mask));
        assert!(Frame::new(lo, hi, 36.0, 0).is_ok());
    }

    #[test]
    fn test_hull_a_class_may_crouch_to_its_own_height() {
        let (lo, hi) = (Vector([-10.0, -10.0, 0.0]), Vector([10.0, 10.0, 72.0]));
        let scene = Rc::new(Scene::default());
        let frame = Frame::new(lo, hi, 48.0, 0).expect("a hull");
        let body = CLuaNextBotBody::new(scene.clone(), scene, frame);
        body.set_crouching(true);
        assert_eq!(body.crouch_hull_height(), Some(48.0));
        assert_eq!(body.hull_height(), Some(48.0));
    }

    #[test]
    fn test_new_sets_its_hull_standing() {
        let (scene, _) = body();
        assert_eq!(
            scene.bounds.borrow()[..],
            [(Vector([-10.0, -10.0, 0.0]), Vector([10.0, 10.0, 72.0]))]
        );
    }

    #[test]
    fn test_hull_answers_stand_and_crouch() {
        let (_, body) = body();
        assert_eq!(body.hull_width(), Some(20.0));
        assert_eq!(body.stand_hull_height(), Some(72.0));
        assert_eq!(body.crouch_hull_height(), Some(CROUCH_HEIGHT));
        assert_eq!(body.hull_height(), Some(72.0));
        assert_eq!(body.solid_mask(), Some(33636363));
    }

    #[test]
    fn test_set_desired_posture_crouching_shortens_the_hull_and_standing_restores_it() {
        let (scene, body) = body();
        assert_eq!(body.set_desired_posture(CROUCH), Some(()));
        assert!(body.is_crouching());
        assert_eq!(body.hull_height(), Some(CROUCH_HEIGHT));
        assert_eq!(body.actual_posture(), Some(CROUCH));
        assert_eq!(
            scene.bounds.borrow().last().map(|b| b.1 .0[2]),
            Some(CROUCH_HEIGHT)
        );
        assert_eq!(body.set_desired_posture(STAND), Some(()));
        assert_eq!(scene.bounds.borrow().last().map(|b| b.1 .0[2]), Some(72.0));
    }

    #[test]
    fn test_set_desired_posture_the_same_one_sets_no_hull_again() {
        let (scene, body) = body();
        body.set_desired_posture(STAND);
        assert_eq!(scene.bounds.borrow().len(), 1);
    }

    #[test]
    fn test_set_desired_posture_it_does_not_sit_or_lie() {
        let (_, body) = body();
        assert_eq!(body.set_desired_posture(2), None);
        assert_eq!(body.set_desired_posture(3), None);
        assert_eq!(body.desired_posture(), Some(STAND));
    }

    #[test]
    fn test_posture_is_never_changing_and_always_mobile() {
        let (_, body) = body();
        assert_eq!(body.is_posture_changing(), Some(false));
        assert_eq!(body.is_posture_mobile(), Some(true));
    }

    #[test]
    fn test_arousal_is_kept() {
        let (_, body) = body();
        assert_eq!(body.arousal(), Some(0));
        body.set_arousal(2);
        assert_eq!(body.arousal(), Some(2));
    }

    #[test]
    fn test_start_activity_plays_it() {
        let (scene, body) = body();
        assert_eq!(body.start_activity(77, 0), Some(true));
        assert_eq!(body.activity(), Some(77));
        assert_eq!(scene.started.borrow()[..], [77]);
    }

    #[test]
    fn test_activity_before_any_is_started_is_none_playing() {
        let (_, body) = body();
        assert_eq!(body.activity(), Some(ACT_INVALID));
    }

    #[test]
    fn test_reset_forgets_the_activity_it_started() {
        let (_, body) = body();
        body.start_activity(77, 0);
        body.reset();
        assert_eq!(body.activity(), Some(ACT_INVALID));
    }

    #[test]
    fn test_aim_head_towards_a_place_is_kept_for_its_lifetime() {
        let (scene, body) = body();
        assert_eq!(
            body.aim_head_towards(Vector([1.0, 2.0, 3.0]), 1, 2.0, None),
            Some(())
        );
        assert_eq!(body.focus(), Some((PLACE, [1.0, 2.0, 3.0])));
        scene.now.set(3.0);
        assert_eq!(body.focus(), None, "its time ran out");
    }

    #[test]
    fn test_aim_head_towards_a_more_pressing_request_takes_it() {
        let (_, body) = body();
        body.attend(7, [1.0, 0.0, 0.0], 0, 5.0);
        body.aim_head_towards(Vector([0.0, 9.0, 0.0]), 3, 5.0, None);
        assert_eq!(body.focus(), Some((PLACE, [0.0, 9.0, 0.0])));
    }

    #[test]
    fn test_attend_a_lifetime_of_none_is_no_request() {
        let (_, body) = body();
        body.attend(7, [1.0, 0.0, 0.0], 5, 0.0);
        body.attend(7, [1.0, 0.0, 0.0], 5, -1.0);
        body.attend(7, [1.0, 0.0, 0.0], 5, f64::NAN);
        assert_eq!(body.focus(), None);
    }

    #[test]
    fn test_forget_drops_what_was_kept_under_a_key() {
        let (_, body) = body();
        body.attend(7, [1.0, 0.0, 0.0], 5, 5.0);
        body.forget(7);
        assert_eq!(body.focus(), None);
    }

    #[test]
    fn test_aim_head_towards_entity_is_left_to_the_binding() {
        let (_, body) = body();
        assert_eq!(
            body.aim_head_towards_entity(Entity::from_raw(4), 1, 1.0, None),
            None
        );
    }

    #[test]
    fn test_head_steadiness_is_left_to_the_engine() {
        let (_, body) = body();
        assert!(!Body::answers(&body, "IsHeadSteady"));
        assert!(!Body::answers(&body, "IsHeadAimingOnTarget"));
        assert!(!Body::answers(&body, "GetHeadSteadyDuration"));
        assert_eq!(body.max_head_angular_velocity(), Some(HEAD_TURN_RATE));
    }

    #[test]
    fn test_tick_plays_its_own_animation_standing_and_walking() {
        let (scene, body) = body();
        body.tick();
        assert_eq!(body.activity().expect("an activity"), STANDING);
        assert_eq!(scene.advanced.get(), 1, "standing: its frame advances");
        scene.moving.set(true);
        scene.now.set(0.1);
        body.tick();
        assert_eq!(body.activity().expect("an activity"), WALKING);
        assert_eq!(scene.moved.get(), 1, "moving: its feet keep to its speed");
        assert_eq!(scene.rates.borrow()[..], [1.0, 1.0]);
    }

    #[test]
    fn test_tick_twice_in_one_game_time_is_one_tick() {
        let (scene, body) = body();
        scene.now.set(2.0);
        body.tick();
        body.tick();
        assert_eq!(scene.advanced.get(), 1, "its frame advances once");
        assert_eq!(scene.refreshed.get(), 1);
        scene.now.set(2.1);
        body.tick();
        assert_eq!(scene.advanced.get(), 2);
    }

    #[test]
    fn test_tick_an_activity_already_playing_is_not_started_again() {
        let (scene, body) = body();
        body.tick();
        scene.now.set(0.1);
        body.tick();
        assert_eq!(scene.started.borrow()[..], [STANDING]);
    }

    #[test]
    fn test_tick_its_class_has_its_say_before_its_own() {
        let (scene, body) = body();
        scene.class.set(Some((CLASSY, None)));
        body.tick();
        assert_eq!(body.activity().expect("an activity"), CLASSY);
        assert!(
            scene.rates.borrow().is_empty(),
            "no rate asked: its own pace"
        );
    }

    #[test]
    fn test_tick_the_model_is_refreshed_and_the_class_aims_first() {
        let (scene, body) = body();
        scene.now.set(4.5);
        body.tick();
        assert_eq!(scene.refreshed.get(), 1);
        assert_eq!(scene.aimed.borrow()[..], [4.5]);
    }

    #[test]
    fn test_tick_a_death_sequence_plays_alone() {
        let (scene, body) = body();
        scene.dying.set(true);
        body.tick();
        assert_eq!(scene.advanced.get(), 1);
        assert!(scene.started.borrow().is_empty());
        assert!(scene.aimed.borrow().is_empty());
    }

    #[test]
    fn test_tick_a_climb_plays_its_own_animation() {
        let (scene, body) = body();
        scene.climb.set(Some(Climb {
            animation: Some((CLIMB, Some(0.5))),
            jumps: false,
            began: 0.0,
        }));
        body.tick();
        assert_eq!(body.activity().expect("an activity"), CLIMB);
        assert_eq!(scene.rates.borrow()[..], [0.5]);
    }

    #[test]
    fn test_tick_a_climb_that_jumps_plays_its_jump_start_then_the_fall() {
        let (scene, body) = body();
        scene.climb.set(Some(Climb {
            animation: None,
            jumps: true,
            began: 1.0,
        }));
        scene.now.set(1.1);
        body.tick();
        assert_eq!(body.activity().expect("an activity"), JUMP_START);
        scene.now.set(1.3);
        body.tick();
        assert_eq!(body.activity().expect("an activity"), JUMP_FLOAT);
    }

    #[test]
    fn test_tick_a_climb_that_does_not_jump_plays_the_class_or_its_own() {
        let (scene, body) = body();
        scene.on_ground.set(false);
        scene.climb.set(Some(Climb {
            animation: None,
            jumps: false,
            began: 0.0,
        }));
        scene.now.set(5.0);
        body.tick();
        assert_eq!(
            body.activity().expect("an activity"),
            STANDING,
            "no jump in a climb that is none"
        );
    }

    #[test]
    fn test_tick_feet_off_the_ground_are_a_jump_only_after_a_moment() {
        let (scene, body) = body();
        scene.on_ground.set(false);
        scene.now.set(10.0);
        body.tick();
        assert_eq!(
            body.activity().expect("an activity"),
            STANDING,
            "a step's bump is no jump"
        );
        scene.now.set(10.15);
        body.tick();
        assert_eq!(body.activity().expect("an activity"), JUMP_START);
        scene.now.set(10.25);
        body.tick();
        assert_eq!(body.activity().expect("an activity"), JUMP_FLOAT);
        scene.on_ground.set(true);
        scene.now.set(10.3);
        body.tick();
        assert_eq!(body.activity().expect("an activity"), STANDING);
    }

    #[test]
    fn test_tick_a_class_that_does_not_play_jumps_never_does() {
        let (scene, body) = body();
        scene.plays_jump.set(false);
        scene.on_ground.set(false);
        scene.now.set(10.0);
        body.tick();
        scene.now.set(11.0);
        body.tick();
        assert_eq!(body.activity().expect("an activity"), STANDING);
    }

    #[test]
    fn test_reset_stands_calms_and_looks_at_nothing() {
        let (_, body) = body();
        body.set_crouching(true);
        body.set_arousal(2);
        body.attend(7, [1.0, 0.0, 0.0], 5, 5.0);
        assert_eq!(body.reset(), Some(()));
        assert!(!body.is_crouching());
        assert_eq!(body.arousal(), Some(0));
        assert_eq!(body.focus(), None);
    }

    #[test]
    fn test_update_is_a_tick() {
        let (scene, body) = body();
        assert_eq!(body.update(0.1), Some(()));
        assert_eq!(scene.refreshed.get(), 1);
    }
}
