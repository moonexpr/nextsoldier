//! The slots, slot counts and ABI-shaped offsets the engine binding reads in GMod's win64
//! server.dll, as MSVC lays them out: an Action's (the interface crate's, re-exported), then the
//! engine's own. `layout/win64.json`'s `layout_rs` records each; `test_msvc_slots_match_win64_record`
//! holds them to it. A GMod update can move any of this: `bind` checks what it can against the
//! running binary and refuses to bind otherwise.

use crate::memory::abi::Abi;
use crate::memory::x86;

pub use nextbot2_api::memory::abi::msvc::*;

// IHandleEntity::GetRefEHandle on every entity's primary vtable (`lea rax, [rcx+0x3FC]; ret`
// in GMod's win64 server.dll, CBaseEntity's and every class's below it): an entity pointer's
// handle, and so its index.
/// IHandleEntity::GetRefEHandle's slot.
pub const ENTITY_REF_EHANDLE: usize = 2;

// CBaseEntity's slots and field, checked by reach.rs against the Lua methods' calls.
/// CBaseEntity::IsAlive.
pub const IS_ALIVE: usize = 66;
/// CBaseEntity::IsPlayer.
pub const IS_PLAYER: usize = 81;
/// CBaseEntity::EyePosition.
pub const EYE_POSITION: usize = 132;
/// CBaseEntity::EyeAngles.
pub const EYE_ANGLES: usize = 133;
/// CBaseEntity::m_iTeamNum.
pub const ENTITY_TEAM: usize = 0x2A4;
/// CBaseEntity::m_lifeState (a char, LIFE_ALIVE 0): what IsAlive reads (`cmp byte ptr
/// [rcx+0x168], 0; sete al; ret` on CBaseEntity, CGMOD_Player and the bot player), and where
/// every SendProp of it puts it. reach.rs holds IsAlive to it before the roster reads it as a
/// field.
pub const ENTITY_LIFE_STATE: usize = 0x168;
/// CBaseEntity::m_fFlags, whose FL_ONGROUND bit IsOnGround reads (`movzx edx, byte ptr
/// [rbx+0x194]; and dl, 1`).
pub const ENTITY_FLAGS: usize = 0x194;
/// CBaseEntity::m_iEFlags, whose EFL_DIRTY_ABSVELOCITY GetVelocity tests before it has
/// CalcAbsoluteVelocity bring m_vecAbsVelocity up to date and reads it. reach.rs holds both
/// methods to them, and finds CalcAbsoluteVelocity by GetVelocity's call.
pub const ENTITY_EFLAGS: usize = 0x190;
/// CBaseEntity::m_vecAbsVelocity.
pub const ENTITY_ABS_VELOCITY: usize = 0x2D4;

/// INextBot, at INEXTBOT_OFFSET in a CLuaNextBot.
pub const INEXTBOT_OFFSET: usize = 0x2240;
// INextBot's component getters, each making its component the first time it is asked on a
// player and a CLuaNextBot's vision.
/// INextBot::GetBodyInterface.
pub const GET_BODY: usize = 49;
/// INextBot::GetIntentionInterface.
pub const GET_INTENTION: usize = 50;
/// INextBot::GetVisionInterface.
pub const GET_VISION: usize = 51;

// The components' slot counts: IVision and IBody are what a bot player has, the CLua ones a
// CLuaNextBot's. CLuaNextBotVision adds one slot, SetMaxVisionRange.
/// IVision's slots.
pub const VISION_SLOTS: usize = 73;
/// CLuaNextBotVision's slots.
pub const LUA_VISION_SLOTS: usize = 74;
/// IBody's slots.
pub const BODY_SLOTS: usize = 82;
/// CKnownEntity's slots.
pub const KNOWN_SLOTS: usize = 20;

