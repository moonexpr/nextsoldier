//! The slots and slot counts the engine binding reads in GMod's linux64 server.so, as GCC lays
//! them out by the Itanium C++ ABI: an Action's (the interface crate's, re-exported), then the
//! engine's own. Written from `layout/linux64.json` (each slot named from TF2's symbolled
//! server_srv.so); `test_itanium_slots_match_linux64_record` holds every one to it.
//!
//! What is not here is not compiled on Linux: the INextBot subobject's offset and CBaseEntity's
//! fields are read from the binary at bind (RTTI and thunks, datamaps), never compiled; the record
//! keeps them only for `nextbot_layout.py check` to name a GMod update that moves them. Of
//! ILocomotion only its slot count is recorded. CBaseEntity's slots are MSVC's one further on (the
//! second destructor, and no overload before them), held to their code in the binary by
//! `reach_itanium`'s tests and at bind to the Lua methods that call them; TF2 names none of them,
//! so the record holds GetRefEHandle and IsAlive by the field each reads, and IsPlayer, EyePosition
//! and EyeAngles not at all.

use crate::memory::abi::Abi;
use crate::memory::x86;

pub use nextbot2_api::memory::abi::itanium::*;

/// IHandleEntity::GetRefEHandle's slot: after IHandleEntity's two destructors.
pub const ENTITY_REF_EHANDLE: usize = 3;

// CBaseEntity's slots, held by reach_itanium to their code and the Lua methods' calls.
/// CBaseEntity::IsAlive: `cmp byte ptr [rdi+m_lifeState], 0; sete al` (and GCC's frame).
pub const IS_ALIVE: usize = 67;
/// CBaseEntity::IsPlayer: `xor eax, eax` on CBaseEntity, `mov eax, 1` on GMod's players.
pub const IS_PLAYER: usize = 82;
/// CBaseEntity::EyePosition, a Vector returned in `xmm0` and `xmm1`.
pub const EYE_POSITION: usize = 133;
/// CBaseEntity::EyeAngles, a `const QAngle&`.
pub const EYE_ANGLES: usize = 134;

/// INextBot's slots: a CLuaNextBot's or a NextBotPlayer's INextBot table is the secondary one of as
/// many (`engine::server`), whose offset the binding reads rather than compiles.
pub const NEXTBOT_SLOTS: usize = 81;

/// INextBot::GetBodyInterface.
pub const GET_BODY: usize = 50;
/// INextBot::GetIntentionInterface.
pub const GET_INTENTION: usize = 51;
/// INextBot::GetVisionInterface.
pub const GET_VISION: usize = 52;

/// IVision's slots.
pub const VISION_SLOTS: usize = 74;
/// CLuaNextBotVision's slots.
pub const LUA_VISION_SLOTS: usize = 75;
/// IBody's slots.
pub const BODY_SLOTS: usize = 83;
/// CKnownEntity's slots.
pub const KNOWN_SLOTS: usize = 21;
/// ILocomotion's slots: MSVC's and the second destructor (`actors`' test holds them to
/// server.so; every slot an actor takes is MSVC's one further on, as `layout/sdk2013.json` has it).
pub const LOCOMOTION_SLOTS: usize = 104;

