//! The engine's NextBot objects as GMod's win64 server.dll lays them out: the
//! SDK's NextBotBehavior.h with Dota's #ifdef block out, read from the binary
//! (CLuaNextBotIntention::Reset constructs both, and its slots 1 and 43 read them).
//! A GMod update can move any of this: `engine::open` checks what it can against
//! the running binary and refuses to bind otherwise.

use std::ffi::{c_char, c_void};

pub const ACTION_CLASS: &str = ".?AV?$Action@VCLuaNextBot@@@@";
pub const ROOT_CLASS: &str = ".?AVCLuaBehaviour@@";
pub const BOT_CLASS: &str = ".?AVCLuaNextBot@@";
pub const INTENTION_CLASS: &str = ".?AVCLuaNextBotIntention@CLuaNextBot@@";
pub const ENTITY_LIST_CLASS: &str = ".?AVCGlobalEntityList@@";
pub const PLAYER_CLASS: &str = ".?AV?$NextBotPlayer@VCGMOD_Player@@@@";
pub const BASE_INTENTION_CLASS: &str = ".?AVIIntention@@";
pub const BEHAVIOR_CLASS: &str = ".?AV?$Behavior@VCLuaNextBot@@@@";

/// INextBotEventResponder's 42, then Action's own.
pub const ACTION_SLOTS: usize = 91;
pub const QUERY_SLOTS: usize = 9;

// Action's slots.
pub const DESTRUCTOR: usize = 0;
pub const GET_NAME: usize = 42;
pub const ON_START: usize = 45;
pub const UPDATE: usize = 46;
pub const ON_END: usize = 47;
pub const ON_SUSPEND: usize = 48;
pub const ON_RESUME: usize = 49;
pub const INITIAL_CONTAINED: usize = 50;
// INextBotEventResponder's events on Action, in the SDK's order (NextBotBehavior.h): the twelve
// CLuaBehaviour overrides (51, 52, 53, 56, 57, 62, 63, 64, 65, 66, 67, 71, which root.rs holds to
// the binary) are GMod's NEXTBOT hooks, and fall where the SDK's order puts those events.
pub const ON_LEAVE_GROUND: usize = 51;
pub const ON_LAND_ON_GROUND: usize = 52;
pub const ON_CONTACT: usize = 53;
pub const ON_MOVE_TO_SUCCESS: usize = 54;
pub const ON_MOVE_TO_FAILURE: usize = 55;
pub const ON_STUCK: usize = 56;
pub const ON_UNSTUCK: usize = 57;
pub const ON_IGNITE: usize = 62;
pub const ON_INJURED: usize = 63;
pub const ON_KILLED: usize = 64;
pub const ON_OTHER_KILLED: usize = 65;
pub const ON_SIGHT: usize = 66;
pub const ON_LOST_SIGHT: usize = 67;
pub const ON_SOUND: usize = 68;
pub const ON_WEAPON_FIRED: usize = 70;
pub const ON_NAV_AREA_CHANGED: usize = 71;
pub const ON_PICK_UP: usize = 73;
pub const ON_DROP: usize = 74;
pub const ON_COMMAND_STRING: usize = 82;

// IHandleEntity::GetRefEHandle on every entity's primary vtable (`lea rax, [rcx+0x3FC]; ret`
// in GMod's win64 server.dll, CBaseEntity's and every class's below it): an entity pointer's
// handle, and so its index.
pub const ENTITY_REF_EHANDLE: usize = 2;

// IContextualQuery's slots, in the vtable at +8.
pub const SHOULD_HURRY: usize = 2;
pub const SHOULD_RETREAT: usize = 3;

// INextBotEventResponder's OnCommandString, on an INextBot: the event's way in.
pub const RESPONDER_COMMAND_STRING: usize = 34;

