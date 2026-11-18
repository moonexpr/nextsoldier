//! What a CLuaNextBotPlayer's components answer from Lua: the slots of a bot player's
//! `ILocomotion`, `IBody` and `IVision` a Lua table may take over (`engine.Puppet`), as a
//! CLuaNextBot's `NEXTBOT` hooks take over its Lua base's.
//!
//! GMod's `NextBotPlayer<CGMOD_Player>` keeps the components `INextBot`'s constructor makes:
//! plain `ILocomotion`, `IBody` and `IVision`, which answer nothing of their own (TF2's
//! `NextBotPlayer<CTFPlayer>` gives `CTFBot` a `PlayerLocomotion` and a `PlayerBody` in their
//! place). A puppet is a Lua table: each method it defines takes its slot in a copy of the
//! component's vtable; every other slot stays the component's own. A method answering nil (or,
//! for one returning nothing, anything but true) leaves the call to the component's own.
//!
//! The slots are the SDK's `NextBot*Interface.h` (Valve's source-sdk-2013) as MSVC lays them
//! out: the 42 of `INextBotEventResponder` (Dota's block out), `INextBotComponent`'s `Reset`
//! (42), `Update` (43), `Upkeep` (44) and `GetBot` (45), then each class's own in declaration
//! order, a name's overloads together at its first and in reverse. The binding refuses to
//! puppet a class whose slot count is not [`Kind::slots`] in the running binary.

/// A component a Lua table can puppet.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kind {
    /// `ILocomotion`: how the bot moves.
    Locomotion,
    /// `IBody`: its head, posture, activity and hull.
    Body,
    /// `IVision`: what it sees and how far.
    Vision,
}

/// Every kind, in `INextBot`'s accessor order.
pub const KINDS: [Kind; 3] = [Kind::Locomotion, Kind::Body, Kind::Vision];

impl Kind {
    /// Its name in Lua (`engine.Puppet(ply, "locomotion", table)`).
    pub fn name(self) -> &'static str {
        match self {
            Kind::Locomotion => "locomotion",
            Kind::Body => "body",
            Kind::Vision => "vision",
        }
    }

    /// The kind named `name` in Lua, if any.
    pub fn parse(name: &[u8]) -> Option<Kind> {
        KINDS
            .into_iter()
            .find(|kind| kind.name().as_bytes() == name)
    }

    /// Its class's MSVC RTTI name in `server.dll`.
    pub fn class(self) -> &'static str {
        match self {
            Kind::Locomotion => ".?AVILocomotion@@",
            Kind::Body => ".?AVIBody@@",
            Kind::Vision => ".?AVIVision@@",
        }
    }

    /// How many slots its primary vtable has.
    pub fn slots(self) -> usize {
        match self {
            Kind::Locomotion => 102,
            Kind::Body => 82,
            Kind::Vision => 73,
        }
    }

    /// `INextBot`'s slot that hands it out: `Get{Locomotion,Body,Vision}Interface`, about
    /// `GetIntentionInterface` (50, `layout::GET_INTENTION`).
    pub fn accessor(self) -> usize {
        match self {
            Kind::Locomotion => 48,
            Kind::Body => 49,
            Kind::Vision => 51,
        }
    }

    /// Its index in [`KINDS`].
    pub fn index(self) -> usize {
        self as usize
    }
}

/// What a slot is called with and answers, `this` first; the binding has a hook per shape.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    /// `void f()`: `Update` is told the component's update interval.
    Void,
    /// `bool f() const`
    Bool,
    /// `float f() const`
    Float,
    /// `int f() const` (an `Activity`, a `PostureType`, an `ArousalType`, a mask)
    Int,
    /// `void f(float)`
    VoidFloat,
    /// `void f(int)`
    VoidInt,
    /// `void f(const Vector &)`
    VoidVector,
    /// `void f(const Vector &, float)`
    VoidVectorFloat,
    /// `bool f(const Vector &) const`
    BoolVector,
    /// `bool f(CBaseEntity *) const`, and one with a pointer after it that Lua is not told
    BoolEntity,
    /// `bool f(CBaseEntity *, int) const`
    BoolEntityInt,
    /// `bool f(int, unsigned int)`
    BoolIntInt,
    /// `float f(int) const`
    FloatInt,
    /// `void AimHeadTowards(CBaseEntity *, LookAtPriorityType, float, INextBotReply *, const char *)`
    AimEntity,
    /// `void AimHeadTowards(const Vector &, LookAtPriorityType, float, INextBotReply *, const char *)`
    AimVector,
}