// IVision's slots, overloads in their declaration order (MSVC reverses each pair).
/// IVision::ForEachKnownEntity.
pub const VISION_FOR_EACH_KNOWN: usize = 47;
/// IVision::GetPrimaryKnownThreat.
pub const VISION_PRIMARY_THREAT: usize = 49;
/// IVision::GetTimeSinceVisible.
pub const VISION_TIME_SINCE_VISIBLE: usize = 50;
/// IVision::GetClosestKnown(int team).
pub const VISION_CLOSEST_KNOWN: usize = 51;
/// IVision::GetKnownCount.
pub const VISION_KNOWN_COUNT: usize = 52;
/// IVision::GetClosestKnown(const INextBotEntityFilter&).
pub const VISION_CLOSEST_KNOWN_FILTER: usize = 53;
/// IVision::GetKnown.
pub const VISION_GET_KNOWN: usize = 54;
/// IVision::AddKnownEntity.
pub const VISION_ADD_KNOWN: usize = 55;
/// IVision::ForgetEntity.
pub const VISION_FORGET: usize = 56;
/// IVision::ForgetAllKnownEntities.
pub const VISION_FORGET_ALL: usize = 57;
/// IVision::GetMaxVisionRange.
pub const VISION_MAX_RANGE: usize = 59;
/// IVision::GetMinRecognizeTime.
pub const VISION_MIN_RECOGNIZE: usize = 60;
/// IVision::IsAbleToSee(CBaseEntity*, FieldOfViewCheckType, Vector*).
pub const VISION_ABLE_TO_SEE: usize = 61;
/// IVision::IsAbleToSee(const Vector&, FieldOfViewCheckType).
pub const VISION_ABLE_TO_SEE_POINT: usize = 62;
/// IVision::IsInFieldOfView(const Vector&).
pub const VISION_IN_FOV_POINT: usize = 65;
/// IVision::IsInFieldOfView(CBaseEntity*).
pub const VISION_IN_FOV: usize = 66;
/// IVision::GetDefaultFieldOfView.
pub const VISION_DEFAULT_FOV: usize = 67;
/// IVision::GetFieldOfView.
pub const VISION_FOV: usize = 68;
/// IVision::SetFieldOfView.
pub const VISION_SET_FOV: usize = 69;
/// IVision::IsLineOfSightClear.
pub const VISION_CLEAR_TO_POINT: usize = 70;
/// IVision::IsLineOfSightClearToEntity.
pub const VISION_CLEAR_TO: usize = 71;
/// IVision::IsLookingAt(const Vector&, float).
pub const VISION_LOOKING_AT_POINT: usize = 72;
/// IVision::IsLookingAt(CBaseCombatCharacter*, float).
pub const VISION_LOOKING_AT: usize = 73;
/// CLuaNextBotVision's own SetMaxVisionRange.
pub const VISION_SET_MAX_RANGE: usize = 74;

// CKnownEntity's slots.
/// CKnownEntity::GetEntity.
pub const KNOWN_ENTITY: usize = 4;
/// CKnownEntity::GetLastKnownPosition.
pub const KNOWN_POSITION: usize = 5;
/// CKnownEntity::HasLastKnownPositionBeenSeen.
pub const KNOWN_POSITION_SEEN: usize = 6;
/// CKnownEntity::GetTimeSinceLastKnown.
pub const KNOWN_SINCE_KNOWN: usize = 9;
/// CKnownEntity::GetTimeSinceBecameKnown.
pub const KNOWN_SINCE_BECAME_KNOWN: usize = 10;
/// CKnownEntity::IsVisibleInFOVNow.
pub const KNOWN_VISIBLE_NOW: usize = 12;
/// CKnownEntity::IsVisibleRecently.
pub const KNOWN_VISIBLE_RECENTLY: usize = 13;
/// CKnownEntity::GetTimeSinceBecameVisible.
pub const KNOWN_SINCE_BECAME_VISIBLE: usize = 14;
/// CKnownEntity::GetTimeSinceLastSeen.
pub const KNOWN_SINCE_SEEN: usize = 16;
/// CKnownEntity::WasEverVisible.
pub const KNOWN_EVER_VISIBLE: usize = 17;

// IBody's slots.
/// IBody::GetEyePosition.
pub const BODY_EYE_POSITION: usize = 48;
/// IBody::GetViewVector.
pub const BODY_VIEW_VECTOR: usize = 49;
/// IBody::AimHeadTowards(CBaseEntity*, ...).
pub const BODY_AIM_HEAD: usize = 51;
/// IBody::IsHeadAimingOnTarget.
pub const BODY_HEAD_ON_TARGET: usize = 52;
/// IBody::IsHeadSteady.
pub const BODY_HEAD_STEADY: usize = 53;
/// IBody::StartActivity.
pub const BODY_START_ACTIVITY: usize = 59;
/// IBody::GetActivity.
pub const BODY_ACTIVITY: usize = 61;
/// IBody::IsActivity.
pub const BODY_IS_ACTIVITY: usize = 62;
/// IBody::GetHullWidth.
pub const BODY_HULL_WIDTH: usize = 75;
/// IBody::GetHullHeight.
pub const BODY_HULL_HEIGHT: usize = 76;
/// IBody::GetStandHullHeight.
pub const BODY_STAND_HEIGHT: usize = 77;
/// IBody::GetCrouchHullHeight.
pub const BODY_CROUCH_HEIGHT: usize = 78;
/// IBody::GetHullMins.
pub const BODY_HULL_MINS: usize = 79;
/// IBody::GetHullMaxs.
pub const BODY_HULL_MAXS: usize = 80;
/// IBody::GetSolidMask.
pub const BODY_SOLID_MASK: usize = 81;
/// IBody::GetCollisionGroup.
pub const BODY_COLLISION_GROUP: usize = 82;