// CBaseEntity's slots and field, checked by reach.rs against the Lua methods' calls.
pub const IS_ALIVE: usize = 66;
pub const IS_PLAYER: usize = 81;
pub const EYE_POSITION: usize = 132;
pub const EYE_ANGLES: usize = 133;
pub const ENTITY_TEAM: usize = 0x2A4;
// CBaseEntity::m_lifeState (a char, LIFE_ALIVE 0): what IsAlive reads (`cmp byte ptr [rcx+0x168],
// 0; sete al; ret` on CBaseEntity, CGMOD_Player and the bot player), and where every SendProp of
// it puts it. reach.rs holds IsAlive to it before the roster reads it as a field.
pub const ENTITY_LIFE_STATE: usize = 0x168;
// CBaseEntity::m_fFlags, whose FL_ONGROUND bit IsOnGround reads (`movzx edx, byte ptr [rbx+0x194];
// and dl, 1`); m_iEFlags, whose EFL_DIRTY_ABSVELOCITY GetVelocity tests before it has
// CalcAbsoluteVelocity bring m_vecAbsVelocity up to date and reads it. reach.rs holds both methods
// to them, and finds CalcAbsoluteVelocity by GetVelocity's call.
pub const ENTITY_FLAGS: usize = 0x194;
pub const FL_ONGROUND: u8 = 1;
pub const ENTITY_EFLAGS: usize = 0x190;
pub const EFL_DIRTY_ABSVELOCITY: u32 = 1 << 12;
pub const ENTITY_ABS_VELOCITY: usize = 0x2D4;
// GMod's player classes, whose IsPlayer answers `mov al, 1; ret`: a real player and a bot player.
pub const GMOD_PLAYER_CLASS: &str = ".?AVCGMOD_Player@@";

// INextBot, at INEXTBOT_OFFSET in a CLuaNextBot. Its component getters, each making
// its component the first time it is asked on a player and a CLuaNextBot's vision.
pub const INEXTBOT_OFFSET: usize = 0x2240;
pub const GET_BODY: usize = 49;
pub const GET_INTENTION: usize = 50;
pub const GET_VISION: usize = 51;

// The components' classes: IVision and IBody are what a bot player has, the CLua ones a
// CLuaNextBot's. CLuaNextBotVision adds one slot, SetMaxVisionRange.
pub const VISION_CLASS: &str = ".?AVIVision@@";
pub const LUA_VISION_CLASS: &str = ".?AVCLuaNextBotVision@@";
pub const BODY_CLASS: &str = ".?AVIBody@@";
pub const LUA_BODY_CLASS: &str = ".?AVCLuaNextBotBody@@";
pub const KNOWN_CLASS: &str = ".?AVCKnownEntity@@";
pub const VISION_SLOTS: usize = 73;
pub const LUA_VISION_SLOTS: usize = 74;
pub const BODY_SLOTS: usize = 82;
pub const KNOWN_SLOTS: usize = 20;

// IVision's slots, as the binary orders them: MSVC puts an overloaded virtual's overloads
// together, last declared first, so each pair is the SDK header's reversed.
pub const VISION_PRIMARY_THREAT: usize = 48;
pub const VISION_TIME_SINCE_VISIBLE: usize = 49;
pub const VISION_CLOSEST_KNOWN_FILTER: usize = 50;
pub const VISION_CLOSEST_KNOWN: usize = 51;
pub const VISION_KNOWN_COUNT: usize = 52;
pub const VISION_GET_KNOWN: usize = 53;
pub const VISION_ADD_KNOWN: usize = 54;
pub const VISION_FORGET: usize = 55;
pub const VISION_FORGET_ALL: usize = 56;
pub const VISION_MAX_RANGE: usize = 58;
pub const VISION_MIN_RECOGNIZE: usize = 59;
pub const VISION_ABLE_TO_SEE_POINT: usize = 60;
pub const VISION_ABLE_TO_SEE: usize = 61;
pub const VISION_IN_FOV: usize = 64;
pub const VISION_IN_FOV_POINT: usize = 65;
pub const VISION_DEFAULT_FOV: usize = 66;
pub const VISION_FOV: usize = 67;
pub const VISION_SET_FOV: usize = 68;
pub const VISION_CLEAR_TO_POINT: usize = 69;
pub const VISION_CLEAR_TO: usize = 70;
pub const VISION_LOOKING_AT: usize = 71;
pub const VISION_LOOKING_AT_POINT: usize = 72;
pub const VISION_FOR_EACH_KNOWN: usize = 46;
/// CLuaNextBotVision's own: its range at VISION_RANGE, which slot 58 reads.
pub const VISION_SET_MAX_RANGE: usize = 73;
/// CLuaNextBotVision's range, a float.
pub const VISION_RANGE: usize = 0x260;
/// IVision::FieldOfViewCheckType
pub const USE_FOV: i32 = 0;
pub const DISREGARD_FOV: i32 = 1;
/// TEAM_ANY, which slot 51 compares its team with.
pub const TEAM_ANY: i32 = -2;

