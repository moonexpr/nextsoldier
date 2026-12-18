//! The interface NextBot2's engine (`gmsv_nextbot2`) hands every binary that adds kinds of
//! action to it (`gmsv_nextsoldier`), as Source's modules hand theirs (`CreateInterface`): one
//! versioned table of function pointers the engine owns, its address put in Lua's registry
//! under `KEY` (a userdata whose block holds it) when the engine binds. A binary that wants it requires the engine's
//! module first, reads the key and checks `version`; the engine's state (its binding, the live
//! actions, the kinds) exists once, in the engine, and is reached only through this table.
//!
//! Two binaries share no Rust: Rust has no stable ABI, and a library linked into both would
//! give each its own copy of the engine's statics. So everything here is `#[repr(C)]`, and
//! what changes it bumps `VERSION`.

use crate::memory::action::{Action, LuaAction};
use foundation::lua::L;
use std::ffi::{c_char, c_int, CStr};

/// The interface's version: a binary built against another refuses to load, naming both.
pub const VERSION: u32 = 1;

/// Lua 5.1's registry pseudo-index (LUA_REGISTRYINDEX), where `KEY` is.
pub const REGISTRY: c_int = -10000;

/// Where the engine puts its interface in Lua's registry: a userdata whose block holds the
/// `*const Engine` (foundation's Lua API has no light userdata).
pub const KEY: &CStr = c"NextBot2Interface001";

/// The field a native kind's config is marked with (its kind's name): the engine makes an
/// action of that kind for it, its hooks the kind's, not its table's.
pub const NATIVE_KIND: &CStr = c"_native_kind";

/// What the engine's `engine.Event` sends through OnCommandString in place of a command; no
/// command is called this, and no act is told of it.
pub const EVENT_MARK: &CStr = c"\x01nextbot2.event";

/// A slot a kind answers: of the primary vtable, or of IContextualQuery's (`query`), and the
/// function answering it, in the kind's binary.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlotAnswer {
    pub query: bool,
    pub at: usize,
    pub answer: usize,
}

/// A kind of action implemented in a binary: its name (Action::GetName, and its config's
/// mark) and the slots it answers. The engine copies both as it registers it.
#[repr(C)]
pub struct Kind {
    pub name: *const c_char,
    pub slots: *const SlotAnswer,
    pub slot_count: usize,
}

/// Where an Action's fields are, as the engine reads them (compiled, or as a gamedata file
/// moves them): the query subobject's, the actor's, and the engine's own tail after them.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionFields {
    pub query: usize,
    pub actor: usize,
    pub tail: usize,
}

/// `register_kind`'s answers.
pub const REGISTERED: c_int = 0;
/// Another kind has the name.
pub const TAKEN: c_int = 1;
/// The engine is not bound (no server.dll it can read, or closed).
pub const UNBOUND: c_int = 2;
/// A slot lies outside its vtable.
pub const BAD_SLOT: c_int = 3;

/// The engine's interface.
#[repr(C)]
pub struct Engine {
    /// `VERSION` as the engine was built.
    pub version: u32,
    /// The table's size as the engine was built: a later engine may append.
    pub size: u32,
    /// The server's Lua state, which every hook runs on.
    pub lua: L,
    /// Where an Action's fields are.
    pub action: ActionFields,
    /// Registers a kind (`REGISTERED`, `TAKEN`, `UNBOUND` or `BAD_SLOT`): the engine builds its
    /// vtables then, and makes an action of it for any config marked with its name.
    pub register_kind: unsafe extern "C-unwind" fn(*const Kind) -> c_int,
    /// Keeps a panic a hook caught (its line, UTF-8), for `engine.DrainPanicPool()`.
    pub keep_panic: unsafe extern "C-unwind" fn(*const u8, usize),
    /// Pushes the Lua table (the config) of an action of ours.
    pub push_config: unsafe extern "C-unwind" fn(L, *mut LuaAction),
    /// A new action of the table at the top of the stack, for `this`'s actor; nil or any
    /// other value makes none (null).
    pub action_from_top: unsafe extern "C-unwind" fn(L, *mut LuaAction) -> *mut Action,
    /// Calls the function at the top of the stack with `this`'s actor, protected; its result
    /// is left on the stack, or false (a failure is reported).
    pub call_with_me: unsafe extern "C-unwind" fn(L, *mut LuaAction) -> bool,
    /// As `call_with_me`, with the config at the index given first.
    pub call_with_config: unsafe extern "C-unwind" fn(L, *mut LuaAction, c_int) -> bool,
    /// The intention's answer to the IContextualQuery at the slot given, for the actor at `me`.
    pub intention_answer: unsafe extern "C-unwind" fn(*mut u8, usize) -> i32,
    /// A reason the engine keeps for good, by pointer.
    pub intern: unsafe extern "C-unwind" fn(*const u8, usize) -> *const c_char,
    /// Unbinds the engine now, while the calling binary's code is loaded: every swap put back
    /// and every action of ours deleted. Idempotent: what runs it later finds nothing to do.
    pub close: unsafe extern "C-unwind" fn(),
}