/// CLuaNextBotIntention's FirstContainedResponder: `mov rax, [rdi + 0x28]; ret`.
pub const FIRST_CONTAINED: usize = 2;
/// CLuaNextBotIntention's NextContainedResponder.
pub const NEXT_CONTAINED: usize = 3;
/// FirstContainedResponder's code: the intention's Behavior at INTENTION_BEHAVIOR.
pub const RETURNS_BEHAVIOR: [u8; 5] =
    x86::returns_qword_at(Abi::Itanium, crate::memory::layout::INTENTION_BEHAVIOR);
/// CLuaNextBotIntention's Reset, which builds a CLuaBehaviour (read in its code: it allocates
/// 0x68 and 0x70 and loads CLuaBehaviour's and Behavior's vtables).
pub const INTENTION_RESET: usize = 43;
/// The plain IIntention: 55 slots, the 8 IContextualQuery answers its overriders also put in
/// its primary table at 47 to 54.
pub const INTENTION_SLOTS: usize = 55;
/// IIntention::Update.
pub const INTENTION_UPDATE: usize = 44;
/// INextBotComponent::Upkeep.
pub const INTENTION_UPKEEP: usize = 45;
/// INextBotComponent::GetBot.
pub const COMPONENT_GET_BOT: usize = 46;
/// GetBot's code: the component's bot at COMPONENT_BOT.
pub const RETURNS_BOT: [u8; 5] =
    x86::returns_qword_at(Abi::Itanium, crate::memory::layout::COMPONENT_BOT);

/// IIntention's IContextualQuery answers in the table at INTENTION_QUERY (after its two
/// destructor thunks).
pub const INTENTION_QUERY_ANSWERS: std::ops::Range<usize> = 2..QUERY_SLOTS;
/// The same answers as IIntention's primary table repeats them: a change to one is a change to
/// both (`abi::set_intention_answer`).
pub const INTENTION_PRIMARY_ANSWERS: Option<std::ops::Range<usize>> = Some(47..INTENTION_SLOTS);

