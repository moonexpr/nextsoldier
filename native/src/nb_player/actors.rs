//! What a CLuaNextBotPlayer's components answer from Lua: the slots of a bot player's
//! `ILocomotion`, `IBody` and `IVision` a Lua table may take over (`engine.Actor`), as a
//! CLuaNextBot's `NEXTBOT` hooks take over its Lua base's.
//!
//! GMod's `NextBotPlayer<CGMOD_Player>` keeps the components `INextBot`'s constructor makes:
//! plain `ILocomotion`, `IBody` and `IVision`, which answer nothing of their own (TF2's
//! `NextBotPlayer<CTFPlayer>` gives `CTFBot` a `PlayerLocomotion` and a `PlayerBody` in their
//! place). An actor is a Lua table: each method it defines takes its slot in a copy of the
//! component's vtable; every other slot stays the component's own. A method answering nil (or,
//! for one returning nothing, anything but true) leaves the call to the component's own.
//!
//! The slots are the SDK's `NextBot*Interface.h` (Valve's source-sdk-2013) as MSVC lays them
//! out: the 42 of `INextBotEventResponder` (Dota's block out), `INextBotComponent`'s `Reset`
//! (42), `Update` (43), `Upkeep` (44) and `GetBot` (45), then each class's own in declaration
//! order, a name's overloads together at its first and in reverse. `IBody`'s and `IVision`'s
//! are held to `layout`'s, which were read from GMod's binary (`actor.rs`); `ILocomotion`'s to
//! `layout::LOCOMOTION_METHODS`, read from it with GMod's one extra virtual at 100 (103 slots,
//! the SDK's 102; root.rs's test). A kind not yet read would be refused ([`Kind::unverified`]).
//! The binding refuses a kind whose slot count is not [`Kind::slots`] in the running binary.

use crate::memory::abi::{host, itanium, msvc, Abi};
use crate::memory::rtti::{Class, Msvc, Rtti};

