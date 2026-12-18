//! The interface a bot player's components are written to: `Locomotion`, `Body` and `Vision`, each
//! a trait with a method per slot of `ILocomotion`, `IBody` and `IVision` a implementation may
//! answer (`component_slots::SLOTS`, which this table is). As `Act` is to an Action, these are to a
//! component: plain Rust over plain values, with no vtable, pointer, Lua stack or layout in them.
//!
//! A method answering `None` leaves the call to the component's own slot, as an implementation's
//! method answering nil does. Only the methods `answers` names are installed (`override_bind`),
//! so a method overridden but not named is never called.
//!
//! Methods take `&self`: the engine may call a component again while it answers (a Lua
//! method asking the bot what its own locomotion says), so a component that keeps state keeps
//! it behind a `Cell` or `RefCell` of its own and says what it does when re-entered.
//!
//! An implementation either overrides the typed methods (a component in Rust) or answers
//! every one through `any`, by the slot's name (`override_bind`'s `LuaComponent`: a Lua table).

use crate::nb_player::component_slots::{slot, Kind, Shape, Slot};
use std::ffi::CStr;
use std::rc::Rc;

pub use crate::utils::types::{Entity, Vector};

/// What a slot is called with, past the component itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Call<'a> {
    Nothing,
    Float(f32),
    Int(i32),
    Vector(Vector),
    VectorFloat(Vector, f32),
    Entity(Option<Entity>),
    EntityInt(Option<Entity>, i32),
    IntUint(i32, u32),
    /// What it aims at, its LookAtPriorityType, its duration and its reason.
    AimEntity(Option<Entity>, i32, f32, Option<&'a CStr>),
    AimVector(Vector, i32, f32, Option<&'a CStr>),
    VectorVector(Vector, Vector),
    VectorVectorEntity(Vector, Vector, Option<Entity>),
    /// A nav ladder and the nav area it is left for, by their addresses: what a component in
    /// Rust looks up, never reads (`ClimbLadder`, `DescendLadder`).
    Ladder(usize, usize),
}

/// What a slot answers when the component answers it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reply {
    /// A slot returning nothing: the component did all of it.
    Handled,
    Bool(bool),
    Float(f32),
    Int(i32),
    /// A slot returning a reference: a vector that outlives every call.
    Fixed(&'static Vector),
}

/// Which `Reply` a slot answers with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Want {
    Handled,
    Bool,
    Float,
    Int,
    Fixed,
}

/// A method's answer type, and its `Reply`.
pub trait Returned: Sized {
    const WANT: Want;
    fn from_reply(reply: Reply) -> Option<Self>;
    fn into_reply(self) -> Reply;
}

impl Returned for () {
    const WANT: Want = Want::Handled;
    fn from_reply(reply: Reply) -> Option<Self> {
        matches!(reply, Reply::Handled).then_some(())
    }
    fn into_reply(self) -> Reply {
        Reply::Handled
    }
}

