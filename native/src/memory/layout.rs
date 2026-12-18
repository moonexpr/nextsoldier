//! The engine's NextBot objects as GMod's win64 server.dll lays them out: the
//! SDK's NextBotBehavior.h with Dota's #ifdef block out, read from the binary
//! (CLuaNextBotIntention::Reset constructs both, and its slots 1 and 43 read them).
//! A GMod update can move any of this: `engine::open` checks what it can against
//! the running binary and refuses to bind otherwise.

pub use nextbot2_api::memory::action::*;

// The engine's classes, slots and offsets, the built engine's column of `layout.toml`'s
// [layout] (build.rs).
include!(concat!(env!("OUT_DIR"), "/layout.rs"));

pub const FL_ONGROUND: u8 = 1;
pub const EFL_DIRTY_ABSVELOCITY: u32 = 1 << 12;
/// The move type the game holds a player on a ladder by (MoveType_t).
pub const MOVETYPE_LADDER: u8 = 9;
/// The move type a player walks by (MoveType_t).
pub const MOVETYPE_WALK: u8 = 2;
/// The move type of a player moved by the game alone (MoveType_t): HL2's ladders move a player
/// onto a ladder or off it by it (`CHL2GameMovement::StartForcedMove`).
pub const MOVETYPE_NONE: u8 = 0;

/// CLuaNextBotVision's range, a float.
pub const VISION_RANGE: usize = 0x260;
/// IVision::FieldOfViewCheckType
pub const USE_FOV: i32 = 0;
pub const DISREGARD_FOV: i32 = 1;
/// TEAM_ANY, which slot 51 compares its team with.
pub const TEAM_ANY: i32 = -2;

/// CKnownEntity's last known position, a Vector, which slot KNOWN_POSITION returns.
pub const KNOWN_LAST_POSITION: usize = 0x0C;
pub const KNOWN_HANDLE: usize = 0x08;
pub const HANDLE_INDEX_BITS: u32 = 14;

pub const INTENTION_BEHAVIOR: usize = 0x28;

pub const RESET_SCAN: usize = 0x200;

// Behavior<CLuaNextBot>: the action at its root.
pub const BEHAVIOR_ACTION: usize = 0x10;
pub const BEHAVIOR_WORDS: usize = 14; // CLuaNextBotIntention::Reset allocates 0x70
                                      // The actor it last updated with; ~Behavior ends its actions only when one is set.
pub const BEHAVIOR_ME: usize = 0x48;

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