/// A slot a puppet may take: its kind, index, method name in Lua and shape.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Slot {
    /// The component it belongs to.
    pub kind: Kind,
    /// Its index in the component's primary vtable.
    pub index: usize,
    /// The Lua method answering it.
    pub name: &'static str,
    /// What it is called with and answers.
    pub shape: Shape,
}

/// The slot every kind has for its destructor, which a puppet always takes: the component's
/// entry goes with it.
pub const DESTRUCTOR: usize = 0;
/// `INextBotComponent::Update`'s slot, whose hook is told the component's interval.
pub const UPDATE: usize = 43;

const fn slot(kind: Kind, index: usize, name: &'static str, shape: Shape) -> Slot {
    Slot {
        kind,
        index,
        name,
        shape,
    }
}

use Kind::{Body, Locomotion, Vision};
use Shape::*;

/// Every slot a puppet may take. Those returning a reference or a known entity
/// (`GetVelocity`, `GetPrimaryKnownThreat`) are left out: Lua has nothing for them to point at.
pub const SLOTS: &[Slot] = &[
    slot(Locomotion, 42, "Reset", Void),
    slot(Locomotion, UPDATE, "Update", Void),
    slot(Locomotion, 46, "Approach", VoidVectorFloat),
    slot(Locomotion, 47, "DriveTo", VoidVector),
    slot(Locomotion, 50, "Jump", Void),
    slot(Locomotion, 51, "IsClimbingOrJumping", Bool),
    slot(Locomotion, 54, "IsScrambling", Bool),
    slot(Locomotion, 55, "Run", Void),
    slot(Locomotion, 56, "Walk", Void),
    slot(Locomotion, 57, "Stop", Void),
    slot(Locomotion, 58, "IsRunning", Bool),
    slot(Locomotion, 59, "SetDesiredSpeed", VoidFloat),
    slot(Locomotion, 60, "GetDesiredSpeed", Float),
    slot(Locomotion, 61, "SetSpeedLimit", VoidFloat),
    slot(Locomotion, 62, "GetSpeedLimit", Float),
    slot(Locomotion, 63, "IsOnGround", Bool),
    slot(Locomotion, 66, "GetGroundSpeed", Float),
    slot(Locomotion, 70, "IsUsingLadder", Bool),
    slot(Locomotion, 73, "FaceTowards", VoidVector),
    slot(Locomotion, 76, "IsAbleToJumpAcrossGaps", Bool),
    slot(Locomotion, 77, "IsAbleToClimb", Bool),
    slot(Locomotion, 79, "GetStepHeight", Float),
    slot(Locomotion, 80, "GetMaxJumpHeight", Float),
    slot(Locomotion, 81, "GetDeathDropHeight", Float),
    slot(Locomotion, 82, "GetRunSpeed", Float),
    slot(Locomotion, 83, "GetWalkSpeed", Float),
    slot(Locomotion, 84, "GetMaxAcceleration", Float),
    slot(Locomotion, 85, "GetMaxDeceleration", Float),
    slot(Locomotion, 87, "GetSpeed", Float),
    slot(Locomotion, 90, "GetTraversableSlopeLimit", Float),
    slot(Locomotion, 94, "IsEntityTraversable", BoolEntityInt),
    slot(Locomotion, 95, "IsStuck", Bool),
    slot(Locomotion, 96, "GetStuckDuration", Float),
    slot(Locomotion, 98, "IsAttemptingToMove", Bool),
    slot(Locomotion, 99, "ShouldCollideWith", BoolEntity),
    slot(Body, 42, "Reset", Void),
    slot(Body, UPDATE, "Update", Void),
    // overloads: MSVC puts the later declaration first
    slot(Body, 49, "AimHeadTowardsEntity", AimEntity),
    slot(Body, 50, "AimHeadTowards", AimVector),
    slot(Body, 51, "IsHeadAimingOnTarget", Bool),
    slot(Body, 52, "IsHeadSteady", Bool),
    slot(Body, 53, "GetHeadSteadyDuration", Float),
    slot(Body, 57, "GetMaxHeadAngularVelocity", Float),
    slot(Body, 58, "StartActivity", BoolIntInt),
    slot(Body, 60, "GetActivity", Int),
    slot(Body, 63, "SetDesiredPosture", VoidInt),
    slot(Body, 64, "GetDesiredPosture", Int),
    slot(Body, 67, "GetActualPosture", Int),
    slot(Body, 69, "IsPostureMobile", Bool),
    slot(Body, 70, "IsPostureChanging", Bool),
    slot(Body, 71, "SetArousal", VoidInt),
    slot(Body, 72, "GetArousal", Int),
    slot(Body, 74, "GetHullWidth", Float),
    slot(Body, 75, "GetHullHeight", Float),
    slot(Body, 76, "GetStandHullHeight", Float),
    slot(Body, 77, "GetCrouchHullHeight", Float),
    slot(Body, 80, "GetSolidMask", Int),
    slot(Body, 81, "GetCollisionGroup", Int),
    slot(Vision, 42, "Reset", Void),
    slot(Vision, UPDATE, "Update", Void),
    slot(Vision, 49, "GetTimeSinceVisible", FloatInt),
    slot(Vision, 58, "GetMaxVisionRange", Float),
    slot(Vision, 59, "GetMinRecognizeTime", Float),
    slot(Vision, 62, "IsIgnored", BoolEntity),
    slot(Vision, 63, "IsVisibleEntityNoticed", BoolEntity),
    slot(Vision, 66, "GetDefaultFieldOfView", Float),
    slot(Vision, 67, "GetFieldOfView", Float),
    slot(Vision, 68, "SetFieldOfView", VoidFloat),
    slot(Vision, 69, "IsLineOfSightClear", BoolVector),
    slot(Vision, 70, "IsLineOfSightClearToEntity", BoolEntity),
];

