//! An Action<CLuaNextBot> as GMod's server binary lays it out (win64's and linux64's, a column
//! each where they differ), and what its hooks answer: the
//! SDK's NextBotBehavior.h with Dota's #ifdef block out. What every binary on NextBot2's engine
//! shares to implement an action's hooks; the engine reads the rest of the binary itself.

use std::ffi::{c_char, c_void};

// Where the builds differ: Itanium gives every class a second destructor slot (the deleting
// one, after the complete one), so each slot past a destructor is MSVC's and one. Neither
// compiler moves any other of these: none is an overloaded virtual.
crate::platform_constants! {
    /// INextBotEventResponder's 42, then Action's own.
    ACTION_SLOTS: usize = 91, 92;
    QUERY_SLOTS: usize = 9, 10;

    // Action's slots.
    DESTRUCTOR: usize = 0, 0;
    GET_NAME: usize = 42, 43;
    ON_START: usize = 45, 46;
    UPDATE: usize = 46, 47;
    ON_END: usize = 47, 48;
    ON_SUSPEND: usize = 48, 49;
    ON_RESUME: usize = 49, 50;
    INITIAL_CONTAINED: usize = 50, 51;
    // INextBotEventResponder's events on Action, in the SDK's order (NextBotBehavior.h): the twelve
    // CLuaBehaviour overrides (51, 52, 53, 56, 57, 62, 63, 64, 65, 66, 67, 71, which root.rs holds to
    // the binary) are GMod's NEXTBOT hooks, and fall where the SDK's order puts those events.
    ON_LEAVE_GROUND: usize = 51, 52;
    ON_LAND_ON_GROUND: usize = 52, 53;
    ON_CONTACT: usize = 53, 54;
    ON_MOVE_TO_SUCCESS: usize = 54, 55;
    ON_MOVE_TO_FAILURE: usize = 55, 56;
    ON_STUCK: usize = 56, 57;
    ON_UNSTUCK: usize = 57, 58;
    ON_IGNITE: usize = 62, 63;
    ON_INJURED: usize = 63, 64;
    ON_KILLED: usize = 64, 65;
    ON_OTHER_KILLED: usize = 65, 66;
    ON_SIGHT: usize = 66, 67;
    ON_LOST_SIGHT: usize = 67, 68;
    ON_SOUND: usize = 68, 69;
    ON_WEAPON_FIRED: usize = 70, 71;
    ON_NAV_AREA_CHANGED: usize = 71, 72;
    ON_PICK_UP: usize = 73, 74;
    ON_DROP: usize = 74, 75;
    ON_COMMAND_STRING: usize = 82, 83;

    // IContextualQuery's slots, in the vtable at +8, in TF2's order (GMod's NextBot is TF2's): the
    // destructor, ShouldPickUp, ShouldHurry, ShouldRetreat, ShouldAttack, IsHindrance,
    // SelectTargetPoint, IsPositionAllowed, SelectMoreDangerousThreat: QUERY_SLOTS of them.
    SHOULD_HURRY: usize = 2, 3;
    SHOULD_RETREAT: usize = 3, 4;
    IS_HINDRANCE: usize = 5, 6;

    // INextBotEventResponder's OnCommandString, on an INextBot: the event's way in.
    RESPONDER_COMMAND_STRING: usize = 34, 35;
}

/// IsHindrance's blocker when the engine asks whether any hindrance is possible at all
/// (IS_ANY_HINDRANCE_POSSIBLE: `(CBaseEntity*)0xFFFFFFFF`), before it looks for one.
pub const ANY_HINDRANCE_POSSIBLE: usize = 0xFFFF_FFFF;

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
