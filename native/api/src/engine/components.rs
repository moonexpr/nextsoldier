//! Components: a bot player's `ILocomotion`, `IBody` or `IVision` answered by a component another
//! binary writes in Rust, as `engine.OverrideComponent` has one answered by a Lua table. The slots
//! are the same (NextBot2's `nb_player::component_slots::SLOTS`): the component says which it
//! answers by their Lua names (`"GetRunSpeed"`), and the engine calls it at those, native to
//! native, with the slot's index (MSVC's, as `SLOTS` numbers it) and its arguments (`SlotCall`);
//! every other slot stays the component's own.
//!
//! The registration is a table of its own (`Components`, under `KEY` in Lua's registry), apart
//! from the engine's (`crate::engine::interface`, which it leaves as it is) and the path
//! pricers' (`crate::nb_locomotion::path_pricer`), and found as they are. A component answers
//! only on a server NextBot2 binds, so the table is there only on one. It is versioned as they
//! are: `#[repr(C)]`, a later one may append (`size`), and what changes it bumps `VERSION`.
//!
//! An installed component is released exactly once: when NextBot2 lets it go (its player removed,
//! another implementation given the same component, `engine.RestoreComponent`, NextBot2 closing),
//! when its binary closes (`release_all`, before its code unloads), or at once where `install`
//! refuses it, whichever is first.

use crate::engine::interface::REGISTRY;
use foundation::lua::L;
use std::ffi::{c_char, c_int, c_void, CStr};

/// The table's version: a binary built against another does not install, saying both.
pub const VERSION: u32 = 1;

/// Where NextBot2 puts the table in Lua's registry: a userdata whose block holds the
/// `*const Components` (foundation's Lua API has no light userdata).
pub const KEY: &CStr = c"NextBot2Components001";

/// The kinds a component is installed as, by the names `engine.OverrideComponent` takes.
pub const KINDS: [&CStr; 3] = [c"locomotion", c"body", c"vision"];

/// `install`'s answers: the component answers for the player's, and the names it took are
/// pushed.
pub const INSTALLED: c_int = 0;
/// The kind is none of `KINDS`; the reason pushed names it.
pub const UNKNOWN_KIND: c_int = 1;
/// The component's table is null; the reason pushed says so.
pub const NO_COMPONENT: c_int = 2;
/// The engine refused it (not bound, not a bot player, the kind not read from this server,
/// the component not the class's plain one); the reason pushed says which.
pub const REFUSED: c_int = 3;

/// A slot's call, as the engine passed it: its index, and its arguments in the fields its shape
/// uses (the rest zero or null).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlotCall {
    /// The slot's index in its class's vtable, MSVC's, as `SLOTS` numbers it.
    pub index: u32,
    /// A vector's argument first, a second after it (`JumpAcrossGap`'s landing and forward).
    pub vectors: [[f32; 3]; 2],
    /// A float argument: an interval, a speed, a weight, an aim's duration.
    pub float: f32,
    /// An int argument: a team, an activity, a posture, an aim's priority.
    pub int: i32,
    /// An unsigned argument: `StartActivity`'s flags.
    pub flags: u32,
    /// An entity argument, its CBaseEntity's address (0: none).
    pub entity: usize,
    /// An aim's reason (null: none), live for the call.
    pub reason: *const c_char,
}

impl SlotCall {
    /// A call of the slot at `index` with no argument: what a call's fields are before its shape
    /// fills them.
    pub const fn at(index: u32) -> SlotCall {
        SlotCall {
            index,
            vectors: [[0.0; 3]; 2],
            float: 0.0,
            int: 0,
            flags: 0,
            entity: 0,
            reason: std::ptr::null(),
        }
    }
}

/// A slot's answer, in the field its shape returns: `boolean`, `float`, `int`, or `fixed` (a
/// slot returning a reference to a vector: one that outlives the component's binary, a static).
/// A slot returning nothing reads none.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlotReply {
    /// A `bool` slot's answer.
    pub boolean: bool,
    /// A `float` slot's answer.
    pub float: f32,
    /// An `int` slot's answer.
    pub int: i32,
    /// A `const Vector &` slot's answer, null where it gave none.
    pub fixed: *const [f32; 3],
}

impl SlotReply {
    /// A reply with nothing in it, which the engine hands a component to fill.
    pub const EMPTY: SlotReply = SlotReply {
        boolean: false,
        float: 0.0,
        int: 0,
        fixed: std::ptr::null(),
    };
}

/// A component's question at installing: whether it answers the slot of this Lua name.
pub type AnswersSlot = unsafe extern "C-unwind" fn(*const c_void, *const c_char) -> bool;

/// A component's answer to a slot's call, written in the reply: true where it answered, false
/// to leave the call to the component's own slot.
pub type AnswerSlot =
    unsafe extern "C-unwind" fn(*const c_void, *const SlotCall, *mut SlotReply) -> bool;

/// A component's destructor: frees its state.
pub type Release = unsafe extern "C-unwind" fn(*mut c_void);