// IVision's slots, as the binary orders them: MSVC puts an overloaded virtual's overloads
// together, last declared first, so each pair is the SDK header's reversed.
/// IVision::GetPrimaryKnownThreat.
pub const VISION_PRIMARY_THREAT: usize = 48;
/// IVision::GetTimeSinceVisible.
pub const VISION_TIME_SINCE_VISIBLE: usize = 49;
/// IVision::GetClosestKnown(const INextBotEntityFilter&).
pub const VISION_CLOSEST_KNOWN_FILTER: usize = 50;
/// IVision::GetClosestKnown(int team).
pub const VISION_CLOSEST_KNOWN: usize = 51;
/// IVision::GetKnownCount.
pub const VISION_KNOWN_COUNT: usize = 52;
/// IVision::GetKnown.
pub const VISION_GET_KNOWN: usize = 53;
/// IVision::AddKnownEntity.
pub const VISION_ADD_KNOWN: usize = 54;
/// IVision::ForgetEntity.
pub const VISION_FORGET: usize = 55;
/// IVision::ForgetAllKnownEntities.
pub const VISION_FORGET_ALL: usize = 56;
/// IVision::GetMaxVisionRange.
pub const VISION_MAX_RANGE: usize = 58;
/// IVision::GetMinRecognizeTime.
pub const VISION_MIN_RECOGNIZE: usize = 59;
/// IVision::IsAbleToSee(const Vector&, FieldOfViewCheckType).
pub const VISION_ABLE_TO_SEE_POINT: usize = 60;
/// IVision::IsAbleToSee(CBaseEntity*, FieldOfViewCheckType, Vector*).
pub const VISION_ABLE_TO_SEE: usize = 61;
/// IVision::IsInFieldOfView(CBaseEntity*).
pub const VISION_IN_FOV: usize = 64;
/// IVision::IsInFieldOfView(const Vector&).
pub const VISION_IN_FOV_POINT: usize = 65;
/// IVision::GetDefaultFieldOfView.
pub const VISION_DEFAULT_FOV: usize = 66;
/// IVision::GetFieldOfView.
pub const VISION_FOV: usize = 67;
/// IVision::SetFieldOfView.
pub const VISION_SET_FOV: usize = 68;
/// IVision::IsLineOfSightClear.
pub const VISION_CLEAR_TO_POINT: usize = 69;
/// IVision::IsLineOfSightClearToEntity.
pub const VISION_CLEAR_TO: usize = 70;
/// IVision::IsLookingAt(CBaseCombatCharacter*, float).
pub const VISION_LOOKING_AT: usize = 71;
/// IVision::IsLookingAt(const Vector&, float).
pub const VISION_LOOKING_AT_POINT: usize = 72;
/// IVision::ForEachKnownEntity.
pub const VISION_FOR_EACH_KNOWN: usize = 46;
/// CLuaNextBotVision's own: its range at VISION_RANGE, which slot 58 reads.
pub const VISION_SET_MAX_RANGE: usize = 73;

// CKnownEntity's slots.
/// CKnownEntity::GetEntity.
pub const KNOWN_ENTITY: usize = 3;
/// CKnownEntity::GetLastKnownPosition.
pub const KNOWN_POSITION: usize = 4;
/// CKnownEntity::HasLastKnownPositionBeenSeen.
pub const KNOWN_POSITION_SEEN: usize = 5;
/// CKnownEntity::GetTimeSinceLastKnown.
pub const KNOWN_SINCE_KNOWN: usize = 8;
/// CKnownEntity::GetTimeSinceBecameKnown.
pub const KNOWN_SINCE_BECAME_KNOWN: usize = 9;
/// CKnownEntity::IsVisibleInFOVNow.
pub const KNOWN_VISIBLE_NOW: usize = 11;
/// CKnownEntity::IsVisibleRecently.
pub const KNOWN_VISIBLE_RECENTLY: usize = 12;
/// CKnownEntity::GetTimeSinceBecameVisible.
pub const KNOWN_SINCE_BECAME_VISIBLE: usize = 13;
/// CKnownEntity::GetTimeSinceLastSeen.
pub const KNOWN_SINCE_SEEN: usize = 15;
/// CKnownEntity::WasEverVisible.
pub const KNOWN_EVER_VISIBLE: usize = 16;

// IBody's slots. Head aiming (49 to 57) is a stub in both of GMod's bodies, so a head is
// ours (`body::look`); the rest is the engine's.
/// IBody::GetEyePosition.
pub const BODY_EYE_POSITION: usize = 47;
/// IBody::GetViewVector.
pub const BODY_VIEW_VECTOR: usize = 48;
/// IBody::AimHeadTowards(const Vector&, ...).
pub const BODY_AIM_HEAD: usize = 49;
/// IBody::IsHeadAimingOnTarget.
pub const BODY_HEAD_ON_TARGET: usize = 51;
/// IBody::IsHeadSteady.
pub const BODY_HEAD_STEADY: usize = 52;
/// IBody::StartActivity.
pub const BODY_START_ACTIVITY: usize = 58;
/// IBody::GetActivity.
pub const BODY_ACTIVITY: usize = 60;
/// IBody::IsActivity.
pub const BODY_IS_ACTIVITY: usize = 61;
/// IBody::GetHullWidth.
pub const BODY_HULL_WIDTH: usize = 74;
/// IBody::GetHullHeight.
pub const BODY_HULL_HEIGHT: usize = 75;
/// IBody::GetStandHullHeight.
pub const BODY_STAND_HEIGHT: usize = 76;
/// IBody::GetCrouchHullHeight.
pub const BODY_CROUCH_HEIGHT: usize = 77;
/// IBody::GetHullMins.
pub const BODY_HULL_MINS: usize = 78;
/// IBody::GetHullMaxs.
pub const BODY_HULL_MAXS: usize = 79;
/// IBody::GetSolidMask.
pub const BODY_SOLID_MASK: usize = 80;
/// IBody::GetCollisionGroup.
pub const BODY_COLLISION_GROUP: usize = 81;

