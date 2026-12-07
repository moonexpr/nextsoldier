//! An Action<CLuaNextBot> as GMod's win64 server.dll lays it out, and what its hooks answer: the
//! SDK's NextBotBehavior.h with Dota's #ifdef block out. What every binary on NextBot2's engine
//! shares to implement an action's hooks; the engine reads the rest of the binary itself.

use std::ffi::{c_char, c_void};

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

// IContextualQuery's slots, in the vtable at +8, in TF2's order (GMod's NextBot is TF2's): the
// destructor, ShouldPickUp, ShouldHurry, ShouldRetreat, ShouldAttack, IsHindrance,
// SelectTargetPoint, IsPositionAllowed, SelectMoreDangerousThreat: QUERY_SLOTS of them.
pub const SHOULD_HURRY: usize = 2;
pub const SHOULD_RETREAT: usize = 3;
pub const IS_HINDRANCE: usize = 5;
/// IsHindrance's blocker when the engine asks whether any hindrance is possible at all
/// (IS_ANY_HINDRANCE_POSSIBLE: `(CBaseEntity*)0xFFFFFFFF`), before it looks for one.
pub const ANY_HINDRANCE_POSSIBLE: usize = 0xFFFF_FFFF;

// INextBotEventResponder's OnCommandString, on an INextBot: the event's way in.
pub const RESPONDER_COMMAND_STRING: usize = 34;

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
    pub entered: crate::nb_intention::outcome::Reason,
    /// Why it last answered to leave (a change, a suspension or done): told as it ends or is
    /// suspended, and to what it uncovers as that resumes.
    pub leaving: crate::nb_intention::outcome::Reason,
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
