//! The engine's NextBot objects as GMod's win64 server.dll lays them out: the
//! SDK's NextBotBehavior.h with Dota's #ifdef block out, read from the binary
//! (CLuaNextBotIntention::Reset constructs both, and its slots 1 and 43 read them).
//! A GMod update can move any of this: `engine::open` checks what it can against
//! the running binary and refuses to bind otherwise.

pub use nextbot2_api::memory::action::*;
use nextbot2_api::platform_constants;

platform_constants! {
    ACTION_CLASS: &str = ".?AV?$Action@VCLuaNextBot@@@@", "6ActionI11CLuaNextBotE";
    ROOT_CLASS: &str = ".?AVCLuaBehaviour@@", "13CLuaBehaviour";
    BOT_CLASS: &str = ".?AVCLuaNextBot@@", "11CLuaNextBot";
    INTENTION_CLASS: &str = ".?AVCLuaNextBotIntention@CLuaNextBot@@", "N11CLuaNextBot20CLuaNextBotIntentionE";
    ENTITY_LIST_CLASS: &str = ".?AVCGlobalEntityList@@", "17CGlobalEntityList";
    PLAYER_CLASS: &str = ".?AV?$NextBotPlayer@VCGMOD_Player@@@@", "13NextBotPlayerI12CGMOD_PlayerE";
    BASE_INTENTION_CLASS: &str = ".?AVIIntention@@", "10IIntention";
    BEHAVIOR_CLASS: &str = ".?AV?$Behavior@VCLuaNextBot@@@@", "8BehaviorI11CLuaNextBotE";
}

// IHandleEntity::GetRefEHandle on every entity's primary vtable (`lea rax, [rcx+0x3FC]; ret`
// in GMod's win64 server.dll, CBaseEntity's and every class's below it): an entity pointer's
// handle, and so its index.
platform_constants! {
    ENTITY_REF_EHANDLE: usize = 2, 3;
    BASE_ENTITY_CLASS: &str = ".?AVCBaseEntity@@", "11CBaseEntity";
}

// CBaseEntity's slots and field, checked by reach.rs against the Lua methods' calls.
platform_constants! {
    IS_ALIVE: usize = 66, 67;
    IS_PLAYER: usize = 81, 82;
    EYE_POSITION: usize = 132, 133;
    EYE_ANGLES: usize = 133, 134;
    ENTITY_TEAM: usize = 0x2A4, 0x2D4;
    // CBaseEntity::m_lifeState (a char, LIFE_ALIVE 0): what IsAlive reads (`cmp byte ptr [rcx+0x168],
    // 0; sete al; ret` on CBaseEntity, CGMOD_Player and the bot player), and where every SendProp of
    // it puts it. reach.rs holds IsAlive to it before the roster reads it as a field.
    ENTITY_LIFE_STATE: usize = 0x168, 0x198;
    // CBaseEntity::m_fFlags, whose FL_ONGROUND bit IsOnGround reads (`movzx edx, byte ptr [rbx+0x194];
    // and dl, 1`); m_iEFlags, whose EFL_DIRTY_ABSVELOCITY GetVelocity tests before it has
    // CalcAbsoluteVelocity bring m_vecAbsVelocity up to date and reads it. reach.rs holds both methods
    // to them, and finds CalcAbsoluteVelocity by GetVelocity's call.
    ENTITY_FLAGS: usize = 0x194, 0x1C4;
}
pub const FL_ONGROUND: u8 = 1;
platform_constants! {
    ENTITY_EFLAGS: usize = 0x190, 0x1C0;
}
pub const EFL_DIRTY_ABSVELOCITY: u32 = 1 << 12;
platform_constants! {
    ENTITY_ABS_VELOCITY: usize = 0x2D4, 0x304;
    // GMod's player classes, whose IsPlayer answers `mov al, 1; ret`: a real player and a bot player.
    GMOD_PLAYER_CLASS: &str = ".?AVCGMOD_Player@@", "12CGMOD_Player";
}