// CKnownEntity's slots, and its handle: the entity's index in its low 14 bits, its serial
// above (CKnownEntity::GetEntity decodes it so).
pub const KNOWN_ENTITY: usize = 3;
pub const KNOWN_POSITION: usize = 4;
/// CKnownEntity's last known position, a Vector, which slot KNOWN_POSITION returns.
pub const KNOWN_LAST_POSITION: usize = 0x0C;
pub const KNOWN_POSITION_SEEN: usize = 5;
pub const KNOWN_SINCE_KNOWN: usize = 8;
pub const KNOWN_SINCE_BECAME_KNOWN: usize = 9;
pub const KNOWN_VISIBLE_NOW: usize = 11;
pub const KNOWN_VISIBLE_RECENTLY: usize = 12;
pub const KNOWN_SINCE_BECAME_VISIBLE: usize = 13;
pub const KNOWN_SINCE_SEEN: usize = 15;
pub const KNOWN_EVER_VISIBLE: usize = 16;
pub const KNOWN_HANDLE: usize = 0x08;
pub const HANDLE_INDEX_BITS: u32 = 14;

// IBody's slots. Head aiming (49 to 57) is a stub in both of GMod's bodies, so a head is
// ours (`body::look`); the rest is the engine's.
pub const BODY_EYE_POSITION: usize = 47;
pub const BODY_VIEW_VECTOR: usize = 48;
pub const BODY_AIM_HEAD: usize = 49;
pub const BODY_HEAD_ON_TARGET: usize = 51;
pub const BODY_HEAD_STEADY: usize = 52;
pub const BODY_START_ACTIVITY: usize = 58;
pub const BODY_ACTIVITY: usize = 60;
pub const BODY_IS_ACTIVITY: usize = 61;
pub const BODY_HULL_WIDTH: usize = 74;
pub const BODY_HULL_HEIGHT: usize = 75;
pub const BODY_STAND_HEIGHT: usize = 76;
pub const BODY_CROUCH_HEIGHT: usize = 77;
pub const BODY_HULL_MINS: usize = 78;
pub const BODY_HULL_MAXS: usize = 79;
pub const BODY_SOLID_MASK: usize = 80;
pub const BODY_COLLISION_GROUP: usize = 81;

// CLuaNextBotIntention: slot FIRST_CONTAINED is `mov rax, [rcx + 0x28]; ret`.
pub const FIRST_CONTAINED: usize = 1;
pub const NEXT_CONTAINED: usize = 2;
pub const INTENTION_BEHAVIOR: usize = 0x28;
pub const RETURNS_BEHAVIOR: [u8; 5] = crate::x86::returns_qword_at(INTENTION_BEHAVIOR);

// CLuaNextBotIntention's Reset (INextBotComponent's, slot 42 of 46): it deletes its Behavior
// and builds a new one over a fresh CLuaBehaviour, with the engine's own allocator. Unloading
// gives an adopted bot back its CLuaBehaviour through it (root.rs). `bind` trusts the slot
// only when its first RESET_SCAN bytes load CLuaBehaviour's vtable (0x9A in, in build 25375525).
pub const INTENTION_RESET: usize = 42;
pub const RESET_SCAN: usize = 0x200;

// Behavior<CLuaNextBot>: the action at its root.
pub const BEHAVIOR_ACTION: usize = 0x10;
pub const BEHAVIOR_WORDS: usize = 14; // CLuaNextBotIntention::Reset allocates 0x70
                                      // The actor it last updated with; ~Behavior ends its actions only when one is set.
pub const BEHAVIOR_ME: usize = 0x48;

// NextBotPlayer<CGMOD_Player>'s INextBot, and the plain IIntention it holds: 46
// slots, its fields those of INextBotComponent (0x28 bytes). A player has no
// statechart of its own, so CreateNextSoldier gives it one: the engine's Behavior,
// run by CLuaNextBotIntention::Update on a shadow of the intention. That code takes
// its actor from GetBot() - INEXTBOT_OFFSET and reaches it only at + INEXTBOT_OFFSET,
// so it never sees that the actor is no CLuaNextBot.
pub const PLAYER_INEXTBOT_OFFSET: usize = 0x32C0;
pub const INTENTION_SLOTS: usize = 46;
pub const INTENTION_UPDATE: usize = 43;
pub const INTENTION_UPKEEP: usize = 44;
pub const COMPONENT_GET_BOT: usize = 45;
pub const COMPONENT_INTERVAL: usize = 0x0C;
pub const COMPONENT_BOT: usize = 0x10;
pub const INTENTION_QUERY: usize = 0x20;
pub const SHADOW_WORDS: usize = 6;
pub const RETURNS_BOT: [u8; 5] = crate::x86::returns_qword_at(COMPONENT_BOT);