/// CLuaNextBotIntention's FirstContainedResponder: `mov rax, [rcx + 0x28]; ret`.
pub const FIRST_CONTAINED: usize = 1;
/// CLuaNextBotIntention's NextContainedResponder.
pub const NEXT_CONTAINED: usize = 2;
/// FirstContainedResponder's code: the intention's Behavior at INTENTION_BEHAVIOR.
pub const RETURNS_BEHAVIOR: [u8; 5] =
    x86::returns_qword_at(Abi::Msvc, crate::memory::layout::INTENTION_BEHAVIOR);

/// CLuaNextBotIntention's Reset (INextBotComponent's, slot 42 of 46): it deletes its Behavior
/// and builds a new one over a fresh CLuaBehaviour, with the engine's own allocator. Unloading
/// gives an adopted bot back its CLuaBehaviour through it (root.rs). `bind` trusts the slot
/// only when its first RESET_SCAN bytes load CLuaBehaviour's vtable (0x9A in, in build 25375525).
pub const INTENTION_RESET: usize = 42;

/// NextBotPlayer<CGMOD_Player>'s INextBot. A player has no statechart of its own, so
/// CreateNextBot2 gives it one: the engine's Behavior, run by CLuaNextBotIntention::Update on a
/// shadow of the intention. That code takes its actor from GetBot() - INEXTBOT_OFFSET and
/// reaches it only at + INEXTBOT_OFFSET, so it never sees that the actor is no CLuaNextBot.
pub const PLAYER_INEXTBOT_OFFSET: usize = 0x32C0;
/// The plain IIntention a player holds: 46 slots, its fields those of INextBotComponent.
pub const INTENTION_SLOTS: usize = 46;
/// IIntention::Update.
pub const INTENTION_UPDATE: usize = 43;
/// INextBotComponent::Upkeep.
pub const INTENTION_UPKEEP: usize = 44;
/// INextBotComponent::GetBot.
pub const COMPONENT_GET_BOT: usize = 45;
/// GetBot's code: the component's bot at COMPONENT_BOT.
pub const RETURNS_BOT: [u8; 5] =
    x86::returns_qword_at(Abi::Msvc, crate::memory::layout::COMPONENT_BOT);

/// IIntention's IContextualQuery answers: in the table at INTENTION_QUERY only (its slot 0 the
/// destructor's thunk), none in the primary table.
pub const INTENTION_QUERY_ANSWERS: std::ops::Range<usize> = 1..QUERY_SLOTS;
/// IIntention's answers as its primary table repeats them: none on MSVC.
pub const INTENTION_PRIMARY_ANSWERS: Option<std::ops::Range<usize>> = None;

// ILocomotion's vtable in GMod's win64 server.dll: INextBotComponent's 46 slots, then its own from
// LOCOMOTION_FIRST in the SDK's declaration order (NextBotLocomotionInterface.h at source-sdk-2013
// be57e3d), but for one virtual GMod has that the SDK lacks, at 100, between ShouldCollideWith
// and AdjustPosture, which answers true; `GModExtra` here. root.rs's test holds the count and the
// slots whose code is recognisable to the binary.
/// ILocomotion's slots.
pub const LOCOMOTION_SLOTS: usize = 103;
/// ILocomotion's first own slot.
pub const LOCOMOTION_FIRST: usize = 46;
/// ILocomotion's own slots' methods, from LOCOMOTION_FIRST.
pub const LOCOMOTION_METHODS: [&str; LOCOMOTION_SLOTS - LOCOMOTION_FIRST] = [
    "Approach",
    "DriveTo",
    "ClimbUpToLedge",
    "JumpAcrossGap",
    "Jump",
    "IsClimbingOrJumping",
    "IsClimbingUpToLedge",
    "IsJumpingAcrossGap",
    "IsScrambling",
    "Run",
    "Walk",
    "Stop",
    "IsRunning",
    "SetDesiredSpeed",
    "GetDesiredSpeed",
    "SetSpeedLimit",
    "GetSpeedLimit",
    "IsOnGround",
    "GetGround",
    "GetGroundNormal",
    "GetGroundSpeed",
    "GetGroundMotionVector",
    "ClimbLadder",
    "DescendLadder",
    "IsUsingLadder",
    "IsAscendingOrDescendingLadder",
    "IsAbleToAutoCenterOnLadder",
    "FaceTowards",
    "SetDesiredLean",
    "GetDesiredLean",
    "IsAbleToJumpAcrossGaps",
    "IsAbleToClimb",
    "GetFeet",
    "GetStepHeight",
    "GetMaxJumpHeight",
    "GetDeathDropHeight",
    "GetRunSpeed",
    "GetWalkSpeed",
    "GetMaxAcceleration",
    "GetMaxDeceleration",
    "GetVelocity",
    "GetSpeed",
    "GetMotionVector",
    "IsAreaTraversable",
    "GetTraversableSlopeLimit",
    "IsPotentiallyTraversable",
    "HasPotentialGap",
    "IsGap",
    "IsEntityTraversable",
    "IsStuck",
    "GetStuckDuration",
    "ClearStuckStatus",
    "IsAttemptingToMove",
    "ShouldCollideWith",
    "GModExtra",
    "AdjustPosture",
    "StuckMonitor",
];