// INextBot, at INEXTBOT_OFFSET in a CLuaNextBot. Its component getters, each making
// its component the first time it is asked on a player and a CLuaNextBot's vision.
platform_constants! {
    INEXTBOT_OFFSET: usize = 0x2240, 0x2258;
    GET_BODY: usize = 49, 50;
    GET_INTENTION: usize = 50, 51;
    GET_VISION: usize = 51, 52;
}

// The components' classes: IVision and IBody are what a bot player has, the CLua ones a
// CLuaNextBot's. CLuaNextBotVision adds one slot, SetMaxVisionRange.
platform_constants! {
    VISION_CLASS: &str = ".?AVIVision@@", "7IVision";
    LUA_VISION_CLASS: &str = ".?AVCLuaNextBotVision@@", "17CLuaNextBotVision";
    BODY_CLASS: &str = ".?AVIBody@@", "5IBody";
    LUA_BODY_CLASS: &str = ".?AVCLuaNextBotBody@@", "15CLuaNextBotBody";
}
platform_constants! {
    /// A CLuaNextBot's locomotion: GMod's own, a `NextBotGroundLocomotion` (111 slots, the first
    /// 103 `ILocomotion`'s), read from server.dll's RTTI.
    LUA_LOCOMOTION_CLASS: &str = ".?AVCLuaLocomotion@@", "14CLuaLocomotion";
    KNOWN_CLASS: &str = ".?AVCKnownEntity@@", "12CKnownEntity";
    VISION_SLOTS: usize = 73, 74;
    LUA_VISION_SLOTS: usize = 74, 75;
    BODY_SLOTS: usize = 82, 83;
    LUA_LOCOMOTION_SLOTS: usize = 111, 112;
    KNOWN_SLOTS: usize = 20, 21;
}

// IVision's slots, as the binary orders them: MSVC puts an overloaded virtual's overloads
// together, last declared first, so each pair is the SDK header's reversed.
platform_constants! {
    VISION_PRIMARY_THREAT: usize = 48, 49;
    VISION_TIME_SINCE_VISIBLE: usize = 49, 50;
    VISION_CLOSEST_KNOWN_FILTER: usize = 50, 53;
    VISION_CLOSEST_KNOWN: usize = 51, 51;
    VISION_KNOWN_COUNT: usize = 52, 52;
    VISION_GET_KNOWN: usize = 53, 54;
    VISION_ADD_KNOWN: usize = 54, 55;
    VISION_FORGET: usize = 55, 56;
    VISION_FORGET_ALL: usize = 56, 57;
    VISION_MAX_RANGE: usize = 58, 59;
    VISION_MIN_RECOGNIZE: usize = 59, 60;
    VISION_ABLE_TO_SEE_POINT: usize = 60, 62;
    VISION_ABLE_TO_SEE: usize = 61, 61;
    VISION_IN_FOV: usize = 64, 66;
    VISION_IN_FOV_POINT: usize = 65, 65;
    VISION_DEFAULT_FOV: usize = 66, 67;
    VISION_FOV: usize = 67, 68;
    VISION_SET_FOV: usize = 68, 69;
    VISION_CLEAR_TO_POINT: usize = 69, 70;
    VISION_CLEAR_TO: usize = 70, 71;
    VISION_LOOKING_AT: usize = 71, 73;
    VISION_LOOKING_AT_POINT: usize = 72, 72;
    VISION_FOR_EACH_KNOWN: usize = 46, 47;
}
platform_constants! {
    /// CLuaNextBotVision's own: its range at VISION_RANGE, which slot 58 reads.
    VISION_SET_MAX_RANGE: usize = 73, 74;
}
/// CLuaNextBotVision's range, a float.
pub const VISION_RANGE: usize = 0x260;
/// IVision::FieldOfViewCheckType
pub const USE_FOV: i32 = 0;
pub const DISREGARD_FOV: i32 = 1;
/// TEAM_ANY, which slot 51 compares its team with.
pub const TEAM_ANY: i32 = -2;