macro_rules! returned {
    ($ty:ty, $want:ident) => {
        impl Returned for $ty {
            const WANT: Want = Want::$want;
            fn from_reply(reply: Reply) -> Option<Self> {
                match reply {
                    Reply::$want(value) => Some(value),
                    _ => None,
                }
            }
            fn into_reply(self) -> Reply {
                Reply::$want(self)
            }
        }
    };
}
returned!(bool, Bool);
returned!(f32, Float);
returned!(i32, Int);
returned!(&'static Vector, Fixed);

/// Each component's trait and its dispatch, and `SLOTS`, from one table: a slot's index in its
/// class's vtable, its name in Lua, its shape (what the engine calls it with), its method, and
/// the `Call` its arguments make.
macro_rules! components {
    ($(
        $kind:ident, $dispatch:ident {
            $( $index:literal $name:ident $shape:ident
                fn $method:ident ( $($arg:ident : $ty:ty),* ) -> $ret:ty = [$($call:tt)*]; )*
        }
    )*) => {
        $(
            #[doc = concat!("A bot player's `I", stringify!($kind), "`, answered in Rust or Lua.")]
            pub trait $kind {
                /// Whether it answers the slot named `name` (its Lua name): only those are
                /// installed.
                fn answers(&self, name: &str) -> bool;

                /// Every slot, by its name, for an implementation that answers by name; what
                /// each typed method answers unless overridden. None: the component's own.
                fn any(&self, name: &'static str, call: Call<'_>, want: Want) -> Option<Reply> {
                    let _ = (name, call, want);
                    None
                }

                $(
                    #[doc = concat!("`", stringify!($name), "`.")]
                    fn $method(&self, $($arg: $ty),*) -> Option<$ret> {
                        self.any(stringify!($name), $($call)*, <$ret as Returned>::WANT)
                            .and_then(<$ret as Returned>::from_reply)
                    }
                )*
            }

            /// The typed method for the slot at `index` of its class's vtable, called with
            /// `call`. A call not of the slot's shape is the binding's fault, and panics.
            fn $dispatch(component: &dyn $kind, index: usize, call: Call<'_>) -> Option<Reply> {
                match (index, call) {
                    $( ($index, $($call)*) => component.$method($($arg),*).map(Returned::into_reply), )*
                    (index, call) => panic!(
                        "{} slot {index} is not called with {call:?}",
                        stringify!($kind)
                    ),
                }
            }
        )*

        /// Every slot an override may take. Those returning a reference to what changes or a known
        /// entity (`GetVelocity`, `GetPrimaryKnownThreat`) are left out: nothing outside the
        /// engine has anything for them to point at. `GetGroundNormal` answers a fixed vector.
        pub const SLOTS: &[Slot] = &[
            $( $( slot(Kind::$kind, $index, stringify!($name), Shape::$shape), )* )*
        ];
    };
}

components! {
    Locomotion, dispatch_locomotion {
        42 Reset Void fn reset() -> () = [Call::Nothing];
        43 Update Void fn update(interval: f32) -> () = [Call::Float(interval)];
        46 Approach VoidVectorFloat fn approach(goal: Vector, weight: f32) -> () = [Call::VectorFloat(goal, weight)];
        47 DriveTo VoidVector fn drive_to(pos: Vector) -> () = [Call::Vector(pos)];
        48 ClimbUpToLedge BoolVectorVectorEntity fn climb_up_to_ledge(landing: Vector, forward: Vector, obstacle: Option<Entity>) -> bool = [Call::VectorVectorEntity(landing, forward, obstacle)];
        49 JumpAcrossGap VoidVectorVector fn jump_across_gap(landing: Vector, forward: Vector) -> () = [Call::VectorVector(landing, forward)];
        50 Jump Void fn jump() -> () = [Call::Nothing];
        51 IsClimbingOrJumping Bool fn is_climbing_or_jumping() -> bool = [Call::Nothing];
        52 IsClimbingUpToLedge Bool fn is_climbing_up_to_ledge() -> bool = [Call::Nothing];
        53 IsJumpingAcrossGap Bool fn is_jumping_across_gap() -> bool = [Call::Nothing];
        54 IsScrambling Bool fn is_scrambling() -> bool = [Call::Nothing];
        55 Run Void fn run() -> () = [Call::Nothing];
        56 Walk Void fn walk() -> () = [Call::Nothing];
        57 Stop Void fn stop() -> () = [Call::Nothing];
        58 IsRunning Bool fn is_running() -> bool = [Call::Nothing];
        59 SetDesiredSpeed VoidFloat fn set_desired_speed(speed: f32) -> () = [Call::Float(speed)];
        60 GetDesiredSpeed Float fn desired_speed() -> f32 = [Call::Nothing];
        61 SetSpeedLimit VoidFloat fn set_speed_limit(limit: f32) -> () = [Call::Float(limit)];
        62 GetSpeedLimit Float fn speed_limit() -> f32 = [Call::Nothing];
        63 IsOnGround Bool fn is_on_ground() -> bool = [Call::Nothing];
        65 GetGroundNormal VectorRef fn ground_normal() -> &'static Vector = [Call::Nothing];
        66 GetGroundSpeed Float fn ground_speed() -> f32 = [Call::Nothing];
        68 ClimbLadder VoidLadder fn climb_ladder(ladder: usize, dismount: usize) -> () = [Call::Ladder(ladder, dismount)];
        69 DescendLadder VoidLadder fn descend_ladder(ladder: usize, dismount: usize) -> () = [Call::Ladder(ladder, dismount)];
        70 IsUsingLadder Bool fn is_using_ladder() -> bool = [Call::Nothing];
        73 FaceTowards VoidVector fn face_towards(target: Vector) -> () = [Call::Vector(target)];
        76 IsAbleToJumpAcrossGaps Bool fn is_able_to_jump_across_gaps() -> bool = [Call::Nothing];
        77 IsAbleToClimb Bool fn is_able_to_climb() -> bool = [Call::Nothing];
        79 GetStepHeight Float fn step_height() -> f32 = [Call::Nothing];
        80 GetMaxJumpHeight Float fn max_jump_height() -> f32 = [Call::Nothing];
        81 GetDeathDropHeight Float fn death_drop_height() -> f32 = [Call::Nothing];
        82 GetRunSpeed Float fn run_speed() -> f32 = [Call::Nothing];
        83 GetWalkSpeed Float fn walk_speed() -> f32 = [Call::Nothing];
        84 GetMaxAcceleration Float fn max_acceleration() -> f32 = [Call::Nothing];
        85 GetMaxDeceleration Float fn max_deceleration() -> f32 = [Call::Nothing];
        87 GetSpeed Float fn speed() -> f32 = [Call::Nothing];
        90 GetTraversableSlopeLimit Float fn traversable_slope_limit() -> f32 = [Call::Nothing];
        94 IsEntityTraversable BoolEntityInt fn is_entity_traversable(entity: Option<Entity>, when: i32) -> bool = [Call::EntityInt(entity, when)];
        95 IsStuck Bool fn is_stuck() -> bool = [Call::Nothing];
        96 GetStuckDuration Float fn stuck_duration() -> f32 = [Call::Nothing];
        98 IsAttemptingToMove Bool fn is_attempting_to_move() -> bool = [Call::Nothing];
        99 ShouldCollideWith BoolEntity fn should_collide_with(entity: Option<Entity>) -> bool = [Call::Entity(entity)];
    }
    Body, dispatch_body {
        42 Reset Void fn reset() -> () = [Call::Nothing];
        43 Update Void fn update(interval: f32) -> () = [Call::Float(interval)];
        // overloads: MSVC puts the later declaration first
        49 AimHeadTowardsEntity AimEntity fn aim_head_towards_entity(subject: Option<Entity>, priority: i32, duration: f32, reason: Option<&CStr>) -> () = [Call::AimEntity(subject, priority, duration, reason)];
        50 AimHeadTowards AimVector fn aim_head_towards(at: Vector, priority: i32, duration: f32, reason: Option<&CStr>) -> () = [Call::AimVector(at, priority, duration, reason)];
        51 IsHeadAimingOnTarget Bool fn is_head_aiming_on_target() -> bool = [Call::Nothing];
        52 IsHeadSteady Bool fn is_head_steady() -> bool = [Call::Nothing];
        53 GetHeadSteadyDuration Float fn head_steady_duration() -> f32 = [Call::Nothing];
        57 GetMaxHeadAngularVelocity Float fn max_head_angular_velocity() -> f32 = [Call::Nothing];
        58 StartActivity BoolIntInt fn start_activity(activity: i32, flags: u32) -> bool = [Call::IntUint(activity, flags)];
        60 GetActivity Int fn activity() -> i32 = [Call::Nothing];
        63 SetDesiredPosture VoidInt fn set_desired_posture(posture: i32) -> () = [Call::Int(posture)];
        64 GetDesiredPosture Int fn desired_posture() -> i32 = [Call::Nothing];
        67 GetActualPosture Int fn actual_posture() -> i32 = [Call::Nothing];
        68 IsActualPosture BoolInt fn is_actual_posture(posture: i32) -> bool = [Call::Int(posture)];
        69 IsPostureMobile Bool fn is_posture_mobile() -> bool = [Call::Nothing];
        70 IsPostureChanging Bool fn is_posture_changing() -> bool = [Call::Nothing];
        71 SetArousal VoidInt fn set_arousal(arousal: i32) -> () = [Call::Int(arousal)];
        72 GetArousal Int fn arousal() -> i32 = [Call::Nothing];
        74 GetHullWidth Float fn hull_width() -> f32 = [Call::Nothing];
        75 GetHullHeight Float fn hull_height() -> f32 = [Call::Nothing];
        76 GetStandHullHeight Float fn stand_hull_height() -> f32 = [Call::Nothing];
        77 GetCrouchHullHeight Float fn crouch_hull_height() -> f32 = [Call::Nothing];
        80 GetSolidMask Int fn solid_mask() -> i32 = [Call::Nothing];
        81 GetCollisionGroup Int fn collision_group() -> i32 = [Call::Nothing];
    }
    Vision, dispatch_vision {
        42 Reset Void fn reset() -> () = [Call::Nothing];
        43 Update Void fn update(interval: f32) -> () = [Call::Float(interval)];
        49 GetTimeSinceVisible FloatInt fn time_since_visible(team: i32) -> f32 = [Call::Int(team)];
        58 GetMaxVisionRange Float fn max_vision_range() -> f32 = [Call::Nothing];
        59 GetMinRecognizeTime Float fn min_recognize_time() -> f32 = [Call::Nothing];
        62 IsIgnored BoolEntity fn is_ignored(entity: Option<Entity>) -> bool = [Call::Entity(entity)];
        63 IsVisibleEntityNoticed BoolEntity fn is_visible_entity_noticed(entity: Option<Entity>) -> bool = [Call::Entity(entity)];
        66 GetDefaultFieldOfView Float fn default_field_of_view() -> f32 = [Call::Nothing];
        67 GetFieldOfView Float fn field_of_view() -> f32 = [Call::Nothing];
        68 SetFieldOfView VoidFloat fn set_field_of_view(fov: f32) -> () = [Call::Float(fov)];
        69 IsLineOfSightClear BoolVector fn is_line_of_sight_clear(at: Vector) -> bool = [Call::Vector(at)];
        70 IsLineOfSightClearToEntity BoolEntity fn is_line_of_sight_clear_to_entity(entity: Option<Entity>) -> bool = [Call::Entity(entity)];
    }
}

/// A component's answering half, of whichever kind.
#[derive(Clone)]
pub enum Implementation {
    Locomotion(Rc<dyn Locomotion>),
    Body(Rc<dyn Body>),
    Vision(Rc<dyn Vision>),
}

impl Implementation {
    pub fn kind(&self) -> Kind {
        match self {
            Implementation::Locomotion(_) => Kind::Locomotion,
            Implementation::Body(_) => Kind::Body,
            Implementation::Vision(_) => Kind::Vision,
        }
    }

    /// Whether it answers the slot named `name`.
    pub fn answers(&self, name: &str) -> bool {
        match self {
            Implementation::Locomotion(c) => c.answers(name),
            Implementation::Body(c) => c.answers(name),
            Implementation::Vision(c) => c.answers(name),
        }
    }

    /// Its answer to the slot at `index` of its class's vtable; None: the component's own.
    pub fn dispatch(&self, index: usize, call: Call<'_>) -> Option<Reply> {
        match self {
            Implementation::Locomotion(c) => dispatch_locomotion(&**c, index, call),
            Implementation::Body(c) => dispatch_body(&**c, index, call),
            Implementation::Vision(c) => dispatch_vision(&**c, index, call),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nb_player::component_slots::{plan, UPDATE};
    use std::cell::RefCell;

    /// A call of the slot's shape, as the binding makes one.
    fn sample(slot: &Slot) -> Call<'static> {
        let (v, e) = (Vector([1.0, 2.0, 3.0]), Entity::from_raw(7));
        assert!(e.is_some());
        match slot.shape {
            Shape::Void if slot.index == UPDATE => Call::Float(0.1),
            Shape::Void | Shape::Bool | Shape::Float | Shape::Int => Call::Nothing,
            Shape::VoidFloat => Call::Float(2.5),
            Shape::VoidInt | Shape::FloatInt | Shape::BoolInt => Call::Int(3),
            Shape::VoidVector | Shape::BoolVector => Call::Vector(v),
            Shape::VoidVectorFloat => Call::VectorFloat(v, 0.5),
            Shape::BoolEntity => Call::Entity(e),
            Shape::BoolEntityInt => Call::EntityInt(e, 1),
            Shape::BoolIntInt => Call::IntUint(4, 5),
            Shape::AimEntity => Call::AimEntity(e, 2, 1.0, Some(c"look")),
            Shape::AimVector => Call::AimVector(v, 2, 1.0, None),
            Shape::VectorRef => Call::Nothing,
            Shape::VoidVectorVector => Call::VectorVector(v, v),
            Shape::BoolVectorVectorEntity => Call::VectorVectorEntity(v, v, e),
            Shape::VoidLadder => Call::Ladder(0x1000, 0x2000),
        }
    }

    static FIXED: Vector = Vector([0.0, 0.0, 1.0]);

    /// Answers every slot by name, as a Lua table does, and keeps what it was asked.
    #[derive(Default)]
    struct ByName {
        asked: RefCell<Vec<(&'static str, String, Want)>>,
    }

    impl ByName {
        fn reply(&self, name: &'static str, call: Call<'_>, want: Want) -> Option<Reply> {
            self.asked
                .borrow_mut()
                .push((name, format!("{call:?}"), want));
            Some(match want {
                Want::Handled => Reply::Handled,
                Want::Bool => Reply::Bool(true),
                Want::Float => Reply::Float(9.0),
                Want::Int => Reply::Int(9),
                Want::Fixed => Reply::Fixed(&FIXED),
            })
        }
    }

    impl Locomotion for ByName {
        fn answers(&self, _: &str) -> bool {
            true
        }
        fn any(&self, name: &'static str, call: Call<'_>, want: Want) -> Option<Reply> {
            self.reply(name, call, want)
        }
    }
    impl Body for ByName {
        fn answers(&self, _: &str) -> bool {
            true
        }
        fn any(&self, name: &'static str, call: Call<'_>, want: Want) -> Option<Reply> {
            self.reply(name, call, want)
        }
    }
    impl Vision for ByName {
        fn answers(&self, _: &str) -> bool {
            true
        }
        fn any(&self, name: &'static str, call: Call<'_>, want: Want) -> Option<Reply> {
            self.reply(name, call, want)
        }
    }

    fn implementation_of(kind: Kind, by_name: Rc<ByName>) -> Implementation {
        match kind {
            Kind::Locomotion => Implementation::Locomotion(by_name),
            Kind::Body => Implementation::Body(by_name),
            Kind::Vision => Implementation::Vision(by_name),
        }
    }

    fn want_of(shape: Shape) -> Want {
        match shape {
            Shape::Bool
            | Shape::BoolVector
            | Shape::BoolEntity
            | Shape::BoolEntityInt
            | Shape::BoolIntInt
            | Shape::BoolVectorVectorEntity
            | Shape::BoolInt => Want::Bool,
            Shape::Float | Shape::FloatInt => Want::Float,
            Shape::Int => Want::Int,
            Shape::VectorRef => Want::Fixed,
            _ => Want::Handled,
        }
    }

    #[test]
    fn test_dispatch_every_slot_reaches_its_own_name_with_its_call() {
        for slot in SLOTS {
            let by_name = Rc::new(ByName::default());
            let call = sample(slot);
            let reply = implementation_of(slot.kind, by_name.clone()).dispatch(slot.index, call);
            let asked = by_name.asked.borrow();
            assert_eq!(asked.len(), 1, "{}", slot.name);
            assert_eq!(asked[0].0, slot.name);
            assert_eq!(
                asked[0].1,
                format!("{call:?}"),
                "{}: its arguments",
                slot.name
            );
            assert_eq!(
                asked[0].2,
                want_of(slot.shape),
                "{}: what it answers",
                slot.name
            );
            assert!(reply.is_some(), "{}", slot.name);
        }
    }

    #[test]
    #[should_panic(expected = "is not called with")]
    fn test_dispatch_a_call_not_of_the_slots_shape_is_the_bindings_fault() {
        let by_name = Rc::new(ByName::default());
        Implementation::Locomotion(by_name).dispatch(63, Call::Float(1.0));
    }

    /// A component in Rust: it answers its speed and stops, and nothing else.
    struct Steady {
        stopped: std::cell::Cell<bool>,
    }

    impl Locomotion for Steady {
        fn answers(&self, name: &str) -> bool {
            matches!(name, "GetSpeed" | "Stop")
        }
        fn speed(&self) -> Option<f32> {
            Some(if self.stopped.get() { 0.0 } else { 200.0 })
        }
        fn stop(&self) -> Option<()> {
            self.stopped.set(true);
            Some(())
        }
    }

    #[test]
    fn test_dispatch_a_rust_component_answers_through_its_typed_methods() {
        let steady = Rc::new(Steady {
            stopped: false.into(),
        });
        let implementation = Implementation::Locomotion(steady.clone());
        assert_eq!(
            implementation.dispatch(87, Call::Nothing),
            Some(Reply::Float(200.0))
        );
        assert_eq!(
            implementation.dispatch(57, Call::Nothing),
            Some(Reply::Handled)
        );
        assert_eq!(
            implementation.dispatch(87, Call::Nothing),
            Some(Reply::Float(0.0))
        );
    }

    #[test]
    fn test_dispatch_what_a_component_does_not_override_is_the_components_own() {
        let implementation = Implementation::Locomotion(Rc::new(Steady {
            stopped: false.into(),
        }));
        assert_eq!(
            implementation.dispatch(82, Call::Nothing),
            None,
            "GetRunSpeed"
        );
        assert_eq!(
            implementation.dispatch(46, Call::VectorFloat(Vector([0.0; 3]), 1.0)),
            None
        );
    }

    #[test]
    fn test_plan_installs_only_what_a_component_answers() {
        let implementation = Implementation::Locomotion(Rc::new(Steady {
            stopped: false.into(),
        }));
        let names: Vec<_> = plan(implementation.kind(), |name| implementation.answers(name))
            .iter()
            .map(|s| s.name)
            .collect();
        assert_eq!(names, ["Stop", "GetSpeed"], "in vtable order");
    }

    #[test]
    fn test_returned_takes_only_its_own_reply() {
        assert_eq!(<()>::from_reply(Reply::Handled), Some(()));
        assert_eq!(bool::from_reply(Reply::Float(1.0)), None);
        assert_eq!(f32::from_reply(Reply::Float(1.5)), Some(1.5));
        assert_eq!(i32::from_reply(Reply::Bool(true)), None);
    }
}