/// The slot of `kind` at `index`, if a puppet may take it.
pub fn find(kind: Kind, index: usize) -> Option<&'static Slot> {
    SLOTS.iter().find(|s| s.kind == kind && s.index == index)
}

/// The slots of `kind` a puppet takes when it defines the methods `defines` answers for, in
/// vtable order.
pub fn plan(kind: Kind, defines: impl Fn(&str) -> bool) -> Vec<&'static Slot> {
    SLOTS
        .iter()
        .filter(|s| s.kind == kind && defines(s.name))
        .collect()
}

/// A vtable for a puppet: the component's own `base`, with `hooks` (slot, address) in their
/// slots. `None` when the base has not as many slots as its kind, or a hook is out of it.
pub fn compose(kind: Kind, base: &[usize], hooks: &[(usize, usize)]) -> Option<Box<[usize]>> {
    if base.len() != kind.slots() {
        return None;
    }
    let mut table: Box<[usize]> = base.into();
    for &(index, address) in hooks {
        *table.get_mut(index)? = address;
    }
    Some(table)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn test_slots_each_kind_lies_within_its_vtable_once() {
        let mut seen = HashSet::new();
        for s in SLOTS {
            assert!(s.index < s.kind.slots(), "{} {}", s.kind.name(), s.name);
            assert!(
                s.index >= 42,
                "{}: a puppet takes no event responder",
                s.name
            );
            assert!(seen.insert((s.kind, s.index)), "{} twice", s.name);
        }
    }

    #[test]
    fn test_slots_names_are_unique_within_a_kind() {
        let mut seen = HashSet::new();
        for s in SLOTS {
            assert!(seen.insert((s.kind, s.name)), "{} named twice", s.name);
        }
    }

    #[test]
    fn test_slots_every_kind_has_the_components_reset_and_update() {
        for kind in KINDS {
            assert_eq!(find(kind, 42).map(|s| s.name), Some("Reset"));
            assert_eq!(find(kind, UPDATE).map(|s| s.name), Some("Update"));
        }
    }

    #[test]
    fn test_slots_the_sdks_own_order_as_msvc_lays_it() {
        // first and last of each class's own, and the overloads it reverses
        assert_eq!(find(Locomotion, 46).map(|s| s.name), Some("Approach"));
        assert_eq!(
            find(Locomotion, 99).map(|s| s.name),
            Some("ShouldCollideWith")
        );
        assert_eq!(find(Body, 49).map(|s| s.shape), Some(AimEntity));
        assert_eq!(find(Body, 50).map(|s| s.shape), Some(AimVector));
        assert_eq!(find(Body, 81).map(|s| s.name), Some("GetCollisionGroup"));
        assert_eq!(
            find(Vision, 70).map(|s| s.name),
            Some("IsLineOfSightClearToEntity")
        );
    }

    #[test]
    fn test_kind_accessors_sit_about_get_intention() {
        assert_eq!(Locomotion.accessor() + 2, crate::layout::GET_INTENTION);
        assert_eq!(Body.accessor() + 1, crate::layout::GET_INTENTION);
        assert_eq!(Vision.accessor() - 1, crate::layout::GET_INTENTION);
    }

    #[test]
    fn test_kind_parse_takes_lua_names_only() {
        for kind in KINDS {
            assert_eq!(Kind::parse(kind.name().as_bytes()), Some(kind));
            assert_eq!(KINDS[kind.index()], kind);
        }
        assert_eq!(Kind::parse(b"intention"), None);
        assert_eq!(Kind::parse(b"Body"), None);
    }

    #[test]
    fn test_plan_takes_only_what_the_table_defines() {
        let planned = plan(Locomotion, |name| {
            name == "Approach" || name == "GetRunSpeed"
        });
        let names: Vec<_> = planned.iter().map(|s| s.name).collect();
        assert_eq!(names, ["Approach", "GetRunSpeed"]);
        assert!(plan(Vision, |name| name == "Approach").is_empty());
    }

    #[test]
    fn test_plan_an_empty_table_takes_nothing() {
        for kind in KINDS {
            assert!(plan(kind, |_| false).is_empty());
        }
    }

    #[test]
    fn test_compose_puts_hooks_over_the_base() {
        let base: Vec<usize> = (0..Body.slots()).collect();
        let table = compose(Body, &base, &[(0, 900), (50, 950)]).expect("composed");
        assert_eq!(table[0], 900);
        assert_eq!(table[50], 950);
        assert_eq!(table[49], 49);
        assert_eq!(table.len(), Body.slots());
    }

    #[test]
    fn test_compose_refuses_a_base_of_another_size() {
        let base: Vec<usize> = (0..Body.slots() + 1).collect();
        assert!(compose(Body, &base, &[]).is_none());
    }

    /// The running build, when this machine has it: each class has as many slots as read from
    /// the SDK, so the binding puppets it.
    #[test]
    fn test_kind_slots_hold_against_the_servers_binary() {
        let Some(bytes) = crate::image::server_dll() else {
            return;
        };
        let image = crate::image::Image::parse(&bytes, None).unwrap();
        for kind in KINDS {
            let tables = image.vtables(kind.class()).unwrap();
            assert_eq!(
                image.slots(tables[0].0).len(),
                kind.slots(),
                "{}",
                kind.name()
            );
        }
    }

    #[test]
    fn test_compose_refuses_a_hook_past_the_end() {
        let base: Vec<usize> = (0..Vision.slots()).collect();
        assert!(compose(Vision, &base, &[(Vision.slots(), 1)]).is_none());
    }
}