// CKnownEntity's slots, and its handle: the entity's index in its low 14 bits, its serial
// above (CKnownEntity::GetEntity decodes it so).
platform_constants! {
    KNOWN_ENTITY: usize = 3, 4;
    KNOWN_POSITION: usize = 4, 5;
}
/// CKnownEntity's last known position, a Vector, which slot KNOWN_POSITION returns.
pub const KNOWN_LAST_POSITION: usize = 0x0C;
platform_constants! {
    KNOWN_POSITION_SEEN: usize = 5, 6;
    KNOWN_SINCE_KNOWN: usize = 8, 9;
    KNOWN_SINCE_BECAME_KNOWN: usize = 9, 10;
    KNOWN_VISIBLE_NOW: usize = 11, 12;
    KNOWN_VISIBLE_RECENTLY: usize = 12, 13;
    KNOWN_SINCE_BECAME_VISIBLE: usize = 13, 14;
    KNOWN_SINCE_SEEN: usize = 15, 16;
    KNOWN_EVER_VISIBLE: usize = 16, 17;
}
pub const KNOWN_HANDLE: usize = 0x08;
pub const HANDLE_INDEX_BITS: u32 = 14;

// IBody's slots. Head aiming (49 to 57) is a stub in both of GMod's bodies, so a head is
// ours (`body::look`); the rest is the engine's.
platform_constants! {
    BODY_EYE_POSITION: usize = 47, 48;
    BODY_VIEW_VECTOR: usize = 48, 49;
    BODY_AIM_HEAD: usize = 49, 51;
    BODY_HEAD_ON_TARGET: usize = 51, 52;
    BODY_HEAD_STEADY: usize = 52, 53;
    BODY_START_ACTIVITY: usize = 58, 59;
    BODY_ACTIVITY: usize = 60, 61;
    BODY_IS_ACTIVITY: usize = 61, 62;
    BODY_HULL_WIDTH: usize = 74, 75;
    BODY_HULL_HEIGHT: usize = 75, 76;
    BODY_STAND_HEIGHT: usize = 76, 77;
    BODY_CROUCH_HEIGHT: usize = 77, 78;
    BODY_HULL_MINS: usize = 78, 79;
    BODY_HULL_MAXS: usize = 79, 80;
    BODY_SOLID_MASK: usize = 80, 81;
    BODY_COLLISION_GROUP: usize = 81, 82;
}

// CLuaNextBotIntention: slot FIRST_CONTAINED is `mov rax, [rcx + 0x28]; ret`.
platform_constants! {
    FIRST_CONTAINED: usize = 1, 2;
    NEXT_CONTAINED: usize = 2, 3;
}
pub const INTENTION_BEHAVIOR: usize = 0x28;

// CLuaNextBotIntention's Reset (INextBotComponent's, slot 42 of 46): it deletes its Behavior
// and builds a new one over a fresh CLuaBehaviour, with the engine's own allocator. Unloading
// gives an adopted bot back its CLuaBehaviour through it (root.rs). `bind` trusts the slot
// only when its first RESET_SCAN bytes load CLuaBehaviour's vtable (0x9A in, in build 25375525).
platform_constants! {
    INTENTION_RESET: usize = 42, 43;
}
pub const RESET_SCAN: usize = 0x200;

// Behavior<CLuaNextBot>: the action at its root.
pub const BEHAVIOR_ACTION: usize = 0x10;
pub const BEHAVIOR_WORDS: usize = 14; // CLuaNextBotIntention::Reset allocates 0x70
                                      // The actor it last updated with; ~Behavior ends its actions only when one is set.
pub const BEHAVIOR_ME: usize = 0x48;

