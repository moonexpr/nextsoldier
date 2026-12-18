//! An Action<CLuaNextBot> as GMod's server binary lays it out (win64's and linux64's, a column
//! each where they differ), and what its hooks answer: the
//! SDK's NextBotBehavior.h with Dota's #ifdef block out. What every binary on NextBot2's engine
//! shares to implement an action's hooks; the engine reads the rest of the binary itself.

use std::ffi::{c_char, c_void};

// An Action's slots and offsets, the built engine's column of `layout.toml`'s
// [action] (build.rs).
include!(concat!(env!("OUT_DIR"), "/action.rs"));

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
    /// first contained action), which engine.SetActionObserver's observer is told as it starts.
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