/// A component as its binary installs it. NextBot2 copies it, and owns `state` from the call to
/// `install` until it calls `release` with it, once.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Component {
    /// What it answers by; its binary's alone to read.
    pub state: *mut c_void,
    /// Whether it answers a slot, by the slot's Lua name: asked as it is installed.
    pub answers: AnswersSlot,
    /// Answers a slot's call.
    pub answer: AnswerSlot,
    /// Frees `state`.
    pub release: Release,
}

impl Component {
    /// Whether it answers the slot named `name`.
    ///
    /// # Safety
    /// The component is installed and not yet released, its binary loaded.
    pub unsafe fn answers(&self, name: &CStr) -> bool {
        (self.answers)(self.state, name.as_ptr())
    }

    /// Its answer to `call`; None leaves the call to the component's own slot.
    ///
    /// # Safety
    /// The component is installed and not yet released, its binary loaded.
    pub unsafe fn answer(&self, call: &SlotCall) -> Option<SlotReply> {
        let mut reply = SlotReply::EMPTY;
        (self.answer)(self.state, call, &mut reply).then_some(reply)
    }

    /// Frees the component's state.
    ///
    /// # Safety
    /// Called once, by what owns the component, its binary loaded; no copy of it answers after.
    pub unsafe fn release(self) {
        (self.release)(self.state);
    }
}

/// The registration NextBot2 hands every binary that installs components.
#[repr(C)]
pub struct Components {
    /// `VERSION` as NextBot2 was built.
    pub version: u32,
    /// The table's size as NextBot2 was built: a later one may append.
    pub size: u32,
    /// Installs the component as the kind named (one of `KINDS`) of the bot player at the stack
    /// index given, and pushes one value: the names it took (a sequence, in vtable order) where it
    /// answers `INSTALLED`, else the reason it was refused. NextBot2 owns the component from the
    /// call, refused or not. A value at the index that is no entity raises Lua's error, as
    /// `engine.OverrideComponent` does.
    pub install: unsafe extern "C-unwind" fn(L, c_int, *const c_char, *const Component) -> c_int,
    /// Releases, now, every installed component freed by this destructor: what a binary calls as
    /// it closes, while its code is loaded. Each component it held answers for itself again.
    pub release_components: unsafe extern "C-unwind" fn(Release),
}

/// Why a table found in the registry cannot be used: absent, or another version.
pub fn check(found: Option<&Components>) -> Result<(), String> {
    let components = found.ok_or_else(|| {
        format!(
            "no NextBot2 components in the registry ({}): require gmsv_nextbot2 first, on a \
             server it binds",
            KEY.to_string_lossy()
        )
    })?;
    if components.version != VERSION
        || (components.size as usize) < std::mem::size_of::<Components>()
    {
        return Err(format!(
            "NextBot2's components are version {} ({} bytes), this binary needs {VERSION} ({} bytes)",
            components.version,
            components.size,
            std::mem::size_of::<Components>()
        ));
    }
    Ok(())
}

/// Finds NextBot2's registration in the registry; or why it cannot be used.
///
/// # Safety
/// `l` is a live state, after `foundation::lua::open`. The table is NextBot2's, live until it
/// closes (it takes the key out then): find it again rather than keep it across calls.
pub unsafe fn find<'a>(l: L) -> Result<&'a Components, String> {
    l.getfield(REGISTRY, KEY);
    // the block holds the table's address; none when the key is absent
    let block = l.touserdata(-1).cast::<*const Components>();
    let found = if block.is_null() {
        std::ptr::null()
    } else {
        *block
    };
    l.settop(-2);
    check(found.as_ref())?;
    Ok(&*found)
}

/// What a binary writes a component as: a value answering slots. The lifting below makes it a
/// `Component`, boxed, freed by its own drop.
pub trait Answer: 'static {
    /// Whether it answers the slot of this Lua name (`"GetRunSpeed"`).
    fn answers(&self, name: &str) -> bool;
    /// Its answer to `call`, written in `reply`: true where it answered, false to leave the call
    /// to the component's own slot.
    fn answer(&self, call: &SlotCall, reply: &mut SlotReply) -> bool;
}

unsafe extern "C-unwind" fn answers_of<A: Answer>(
    state: *const c_void,
    name: *const c_char,
) -> bool {
    // SAFETY: `state` is the Box<A> `lifted` leaked, not yet released; `name` the caller's,
    // nul-terminated.
    CStr::from_ptr(name)
        .to_str()
        .is_ok_and(|name| (*state.cast::<A>()).answers(name))
}

unsafe extern "C-unwind" fn answer_of<A: Answer>(
    state: *const c_void,
    call: *const SlotCall,
    reply: *mut SlotReply,
) -> bool {
    // SAFETY: `state` is the Box<A> `lifted` leaked, not yet released; `call` and `reply` the
    // caller's, live for the call.
    (*state.cast::<A>()).answer(&*call, &mut *reply)
}

unsafe extern "C-unwind" fn release_of<A: Answer>(state: *mut c_void) {
    // SAFETY: `state` is the Box<A> `lifted` leaked, released once by what owns the component.
    drop(Box::from_raw(state.cast::<A>()));
}