// NextBotPlayer<CGMOD_Player>'s INextBot, and the plain IIntention it holds: 46
// slots, its fields those of INextBotComponent (0x28 bytes). A player has no
// statechart of its own, so CreateNextBot2 gives it one: the engine's Behavior,
// run by CLuaNextBotIntention::Update on a shadow of the intention. That code takes
// its actor from GetBot() - INEXTBOT_OFFSET and reaches it only at + INEXTBOT_OFFSET,
// so it never sees that the actor is no CLuaNextBot.
platform_constants! {
    PLAYER_INEXTBOT_OFFSET: usize = 0x32C0, 0x3318;
    INTENTION_SLOTS: usize = 46, 55;
    INTENTION_UPDATE: usize = 43, 44;
    INTENTION_UPKEEP: usize = 44, 45;
    COMPONENT_GET_BOT: usize = 45, 46;
}
pub const COMPONENT_INTERVAL: usize = 0x0C;
pub const COMPONENT_BOT: usize = 0x10;
pub const INTENTION_QUERY: usize = 0x20;
pub const SHADOW_WORDS: usize = 6;

// CBaseEntityList: its vtable, then CEntInfo { entity, serial, prev, next } by entindex.
pub const ENTITY_LIST_ENTRIES: usize = 8;
pub const ENTITY_INFO_SIZE: usize = 0x20;
/// A player's entity index is at most this: Source's MAX_PLAYERS, as GMod has it.
pub const MAX_PLAYERS: usize = 128;
/// An entity's index is below this: GMod's MAX_EDICTS (8192, 1 << 13); the list has at least
/// as many entries.
pub const MAX_EDICTS: usize = 8192;

// ILocomotion's vtable in GMod's win64 server.dll: INextBotComponent's 46 slots, then its own from
// LOCOMOTION_FIRST in the SDK's declaration order (NextBotLocomotionInterface.h at source-sdk-2013
// be57e3d), but for one virtual GMod has that the SDK lacks, at 100, between ShouldCollideWith
// and AdjustPosture, which answers true; `GModExtra` here. root.rs's test holds the count and the
// slots whose code is recognisable to the binary.
platform_constants! {
    LOCOMOTION_CLASS: &str = ".?AVILocomotion@@", "11ILocomotion";
    LOCOMOTION_SLOTS: usize = 103, 104;
    LOCOMOTION_FIRST: usize = 46, 47;
}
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    // the engine's 64-bit layout: a 32-bit build binds no engine and lays these out otherwise
    #[cfg(target_pointer_width = "64")]
    #[test]
    fn an_action_is_laid_out_as_the_binary_constructs_it() {
        assert_eq!(offset_of!(Action, query_vtable), 0x08);
        assert_eq!(offset_of!(Action, behavior), 0x10);
        assert_eq!(offset_of!(Action, parent), 0x18);
        assert_eq!(offset_of!(Action, child), 0x20);
        assert_eq!(offset_of!(Action, buried), 0x28);
        assert_eq!(offset_of!(Action, covering), 0x30);
        assert_eq!(offset_of!(Action, actor), 0x38);
        assert_eq!(offset_of!(Action, event), 0x40);
        assert_eq!(offset_of!(Action, started), 0x60);
        assert_eq!(offset_of!(Action, suspended), 0x61);
        assert_eq!(
            size_of::<Action>(),
            0x68,
            "CLuaNextBotIntention::Reset allocates 0x68"
        );
    }

    // the engine's 64-bit layout: a 32-bit build binds no engine and lays these out otherwise
    #[cfg(target_pointer_width = "64")]
    #[test]
    fn a_result_is_laid_out_as_the_hooks_fill_it() {
        assert_eq!(size_of::<ActionResult>(), 0x18);
        assert_eq!(offset_of!(EventResult, action), 0x08);
        assert_eq!(offset_of!(EventResult, reason), 0x10);
        assert_eq!(offset_of!(EventResult, priority), 0x18);
    }

    // the engine's 64-bit layout: a 32-bit build binds no engine and lays these out otherwise
    #[cfg(target_pointer_width = "64")]
    #[test]
    fn our_fields_come_after_the_engines() {
        assert_eq!(offset_of!(LuaAction, id), 0x68);
    }
}