// CBaseEntityList: its vtable, then CEntInfo { entity, serial, prev, next } by entindex.
pub const ENTITY_LIST_ENTRIES: usize = 8;
pub const ENTITY_INFO_SIZE: usize = 0x20;
/// A player's entity index is at most this: Source's MAX_PLAYERS, as GMod has it.
pub const MAX_PLAYERS: usize = 128;
/// An entity's index is below this: GMod's MAX_EDICTS (8192, 1 << 13); the list has at least
/// as many entries.
pub const MAX_EDICTS: usize = 8192;

// ActionResultType, EventResultPriorityType, QueryResultType
pub const CONTINUE: i32 = 0;
pub const CHANGE_TO: i32 = 1;
pub const SUSPEND_FOR: i32 = 2;
pub const RESULT_TRY: i32 = 1;
pub const RESULT_IMPORTANT: i32 = 2;
pub const RESULT_CRITICAL: i32 = 3;
pub const ANSWER_NO: i32 = 0;
pub const ANSWER_YES: i32 = 1;
pub const ANSWER_UNDEFINED: i32 = 2;

/// ActionResult<Actor>, returned through a hidden pointer.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ActionResult {
    pub kind: i32,
    pub action: *mut Action,
    pub reason: *const c_char,
}

/// EventDesiredResult<Actor>, returned through a hidden pointer.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct EventResult {
    pub kind: i32,
    pub action: *mut Action,
    pub reason: *const c_char,
    pub priority: i32,
}

/// Action<CLuaNextBot>'s fields: the engine owns what they mean.
#[repr(C)]
pub struct Action {
    pub vtable: *const usize,
    pub query_vtable: *const usize,
    pub behavior: *mut c_void,
    pub parent: *mut Action,
    pub child: *mut Action,
    pub buried: *mut Action,
    pub covering: *mut Action,
    pub actor: *mut c_void,
    pub event: EventResult,
    pub started: bool,
    pub suspended: bool,
}

/// What the binding keeps on an Action of ours after the engine's own fields: at
/// `ActionLayout::tail()`, which is `LuaAction`'s `id` in the compiled layout.
#[repr(C)]
pub struct Tail {
    pub id: u32,
    /// A native action's own (its `Kind` says what it means); nothing for a Lua one.
    pub state: u64,
    /// engine.End ran its OnEnd already: the engine's destructor must not again.
    pub ended: bool,
    /// Why it was started: the reason of the change or suspension that made it (none for a
    /// first contained action), which engine.Observe's observer is told as it starts.
    pub entered: crate::outcome::Reason,
    /// Why it last answered to leave (a change, a suspension or done): told as it ends or is
    /// suspended, and to what it uncovers as that resumes.
    pub leaving: crate::outcome::Reason,
}

/// An Action of ours: the engine's, and the slot of its Lua table.
#[repr(C)]
pub struct LuaAction {
    pub base: Action,
    pub id: u32,
    /// A native action's own (its `Kind` says what it means); nothing for a Lua one.
    pub state: u64,
    /// engine.End has run its OnEnd: the destructor's own, later, is not to.
    pub ended: bool,
}

// ILocomotion's vtable in GMod's win64 server.dll: INextBotComponent's 46 slots, then its own from
// LOCOMOTION_FIRST in the SDK's declaration order (NextBotLocomotionInterface.h at source-sdk-2013
// be57e3d), but for one virtual GMod has that the SDK lacks, at 100, between ShouldCollideWith
// and AdjustPosture, which answers true; `GModExtra` here. root.rs's test holds the count and the
// slots whose code is recognisable to the binary.
pub const LOCOMOTION_CLASS: &str = ".?AVILocomotion@@";
pub const LOCOMOTION_SLOTS: usize = 103;
pub const LOCOMOTION_FIRST: usize = 46;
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

    #[test]
    fn a_result_is_laid_out_as_the_hooks_fill_it() {
        assert_eq!(size_of::<ActionResult>(), 0x18);
        assert_eq!(offset_of!(EventResult, action), 0x08);
        assert_eq!(offset_of!(EventResult, reason), 0x10);
        assert_eq!(offset_of!(EventResult, priority), 0x18);
    }

    #[test]
    fn our_fields_come_after_the_engines() {
        assert_eq!(offset_of!(LuaAction, id), 0x68);
    }
}