/// A component a Lua table can actor.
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
    /// Its name in Lua (`engine.Actor(ply, "locomotion", table)`).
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

    /// Its class: the component's interface, whose vtable a bot player's keeps.
    pub fn class(self) -> Class {
        match self {
            Kind::Locomotion => Class::Locomotion,
            Kind::Body => Class::Body,
            Kind::Vision => Class::Vision,
        }
    }

    /// Its class's MSVC RTTI name in `server.dll`, the binding's messages name it by.
    pub fn rtti(self) -> &'static str {
        Msvc.name(self.class())
    }

    /// A CLuaNextBot's class for this kind and how many slots its vtable has in the host's
    /// binary: none for locomotion, which only a bot player's is read.
    pub fn npc(self) -> Option<(Class, usize)> {
        match self {
            Kind::Locomotion => None,
            Kind::Body => Some((crate::memory::layout::LUA_BODY_CLASS, host::BODY_SLOTS)),
            Kind::Vision => Some((
                crate::memory::layout::LUA_VISION_CLASS,
                host::LUA_VISION_SLOTS,
            )),
        }
    }

    /// What follows `CLuaNextBot` in that class's name.
    pub fn npc_name(self) -> &'static str {
        match self {
            Kind::Locomotion => "Locomotion",
            Kind::Body => "Body",
            Kind::Vision => "Vision",
        }
    }

    /// How many slots its primary vtable has in the host's GMod binary.
    pub fn slots(self) -> usize {
        self.slots_for(Abi::HOST)
    }

    /// How many slots its primary vtable has in GMod's binary built for `abi`.
    pub fn slots_for(self, abi: Abi) -> usize {
        match (abi, self) {
            (Abi::Msvc, Kind::Locomotion) => msvc::LOCOMOTION_SLOTS,
            (Abi::Msvc, Kind::Body) => msvc::BODY_SLOTS,
            (Abi::Msvc, Kind::Vision) => msvc::VISION_SLOTS,
            (Abi::Itanium, Kind::Locomotion) => itanium::LOCOMOTION_SLOTS,
            (Abi::Itanium, Kind::Body) => itanium::BODY_SLOTS,
            (Abi::Itanium, Kind::Vision) => itanium::VISION_SLOTS,
        }
    }

    /// Why its slots cannot be answered yet, when they cannot: what has not been read from the
    /// binary and held by a test.
    pub fn unverified(self) -> Option<&'static str> {
        match self {
            Kind::Locomotion | Kind::Body | Kind::Vision => None,
        }
    }

    /// `INextBot`'s slot that hands it out in the host's binary.
    pub fn accessor(self) -> usize {
        self.accessor_for(Abi::HOST)
    }

    /// `INextBot`'s slot that hands it out under `abi`: `Get{Locomotion,Body,Vision}Interface`.
    /// Body's and vision's are `layout`'s; locomotion's, just before them, is inferred.
    pub fn accessor_for(self, abi: Abi) -> usize {
        let (body, vision) = match abi {
            Abi::Msvc => (msvc::GET_BODY, msvc::GET_VISION),
            Abi::Itanium => (itanium::GET_BODY, itanium::GET_VISION),
        };
        match self {
            Kind::Locomotion => body - 1,
            Kind::Body => body,
            Kind::Vision => vision,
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
    /// `bool f(int) const` (a `PostureType`)
    BoolInt,
    /// `void AimHeadTowards(CBaseEntity *, LookAtPriorityType, float, INextBotReply *, const char *)`
    AimEntity,
    /// `void AimHeadTowards(const Vector &, LookAtPriorityType, float, INextBotReply *, const char *)`
    AimVector,
}

/// A slot an actor may take: its kind, index, method name in Lua and shape.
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

/// The slot every kind has for its destructor, which an actor always takes: the component's
/// entry goes with it.
pub const DESTRUCTOR: usize = 0;
/// `INextBotComponent::Update`'s slot, whose hook is told the component's interval.
pub const UPDATE: usize = 43;

/// The slots a component's destructors take under `abi`, which an actor always takes: MSVC's
/// one (`(this, flags)`), Itanium's complete and deleting ones (`(this)` each).
pub fn destructors_for(abi: Abi) -> &'static [usize] {
    match abi {
        Abi::Msvc => &[msvc::DESTRUCTOR],
        Abi::Itanium => &[
            crate::memory::abi::itanium::COMPLETE_DESTRUCTOR,
            crate::memory::abi::itanium::DELETING_DESTRUCTOR,
        ],
    }
}

/// Where `slot` (its `index` MSVC's, which names it in `SLOTS` and its dispatch) is in its class's
/// vtable under `abi`. On Itanium every slot is one further on (the second destructor), but
/// IBody's AimHeadTowards pair, which MSVC reverses and Itanium keeps in declaration order (the
/// point's, then the entity's).
pub fn index_for(abi: Abi, slot: &Slot) -> Option<usize> {
    match (abi, slot.kind) {
        (Abi::Msvc, _) => Some(slot.index),
        (Abi::Itanium, Kind::Body) => Some(match slot.shape {
            Shape::AimEntity => slot.index + 2,
            Shape::AimVector => slot.index,
            _ => slot.index + 1,
        }),
        (Abi::Itanium, Kind::Locomotion | Kind::Vision) => Some(slot.index + 1),
    }
}

/// A slot, for `component`'s table.
pub(crate) const fn slot(kind: Kind, index: usize, name: &'static str, shape: Shape) -> Slot {
    Slot {
        kind,
        index,
        name,
        shape,
    }
}

/// Every slot an actor may take: the table `component`'s traits are made from.
pub use crate::nb_player::component::SLOTS;

/// The slot of `kind` at `index`, if an actor may take it.
pub fn find(kind: Kind, index: usize) -> Option<&'static Slot> {
    SLOTS.iter().find(|s| s.kind == kind && s.index == index)
}

/// The slots of `kind` an actor takes when it defines the methods `defines` answers for, in
/// vtable order.
pub fn plan(kind: Kind, defines: impl Fn(&str) -> bool) -> Vec<&'static Slot> {
    SLOTS
        .iter()
        .filter(|s| s.kind == kind && defines(s.name))
        .collect()
}

