//! The engine's NextBot objects as GMod's server lays them out: the SDK's NextBotBehavior.h with
//! Dota's #ifdef block out, read from the binary (CLuaNextBotIntention::Reset constructs both,
//! and its FirstContainedResponder and GetBot read them). What is here is the same on both ABIs
//! (`layout/sdk2013.json`): the SDK's fields, the classes by what they are. What differs (slots,
//! slot counts, CBaseEntity's fields, subobject offsets) is each ABI's (`abi::msvc`,
//! `abi::itanium`), the host's re-exported here. A GMod update can move any of this: `bind`
//! checks what it can against the running binary and refuses to bind otherwise.

use crate::memory::rtti::Class;

pub use crate::memory::abi::host::*;
pub use nextbot2_api::memory::action::{
    Action, ActionResult, EventResult, LuaAction, Tail, ANSWER_NO, ANSWER_UNDEFINED, ANSWER_YES,
    CHANGE_TO, CONTINUE, RESULT_CRITICAL, RESULT_IMPORTANT, RESULT_TRY, SUSPEND_FOR,
};

/// Action<CLuaNextBot>.
pub const ACTION_CLASS: Class = Class::Action;
/// CLuaBehaviour, the root a CLuaNextBot's Behavior is built over.
pub const ROOT_CLASS: Class = Class::LuaBehaviour;
/// CLuaNextBot.
pub const BOT_CLASS: Class = Class::LuaNextBot;
/// CLuaNextBot::CLuaNextBotIntention.
pub const INTENTION_CLASS: Class = Class::LuaNextBotIntention;
/// CGlobalEntityList, whose one instance is gEntList.
pub const ENTITY_LIST_CLASS: Class = Class::GlobalEntityList;
/// NextBotPlayer<CGMOD_Player>.
pub const PLAYER_CLASS: Class = Class::NextBotPlayer;
/// IIntention.
pub const BASE_INTENTION_CLASS: Class = Class::Intention;
/// Behavior<CLuaNextBot>.
pub const BEHAVIOR_CLASS: Class = Class::Behavior;
/// GMod's player class, whose IsPlayer answers `mov al, 1; ret`, as the bot player's does.
pub const GMOD_PLAYER_CLASS: Class = Class::GmodPlayer;
/// The components' classes: IVision and IBody are what a bot player has, the CLua ones a
/// CLuaNextBot's.
pub const VISION_CLASS: Class = Class::Vision;
/// CLuaNextBotVision.
pub const LUA_VISION_CLASS: Class = Class::LuaNextBotVision;
/// IBody.
pub const BODY_CLASS: Class = Class::Body;
/// CLuaNextBotBody.
pub const LUA_BODY_CLASS: Class = Class::LuaNextBotBody;
/// CKnownEntity.
pub const KNOWN_CLASS: Class = Class::KnownEntity;
/// ILocomotion.
pub const LOCOMOTION_CLASS: Class = Class::Locomotion;

/// m_fFlags' FL_ONGROUND bit.
pub const FL_ONGROUND: u8 = 1;
/// m_iEFlags' EFL_DIRTY_ABSVELOCITY bit.
pub const EFL_DIRTY_ABSVELOCITY: u32 = 1 << 12;

/// CLuaNextBotVision's range, a float.
pub const VISION_RANGE: usize = 0x260;
/// IVision::FieldOfViewCheckType
pub const USE_FOV: i32 = 0;
/// IVision::FieldOfViewCheckType's DISREGARD_FOV.
pub const DISREGARD_FOV: i32 = 1;
/// TEAM_ANY, which IVision::GetClosestKnown compares its team with.
pub const TEAM_ANY: i32 = -2;

/// CKnownEntity's last known position, a Vector, which slot KNOWN_POSITION returns.
pub const KNOWN_LAST_POSITION: usize = 0x0C;
/// CKnownEntity's handle: the entity's index in its low 14 bits, its serial above
/// (CKnownEntity::GetEntity decodes it so).
pub const KNOWN_HANDLE: usize = 0x08;
/// The index bits of an entity handle.
pub const HANDLE_INDEX_BITS: u32 = 14;

/// CLuaNextBotIntention's Behavior, which FirstContainedResponder returns.
pub const INTENTION_BEHAVIOR: usize = 0x28;
/// How far into Reset its load of CLuaBehaviour's vtable may be (0x9A in, in win64 build
/// 25375525).
pub const RESET_SCAN: usize = 0x200;

/// Behavior<CLuaNextBot>: the action at its root.
pub const BEHAVIOR_ACTION: usize = 0x10;
/// CLuaNextBotIntention::Reset allocates 0x70.
pub const BEHAVIOR_WORDS: usize = 14;
/// The actor it last updated with; ~Behavior ends its actions only when one is set.
pub const BEHAVIOR_ME: usize = 0x48;

/// INextBotComponent's update interval, a float.
pub const COMPONENT_INTERVAL: usize = 0x0C;
/// INextBotComponent's bot, which GetBot returns.
pub const COMPONENT_BOT: usize = 0x10;
/// IIntention's IContextualQuery subobject.
pub const INTENTION_QUERY: usize = 0x20;
/// The words of the plain IIntention's shadow (INextBotComponent's 0x28 bytes and its query's).
pub const SHADOW_WORDS: usize = 6;

/// CBaseEntityList: its vtable, then CEntInfo { entity, serial, prev, next } by entindex.
pub const ENTITY_LIST_ENTRIES: usize = 8;
/// A CEntInfo's size.
pub const ENTITY_INFO_SIZE: usize = 0x20;
/// A player's entity index is at most this: Source's MAX_PLAYERS, as GMod has it.
pub const MAX_PLAYERS: usize = 128;
/// An entity's index is below this: GMod's MAX_EDICTS (8192, 1 << 13); the list has at least
/// as many entries.
pub const MAX_EDICTS: usize = 8192;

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