// The engine's interfaces a bot's sight calls (`engine::world`), from engine.so's
// `CreateInterface`: the SDK's order, which clang's dump holds (`layout/sdk2013.json`'s itanium), no destructor in either.
/// `IEngineTrace::TraceRay`, after `GetPointContents`, `GetPointContents_Collideable`,
/// `ClipRayToEntity` and `ClipRayToCollideable`.
pub const ENGINE_TRACE_RAY: usize = 4;
/// `IEngineTrace`'s slots in the SDK: GMod's `CEngineTraceServer` has at least as many.
pub const ENGINE_TRACE_SLOTS: usize = 18;
/// `IVEngineServer::GetClusterForOrigin`.
pub const ENGINE_CLUSTER_FOR_ORIGIN: usize = 11;
/// `IVEngineServer::GetPVSForCluster`.
pub const ENGINE_PVS_FOR_CLUSTER: usize = 12;
/// `IVEngineServer::GetClusterCount`.
pub const ENGINE_CLUSTER_COUNT: usize = 114;
/// GMod's `CVEngineServer`'s slots: the SDK's 124, then GMod's own.
pub const ENGINE_SERVER_SLOTS: usize = 132;

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::memory::abi::record;
    use std::error::Error;

    /// Every constant here `layout/linux64.json` records, by the record's name: its `slots`,
    /// then its `counts`. Itanium's complete destructor is what the record calls DESTRUCTOR.
    fn constants() -> Vec<(&'static str, usize)> {
        macro_rules! named {
            ($($name:ident),* $(,)?) => { vec![$((stringify!($name), $name)),*] };
        }
        let mut found = vec![("DESTRUCTOR", COMPLETE_DESTRUCTOR)];
        found.extend(named![
            GET_NAME,
            ON_START,
            UPDATE,
            ON_END,
            ON_SUSPEND,
            ON_RESUME,
            INITIAL_CONTAINED,
            ON_STUCK,
            ON_INJURED,
            ON_COMMAND_STRING,
            SHOULD_HURRY,
            SHOULD_RETREAT,
            RESPONDER_COMMAND_STRING,
            GET_BODY,
            GET_INTENTION,
            GET_VISION,
            VISION_FOR_EACH_KNOWN,
            VISION_PRIMARY_THREAT,
            VISION_TIME_SINCE_VISIBLE,
            VISION_CLOSEST_KNOWN_FILTER,
            VISION_CLOSEST_KNOWN,
            VISION_KNOWN_COUNT,
            VISION_GET_KNOWN,
            VISION_ADD_KNOWN,
            VISION_FORGET,
            VISION_FORGET_ALL,
            VISION_MAX_RANGE,
            VISION_MIN_RECOGNIZE,
            VISION_ABLE_TO_SEE_POINT,
            VISION_ABLE_TO_SEE,
            VISION_IN_FOV,
            VISION_IN_FOV_POINT,
            VISION_DEFAULT_FOV,
            VISION_FOV,
            VISION_SET_FOV,
            VISION_CLEAR_TO_POINT,
            VISION_CLEAR_TO,
            VISION_LOOKING_AT,
            VISION_LOOKING_AT_POINT,
            VISION_SET_MAX_RANGE,
            KNOWN_ENTITY,
            KNOWN_POSITION,
            KNOWN_POSITION_SEEN,
            KNOWN_SINCE_KNOWN,
            KNOWN_SINCE_BECAME_KNOWN,
            KNOWN_VISIBLE_NOW,
            KNOWN_VISIBLE_RECENTLY,
            KNOWN_SINCE_BECAME_VISIBLE,
            KNOWN_SINCE_SEEN,
            KNOWN_EVER_VISIBLE,
            BODY_EYE_POSITION,
            BODY_VIEW_VECTOR,
            BODY_AIM_HEAD,
            BODY_HEAD_ON_TARGET,
            BODY_HEAD_STEADY,
            BODY_START_ACTIVITY,
            BODY_ACTIVITY,
            BODY_IS_ACTIVITY,
            BODY_HULL_WIDTH,
            BODY_HULL_HEIGHT,
            BODY_STAND_HEIGHT,
            BODY_CROUCH_HEIGHT,
            BODY_HULL_MINS,
            BODY_HULL_MAXS,
            BODY_SOLID_MASK,
            BODY_COLLISION_GROUP,
            FIRST_CONTAINED,
            NEXT_CONTAINED,
            INTENTION_UPDATE,
            INTENTION_UPKEEP,
            COMPONENT_GET_BOT,
            ENTITY_REF_EHANDLE,
            IS_ALIVE,
        ]);
        found
    }

    fn counts() -> Vec<(&'static str, usize)> {
        macro_rules! named {
            ($($name:ident),* $(,)?) => { vec![$((stringify!($name), $name)),*] };
        }
        named![
            ACTION_SLOTS,
            QUERY_SLOTS,
            VISION_SLOTS,
            LUA_VISION_SLOTS,
            BODY_SLOTS,
            KNOWN_SLOTS,
            INTENTION_SLOTS,
            LOCOMOTION_SLOTS,
        ]
    }

    #[test]
    fn test_itanium_slots_match_linux64_record() -> Result<(), Box<dyn Error>> {
        let json = record::read("linux64.json")?;
        let slots = json.get("slots").ok_or("linux64.json has no slots")?;
        let ours = constants();
        for (name, value) in &ours {
            let wanted = slots
                .get(name)
                .and_then(|slot| slot.get("slot"))
                .and_then(record::Json::number)
                .ok_or(format!("linux64.json records no slot {name}"))?;
            assert_eq!(*value as i64, wanted, "{name}");
        }
        for name in slots.keys() {
            assert!(
                ours.iter().any(|(ours, _)| *ours == name),
                "linux64.json records slot {name}, which this test does not name"
            );
        }
        let recorded = json.get("counts").ok_or("linux64.json has no counts")?;
        let ours = counts();
        for (name, value) in &ours {
            let wanted = recorded
                .get(name)
                .and_then(record::Json::number)
                .ok_or(format!("linux64.json records no count {name}"))?;
            assert_eq!(*value as i64, wanted, "{name}");
        }
        assert_eq!(recorded.keys().count(), ours.len(), "every count named");
        Ok(())
    }

    /// INextBot's slot count is its table's in the record: what tells a class's INextBot table
    /// from its other secondary ones (`engine::server`).
    #[test]
    fn test_itanium_nextbot_slots_match_linux64_record() -> Result<(), Box<dyn Error>> {
        let json = record::read("linux64.json")?;
        let recorded = json
            .get("classes")
            .and_then(|classes| classes.get("INextBot"))
            .and_then(|class| class.get("tables"))
            .and_then(|tables| tables.items().first().and_then(|t| t.get("slots")))
            .and_then(record::Json::number)
            .ok_or("linux64.json records no INextBot table")?;
        assert_eq!(NEXTBOT_SLOTS as i64, recorded);
        Ok(())
    }

    /// The events not in the record sit where the SDK's order puts them, one past MSVC's each,
    /// and the destructors and the query table's thunks are where the record says the rest moved.
    #[test]
    fn test_itanium_events_are_msvcs_one_further_on() {
        use crate::memory::abi::msvc;
        let pairs = [
            (ON_LEAVE_GROUND, msvc::ON_LEAVE_GROUND),
            (ON_LAND_ON_GROUND, msvc::ON_LAND_ON_GROUND),
            (ON_CONTACT, msvc::ON_CONTACT),
            (ON_MOVE_TO_SUCCESS, msvc::ON_MOVE_TO_SUCCESS),
            (ON_MOVE_TO_FAILURE, msvc::ON_MOVE_TO_FAILURE),
            (ON_UNSTUCK, msvc::ON_UNSTUCK),
            (ON_IGNITE, msvc::ON_IGNITE),
            (ON_KILLED, msvc::ON_KILLED),
            (ON_OTHER_KILLED, msvc::ON_OTHER_KILLED),
            (ON_SIGHT, msvc::ON_SIGHT),
            (ON_LOST_SIGHT, msvc::ON_LOST_SIGHT),
            (ON_SOUND, msvc::ON_SOUND),
            (ON_WEAPON_FIRED, msvc::ON_WEAPON_FIRED),
            (ON_NAV_AREA_CHANGED, msvc::ON_NAV_AREA_CHANGED),
            (ON_PICK_UP, msvc::ON_PICK_UP),
            (ON_DROP, msvc::ON_DROP),
        ];
        for (ours, theirs) in pairs {
            assert_eq!(ours, theirs + 1);
        }
        for (ours, theirs) in LUA_HANDLERS.iter().zip(msvc::LUA_HANDLERS) {
            assert_eq!(*ours, theirs + 1);
        }
        for (ours, theirs) in [
            (IS_ALIVE, msvc::IS_ALIVE),
            (IS_PLAYER, msvc::IS_PLAYER),
            (EYE_POSITION, msvc::EYE_POSITION),
            (EYE_ANGLES, msvc::EYE_ANGLES),
            (ENTITY_REF_EHANDLE, msvc::ENTITY_REF_EHANDLE),
        ] {
            assert_eq!(ours, theirs + 1, "CBaseEntity's slots");
        }
        assert_eq!(RESPONDER_COMMAND_STRING + 48, ON_COMMAND_STRING);
        assert_eq!(DELETING_DESTRUCTOR, COMPLETE_DESTRUCTOR + 1);
        assert_eq!(INTENTION_RESET + 1, INTENTION_UPDATE);
    }
}