/// `component` as the C interface carries it: boxed, its state freed when the `Component` is
/// released (which whoever it is handed to must do, once).
pub fn lifted<A: Answer>(component: A) -> Component {
    Component {
        state: Box::into_raw(Box::new(component)).cast(),
        answers: answers_of::<A>,
        answer: answer_of::<A>,
        release: release_of::<A>,
    }
}

/// Installs `component` as the `kind` (one of `KINDS`) of the bot player at stack index
/// `player`; `install`'s answer, its names or reason pushed.
///
/// # Safety
/// `l` is a live state; `components` as `find` gave it, in this call.
pub unsafe fn install<A: Answer>(
    l: L,
    components: &Components,
    player: c_int,
    kind: &CStr,
    component: A,
) -> c_int {
    let lifted = lifted(component);
    (components.install)(l, player, kind.as_ptr(), &lifted)
}

/// Releases every component of type `A` this binary installed: what it calls as it closes.
///
/// # Safety
/// `components` as `find` gave it, in this call.
pub unsafe fn release_all<A: Answer>(components: &Components) {
    (components.release_components)(release_of::<A>);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    unsafe extern "C-unwind" fn install_nothing(
        _: L,
        _: c_int,
        _: *const c_char,
        _: *const Component,
    ) -> c_int {
        REFUSED
    }
    unsafe extern "C-unwind" fn release_components(_: Release) {}

    fn table(version: u32, size: usize) -> Components {
        Components {
            version,
            size: size as u32,
            install: install_nothing,
            release_components,
        }
    }

    #[test]
    fn test_check_takes_this_version_and_a_larger_table_of_it() {
        let size = std::mem::size_of::<Components>();
        assert_eq!(check(Some(&table(VERSION, size))), Ok(()));
        assert_eq!(
            check(Some(&table(VERSION, size + 8))),
            Ok(()),
            "a later one may append"
        );
    }

    #[test]
    fn test_check_refuses_an_absent_table_naming_the_key() {
        let why = check(None).expect_err("absent");
        assert!(why.contains("NextBot2Components001"), "{why}");
        assert!(why.contains("gmsv_nextbot2"), "{why}");
    }

    #[test]
    fn test_check_refuses_another_version_and_a_smaller_table() {
        let size = std::mem::size_of::<Components>();
        let why = check(Some(&table(VERSION + 1, size))).expect_err("another version");
        assert!(why.contains(&format!("version {}", VERSION + 1)), "{why}");
        assert!(why.contains(&format!("needs {VERSION}")), "{why}");
        let why = check(Some(&table(VERSION, 8))).expect_err("smaller");
        assert!(why.contains("8 bytes"), "{why}");
    }

    #[test]
    fn test_kinds_are_the_names_override_component_takes() {
        let names: Vec<_> = KINDS.iter().map(|k| k.to_str().unwrap_or("")).collect();
        assert_eq!(names, ["locomotion", "body", "vision"]);
    }

    /// A locomotion answering its run speed (slot 82) and nothing else, counting its drops.
    struct Runner {
        speed: f32,
        dropped: Rc<Cell<u32>>,
    }

    const GET_RUN_SPEED: u32 = 82;

    impl Answer for Runner {
        fn answers(&self, name: &str) -> bool {
            name == "GetRunSpeed"
        }
        fn answer(&self, call: &SlotCall, reply: &mut SlotReply) -> bool {
            if call.index != GET_RUN_SPEED {
                return false;
            }
            reply.float = self.speed;
            true
        }
    }

    impl Drop for Runner {
        fn drop(&mut self) {
            self.dropped.set(self.dropped.get() + 1);
        }
    }

    #[test]
    fn test_lifted_answers_the_slots_it_names_and_leaves_the_rest() {
        let dropped = Rc::new(Cell::new(0));
        let component = lifted(Runner {
            speed: 300.0,
            dropped: Rc::clone(&dropped),
        });
        // SAFETY: lifted just now, released once at the end
        unsafe {
            assert!(component.answers(c"GetRunSpeed"));
            assert!(!component.answers(c"GetWalkSpeed"));
            let reply = component.answer(&SlotCall::at(GET_RUN_SPEED));
            assert_eq!(reply.map(|r| r.float), Some(300.0));
            assert_eq!(component.answer(&SlotCall::at(83)), None, "GetWalkSpeed");
            component.release();
        }
        assert_eq!(dropped.get(), 1);
    }

    #[test]
    fn test_lifted_a_name_not_utf8_is_answered_no() {
        let component = lifted(Runner {
            speed: 0.0,
            dropped: Rc::new(Cell::new(0)),
        });
        // SAFETY: lifted just now, released once
        unsafe {
            assert!(!component.answers(c"\xff"));
            component.release();
        }
    }

    #[test]
    fn test_release_drops_the_value_once() {
        let dropped = Rc::new(Cell::new(0));
        let component = lifted(Runner {
            speed: 1.0,
            dropped: Rc::clone(&dropped),
        });
        assert_eq!(dropped.get(), 0, "held while installed");
        // SAFETY: lifted just now, released once
        unsafe { component.release() };
        assert_eq!(dropped.get(), 1);
    }
}