/// A vtable for an actor: the component's own `base`, with `hooks` (slot, address) in their
/// slots. `None` when the base has not as many slots as its kind, or a hook is out of it.
pub fn compose(kind: Kind, base: &[usize], hooks: &[(usize, usize)]) -> Option<Box<[usize]>> {
    compose_over(base, kind.slots(), hooks)
}

/// A vtable of `slots` slots for an actor: `base`, which has that many, with `hooks` (slot,
/// address) in their slots. `None` when `base` has not as many, or a hook is out of it.
pub fn compose_over(
    base: &[usize],
    slots: usize,
    hooks: &[(usize, usize)],
) -> Option<Box<[usize]>> {
    if base.len() != slots {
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
    use Kind::{Body, Locomotion, Vision};
    use Shape::*;

    #[test]
    fn test_slots_each_kind_lies_within_its_vtable_once() {
        let mut seen = HashSet::new();
        for s in SLOTS {
            assert!(
                s.index < s.kind.slots_for(Abi::Msvc),
                "{} {}",
                s.kind.name(),
                s.name
            );
            assert!(
                s.index >= 42,
                "{}: an actor takes no event responder",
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
        use crate::memory::abi::itanium;
        for (abi, get_intention) in [
            (Abi::Msvc, msvc::GET_INTENTION),
            (Abi::Itanium, itanium::GET_INTENTION),
        ] {
            assert_eq!(Locomotion.accessor_for(abi) + 2, get_intention);
            assert_eq!(Body.accessor_for(abi) + 1, get_intention);
            assert_eq!(Vision.accessor_for(abi) - 1, get_intention);
        }
        assert_eq!(Body.accessor_for(Abi::Itanium), itanium::GET_BODY);
        assert_eq!(Vision.accessor_for(Abi::Itanium), itanium::GET_VISION);
    }

    /// Each kind's slot count under each ABI: Itanium's second destructor adds one.
    #[test]
    fn test_kind_slots_for_each_abi() {
        use crate::memory::abi::itanium;
        assert_eq!(Locomotion.slots_for(Abi::Msvc), msvc::LOCOMOTION_SLOTS);
        assert_eq!(
            Locomotion.slots_for(Abi::Itanium),
            itanium::LOCOMOTION_SLOTS
        );
        assert_eq!(itanium::LOCOMOTION_SLOTS, msvc::LOCOMOTION_SLOTS + 1);
        assert_eq!(Body.slots_for(Abi::Itanium), itanium::BODY_SLOTS);
        assert_eq!(Vision.slots_for(Abi::Itanium), itanium::VISION_SLOTS);
        assert_eq!(Body.slots_for(Abi::Msvc), msvc::BODY_SLOTS);
        assert_eq!(Vision.slots_for(Abi::Msvc), msvc::VISION_SLOTS);
    }

    /// The body's and vision's slots are where the binary has them (`layout`, read by actor.rs).
    #[test]
    fn test_slots_body_and_vision_are_the_binarys() {
        use crate::memory::abi::msvc::*;
        let held = [
            (Body, BODY_AIM_HEAD, "AimHeadTowardsEntity"),
            (Body, BODY_HEAD_ON_TARGET, "IsHeadAimingOnTarget"),
            (Body, BODY_HEAD_STEADY, "IsHeadSteady"),
            (Body, BODY_START_ACTIVITY, "StartActivity"),
            (Body, BODY_ACTIVITY, "GetActivity"),
            (Body, BODY_HULL_WIDTH, "GetHullWidth"),
            (Body, BODY_HULL_HEIGHT, "GetHullHeight"),
            (Body, BODY_STAND_HEIGHT, "GetStandHullHeight"),
            (Body, BODY_CROUCH_HEIGHT, "GetCrouchHullHeight"),
            (Body, BODY_SOLID_MASK, "GetSolidMask"),
            (Body, BODY_COLLISION_GROUP, "GetCollisionGroup"),
            (Vision, VISION_TIME_SINCE_VISIBLE, "GetTimeSinceVisible"),
            (Vision, VISION_MAX_RANGE, "GetMaxVisionRange"),
            (Vision, VISION_MIN_RECOGNIZE, "GetMinRecognizeTime"),
            (Vision, VISION_DEFAULT_FOV, "GetDefaultFieldOfView"),
            (Vision, VISION_FOV, "GetFieldOfView"),
            (Vision, VISION_SET_FOV, "SetFieldOfView"),
            (Vision, VISION_CLEAR_TO_POINT, "IsLineOfSightClear"),
            (Vision, VISION_CLEAR_TO, "IsLineOfSightClearToEntity"),
        ];
        for (kind, index, name) in held {
            assert_eq!(
                find(kind, index).map(|s| s.name),
                Some(name),
                "{} {index}",
                kind.name()
            );
        }
        // IsIgnored and IsVisibleEntityNoticed: the two between IsAbleToSee and IsInFieldOfView
        assert_eq!(VISION_ABLE_TO_SEE + 3, VISION_IN_FOV);
        assert_eq!(
            find(Vision, VISION_ABLE_TO_SEE + 1).map(|s| s.name),
            Some("IsIgnored")
        );
    }

    /// ILocomotion's own slots are where the binary has them: every one an actor may answer at
    /// the slot `layout::LOCOMOTION_METHODS` names it (read from GMod's binary, held by root.rs's
    /// test, GMod's extra virtual at 100 included); INextBotComponent's below are every kind's.
    #[test]
    fn test_slots_locomotion_is_the_binarys() {
        let mut held = 0;
        let own = |s: &&Slot| s.kind == Locomotion && s.index >= msvc::LOCOMOTION_FIRST;
        for slot in SLOTS.iter().filter(own) {
            assert_eq!(
                msvc::locomotion_slot(slot.name),
                Some(slot.index),
                "{} at {}",
                slot.name,
                slot.index
            );
            held += 1;
        }
        assert!(held > 30, "{held} slots held");
        assert_eq!(
            find(Locomotion, 82).map(|s| s.name),
            Some("GetRunSpeed"),
            "PhysicsSimulate's speed"
        );
    }

    /// IBody's IsActualPosture is slot 68, between GetActualPosture and IsPostureMobile, and the
    /// base's answers true whatever it is asked: so GMod's bot player, whose IBody is the base's,
    /// reads as crouched to its PhysicsSimulate (which ORs IN_DUCK when it answers
    /// IsActualPosture(CROUCH)) unless an actor answers it.
    #[test]
    fn test_slots_is_actual_posture_is_the_bases_true() {
        assert_eq!(find(Body, 68).map(|s| s.name), Some("IsActualPosture"));
        let Some(bytes) = crate::memory::image::server_dll() else {
            return;
        };
        let image = crate::memory::pe::parse(&bytes, None).unwrap();
        let table = Msvc.vtables(&image, Class::Body).unwrap()[0].rva;
        let slot = image.slots(table)[68];
        assert_eq!(
            image.code(slot, 3),
            Some(&[0xB0, 0x01, 0xC3][..]),
            "mov al, 1; ret"
        );
    }

    /// Each slot an actor may take is, at its Itanium index, the same method clang put at its MSVC
    /// one (`layout/sdk2013.json`): one further on for the second destructor, and IBody's
    /// AimHeadTowards in declaration order, where MSVC reverses the pair. ILocomotion's are all
    /// below GMod's extra virtual (MSVC's 100), so the SDK's dump holds them.
    #[test]
    fn test_index_for_itanium_is_the_same_method_in_the_sdks_dump(
    ) -> Result<(), Box<dyn std::error::Error>> {
        use crate::memory::abi::record;
        let json = record::read("sdk2013.json")?;
        let table = |abi: &str, class: &str| -> Result<Vec<String>, String> {
            Ok(json
                .get("abis")
                .and_then(|a| a.get(abi))
                .and_then(|a| a.get("vtables"))
                .and_then(|v| v.get(class))
                .ok_or(format!("no {abi} {class}"))?
                .items()
                .iter()
                .filter_map(|s| s.text().map(str::to_owned))
                .collect())
        };
        let mut held = 0;
        for (kind, class) in [
            (Locomotion, "ILocomotion"),
            (Body, "IBody"),
            (Vision, "IVision"),
        ] {
            let (msvc, itanium) = (table("msvc", class)?, table("itanium", class)?);
            for slot in SLOTS.iter().filter(|s| s.kind == kind) {
                let at = index_for(Abi::Itanium, slot).ok_or(slot.name)?;
                assert_eq!(
                    itanium.get(at),
                    msvc.get(slot.index),
                    "{class} {}",
                    slot.name
                );
                assert_eq!(index_for(Abi::Msvc, slot), Some(slot.index));
                held += 1;
            }
        }
        assert!(held > 60, "{held} slots held");
        Ok(())
    }

    /// Itanium's two destructors, MSVC's one.
    #[test]
    fn test_destructors_for_each_abi() {
        assert_eq!(destructors_for(Abi::Msvc), &[0][..]);
        assert_eq!(destructors_for(Abi::Itanium), &[0, 1][..]);
    }

    /// The host's slot counts: a CLuaNextBot's body and vision as linux64.json counts them on Linux.
    #[test]
    fn test_npc_counts_are_the_hosts() {
        use crate::memory::abi::host;
        assert_eq!(Body.npc().map(|c| c.1), Some(host::BODY_SLOTS));
        assert_eq!(Vision.npc().map(|c| c.1), Some(host::LUA_VISION_SLOTS));
    }

    #[test]
    fn test_kind_none_waits_for_the_binary() {
        for kind in KINDS {
            assert!(kind.unverified().is_none(), "{kind:?}");
        }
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
    /// the SDK, so the binding actors it.
    #[test]
    fn test_kind_slots_hold_against_the_servers_binary() {
        let Some(bytes) = crate::memory::image::server_dll() else {
            return;
        };
        let image = crate::memory::pe::parse(&bytes, None).unwrap();
        for kind in KINDS {
            let tables = Msvc.vtables(&image, kind.class()).unwrap();
            assert_eq!(
                image.slots(tables[0].rva).len(),
                kind.slots_for(Abi::Msvc),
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

    #[test]
    fn test_compose_over_takes_the_slots_the_classs_own_vtable_has() {
        let base: Vec<usize> = (0..74).collect();
        let table = compose_over(&base, 74, &[(58, 999), (0, 7)]).expect("composed");
        assert_eq!((table[58], table[0], table[1]), (999, 7, 1));
        assert!(
            compose_over(&base, 73, &[]).is_none(),
            "not as many as the class has"
        );
        assert!(
            compose_over(&base, 74, &[(74, 1)]).is_none(),
            "a hook out of the table"
        );
    }

    #[test]
    fn test_npc_a_nextbots_body_and_vision_have_their_own_classes_and_locomotion_none() {
        assert_eq!(Locomotion.npc(), None);
        assert_eq!(
            Vision.npc().map(|c| c.1),
            Some(crate::memory::abi::host::VISION_SLOTS + 1),
            "CLuaNextBotVision adds one"
        );
    }

    /// GMod's linux64 server.so, when NEXTSOLDIER_SERVER_SO names it: each plain component class
    /// has the Itanium count, so the binding actors a bot player's.
    #[test]
    fn test_kind_slots_hold_against_the_server_so() -> Result<(), Box<dyn std::error::Error>> {
        use crate::memory::rtti::Itanium;
        let Some(file) = crate::memory::image::server_so() else {
            return Ok(());
        };
        let image = crate::memory::elf::parse_file(&file)?;
        for kind in KINDS {
            let tables = Itanium.vtables(&image, kind.class())?;
            let rva = tables.first().ok_or("no vtable")?.rva;
            assert_eq!(
                image.slots(rva).len(),
                kind.slots_for(Abi::Itanium),
                "{}",
                kind.name()
            );
        }
        Ok(())
    }
}