/// Why an interface found in the registry cannot be used: absent, or another version.
pub fn check(found: Option<&Engine>) -> Result<(), String> {
    let engine = found.ok_or_else(|| {
        format!(
            "no NextBot2 engine in the registry ({}): require gmsv_nextbot2 first",
            KEY.to_string_lossy()
        )
    })?;
    if engine.version != VERSION || (engine.size as usize) < std::mem::size_of::<Engine>() {
        return Err(format!(
            "the NextBot2 engine is version {} ({} bytes), this binary needs {VERSION} ({} bytes)",
            engine.version,
            engine.size,
            std::mem::size_of::<Engine>()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::action::Action;

    unsafe extern "C-unwind" fn register_kind(_: *const Kind) -> c_int {
        REGISTERED
    }
    unsafe extern "C-unwind" fn keep_panic(_: *const u8, _: usize) {}
    unsafe extern "C-unwind" fn push_config(_: L, _: *mut LuaAction) {}
    unsafe extern "C-unwind" fn action_from_top(_: L, _: *mut LuaAction) -> *mut Action {
        std::ptr::null_mut()
    }
    unsafe extern "C-unwind" fn call_with_me(_: L, _: *mut LuaAction) -> bool {
        false
    }
    unsafe extern "C-unwind" fn call_with_config(_: L, _: *mut LuaAction, _: c_int) -> bool {
        false
    }
    unsafe extern "C-unwind" fn intention_answer(_: *mut u8, _: usize) -> i32 {
        0
    }
    unsafe extern "C-unwind" fn intern(_: *const u8, _: usize) -> *const c_char {
        std::ptr::null()
    }
    unsafe extern "C-unwind" fn close() {}

    fn engine(version: u32, size: usize) -> Engine {
        Engine {
            version,
            size: size as u32,
            // SAFETY: L is a transparent pointer; check never calls into Lua through it
            lua: unsafe { std::mem::transmute::<*mut u8, L>(std::ptr::null_mut()) },
            action: ActionFields {
                query: 0,
                actor: 0,
                tail: 0,
            },
            register_kind,
            keep_panic,
            push_config,
            action_from_top,
            call_with_me,
            call_with_config,
            intention_answer,
            intern,
            close,
        }
    }

    #[test]
    fn test_check_takes_this_version() {
        assert_eq!(
            check(Some(&engine(VERSION, std::mem::size_of::<Engine>()))),
            Ok(())
        );
    }

    #[test]
    fn test_check_takes_a_larger_table_of_this_version() {
        let larger = engine(VERSION, std::mem::size_of::<Engine>() + 8);
        assert_eq!(check(Some(&larger)), Ok(()), "a later engine may append");
    }

    #[test]
    fn test_check_refuses_an_absent_engine_naming_the_key() {
        let why = check(None).expect_err("absent");
        assert!(why.contains("NextBot2Interface001"), "{why}");
        assert!(why.contains("gmsv_nextbot2"), "{why}");
    }

    #[test]
    fn test_check_refuses_another_version_naming_both() {
        let why = check(Some(&engine(VERSION + 1, std::mem::size_of::<Engine>())))
            .expect_err("another version");
        assert!(why.contains(&format!("version {}", VERSION + 1)), "{why}");
        assert!(why.contains(&format!("needs {VERSION}")), "{why}");
    }

    #[test]
    fn test_check_refuses_a_smaller_table() {
        let why = check(Some(&engine(VERSION, 16))).expect_err("smaller");
        assert!(why.contains("16 bytes"), "{why}");
    }
}