/// The slot of ILocomotion's method `name`, by LOCOMOTION_METHODS; None for a name it lacks.
pub fn locomotion_slot(name: &str) -> Option<usize> {
    LOCOMOTION_METHODS
        .iter()
        .position(|method| *method == name)
        .map(|place| LOCOMOTION_FIRST + place)
}

// The engine's interfaces a bot's sight calls (`engine::world`), from engine.dll's
// `CreateInterface`: the SDK's order, which clang's dump holds (`layout/sdk2013.json`'s msvc), no destructor in either.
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
mod tests {
    use super::*;
    use crate::memory::abi::record;
    use crate::memory::layout;
    use std::error::Error;

    /// Every constant `layout/win64.json`'s `layout_rs` records, by its name, with its value here:
    /// this module's and the ABI-neutral ones `layout` and `action` hold.
    fn constants() -> Vec<(&'static str, i64)> {
        macro_rules! named {
            ($($path:path),* $(,)?) => {
                vec![$((stringify!($path).rsplit("::").next().unwrap_or("").trim(), $path as i64)),*]
            };
        }
        named![
            ACTION_SLOTS,
            QUERY_SLOTS,
            DESTRUCTOR,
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
            IS_ALIVE,
            IS_PLAYER,
            EYE_POSITION,
            EYE_ANGLES,
            ENTITY_TEAM,
            INEXTBOT_OFFSET,
            GET_BODY,
            GET_INTENTION,
            GET_VISION,
            VISION_SLOTS,
            LUA_VISION_SLOTS,
            BODY_SLOTS,
            KNOWN_SLOTS,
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
            VISION_FOR_EACH_KNOWN,
            VISION_SET_MAX_RANGE,
            layout::USE_FOV,
            layout::DISREGARD_FOV,
            layout::TEAM_ANY,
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
            layout::KNOWN_HANDLE,
            layout::HANDLE_INDEX_BITS,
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
            layout::INTENTION_BEHAVIOR,
            INTENTION_RESET,
            layout::RESET_SCAN,
            layout::BEHAVIOR_ACTION,
            layout::BEHAVIOR_WORDS,
            layout::BEHAVIOR_ME,
            PLAYER_INEXTBOT_OFFSET,
            INTENTION_SLOTS,
            INTENTION_UPDATE,
            INTENTION_UPKEEP,
            COMPONENT_GET_BOT,
            layout::COMPONENT_INTERVAL,
            layout::COMPONENT_BOT,
            layout::INTENTION_QUERY,
            layout::SHADOW_WORDS,
            layout::ENTITY_LIST_ENTRIES,
            layout::ENTITY_INFO_SIZE,
            layout::MAX_PLAYERS,
            layout::CONTINUE,
            layout::CHANGE_TO,
            layout::SUSPEND_FOR,
            layout::RESULT_TRY,
            layout::ANSWER_NO,
            layout::ANSWER_YES,
            layout::ANSWER_UNDEFINED,
        ]
    }

    #[test]
    fn test_msvc_slots_match_win64_record() -> Result<(), Box<dyn Error>> {
        let json = record::read("win64.json")?;
        let recorded = json.get("layout_rs").ok_or("win64.json has no layout_rs")?;
        let ours = constants();
        for (name, value) in &ours {
            let wanted = recorded
                .get(name)
                .and_then(record::Json::number)
                .ok_or(format!("win64.json records no {name}"))?;
            assert_eq!(*value, wanted, "{name}");
        }
        for name in recorded.keys() {
            assert!(
                ours.iter().any(|(ours, _)| *ours == name),
                "win64.json records {name}, which this test does not name"
            );
        }
        Ok(())
    }

    #[test]
    fn test_responder_events_sit_as_far_from_actions_as_on_itanium() {
        use crate::memory::abi::itanium;
        assert_eq!(
            ON_LEAVE_GROUND - RESPONDER_FIRST_EVENT,
            itanium::ON_LEAVE_GROUND - itanium::RESPONDER_FIRST_EVENT
        );
        assert_eq!(RESPONDER_COMMAND_STRING + 48, ON_COMMAND_STRING);
    }
}
