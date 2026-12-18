//! The binding: finds the classes in the running server.dll, clones Action<CLuaNextBot>'s vtable
//! with hooks that call Lua, and links Actions under a bot's CLuaBehaviour, or puts one of ours in
//! its place (`engine.SetupNextBot2`, `root`). No engine code or shared vtable is written: what
//! changes is one link on a NextBot, one intention's vtable pointer on a NextSoldier, and an
//! overridden component's vtable pointer on a bot player (`engine.OverrideComponent`,
//! `override_bind`).
//!
//! The engine's frames do not expect a Lua error to pass through them, so each
//! hook is a pcall: a hook that fails is reported and answers as if undefined. Nor a Rust
//! panic: each hook runs under `hook::guard`, which answers as if undefined and keeps the
//! panic for engine.DrainPanicPool(). The binding's state is shared (`binding()` is `&Binding`) and
//! what changes is behind a `Cell` or `RefCell`, borrowed only between calls into Lua or the
//! engine, never across one: a hook that re-enters the binding (a Lua hook calling
//! engine.Event) finds nothing held.

use crate::engine::module::{self, Library};
use crate::memory::action_layout::ActionLayout;
use crate::memory::hook::{guard, Swap};
use crate::memory::layout::*;
use crate::memory::x86;
use crate::nb_body::look::{Angles, Kind as SourceKind, Look, Point, Priority, Source, Tuning};
use crate::nb_intention::kinds::{self, Kinds};
use crate::nb_intention::main_nextbot::{self, Legs};
use crate::nb_intention::main_nextbotplayer::{
    self, create_next_bot2, release_soldier, Head, Soldier,
};
use crate::nb_intention::outcome::{Made, Outcome, Reason};
use crate::nb_locomotion::{group, path_follow};
use foundation::lua::{
    api, push_str, set_function, string_at, CFunction, GLOBALSINDEX, L, TFUNCTION, TTABLE,
};
use nextbot2_api::engine::interface::{
    self, ActionFields, Engine, Kind, EVENT_MARK, KEY, NATIVE_KIND, REGISTRY, UNBOUND,
};
use nextbot2_api::engine::lift;
use nextbot2_api::memory::platform::{self, Destructors};
use nextbot2_api::{install_destructor, sret};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::ptr::null_mut;

const ACTIONS: &CStr = c"nextbot2.engine.actions";
/// `debug.traceback` as it was at load, in the registry: a hook's error handler, found by one
/// lookup on every call into Lua instead of two (PERFORMANCE §3.1 #5).
const TRACEBACK: &CStr = c"nextbot2.engine.traceback";
/// The hooks an action's class inherits without defining (engine.SetDefaultHooks: the Lua twin's
/// own, generator.state_chart's), in the registry: a hook that is one of these is no hook of
/// the class's, so the engine answers it as if undefined rather than calling into Lua.
const DEFAULTS: &CStr = c"nextbot2.engine.defaults";
/// The function engine.SetActionObserver was given, in the registry: told each action's start, end,
/// suspension and resumption, with why.
const OBSERVER: &CStr = c"nextbot2.engine.observer";

pub(crate) struct Binding {
    pub(crate) lua: L,
    primary: Box<[usize]>,
    query: Box<[usize]>,
    /// An adopted root's: CLuaBehaviour's handlers, our lifecycle (`root::compose`).
    root_primary: Box<[usize]>,
    /// The kinds implemented natively, this binary's and others' (`register_kind`).
    natives: RefCell<Kinds>,
    original_destructor: usize,
    pub(crate) bot_vtable: usize,
    root_vtable: usize,
    pub(crate) intention_vtable: usize,
    /// CLuaNextBotVision's vtable, the one vision with a range to set; or why the
    /// components' slots did not check out, which refuses only engine.Components.
    pub(crate) components: Result<usize, String>,
    /// A NextBot player's INextBotPlayerInput vtable, absolute, held to the binary at bind
    /// (`player_input::check`); or why not, which refuses only engine.PressFireButton and
    /// engine.ReleaseFireButton.
    pub(crate) player_input: Result<usize, String>,
    entity_list: usize,
    next_id: Cell<u32>,
    free_ids: RefCell<Vec<u32>>,
    live: RefCell<HashSet<*mut LuaAction>>,
    reasons: RefCell<HashMap<Vec<u8>, &'static CStr>>,
    /// Whether engine.SetActionObserver holds a function: the hooks call nothing into Lua unless so.
    observing: Cell<bool>,
    pub(crate) player_vtable: usize,
    pub(crate) base_intention_vtable: usize,
    pub(crate) base_intention_destructor: Destructors,
    pub(crate) player_intention: Box<[usize]>,
    pub(crate) intention_update: usize,
    pub(crate) set_eye_angles: usize,
    /// CBaseEntity::CalcAbsoluteVelocity, absolute (reach.rs): what brings m_vecAbsVelocity up to
    /// date when m_iEFlags says it is dirty.
    calc_abs_velocity: usize,
    /// Whether IsAlive is m_lifeState, read as a field (reach.rs).
    alive_is_field: bool,
    /// GMod's player classes' vtables, absolute; empty: IsPlayer asked.
    player_vtables: Vec<usize>,
    intention_query_vtable: usize,
    /// CLuaNextBotIntention::Reset, which builds a Behavior over a fresh CLuaBehaviour.
    intention_reset: usize,
    behavior_vtables: (usize, usize),
    /// The CLuaNextBots whose root is one of ours (`engine.SetupNextBot2`), by address, until removed:
    /// what unloading gives a CLuaBehaviour back.
    adopted: RefCell<HashSet<usize>>,
    /// The live players of this tick, read once for every soldier (`teammates`).
    pub(crate) roster: RefCell<crate::utils::roster::Roster>,
    pub(crate) soldiers: RefCell<HashMap<usize, Soldier>>,
    /// A CLuaNextBot's legs, the tree beside its main one, by its intention's address: its
    /// intention runs them (main_nextbot), released by engine.EndGroup or its removal.
    pub(crate) npc_legs: RefCell<HashMap<usize, Legs>>,
    /// CLuaNextBotIntention's slots with the legs' over them (main_nextbot::install).
    npc_intention: Box<[usize]>,
    /// CLuaNextBotIntention's own destructor, which a bot with legs ends by.
    pub(crate) intention_destructor: Destructors,
    event: RefCell<Option<EventCall>>,
    /// The bot player whose trees are ending as it is removed (`entity_removed`), by its
    /// address: no longer among the soldiers, so an event its ending actions send it reaches
    /// no one (`event`).
    releasing: Cell<Option<usize>>,
    /// Where an Action's fields are: compiled, or as a gamedata file moves them (action_layout).
    pub(crate) action: ActionLayout,
    /// A bot player's components answering from Lua (`engine.OverrideComponent`).
    pub(crate) overridden: RefCell<crate::nb_player::override_bind::Overridden>,
    /// A CLuaNextBot's vision and body in Rust (`engine.SetupVision`, `engine.SetupBody`),
    /// by its address, until it is removed.
    pub(crate) npc_parts: RefCell<HashMap<usize, crate::engine::nextbot_bind::Parts>>,
    /// The factions each entity is in, every vision's one book (`engine.SetFactions`, a
    /// vision's `Join` and `Leave`), each forgotten as it is removed.
    pub(crate) factions: std::rc::Rc<RefCell<crate::nb_vision::relations::Factions>>,
    /// Whether every bot's looks may cull by the PVS (`engine.SetCullByPVS`); true until said.
    pub(crate) cull_by_pvs: Cell<bool>,
    /// The engine's own trace and PVS for a bot's sight (`engine_world`); or why not, which
    /// refuses engine.SetupVision.
    pub(crate) world: Result<crate::engine::world::Engine, String>,
    /// The console and the overlay `nb_debug`'s output goes to (`nextbot_debug_bind`).
    pub(crate) debug: crate::engine::nextbot_debug_bind::Output,
    /// Where a body's last known nav area is (`CBaseCombatCharacter::m_lastNavArea`, by the
    /// getter NextBot:GetLastKnownArea calls), which a bot player's search starts from
    /// (`path_start`); or why not, which leaves its searches to start where the engine says and
    /// is published as `engine.PathStartRefused`.
    pub(crate) last_area: Result<crate::memory::last_area::LastArea, String>,
    /// Every hull's clearance, and what measures them; or why none is measured.
    pub(crate) clearance: Result<crate::nb_locomotion::clearance_bind::State, String>,
    /// vphysics, which a physics flyer's push calls (`flight_bind`); or why not, which
    /// refuses a flight's `Update`.
    pub(crate) physics: Result<crate::engine::physics::Physics, String>,
    /// The bodies of this game time, shared by every bot that looks in it.
    pub(crate) snapshot: RefCell<crate::engine::world::Snapshot>,
    /// The bodies any bot may look at, as Lua keeps them (`engine.AddVisibleBody`,
    /// `RemoveVisibleBody`).
    pub(crate) sight: RefCell<crate::nb_vision::bodies::Roster>,
}

impl Binding {
    /// A bot player's plain IIntention vtable, and a NextSoldier's over it.
    pub(crate) fn player_swap(&self) -> Swap {
        Swap {
            original: self.base_intention_vtable,
            ours: self.player_intention.as_ptr() as usize,
        }
    }

    /// CLuaNextBotIntention's vtable, and a bot's with legs over it.
    pub(crate) fn npc_swap(&self) -> Swap {
        Swap {
            original: self.intention_vtable,
            ours: self.npc_intention.as_ptr() as usize,
        }
    }
}

/// An event from Lua on its way through the engine's OnCommandString, which carries its
/// priorities and pending results: its name, and where its arguments lie on the stack.
struct EventCall {
    name: CString,
    first: c_int,
    last: c_int,
}

/// A tree beside its main one: a Behavior and the shadow it updates through.
pub(crate) struct Tree {
    pub(crate) behavior: *mut u64,
    pub(crate) shadow: *mut u64,
}

/// A new Behavior for the INextBot at `nextbot`, and the shadow of its intention.
pub(crate) unsafe fn new_tree(nextbot: usize) -> Tree {
    let b = binding();
    let behavior = Box::into_raw(vec![0u64; BEHAVIOR_WORDS].into_boxed_slice()).cast::<u64>();
    *behavior = b.behavior_vtables.0 as u64;
    *behavior.add(1) = b.behavior_vtables.1 as u64;
    let shadow = Box::into_raw(vec![0u64; SHADOW_WORDS].into_boxed_slice()).cast::<u64>();
    *shadow = b.intention_vtable as u64;
    *shadow.cast::<u8>().add(COMPONENT_BOT).cast::<usize>() = nextbot;
    *shadow.cast::<u8>().add(INTENTION_QUERY).cast::<usize>() = b.intention_query_vtable;
    *shadow
        .cast::<u8>()
        .add(INTENTION_BEHAVIOR)
        .cast::<*mut u64>() = behavior;
    Tree { behavior, shadow }
}

static mut BINDING: Option<Binding> = None;

/// The interface this binary hands every binary that adds kinds to it, filled as it binds.
static mut INTERFACE: Option<Engine> = None;

/// The binding if it is open: a destructor Lua runs as it unloads asks, and finds none.
///
/// # Safety
/// Lua's one thread.
pub(crate) unsafe fn binding_open() -> Option<&'static Binding> {
    (*std::ptr::addr_of!(BINDING)).as_ref()
}

/// The binding, shared: what changes in it is behind a `Cell` or `RefCell`.
///
/// # Safety
/// Lua's one thread, while the binding is open (between gmod13_open and gmod13_close).
pub(crate) unsafe fn binding() -> &'static Binding {
    (*std::ptr::addr_of!(BINDING))
        .as_ref()
        .expect("a hook runs only once the binding is open")
}

// An Action's fields, by the binding's layout (action_layout): no code of ours reads one by a
// compiled offset, so a gamedata file can move them.
unsafe fn field<T>(action: *mut Action, at: usize) -> *mut T {
    action.cast::<u8>().add(at).cast()
}
pub(crate) unsafe fn child_of(action: *mut Action) -> *mut Action {
    *field(action, binding().action.child)
}
unsafe fn set_child(action: *mut Action, child: *mut Action) {
    *field(action, binding().action.child) = child;
}
unsafe fn parent_of(action: *mut Action) -> *mut Action {
    *field(action, binding().action.parent)
}
unsafe fn set_parent(action: *mut Action, parent: *mut Action) {
    *field(action, binding().action.parent) = parent;
}
unsafe fn buried_of(action: *mut Action) -> *mut Action {
    *field(action, binding().action.buried)
}
unsafe fn covering_of(action: *mut Action) -> *mut Action {
    *field(action, binding().action.covering)
}
unsafe fn started_of(action: *mut Action) -> bool {
    *field::<bool>(action, binding().action.started)
}
unsafe fn suspended_of(action: *mut Action) -> bool {
    *field::<bool>(action, binding().action.suspended)
}

/// What the binding keeps on an Action of ours, after the engine's fields.
pub(crate) unsafe fn tail<'a>(action: *mut LuaAction) -> &'a mut Tail {
    &mut *action
        .cast::<u8>()
        .add(binding().action.tail())
        .cast::<Tail>()
}

/// An Action of ours in words: the engine's fields, then ours.
fn action_words(layout: &ActionLayout) -> usize {
    (layout.tail() + std::mem::size_of::<Tail>()).div_ceil(8)
}

/// The NextSoldier whose intention is at `intention`, changed by `f` while nothing else
/// holds the soldiers; None when it is no soldier. `f` must not call into Lua or the engine.
pub(crate) unsafe fn with_soldier<R>(
    intention: usize,
    f: impl FnOnce(&mut Soldier) -> R,
) -> Option<R> {
    binding().soldiers.borrow_mut().get_mut(&intention).map(f)
}

/// Runs a hook's body under `hook::guard`, putting Lua's stack back as it was on a panic.
pub(crate) unsafe fn guarded<R>(
    site: impl std::fmt::Display,
    body: impl FnOnce() -> R,
    fallback: impl FnOnce() -> R,
) -> R {
    let l = binding().lua;
    let top = (api().gettop)(l);
    guard(site, body, || {
        (api().settop)(l, top);
        fallback()
    })
}

/// A name or reason the engine keeps by pointer, each held for good.
fn intern(bytes: &[u8]) -> &'static CStr {
    // SAFETY: Lua's one thread, after the binding opened.
    let mut reasons = unsafe { binding().reasons.borrow_mut() };
    if let Some(found) = reasons.get(bytes) {
        return found;
    }
    let owned = CString::new(
        bytes
            .iter()
            .copied()
            .filter(|b| *b != 0)
            .collect::<Vec<u8>>(),
    )
    .unwrap_or_default();
    let leaked: &'static CStr = Box::leak(owned.into_boxed_c_str());
    reasons.insert(bytes.to_vec(), leaked);
    leaked
}

// Lua, from the engine's side ------------------------------------------------------

/// Pushes the error handler every call into Lua runs under (TRACEBACK).
unsafe fn push_traceback(l: L) {
    (api().getfield)(l, REGISTRY, TRACEBACK.as_ptr());
}

unsafe fn push_actions(l: L) {
    (api().getfield)(l, REGISTRY, ACTIONS.as_ptr());
}

fn ours(action: *mut Action) -> bool {
    // SAFETY: an action pointer the engine gave us is live for the call.
    !action.is_null()
        && unsafe {
            let (vtable, b) = ((*action).vtable, binding());
            vtable == b.primary.as_ptr()
                || vtable == b.root_primary.as_ptr()
                || b.natives.borrow().owns(vtable)
        }
}

/// Whether an action of ours is a native kind's (an `Act`), whose hooks are its own and not
/// its Lua table's.
fn native(action: *mut Action) -> bool {
    // SAFETY: an action pointer the engine gave us is live for the call.
    unsafe { binding().natives.borrow().owns((*action).vtable) }
}

/// Pushes the Lua table of an action of ours, nil for any other.
unsafe fn push_table(l: L, action: *mut Action) {
    let api = api();
    if ours(action) {
        push_actions(l);
        (api.rawgeti)(l, -1, tail(action.cast()).id as c_int * 2);
        (api.remove)(l, -2);
    } else {
        (api.pushnil)(l);
    }
}

unsafe fn push_me(l: L, action: *mut LuaAction) {
    let api = api();
    push_actions(l);
    (api.rawgeti)(l, -1, tail(action).id as c_int * 2 + 1);
    (api.remove)(l, -2);
}

/// A new Action of ours over the Lua table at `table`, for the actor at `me`.
/// What generator.state_chart's actions read of their own links, which the engine holds
/// here: on the instance, so what was written for the chart reads the engine's.
const CHART_METHODS: &[(&CStr, CFunction)] = &[
    (c"QueryBelow", chart_query_below),
    (c"GetActionBuriedUnderMe", chart_buried_under),
    (c"IsSuspended", chart_is_suspended),
];
const ACTION_POINTER: &CStr = c"_engine_action";

unsafe fn give_chart_methods(l: L, table: c_int, action: *mut LuaAction) {
    let api = api();
    let top = (api.gettop)(l);
    push_str(l, ACTION_POINTER.to_str().unwrap_or_default());
    (api.pushnumber)(l, action as usize as f64);
    (api.rawset)(l, table);
    for (name, function) in CHART_METHODS {
        push_str(l, name.to_str().unwrap_or_default());
        (api.pushcclosure)(l, *function, 0);
        (api.rawset)(l, table);
    }
    (api.settop)(l, top);
}

/// The action the table at index 1 is, while the engine holds it.
unsafe fn action_of_table(l: L) -> *mut Action {
    let api = api();
    (api.getfield)(l, 1, ACTION_POINTER.as_ptr());
    let pointer = (api.tonumber)(l, -1) as usize as *mut LuaAction;
    (api.settop)(l, -2);
    if binding().live.borrow().contains(&pointer) {
        pointer.cast()
    } else {
        null_mut()
    }
}

/// action:QueryBelow(me, name, ...) -> the first answer of what it contains, innermost out.
unsafe extern "C-unwind" fn chart_query_below(l: L) -> c_int {
    let api = api();
    let last = (api.gettop)(l);
    let action = action_of_table(l);
    let name = name_at(l, 3);
    if !action.is_null() && ask(l, child_of(action), &name, 4, last) {
        return 1;
    }
    (api.pushnumber)(l, ANSWER_UNDEFINED as f64);
    1
}

/// action:GetActionBuriedUnderMe() -> the table of what it buries, or nil.
unsafe extern "C-unwind" fn chart_buried_under(l: L) -> c_int {
    let action = action_of_table(l);
    if action.is_null() {
        return 0;
    }
    push_table(l, buried_of(action));
    1
}

/// action:IsSuspended() -> whether something covers it.
unsafe extern "C-unwind" fn chart_is_suspended(l: L) -> c_int {
    let action = action_of_table(l);
    (api().pushboolean)(l, (!action.is_null() && suspended_of(action)) as c_int);
    1
}

unsafe fn new_action(l: L, table: c_int, me: c_int) -> *mut LuaAction {
    let api = api();
    let top = (api.gettop)(l);
    let (table, me) = (absolute(l, table), absolute(l, me));
    let b = binding();
    let reused = b.free_ids.borrow_mut().pop();
    let id = reused.unwrap_or_else(|| {
        b.next_id.set(b.next_id.get() + 1);
        b.next_id.get()
    });
    // a native kind's config: its hooks are that kind's, not its table's
    (api.getfield)(l, table, NATIVE_KIND.as_ptr());
    let natives = b.natives.borrow();
    let native = string_at(l, -1).and_then(|kind| natives.named(kind));
    let (vtable, query_vtable) = match native {
        Some(n) => (n.primary.as_ptr(), n.query.as_ptr()),
        None => (b.primary.as_ptr(), b.query.as_ptr()),
    };
    drop(natives);
    (api.settop)(l, top);
    push_actions(l);
    (api.pushvalue)(l, table);
    (api.rawseti)(l, -2, id as c_int * 2);
    (api.pushvalue)(l, me);
    (api.rawseti)(l, -2, id as c_int * 2 + 1);
    (api.settop)(l, top);
    // the engine's fields as the layout puts them, zeroed (no parent, child or event: a
    // Continue), its vtables, then ours
    let layout = b.action;
    let words = Box::into_raw(vec![0u64; action_words(&layout)].into_boxed_slice());
    let action = words.cast::<u64>().cast::<LuaAction>();
    *action.cast::<*const usize>() = vtable;
    *field::<*const usize>(action.cast(), layout.query) = query_vtable;
    (*field::<EventResult>(action.cast(), layout.event)).kind = CONTINUE;
    *tail(action) = Tail {
        id,
        state: 0,
        ended: false,
        entered: Reason::NONE,
        leaving: Reason::NONE,
    };
    b.live.borrow_mut().insert(action);
    give_chart_methods(l, table, action);
    action
}

unsafe fn absolute(l: L, index: c_int) -> c_int {
    if index < 0 && index > REGISTRY {
        (api().gettop)(l) + index + 1
    } else {
        index
    }
}

/// Calls table[name](table, me, args pushed by `args`) protected. On return the
/// stack holds one result above `top`; false when there was no such method or it
/// failed, which is reported.
unsafe fn hook(l: L, action: *mut LuaAction, name: &CStr, args: impl FnOnce(L) -> c_int) -> bool {
    let api = api();
    push_traceback(l);
    let handler = (api.gettop)(l);
    push_table(l, action.cast());
    let table = (api.gettop)(l);
    (api.getfield)(l, table, name.as_ptr());
    if (api.type_of)(l, -1) != TFUNCTION || is_default(l, name) {
        return false;
    }
    (api.pushvalue)(l, table);
    push_me(l, action);
    let count = args(l);
    if (api.pcall)(l, count + 2, 1, handler) != 0 {
        (api.getfield)(l, GLOBALSINDEX, c"ErrorNoHalt".as_ptr());
        (api.pushvalue)(l, -2);
        push_str(l, "\n");
        (api.call)(l, 2, 0);
        return false;
    }
    true
}

/// The result in the table at the top of the stack, and its priority. Its action is
/// made only when its kind hands the engine one.
unsafe fn decode(l: L, owner: *mut LuaAction) -> (Outcome, i32) {
    let api = api();
    let at = (api.gettop)(l);
    if (api.type_of)(l, at) != TTABLE {
        return (Outcome::Continue, RESULT_TRY);
    }
    (api.getfield)(l, at, c"type".as_ptr());
    let kind = (api.tonumber)(l, -1) as i32;
    (api.getfield)(l, at, c"priority".as_ptr());
    let priority = match (api.tonumber)(l, -1) as i32 {
        0 => RESULT_TRY,
        given => given,
    };
    (api.getfield)(l, at, c"reason".as_ptr());
    let reason = string_at(l, -1).map_or(Reason::NONE, |text| Reason::of(intern(text)));
    (api.getfield)(l, at, c"action".as_ptr());
    let mut action = None;
    if Outcome::needs_action(kind) && (api.type_of)(l, -1) == TTABLE {
        push_me(l, owner);
        action = Made::new(new_action(l, -2, -1).cast());
    }
    let outcome = Outcome::decode(kind, action, reason);
    remember_reasons(owner, outcome);
    (outcome, priority)
}

/// The reasons a result gives: the action it starts was entered for it, and the action
/// answering leaves for it (what engine.SetActionObserver's observer is told).
unsafe fn remember_reasons(owner: *mut LuaAction, outcome: Outcome) {
    if let Some(reason) = outcome.leaving() {
        tail(owner).leaving = reason;
    }
    if let Some((made, reason)) = outcome.entering() {
        tail(made.as_ptr().cast()).entered = reason;
    }
}

/// An action's name as the engine's stack gives it: ours by its table's, any other the
/// CLuaBehaviour it is.
unsafe fn name_of(action: *mut Action) -> String {
    if ours(action) {
        CStr::from_ptr(get_name(action.cast()))
            .to_string_lossy()
            .into_owned()
    } else {
        "CLuaBehaviour".to_owned()
    }
}

/// Tells engine.SetActionObserver's observer that `this` did `event` ("start", "end", "suspend",
/// "resume"), why, and the other action of it (what it started from, ended for, was covered
/// by, or was uncovered by), or nothing when no observer is set. An observer that fails is
/// reported and the engine goes on.
unsafe fn observe(this: *mut LuaAction, event: &str, reason: Reason, other: *mut Action) {
    let b = binding();
    if !b.observing.get() {
        return;
    }
    let (l, api) = (b.lua, api());
    let top = (api.gettop)(l);
    push_traceback(l);
    let handler = (api.gettop)(l);
    (api.getfield)(l, REGISTRY, OBSERVER.as_ptr());
    push_me(l, this);
    push_str(l, event);
    push_str(l, &name_of(this.cast()));
    match reason.text() {
        Some(text) => push_str(l, &text.to_string_lossy()),
        None => (api.pushnil)(l),
    }
    if other.is_null() {
        (api.pushnil)(l);
    } else {
        push_str(l, &name_of(other));
    }
    if (api.pcall)(l, 5, 0, handler) != 0 {
        (api.getfield)(l, GLOBALSINDEX, c"ErrorNoHalt".as_ptr());
        (api.pushvalue)(l, -2);
        push_str(l, "\n");
        (api.call)(l, 2, 0);
    }
    (api.settop)(l, top);
}

/// engine.SetActionObserver(fn)
///
/// Has a function told each action's start, end, suspension and resumption on every actor, until it is
/// set again.
///
/// @param fn function The observer, called `fn (me, event, name, reason, other)`, or nil to stop.
/// @return nil
unsafe extern "C-unwind" fn observe_with(l: L) -> c_int {
    let api = api();
    (api.settop)(l, 1);
    let kind = (api.type_of)(l, 1);
    if kind != TFUNCTION && kind != foundation::lua::TNIL {
        foundation::lua::raise_where(
            l,
            "engine.SetActionObserver takes a function, or nil to stop".into(),
        );
    }
    (api.setfield)(l, REGISTRY, OBSERVER.as_ptr());
    binding().observing.set(kind == TFUNCTION);
    0
}

/// What a Lua hook answered, the top of the stack put back after; an ended action, a
/// missing hook and a failing one continue.
unsafe fn answered(
    this: *mut LuaAction,
    name: &CStr,
    args: impl FnOnce(L) -> c_int,
) -> (Outcome, i32) {
    if tail(this).ended {
        return (Outcome::Continue, RESULT_TRY);
    }
    let l = binding().lua;
    let top = (api().gettop)(l);
    let answer = if hook(l, this, name, args) {
        decode(l, this)
    } else {
        (Outcome::Continue, RESULT_TRY)
    };
    (api().settop)(l, top);
    answer
}

unsafe fn action_result(
    this: *mut LuaAction,
    name: &CStr,
    args: impl FnOnce(L) -> c_int,
) -> ActionResult {
    answered(this, name, args).0.action_result()
}

unsafe fn event_result(
    this: *mut LuaAction,
    name: &CStr,
    args: impl FnOnce(L) -> c_int,
) -> EventResult {
    let (outcome, priority) = answered(this, name, args);
    outcome.event_result(priority)
}

// The hooks, in the engine's calling convention ---------------------------------------

/// Our actions' destructor, as MSVC calls one: `install_destructor!` fits it to the engine's.
unsafe fn destructor(this: *mut LuaAction, flags: u32) -> *mut LuaAction {
    guarded("Action destructor", || destroy_action(this, flags), || this)
}

unsafe fn destroy_action(this: *mut LuaAction, flags: u32) -> *mut LuaAction {
    let b = binding();
    platform::destroy_in_place(b.original_destructor, this as usize);
    let (l, id) = (b.lua, tail(this).id);
    let top = (api().gettop)(l);
    push_actions(l);
    (api().pushnil)(l);
    (api().rawseti)(l, -2, id as c_int * 2);
    (api().pushnil)(l);
    (api().rawseti)(l, -2, id as c_int * 2 + 1);
    (api().settop)(l, top);
    let b = binding();
    b.free_ids.borrow_mut().push(id);
    b.live.borrow_mut().remove(&this);
    if flags & 1 != 0 {
        let words = action_words(&b.action);
        drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(
            this.cast::<u64>(),
            words,
        )));
    }
    this
}

unsafe extern "C" fn get_name(this: *mut LuaAction) -> *const c_char {
    guarded(
        "GetName",
        || {
            let l = binding().lua;
            let top = (api().gettop)(l);
            push_table(l, this.cast());
            (api().getfield)(l, -1, c"name".as_ptr());
            let name = string_at(l, -1).map_or(c"Action", intern).as_ptr();
            (api().settop)(l, top);
            name
        },
        || c"Action".as_ptr(),
    )
}

sret! {
    unsafe fn on_start(
        this: *mut LuaAction,
        ret: *mut ActionResult,
        _me: *mut c_void,
        prior: *mut Action,
    ) -> *mut ActionResult {
        let result = guarded(
            "OnStart",
            || {
                let from = crate::nb_intention::outcome::started_from(this.cast(), prior);
                observe(this, "start", tail(this).entered, from);
                action_result(this, c"OnStart", |l| {
                    push_table(l, prior);
                    1
                })
            },
            || Outcome::Continue.action_result(),
        );
        ret.write(result);
        ret
    }
}

sret! {
    unsafe fn update(
        this: *mut LuaAction,
        ret: *mut ActionResult,
        _me: *mut c_void,
        interval: f32,
    ) -> *mut ActionResult {
        let result = guarded(
            "Update",
            || {
                action_result(this, c"Update", |l| {
                    (api().pushnumber)(l, interval as f64);
                    1
                })
            },
            || Outcome::Continue.action_result(),
        );
        ret.write(result);
        ret
    }
}

unsafe extern "C" fn on_end(this: *mut LuaAction, _me: *mut c_void, next: *mut Action) {
    if tail(this).ended {
        return;
    }
    guarded(
        "OnEnd",
        || {
            observe(this, "end", tail(this).leaving, next);
            let l = binding().lua;
            let top = (api().gettop)(l);
            hook(l, this, c"OnEnd", |l| {
                push_table(l, next);
                1
            });
            (api().settop)(l, top);
        },
        || (),
    )
}

sret! {
    unsafe fn on_suspend(
        this: *mut LuaAction,
        ret: *mut ActionResult,
        _me: *mut c_void,
        other: *mut Action,
    ) -> *mut ActionResult {
        let result = guarded(
            "OnSuspend",
            || {
                observe(this, "suspend", tail(this).leaving, other);
                action_result(this, c"OnSuspend", |l| {
                    push_table(l, other);
                    1
                })
            },
            || Outcome::Continue.action_result(),
        );
        ret.write(result);
        ret
    }
}

sret! {
    unsafe fn on_resume(
        this: *mut LuaAction,
        ret: *mut ActionResult,
        _me: *mut c_void,
        other: *mut Action,
    ) -> *mut ActionResult {
        let result = guarded(
            "OnResume",
            || {
                // why what covered it is done: its reason for leaving
                let why = if ours(other) {
                    tail(other.cast()).leaving
                } else {
                    Reason::NONE
                };
                observe(this, "resume", why, other);
                action_result(this, c"OnResume", |l| {
                    push_table(l, other);
                    1
                })
            },
            || Outcome::Continue.action_result(),
        );
        ret.write(result);
        ret
    }
}

unsafe extern "C" fn initial_contained(this: *mut LuaAction, _me: *mut c_void) -> *mut Action {
    guarded("InitialContainedAction", || first_contained(this), null_mut)
}

unsafe fn first_contained(this: *mut LuaAction) -> *mut Action {
    let l = binding().lua;
    let api = api();
    let top = (api.gettop)(l);
    let mut child = null_mut();
    if hook(l, this, c"InitialContainedAction", |_| 0) && (api.type_of)(l, -1) == TTABLE {
        push_me(l, this);
        child = new_action(l, -2, -1).cast();
    }
    (api.settop)(l, top);
    child
}

/// Pushes the entity at `entity` (a CBaseEntity*) as Lua's Entity, or nil for none or one gone:
/// its handle (ENTITY_REF_EHANDLE) gives its index. One value.
unsafe fn push_entity_pointer(l: L, entity: usize) -> c_int {
    let api = api();
    let index = if entity == 0 {
        None
    } else {
        let handle: unsafe extern "C" fn(usize) -> *const u32 =
            std::mem::transmute(virtual_at(entity, ENTITY_REF_EHANDLE));
        crate::memory::actor_layout::handle_index(*handle(entity))
    };
    match index {
        Some(index) => {
            (api.getfield)(l, GLOBALSINDEX, c"Entity".as_ptr());
            (api.pushnumber)(l, index as f64);
            (api.call)(l, 1, 1);
        }
        None => (api.pushnil)(l),
    }
    1
}

/// An engine event's hook: the Lua action's method of its name, told what the macro pushes (its
/// arguments the engine's), guarded, its Try result the engine's.
macro_rules! event_hook {
    ($hook:ident, $name:literal, ($($arg:ident: $ty:ty),*), |$l:ident| $push:expr) => {
        sret! {
            #[allow(unused_variables)] // an event's arguments a hook is not told
            unsafe fn $hook(
                this: *mut LuaAction,
                ret: *mut EventResult,
                _me: *mut c_void,
                $($arg: $ty),*
            ) -> *mut EventResult {
                let name = CStr::from_bytes_with_nul(concat!($name, "\0").as_bytes())
                    .unwrap_or(c"OnEvent");
                let result = guarded(
                    $name,
                    || event_result(this, name, |$l| $push),
                    || Outcome::Continue.event_result(0),
                );
                ret.write(result);
                ret
            }
        }
    };
}

// The events nothing in Lua forwards, told to the actions as the engine sends them. The twelve
// GMod raises as NEXTBOT hooks (OnSight, OnKilled, OnContact...) reach them through the mode
// (an ENT hook's npc:Event, the war's own vision), with the damage and what NextSoldier means
// by them (its OnContact is an enemy settled on, not a touch): sent here too, each would arrive
// twice. OnWeaponFired and OnSound would be NextBotManager's fan-out to every bot, but GMod's
// server never calls the manager's (its only virtual calls through TheNextBots() are Update,
// OnMapLoaded and OnKilled), so no engine event of either reaches an action: hearing is the
// mode's own (PERFORMANCE §2.2 #4). A Path is not told: its layout is held by no check, so the
// path is nil where Valve's hook takes one. The arguments keep its places, (path, reason), which a
// locomotion's own move events fill (nextbot2.locomotion.move: its move in the path's place), so
// an action tells the engine's follower's from its own move's by the nil.
event_hook!(on_move_to_success, "OnMoveToSuccess", (path: usize), |l| {
    (api().pushnil)(l);
    1
});
event_hook!(on_move_to_failure, "OnMoveToFailure", (path: usize, reason: i32), |l| {
    (api().pushnil)(l);
    (api().pushnumber)(l, reason as f64);
    2
});
event_hook!(on_pick_up, "OnPickUp", (item: usize, giver: usize), |l| {
    push_entity_pointer(l, item) + push_entity_pointer(l, giver)
});
event_hook!(on_drop, "OnDrop", (item: usize), |l| push_entity_pointer(l, item));

sret! {
    unsafe fn on_stuck(
        this: *mut LuaAction,
        ret: *mut EventResult,
        _me: *mut c_void,
    ) -> *mut EventResult {
        let result = guarded(
            "OnStuck",
            || event_result(this, c"OnStuck", |_| 0),
            || Outcome::Continue.event_result(0),
        );
        ret.write(result);
        ret
    }
}

sret! {
    unsafe fn on_injured(
        this: *mut LuaAction,
        ret: *mut EventResult,
        _me: *mut c_void,
        _info: *const c_void,
    ) -> *mut EventResult {
        let result = guarded(
            "OnInjured",
            || event_result(this, c"OnInjured", |_| 0),
            || Outcome::Continue.event_result(0),
        );
        ret.write(result);
        ret
    }
}

/// IContextualQuery's slot: `this` is 8 into the action.
unsafe extern "C" fn should_hurry(this: *mut u8, _me: *const c_void) -> i32 {
    query_answer(this, c"ShouldHurry")
}

sret! {
    unsafe fn on_command_string(
        this: *mut LuaAction,
        ret: *mut EventResult,
        _me: *mut c_void,
        command: *const c_char,
    ) -> *mut EventResult {
        let result = guarded(
            "OnCommandString",
            || {
                if CStr::from_ptr(command) == EVENT_MARK {
                    // copied out: its hooks may send an event of their own (engine.Event)
                    let call = binding()
                        .event
                        .borrow()
                        .as_ref()
                        .map(|call| (call.name.clone(), call.first, call.last));
                    if let Some((name, first, last)) = call {
                        return event_result(this, &name, |l| {
                            for at in first..=last {
                                (api().pushvalue)(l, at);
                            }
                            last - first + 1
                        });
                    }
                }
                event_result(this, c"OnCommandString", |l| {
                    let text = CStr::from_ptr(command).to_bytes();
                    (api().pushlstring)(l, text.as_ptr().cast(), text.len());
                    1
                })
            },
            || Outcome::Continue.event_result(0),
        );
        ret.write(result);
        ret
    }
}

/// QueryResultType from what a Lua query hook returned (`None` for nil or any value that is not
/// a number): `Action.ANSWER_YES` and `ANSWER_NO` as themselves, anything else no opinion, so the
/// engine is never handed a value its walk has no meaning for.
fn query_result(answer: Option<f64>) -> i32 {
    match answer {
        Some(n) if n == f64::from(ANSWER_YES) => ANSWER_YES,
        Some(n) if n == f64::from(ANSWER_NO) => ANSWER_NO,
        _ => ANSWER_UNDEFINED,
    }
}

/// The answer a hook named `name` gives on the action at IContextualQuery's `this`.
unsafe fn query_answer(this: *mut u8, name: &CStr) -> i32 {
    query_answer_with(this, name, |_| 0)
}

/// A query's answer from the Lua hook `name`, given `args` more arguments after the soldier.
unsafe fn query_answer_with(this: *mut u8, name: &CStr, args: impl FnOnce(L) -> c_int) -> i32 {
    guarded(
        "a query",
        || {
            let action = this.sub(binding().action.query).cast::<LuaAction>();
            let l = binding().lua;
            let top = (api().gettop)(l);
            let answered =
                hook(l, action, name, args) && (api().type_of)(l, -1) == foundation::lua::TNUMBER;
            let answer = query_result(answered.then(|| (api().tonumber)(l, -1)));
            (api().settop)(l, top);
            answer
        },
        || ANSWER_UNDEFINED,
    )
}

unsafe extern "C" fn should_retreat(this: *mut u8, _me: *const c_void) -> i32 {
    query_answer(this, c"ShouldRetreat")
}

/// ShouldPickUp's slot: the Lua hook is given the item as Lua has it (nil for one the entity
/// list does not hold).
unsafe extern "C" fn should_pick_up(this: *mut u8, _me: *const c_void, item: usize) -> i32 {
    query_answer_with(this, c"ShouldPickUp", |l| {
        push_entity(l, item);
        1
    })
}

/// ShouldAttack's slot: the Lua hook is given the entity the bot knows (nil once it is gone) and
/// where it was last known, from the CKnownEntity the engine passes (`actor_bind::push_known`),
/// never the pointer.
unsafe extern "C" fn should_attack(this: *mut u8, _me: *const c_void, them: usize) -> i32 {
    query_answer_with(this, c"ShouldAttack", |l| {
        crate::engine::actor_bind::push_known(l, them)
    })
}

/// IsHindrance's slot: the Lua hook is given `true` when the engine asks whether any hindrance
/// is possible at all (IS_ANY_HINDRANCE_POSSIBLE), else the blocker as Lua has it (nil for one
/// the entity list does not hold).
unsafe extern "C" fn is_hindrance(this: *mut u8, _me: *const c_void, blocker: usize) -> i32 {
    query_answer_with(this, c"IsHindrance", |l| {
        if blocker == ANY_HINDRANCE_POSSIBLE {
            (api().pushboolean)(l, 1);
        } else {
            push_entity(l, blocker);
        }
        1
    })
}

// What a native action has of the binding ---------------------------------------------

/// A new action of the table at the top of the stack, for this action's soldier; nil
/// or any other value makes none.
pub(crate) unsafe fn action_from_top(l: L, this: *mut LuaAction) -> *mut Action {
    let api = api();
    if (api.type_of)(l, -1) != TTABLE {
        return null_mut();
    }
    push_me(l, this);
    new_action(l, -2, -1).cast()
}

/// Calls the function at the top of the stack with `this`'s soldier and `count` more
/// arguments pushed above it by `args`, protected: the engine's frames do not expect a
/// Lua error. One that fails is reported. Its result is left on the stack, or false.
pub(crate) unsafe fn call_with_me(
    l: L,
    this: *mut LuaAction,
    args: impl FnOnce(L) -> c_int,
) -> bool {
    let api = api();
    let function = (api.gettop)(l);
    if (api.iscfunction)(l, function) == 0 && (api.type_of)(l, function) != TFUNCTION {
        return false;
    }
    push_traceback(l);
    (api.insert)(l, function);
    push_me(l, this);
    let count = args(l);
    if (api.pcall)(l, count + 1, 1, function) != 0 {
        (api.getfield)(l, GLOBALSINDEX, c"ErrorNoHalt".as_ptr());
        (api.pushvalue)(l, -2);
        push_str(l, "\n");
        (api.call)(l, 2, 0);
        return false;
    }
    true
}

/// As call_with_me, with the config at `config` first: a native C function's arguments.
pub(crate) unsafe fn call_with_config(l: L, this: *mut LuaAction, config: c_int) -> bool {
    let api = api();
    let function = (api.gettop)(l);
    push_traceback(l);
    (api.insert)(l, function);
    (api.pushvalue)(l, config);
    push_me(l, this);
    if (api.pcall)(l, 2, 1, function) != 0 {
        (api.getfield)(l, GLOBALSINDEX, c"ErrorNoHalt".as_ptr());
        (api.pushvalue)(l, -2);
        push_str(l, "\n");
        (api.call)(l, 2, 0);
        return false;
    }
    true
}

/// What the engine's Behavior answers to the IContextualQuery at `slot`, walking from
/// the innermost action out. `me` is the actor the action was handed.
/// The intention's answer to the query at `slot` (IContextualQuery's) for the actor at `me`:
/// IIntention asks each Behavior it holds in turn, the primary then the legs (main_nextbotplayer,
/// main_nextbot), and takes the first that is not ANSWER_UNDEFINED, as L4D2's survivors' does.
/// The legs speak only where the primary has no opinion.
pub(crate) unsafe fn intention_answer(me: *mut u8, slot: usize) -> i32 {
    let nextbot = me.add(INEXTBOT_OFFSET);
    let intention = intention_of(nextbot as usize);
    if intention == 0 {
        return ANSWER_UNDEFINED;
    }
    let query = (intention + INTENTION_QUERY) as *mut u8;
    let table = *(query as *const *const usize);
    let ask: unsafe extern "C" fn(*mut u8, *const c_void) -> i32 =
        std::mem::transmute(*table.add(slot));
    ask(query, nextbot.cast())
}

// What Lua calls -----------------------------------------------------------------------

/// The entity at `index` as the engine holds it: null when empty.
pub(crate) unsafe fn entity_at(l: L, index: c_int) -> (usize, usize) {
    let api = api();
    (api.getfield)(l, index, c"EntIndex".as_ptr());
    (api.pushvalue)(l, index);
    (api.call)(l, 1, 1);
    let entindex = (api.tonumber)(l, -1) as usize;
    (api.settop)(l, -2);
    (entity_by_index(entindex), entindex)
}

/// The entity the engine holds at `entindex`: null when empty.
pub(crate) unsafe fn entity_by_index(entindex: usize) -> usize {
    let info = binding().entity_list + ENTITY_LIST_ENTRIES + entindex * ENTITY_INFO_SIZE;
    *(info as *const usize)
}

/// The index of the entity at `entity` in the engine's entity list, found by its address; none
/// for null or one not in it (so an entity removed is not found, and nothing at its address is
/// read).
pub(crate) unsafe fn index_of_entity(entity: usize) -> Option<usize> {
    let list = binding().entity_list + ENTITY_LIST_ENTRIES;
    (entity != 0)
        .then(|| {
            (0..MAX_EDICTS).find(|&i| *((list + i * ENTITY_INFO_SIZE) as *const usize) == entity)
        })
        .flatten()
}

/// Pushes the entity at `entity` as Lua has it (`Entity(index)`), found in the entity list by
/// its address; nil for null or one not in it.
pub(crate) unsafe fn push_entity(l: L, entity: usize) {
    let api = api();
    let found = index_of_entity(entity);
    let Some(index) = found else {
        (api.pushnil)(l);
        return;
    };
    (api.getfield)(l, GLOBALSINDEX, c"Entity".as_ptr());
    (api.pushnumber)(l, index as f64);
    (api.call)(l, 1, 1);
}

/// Pushes `names` as a Lua list, in order.
pub(crate) unsafe fn push_names(l: L, names: &[&str]) {
    let api = api();
    (api.createtable)(l, names.len() as c_int, 0);
    for (place, name) in names.iter().enumerate() {
        push_str(l, name);
        (api.rawseti)(l, -2, place as c_int + 1);
    }
}

/// Pushes the Vector at `at` as Lua has it (`Vector(x, y, z)`); nil for null.
pub(crate) unsafe fn push_vector(l: L, at: *const [f32; 3]) {
    let api = api();
    if at.is_null() {
        (api.pushnil)(l);
        return;
    }
    (api.getfield)(l, GLOBALSINDEX, c"Vector".as_ptr());
    for axis in *at {
        (api.pushnumber)(l, axis as f64);
    }
    (api.call)(l, 3, 1);
}

/// The INextBot at `nextbot`'s intention.
pub(crate) unsafe fn intention_of(nextbot: usize) -> usize {
    let table = *(nextbot as *const *const usize);
    let get: unsafe extern "C" fn(usize) -> usize = std::mem::transmute(*table.add(GET_INTENTION));
    get(nextbot)
}

/// A bot's or a NextSoldier's Behavior, and whether a CLuaBehaviour holds its root.
/// Anything else is a Lua error naming what did not check out.
unsafe fn behavior_of(l: L, index: c_int) -> (*mut u8, bool) {
    let b = binding();
    let (entity, entindex) = entity_at(l, index);
    let vtable = if entity == 0 {
        0
    } else {
        *(entity as *const usize)
    };
    if vtable == b.bot_vtable {
        let intention = intention_of(entity + INEXTBOT_OFFSET);
        if intention == 0 || !is_bot_intention(intention) {
            foundation::lua::raise_where(
                l,
                format!("entity {entindex}'s intention is not CLuaNextBotIntention"),
            );
        }
        return (*((intention + INTENTION_BEHAVIOR) as *const *mut u8), true);
    }
    if vtable == b.player_vtable {
        let intention = intention_of(entity + PLAYER_INEXTBOT_OFFSET);
        let behavior = b
            .soldiers
            .borrow()
            .get(&intention)
            .map(|soldier| soldier.behavior);
        if let Some(behavior) = behavior {
            return (behavior.cast(), false);
        }
        foundation::lua::raise_where(
            l,
            format!("player {entindex} was not made with player.CreateNextBot2"),
        );
    }
    foundation::lua::raise_where(
        l,
        format!("entity {entindex} is not a CLuaNextBot or a NextSoldier"),
    )
}

/// Whether the intention at `intention` is a CLuaNextBotIntention: GMod's vtable, or its copy
/// with legs (main_nextbot).
unsafe fn is_bot_intention(intention: usize) -> bool {
    let b = binding();
    let vtable = *(intention as *const usize);
    vtable == b.intention_vtable || vtable == b.npc_intention.as_ptr() as usize
}

// A NextSoldier: a player bot's intention, with a Behavior ----------------------------

pub(crate) unsafe fn virtual_at(entity: usize, slot: usize) -> usize {
    *(*(entity as *const *const usize)).add(slot)
}

pub(crate) unsafe fn eye_position(entity: usize) -> Point {
    platform::call_returning_vector(virtual_at(entity, EYE_POSITION), entity)
}

/// m_fFlags' FL_NOTARGET (GMod's, `1 << 16`): nothing may target it.
const FL_NOTARGET: u32 = 1 << 16;

/// What the engine says of a body this tick, for every bot's sight: its eye position and eye
/// angles; none while it may not be looked at (dead, or not to be targeted).
pub(crate) unsafe fn read_body(entity: usize) -> Option<crate::nb_vision::bodies::Reading> {
    if !is_alive(entity) || *((entity + ENTITY_FLAGS) as *const u32) & FL_NOTARGET != 0 {
        return None;
    }
    let angles = eye_angles(entity);
    Some(crate::nb_vision::bodies::Reading {
        eye: eye_position(entity),
        pitch: angles.pitch,
        yaw: angles.yaw,
    })
}

/// Whether the entity stands on something: m_fFlags' FL_ONGROUND, as IsOnGround reads it.
pub(crate) unsafe fn on_ground(entity: usize) -> bool {
    *((entity + ENTITY_FLAGS) as *const u8) & FL_ONGROUND != 0
}

/// m_fFlags' FL_DUCKING: a player fully crouched, its hull a crouched one.
const FL_DUCKING: u8 = 1 << 1;

/// Whether the player is fully crouched, its hull and eyes a crouched player's: m_fFlags'
/// FL_DUCKING, as the game's movement sets it once a duck is finished.
///
/// # Safety
/// `entity` is a live player, on the game's thread.
pub(crate) unsafe fn ducked(entity: usize) -> bool {
    // SAFETY: m_fFlags is at ENTITY_FLAGS within the live entity, as `on_ground` reads it
    *((entity + ENTITY_FLAGS) as *const u8) & FL_DUCKING != 0
}

/// The entity's move type (`MoveType_t`): m_MoveType, a byte.
///
/// # Safety
/// `entity` is a live entity, on the game's thread.
pub(crate) unsafe fn move_type(entity: usize) -> u8 {
    // SAFETY: m_MoveType is the byte at ENTITY_MOVE_TYPE (reach.rs's tests hold it to both
    // binaries' send tables), within the live entity
    *((entity + ENTITY_MOVE_TYPE) as *const u8)
}

/// Whether the game holds the entity on a ladder: m_MoveType is MOVETYPE_LADDER.
///
/// # Safety
/// `entity` is a live entity, on the game's thread.
pub(crate) unsafe fn on_ladder(entity: usize) -> bool {
    move_type(entity) == MOVETYPE_LADDER
}

/// The entity's velocity in the world, as GetVelocity reads it: m_vecAbsVelocity, brought up to
/// date first when m_iEFlags says it is dirty.
pub(crate) unsafe fn abs_velocity(entity: usize) -> Point {
    if *((entity + ENTITY_EFLAGS) as *const u32) & EFL_DIRTY_ABSVELOCITY != 0 {
        let calc: unsafe extern "C" fn(usize) = std::mem::transmute(binding().calc_abs_velocity);
        calc(entity);
    }
    *((entity + ENTITY_ABS_VELOCITY) as *const Point)
}

pub(crate) unsafe fn eye_angles(entity: usize) -> Angles {
    let get: unsafe extern "C" fn(usize) -> *const [f32; 3] =
        std::mem::transmute(virtual_at(entity, EYE_ANGLES));
    let angles = *get(entity);
    Angles {
        pitch: angles[0],
        yaw: angles[1],
    }
}

/// Whether the entity lives: m_lifeState read as a field where IsAlive was checked to be that
/// read at bind (reach.rs), else the virtual (PERFORMANCE §2.2 #8).
pub(crate) unsafe fn is_alive(entity: usize) -> bool {
    if binding().alive_is_field {
        return *((entity + ENTITY_LIFE_STATE) as *const u8) == 0;
    }
    let get: unsafe extern "C" fn(usize) -> bool =
        std::mem::transmute(virtual_at(entity, IS_ALIVE));
    get(entity)
}

/// Whether the entity is a player: its vtable one of GMod's player classes' where they checked
/// out at bind, else the virtual.
unsafe fn is_player(entity: usize) -> bool {
    let tables = &binding().player_vtables;
    if !tables.is_empty() {
        return tables.contains(&*(entity as *const usize));
    }
    let get: unsafe extern "C" fn(usize) -> bool =
        std::mem::transmute(virtual_at(entity, IS_PLAYER));
    get(entity)
}

unsafe fn team_of(entity: usize) -> i32 {
    *((entity + ENTITY_TEAM) as *const i32)
}

/// Where the eyes of the other live players of `me`'s team are: from this tick's roster, read
/// the first time a tick asks (`roster.rs`), one walk of the player slots for every soldier.
pub(crate) unsafe fn teammates(me: usize) -> Vec<Point> {
    let b = binding();
    if b.roster.borrow().stale() {
        let list = b.entity_list + ENTITY_LIST_ENTRIES;
        let members = (1..=MAX_PLAYERS)
            .map(|index| *((list + index * ENTITY_INFO_SIZE) as *const usize))
            .filter(|&other| other != 0 && is_player(other) && is_alive(other))
            .map(|other| crate::utils::roster::Member {
                entity: other,
                team: team_of(other),
                eye: eye_position(other),
            })
            .collect::<Vec<_>>();
        b.roster.borrow_mut().fill(members);
    }
    let team = team_of(me);
    b.roster.borrow().teammates(me, team)
}

pub(crate) unsafe fn release_tree(tree: Tree) {
    let table = *(tree.behavior as *const *const usize);
    platform::destroy_in_place(*table.add(DESTRUCTOR), tree.behavior as usize);
    drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(
        tree.behavior,
        BEHAVIOR_WORDS,
    )));
    drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(
        tree.shadow,
        SHADOW_WORDS,
    )));
}

/// EntityRemoved: a NextSoldier's actions end while the player is still whole.
unsafe extern "C-unwind" fn entity_removed(l: L) -> c_int {
    let b = binding();
    if b.soldiers.borrow().is_empty()
        && b.npc_legs.borrow().is_empty()
        && b.adopted.borrow().is_empty()
        && b.overridden.borrow().is_empty()
        && b.npc_parts.borrow().is_empty()
        && b.factions.borrow().is_empty()
    {
        return 0;
    }
    let (entity, _) = entity_at(l, 1);
    crate::engine::nextbot_bind::entity_removed(b, entity);
    // its components are their own again before ~INextBot deletes them
    crate::nb_player::override_bind::entity_removed(b, entity);
    // its root goes with it, by the engine's own destructors; a bot made later at the same
    // address is not taken for it
    b.adopted.borrow_mut().remove(&entity);
    // a CLuaNextBot's legs, while it is whole, whatever its Lua did as it went
    if entity != 0 && *(entity as *const usize) == b.bot_vtable {
        let intention = intention_of(entity + INEXTBOT_OFFSET);
        if intention != 0 {
            main_nextbot::detach(intention);
        }
        return 0;
    }
    if entity == 0 || *(entity as *const usize) != b.player_vtable {
        return 0;
    }
    let intention = intention_of(entity + PLAYER_INEXTBOT_OFFSET);
    let soldier = b.soldiers.borrow_mut().remove(&intention);
    if let Some(mut soldier) = soldier {
        b.player_swap().restore(intention);
        // the path it followed is let go of while Lua is here to do it
        if let Some(driven) = soldier.vinputs.as_mut() {
            driven.let_go_path();
        }
        // its actions end here, and may send it events as they do (an action letting its legs
        // go): there is no tree left to hear them
        b.releasing.set(Some(entity));
        release_soldier(soldier);
        b.releasing.set(None);
    }
    0
}

unsafe fn root_of(behavior: *mut u8) -> *mut Action {
    *(behavior.add(BEHAVIOR_ACTION) as *const *mut Action)
}

/// Whether engine.End has ended this tree, so a new one may take its place.
unsafe fn is_ended(action: *mut Action) -> bool {
    ours(action) && tail(action.cast()).ended
}

/// The engine's own deleting destructor, which takes what the action holds with it.
unsafe fn delete_action(action: *mut Action) {
    platform::delete(action as usize);
}

/// engine.Insert(bot, action[, me])
///
/// Runs an action on an actor from its next update. The engine starts it and runs its hooks, each given
/// `me` first. On a NextBot the action goes under its root, a CLuaBehaviour or the root
/// `engine.SetupNextBot2` put there, and is inserted from its BehaveStart or later. On a bot player
/// made by `player.CreateNextBot2` it is the root. An actor that already runs an action is refused,
/// unless `engine.End` ended it.
///
/// @param bot Entity A NextBot or a bot player made by `player.CreateNextBot2`.
/// @param action table The action, a table of hooks, or a native kind's config.
/// @param me any What its hooks are given first; the actor where none is given.
/// @return nil
pub(crate) unsafe extern "C-unwind" fn insert(l: L) -> c_int {
    let api = api();
    (api.settop)(l, 3);
    (api.checktype)(l, 2, TTABLE);
    let me = if (api.type_of)(l, 3) == foundation::lua::TNIL {
        1
    } else {
        3
    };
    let (behavior, under_lua) = behavior_of(l, 1);
    let root = root_of(behavior);
    if !under_lua {
        if !root.is_null() {
            if !is_ended(root) {
                foundation::lua::raise_where(l, "the bot already runs an action".into());
            }
            *(behavior.add(BEHAVIOR_ACTION) as *mut *mut Action) = null_mut();
            delete_action(root);
        }
        let action = new_action(l, 2, me).cast::<Action>();
        *(behavior.add(BEHAVIOR_ACTION) as *mut *mut Action) = action;
        return 0;
    }
    // an adopted root holds what is inserted as CLuaBehaviour did
    let adopted = !root.is_null() && (*root).vtable == binding().root_primary.as_ptr();
    if !adopted && (root.is_null() || (*root).vtable as usize != binding().root_vtable) {
        foundation::lua::raise_where(
            l,
            "the bot's root action is neither CLuaBehaviour nor adopted".into(),
        );
    }
    // its InvokeOnStart sets its child from InitialContainedAction, over any link
    // made before: BehaveStart, which runs just after, is the first moment that holds
    if !started_of(root) {
        foundation::lua::raise_where(
            l,
            "the bot has not started: insert from its BehaveStart or later".into(),
        );
    }
    let running = child_of(root);
    if !running.is_null() {
        if !is_ended(running) {
            foundation::lua::raise_where(l, "the bot already runs an action".into());
        }
        set_child(root, null_mut());
        set_parent(running, null_mut());
        delete_action(running);
    }
    let action = new_action(l, 2, me).cast::<Action>();
    set_parent(action, root);
    set_child(root, action);
    0
}

/// The CLuaNextBot at `index` and its Behavior, or a Lua error naming what it is instead.
unsafe fn bot_behavior_at(l: L, index: c_int) -> (usize, *mut u8) {
    let (entity, entindex) = entity_at(l, index);
    if entity == 0 || *(entity as *const usize) != binding().bot_vtable {
        foundation::lua::raise_where(l, format!("entity {entindex} is not a CLuaNextBot"));
    }
    (entity, behavior_of(l, index).0)
}

/// engine.SetupNextBot2(bot, action[, me])
///
/// Puts an action at the root of a NextBot's behaviour, in CLuaBehaviour's place, and runs it from
/// the NPC's next update. The engine starts it, updates it and gives it what it contains (its
/// InitialContainedAction). The NPC's `NEXTBOT` hooks (OnInjured, OnKilled, OnContact and the rest)
/// still fire, since CLuaBehaviour's own handlers are kept on the root; its OnStart and Update are
/// the action's, which call BehaveStart and BehaveUpdate where the NPC needs them.
///
/// `engine.Insert` puts an action under it, and `engine.End` ends what it holds, as under a
/// CLuaBehaviour. It is called from the NPC's Initialize: CLuaNextBot::Spawn resets the intention
/// before it calls Initialize, so the root holds for the NPC's life. It is never called from inside
/// the NPC's BehaveStart, BehaveUpdate or `NEXTBOT` hooks, which run on the root it deletes. A later
/// Reset of the NPC's intention puts a CLuaBehaviour back, which `engine.IsNextBot2` reports.
///
/// @param bot NextBot A CLuaNextBot whose root is still its CLuaBehaviour, with nothing inserted under it; any other is refused with a Lua error.
/// @param action table The root action, a table of hooks; a native kind's config is refused.
/// @param me any What its hooks are given first; the NPC where none is given.
/// @return nil
unsafe extern "C-unwind" fn adopt(l: L) -> c_int {
    let api = api();
    (api.settop)(l, 3);
    (api.checktype)(l, 2, TTABLE);
    let me = if (api.type_of)(l, 3) == foundation::lua::TNIL {
        1
    } else {
        3
    };
    let (entity, behavior) = bot_behavior_at(l, 1);
    let root = root_of(behavior);
    if root.is_null() || (*root).vtable as usize != binding().root_vtable {
        foundation::lua::raise_where(
            l,
            "the bot's root is not CLuaBehaviour: it has adopted one already".into(),
        );
    }
    if !child_of(root).is_null() || !buried_of(root).is_null() || !covering_of(root).is_null() {
        foundation::lua::raise_where(
            l,
            "the bot runs actions under its CLuaBehaviour (engine.Insert): adopt before inserting"
                .into(),
        );
    }
    (api.getfield)(l, 2, NATIVE_KIND.as_ptr());
    let native = (api.type_of)(l, -1) != foundation::lua::TNIL;
    (api.settop)(l, 3);
    if native {
        foundation::lua::raise_where(
            l,
            "a root is a Lua action, not a native kind's config".into(),
        );
    }
    let action = new_action(l, 2, me);
    *action.cast::<*const usize>() = binding().root_primary.as_ptr();
    *(behavior.add(BEHAVIOR_ACTION) as *mut *mut Action) = action.cast();
    // nothing links to it now but this: unstarted, or started with nothing under it
    delete_action(root);
    binding().adopted.borrow_mut().insert(entity);
    0
}

/// engine.IsNextBot2(bot)
///
/// Says whether a NextBot's root is still the one `engine.SetupNextBot2` put there. It is false once
/// a Reset of the NPC's intention has put a CLuaBehaviour back.
///
/// @param bot NextBot A CLuaNextBot; any other entity is refused with a Lua error.
/// @return boolean ours True while its root is the one `engine.SetupNextBot2` put there.
unsafe extern "C-unwind" fn adopted(l: L) -> c_int {
    let (_, behavior) = bot_behavior_at(l, 1);
    let root = root_of(behavior);
    let ours = !root.is_null() && (*root).vtable == binding().root_primary.as_ptr();
    (api().pushboolean)(l, ours as c_int);
    1
}

/// Marks each action of ours from `action` down as ended, so no OnEnd of theirs calls Lua as
/// the engine's destructors take them.
unsafe fn mark_ended(action: *mut Action) {
    let mut at = action;
    while !at.is_null() {
        mark_ended(child_of(at));
        if ours(at) {
            tail(at.cast()).ended = true;
        }
        at = buried_of(at);
    }
}

unsafe fn push_frames(l: L, action: *mut Action, depth: f64, frames: c_int, count: &mut c_int) {
    let api = api();
    let mut at = action;
    while !at.is_null() {
        (api.createtable)(l, 0, 6);
        if ours(at) {
            let get: unsafe extern "C" fn(*mut LuaAction) -> *const c_char = get_name;
            push_str(l, &CStr::from_ptr(get(at.cast())).to_string_lossy());
        } else {
            push_str(l, "CLuaBehaviour");
        }
        (api.setfield)(l, -2, c"name".as_ptr());
        (api.pushnumber)(l, depth);
        (api.setfield)(l, -2, c"depth".as_ptr());
        (api.pushboolean)(l, started_of(at) as c_int);
        (api.setfield)(l, -2, c"started".as_ptr());
        (api.pushboolean)(l, suspended_of(at) as c_int);
        (api.setfield)(l, -2, c"suspended".as_ptr());
        push_table(l, at);
        (api.setfield)(l, -2, c"action".as_ptr());
        *count += 1;
        (api.rawseti)(l, frames, *count);
        push_frames(l, child_of(at), depth + 1.0, frames, count);
        at = buried_of(at);
    }
}

/// engine.Stack(bot)
///
/// Lists the actions the engine holds for an actor, read from the engine's own objects, outermost
/// first. Each frame is `{ name, depth, started, suspended, action }`, where `action` is the action's
/// own Lua table, or nil for an action of the engine's own.
///
/// @param bot Entity A NextBot or a bot player made by `player.CreateNextBot2`.
/// @return table frames The frames, in order.
pub(crate) unsafe extern "C-unwind" fn stack(l: L) -> c_int {
    let api = api();
    (api.settop)(l, 1);
    let root = root_of(behavior_of(l, 1).0);
    (api.createtable)(l, 0, 0);
    let frames = (api.gettop)(l);
    let mut count = 0;
    push_frames(l, root, 1.0, frames, &mut count);
    1
}

/// engine.ShouldHurry(bot)
///
/// Asks an actor's Behavior the query ShouldHurry as the engine asks it, from the innermost action
/// out.
///
/// @param bot Entity A NextBot or a bot player made by `player.CreateNextBot2`.
/// @return number answer The answer: 0 no, 1 yes, 2 no opinion.
pub(crate) unsafe extern "C-unwind" fn query_hurry(l: L) -> c_int {
    let api = api();
    (api.settop)(l, 1);
    let behavior = behavior_of(l, 1).0;
    let query = behavior.add(8);
    let table = *(query as *const *const usize);
    let ask: unsafe extern "C" fn(*mut u8, *const c_void) -> i32 =
        std::mem::transmute(*table.add(SHOULD_HURRY));
    (api.pushnumber)(l, ask(query, std::ptr::null()) as f64);
    1
}

/// Whether the function at the top of the stack is the default `name` engine.SetDefaultHooks gave.
unsafe fn is_default(l: L, name: &CStr) -> bool {
    let api = api();
    (api.getfield)(l, REGISTRY, DEFAULTS.as_ptr());
    if (api.type_of)(l, -1) != TTABLE {
        (api.settop)(l, -2);
        return false;
    }
    (api.getfield)(l, -1, name.as_ptr());
    let same = (api.rawequal)(l, -1, -3) != 0;
    (api.settop)(l, -3);
    same
}

/// engine.SetDefaultHooks(hooks)
///
/// Tells the engine the hooks every action inherits from the Lua twin without its class defining
/// them. The engine answers a hook that is still one of these as undefined, with no call into Lua.
/// `nextbot2.behavior.action` calls it once, as it loads.
///
/// @param hooks table The default hooks, each a function by its hook's name.
/// @return nil
unsafe extern "C-unwind" fn defaults(l: L) -> c_int {
    let api = api();
    (api.settop)(l, 1);
    (api.checktype)(l, 1, TTABLE);
    (api.setfield)(l, REGISTRY, DEFAULTS.as_ptr());
    0
}

/// engine.DrainPanicPool()
///
/// Takes the Rust panics the binary's hooks caught since it was last called. The pool is emptied as
/// it is read, so a second reader sees only what came after. These are faults of the binary; a
/// soldier's panic is NextLegs' `MODE.PANIC`. A hook that panics answers as if it were undefined,
/// and this is where the panic is seen.
///
/// @return table lines Each panic kept, as "hook: message", oldest first.
/// @return number dropped How many more were caught and not kept.
unsafe extern "C-unwind" fn panics(l: L) -> c_int {
    let api = api();
    let (kept, dropped) = crate::memory::hook::take_panics();
    (api.createtable)(l, kept.len() as c_int, 0);
    for (place, line) in kept.iter().enumerate() {
        push_str(l, line);
        (api.rawseti)(l, -2, place as c_int + 1);
    }
    (api.pushnumber)(l, dropped as f64);
    2
}

/// engine.GetActionCount()
///
/// Counts the Lua actions the engine holds, across every actor.
///
/// @return number count How many actions of ours the engine holds.
unsafe extern "C-unwind" fn live(l: L) -> c_int {
    (api().pushnumber)(l, binding().live.borrow().len() as f64);
    1
}

/// engine.Command(bot, text)
///
/// Sends an actor a command string through the engine's own OnCommandString, as the console's
/// `nb_command` does, down its actions.
///
/// @param bot Entity A NextBot or a bot player made by `player.CreateNextBot2`.
/// @param text string The command.
/// @return nil
pub(crate) unsafe extern "C-unwind" fn command(l: L) -> c_int {
    let api = api();
    (api.settop)(l, 2);
    (api.checktype)(l, 2, foundation::lua::TSTRING);
    behavior_of(l, 1);
    send_command(l, 1, (api.tolstring)(l, 2, null_mut()));
    0
}

/// Through the INextBot's own OnCommandString, down its actions.
unsafe fn send_command(l: L, bot: c_int, command: *const c_char) {
    let b = binding();
    let (entity, _) = entity_at(l, bot);
    let offset = if *(entity as *const usize) == b.bot_vtable {
        INEXTBOT_OFFSET
    } else {
        PLAYER_INEXTBOT_OFFSET
    };
    let nextbot = entity + offset;
    let table = *(nextbot as *const *const usize);
    let send: unsafe extern "C" fn(usize, *const c_char) =
        std::mem::transmute(*table.add(RESPONDER_COMMAND_STRING));
    send(nextbot, command);
}

/// engine.ProbeResponder(bot, event)
///
/// Sends an actor an event through its own INextBot responder slot, as NextBotManager's fan-out would,
/// since GMod's server never calls the manager's for these. The event has no source, weapon or keys,
/// and the sound's position is the origin. Its components, intention, Behavior and every action hear
/// it. It is for checking live that each event reaches its Action slot, and is present only in a
/// binary built with its `probe` feature, never in a shipped build.
///
/// @param bot Entity A NextBot or a bot player made by `player.CreateNextBot2`.
/// @param event string "OnSound" or "OnWeaponFired".
/// @return nil
#[cfg(feature = "probe")]
pub(crate) unsafe extern "C-unwind" fn probe_responder(l: L) -> c_int {
    use nextbot2_api::memory::action_layout::RESPONDER_TO_ACTION;
    let b = binding();
    let (entity, _) = entity_at(l, 1);
    let offset = if *(entity as *const usize) == b.bot_vtable {
        INEXTBOT_OFFSET
    } else {
        PLAYER_INEXTBOT_OFFSET
    };
    let nextbot = entity + offset;
    let table = *(nextbot as *const *const usize);
    match string_at(l, 2) {
        Some(b"OnSound") => {
            let send: unsafe extern "C" fn(usize, usize, *const [f32; 3], usize) =
                std::mem::transmute(*table.add(ON_SOUND - RESPONDER_TO_ACTION));
            send(nextbot, 0, &[0.0; 3], 0);
        }
        Some(b"OnWeaponFired") => {
            let send: unsafe extern "C" fn(usize, usize, usize) =
                std::mem::transmute(*table.add(ON_WEAPON_FIRED - RESPONDER_TO_ACTION));
            send(nextbot, 0, 0);
        }
        _ => {
            foundation::lua::raise_where(l, "ProbeResponder sends OnSound or OnWeaponFired".into())
        }
    }
    0
}

unsafe fn name_at(l: L, index: c_int) -> CString {
    let text = string_at(l, index).unwrap_or_default();
    match CString::new(text) {
        Ok(name) => name,
        Err(_) => foundation::lua::raise_where(l, "a name with a zero byte in it".into()),
    }
}

/// engine.Event(bot, name, ...)
///
/// Sends an actor an event as the engine sends its own: each running action with a hook named `name`
/// is called with these arguments, and the Try result it gives is applied at the actor's next update.
/// An event sent to a bot player as it is removed reaches no one, since its trees are going.
///
/// @param bot Entity A NextBot or a bot player made by `player.CreateNextBot2`.
/// @param name string The event's name, which is the hook's.
/// @param ... any The arguments the hook is called with after `me`.
/// @return nil
pub(crate) unsafe extern "C-unwind" fn event(l: L) -> c_int {
    let api = api();
    (api.checktype)(l, 2, foundation::lua::TSTRING);
    if binding().releasing.get() == Some(entity_at(l, 1).0) {
        return 0;
    }
    behavior_of(l, 1);
    let call = EventCall {
        name: name_at(l, 2),
        first: 3,
        last: (api.gettop)(l),
    };
    let outer = binding().event.replace(Some(call));
    send_command(l, 1, EVENT_MARK.as_ptr());
    binding().event.replace(outer);
    0
}

/// Asks name of `action`, what it contains first, then what it buries: leaves the first
/// answer on the stack's top and says so. nil and ANSWER_UNDEFINED are no answer.
unsafe fn ask(l: L, action: *mut Action, name: &CStr, first: c_int, last: c_int) -> bool {
    let api = api();
    let mut at = action;
    while !at.is_null() {
        if ask(l, child_of(at), name, first, last) {
            return true;
        }
        if ours(at) && !tail(at.cast()).ended {
            let top = (api.gettop)(l);
            let hooked = hook(l, at.cast(), name, |l| {
                for place in first..=last {
                    (api.pushvalue)(l, place);
                }
                last - first + 1
            });
            if hooked {
                let kind = (api.type_of)(l, -1);
                let undefined = kind == foundation::lua::TNUMBER
                    && (api.tonumber)(l, -1) as i32 == ANSWER_UNDEFINED;
                if kind != foundation::lua::TNIL && !undefined {
                    return true;
                }
            }
            (api.settop)(l, top);
        }
        at = buried_of(at);
    }
    false
}

/// Runs each action's OnEnd, what it contains first, and marks it as ended.
unsafe fn end_actions(l: L, action: *mut Action) {
    let mut at = action;
    while !at.is_null() {
        end_actions(l, child_of(at));
        if ours(at) && !tail(at.cast()).ended {
            if started_of(at) {
                if native(at) {
                    // its act's OnEnd, through its own slot (act_bind::on_end)
                    let end: unsafe extern "C" fn(*mut Action, *mut c_void, *mut Action) =
                        std::mem::transmute(*(*at).vtable.add(ON_END));
                    end(
                        at,
                        *field::<*mut c_void>(at, binding().action.actor),
                        null_mut(),
                    );
                } else {
                    let top = (api().gettop)(l);
                    hook(l, at.cast(), c"OnEnd", |_| 0);
                    (api().settop)(l, top);
                }
            }
            tail(at.cast()).ended = true;
        }
        at = buried_of(at);
    }
}

/// engine.End(bot)
///
/// Runs the `OnEnd` of an actor's actions now, while the actor is whole. The engine would run them from
/// the actor's destructor, where an OnEnd could no longer use it. A root that `engine.SetupNextBot2`
/// put there is not ended, only what it holds, so it goes on calling the actor's BehaveUpdate and holds
/// what is inserted next.
///
/// @param bot Entity A NextBot or a bot player made by `player.CreateNextBot2`.
/// @return nil
pub(crate) unsafe extern "C-unwind" fn end(l: L) -> c_int {
    let root = root_of(behavior_of(l, 1).0);
    if !root.is_null() && (*root).vtable == binding().root_primary.as_ptr() {
        end_actions(l, child_of(root));
    } else {
        end_actions(l, root);
    }
    0
}

// A bot player's buttons --------------------------------------------------------------

/// The INextBotPlayerInput of the bot player at 1: a NextBot player whose subobject at
/// `player_input::OFFSET` has the vtable read at bind; else a Lua error saying which is not so.
unsafe fn player_input_at(l: L) -> *mut u8 {
    let b = binding();
    let vtable = match &b.player_input {
        Ok(vtable) => *vtable,
        Err(why) => {
            foundation::lua::raise_where(l, format!("a bot player's buttons are not bound: {why}"))
        }
    };
    let (entity, entindex) = entity_at(l, 1);
    if entity == 0 || *(entity as *const usize) != b.player_vtable {
        foundation::lua::raise_where(l, format!("entity {entindex} is not a NextBot player"));
    }
    let input = (entity + crate::nb_player::input::OFFSET) as *mut u8;
    if *(input as *const usize) != vtable {
        foundation::lua::raise_where(
            l,
            format!("player {entindex}'s INextBotPlayerInput is not the binary's"),
        );
    }
    input
}

/// The input's slot `slot`, through its own vtable.
unsafe fn input_slot(input: *mut u8, slot: usize) -> usize {
    *(*(input as *const *const usize)).add(slot)
}

/// Pushes the buttons the input holds pressed, its word at `player_input::BUTTONS`.
unsafe fn push_buttons(l: L, input: *mut u8) -> c_int {
    let word = *(input.add(crate::nb_player::input::BUTTONS) as *const u32);
    (api().pushnumber)(l, word as f64);
    1
}

/// Presses the input's button whose press is `slot`, held `seconds` (argument 2; -1, the SDK's
/// default, when none: one tick), and pushes the buttons it holds after.
unsafe fn press_button(l: L, slot: usize) -> c_int {
    let api = api();
    let seconds = if (api.type_of)(l, 2) == foundation::lua::TNIL {
        -1.0
    } else {
        (api.tonumber)(l, 2) as f32
    };
    let input = player_input_at(l);
    let press: unsafe extern "C" fn(*mut u8, f32) = std::mem::transmute(input_slot(input, slot));
    press(input, seconds);
    push_buttons(l, input)
}

/// Releases the input's button whose release is `slot`: its bit cleared, its timer stopped;
/// pushes the buttons it holds after.
unsafe fn release_button(l: L, slot: usize) -> c_int {
    let input = player_input_at(l);
    let release: unsafe extern "C" fn(*mut u8) = std::mem::transmute(input_slot(input, slot));
    release(input);
    push_buttons(l, input)
}

/// engine.Press<X>Button(ply[, seconds])
///
/// Presses one of a bot player's buttons through its own INextBotPlayerInput, held for `seconds`.
/// While the button is held, the bot's PhysicsSimulate presses its bit into the command it runs.
/// There is one for each of the buttons `Fire`, `AltFire`, `Melee`, `Use`, `Reload`, `Forward`,
/// `Backward`, `Left`, `Right`, `Jump`, `Crouch` and `Walk`.
///
/// @param ply Player A NextBot player, as `engine.IsNextBotPlayer` counts them: one `player.CreateNextBot2` made or one GMod's `player.CreateNextBot` made. Any other is refused with a Lua error.
/// @param seconds number How long it is held; -1, the SDK's default, where none is given, which holds it until its next command.
/// @return number buttons The buttons it holds pressed after, as `IN_*` bits.
unsafe extern "C-unwind" fn press_bound<const I: usize>(l: L) -> c_int {
    press_button(l, crate::nb_player::input::BOUND_BUTTONS[I].press)
}

/// engine.Release<X>Button(ply)
///
/// Releases one of a bot player's buttons through its own INextBotPlayerInput: its bit is cleared
/// and its timer stopped. There is one for each button that `engine.Press<X>Button` presses.
///
/// @param ply Player A NextBot player, as `engine.IsNextBotPlayer` counts them: one `player.CreateNextBot2` made or one GMod's `player.CreateNextBot` made. Any other is refused with a Lua error.
/// @return number buttons The buttons it holds pressed after, as `IN_*` bits.
unsafe extern "C-unwind" fn release_bound<const I: usize>(l: L) -> c_int {
    release_button(l, crate::nb_player::input::BOUND_BUTTONS[I].release)
}

/// `[(press, release), ...]` for each index into `BOUND_BUTTONS`: a Lua function can carry no
/// slot of its own, so each is its own instance of `press_bound`/`release_bound`.
macro_rules! button_functions {
    ($($i:literal),* $(,)?) => {
        [$((press_bound::<$i> as CFunction, release_bound::<$i> as CFunction)),*]
    };
}

/// Each bound button's press and release, by its place in `BOUND_BUTTONS`. The array's length is
/// the list's, so a button added there does not compile until its index is added here.
const BUTTON_FUNCTIONS: [(CFunction, CFunction); crate::nb_player::input::BOUND_BUTTONS.len()] =
    button_functions![0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];

/// engine.SetButtonScale(ply, forward, right)
///
/// Sets how far a bot player's move buttons push it, for the next 0.01 seconds. A mover sets it
/// every tick.
///
/// @param ply Player A NextBot player, as `engine.IsNextBotPlayer` counts them: one `player.CreateNextBot2` made or one GMod's `player.CreateNextBot` made. Any other is refused with a Lua error.
/// @param forward number How far forward, from -1 to 1.
/// @param right number How far to the right, from -1 to 1.
/// @return nil
pub(crate) unsafe extern "C-unwind" fn set_button_scale(l: L) -> c_int {
    let api = api();
    let forward = (api.checknumber)(l, 2) as f32;
    let right = (api.checknumber)(l, 3) as f32;
    let input = player_input_at(l);
    let scale: unsafe extern "C" fn(*mut u8, f32, f32) =
        std::mem::transmute(input_slot(input, crate::nb_player::input::SET_BUTTON_SCALE));
    scale(input, forward, right);
    0
}

/// engine.Query(bot, name, ...)
///
/// Asks an actor's actions a query, from the innermost action out, and gives the first answer. An
/// action answering nil, or no opinion, gives none.
///
/// @param bot Entity A NextBot or a bot player made by `player.CreateNextBot2`.
/// @param name string The query's name, which is the hook's.
/// @param ... any The arguments the hook is called with after `me`.
/// @return any answer The first answer, or nothing where no action gave one.
pub(crate) unsafe extern "C-unwind" fn query(l: L) -> c_int {
    let api = api();
    (api.checktype)(l, 2, foundation::lua::TSTRING);
    let last = (api.gettop)(l);
    let root = root_of(behavior_of(l, 1).0);
    let name = name_at(l, 2);
    if ask(l, root, &name, 3, last) {
        return 1;
    }
    0
}

/// engine.SetManualUpdate(bot)
///
/// Takes a bot player's main tree off the engine's turn from now on, so that it runs only when
/// `engine.Update` says. Its legs stay on the engine's turn.
///
/// @param bot Player A bot player made by `player.CreateNextBot2`; any other is refused with a Lua error.
/// @return nil
pub(crate) unsafe extern "C-unwind" fn pace(l: L) -> c_int {
    let intention = soldier_at(l, 1);
    with_soldier(intention, |soldier| soldier.paced = true);
    0
}

/// engine.Update(bot, interval)
///
/// Runs a bot player's main tree now, as the engine's own update would. It is for a bot player whose tree
/// `engine.SetManualUpdate` took off the engine's turn.
///
/// @param bot Player A bot player made by `player.CreateNextBot2`; any other is refused with a Lua error.
/// @param interval number The seconds since its tree last ran.
/// @return nil
pub(crate) unsafe extern "C-unwind" fn update_now(l: L) -> c_int {
    let interval = (api().tonumber)(l, 2) as f32;
    let intention = soldier_at(l, 1);
    let Some(shadow) = with_soldier(intention, |soldier| soldier.shadow) else {
        return 0;
    };
    *(shadow.cast::<u8>().add(COMPONENT_INTERVAL).cast::<f32>()) = interval;
    let run: unsafe extern "C" fn(*mut u64) = std::mem::transmute(binding().intention_update);
    run(shadow);
    0
}

/// engine.InsertGroup(bot, action[, me])
///
/// Gives an actor its legs, a second tree beside its main one, from its next update, as L4D2's
/// survivors have theirs. The engine starts it and runs it on the actor's turn after its main tree,
/// and its actions hear the engine's events after the main tree's. A CLuaNextBot's intention is
/// taken over by `main_nextbot` for it. An actor that already has its legs is refused.
///
/// @param bot Entity A NextBot or a bot player made by `player.CreateNextBot2`.
/// @param action table The legs' root action, a table of hooks, or a native kind's config.
/// @param me any What its hooks are given first; the actor where none is given.
/// @return nil
pub(crate) unsafe extern "C-unwind" fn insert_group(l: L) -> c_int {
    let api = api();
    (api.settop)(l, 3);
    (api.checktype)(l, 2, TTABLE);
    let me = if (api.type_of)(l, 3) == foundation::lua::TNIL {
        1
    } else {
        3
    };
    let (entity, _) = entity_at(l, 1);
    if entity != 0 && *(entity as *const usize) == binding().bot_vtable {
        behavior_of(l, 1);
        let intention = intention_of(entity + INEXTBOT_OFFSET);
        if binding().npc_legs.borrow().contains_key(&intention) {
            foundation::lua::raise_where(l, "the bot already runs its legs".into());
        }
        let tree = new_tree(entity + INEXTBOT_OFFSET);
        let action = new_action(l, 2, me).cast::<Action>();
        *(tree.behavior.cast::<u8>().add(BEHAVIOR_ACTION) as *mut *mut Action) = action;
        let b = binding();
        if !b.npc_swap().install(intention) {
            release_tree(tree);
            foundation::lua::raise_where(
                l,
                "the bot's intention is not GMod's own: something else hooks it".into(),
            );
        }
        b.npc_legs.borrow_mut().insert(intention, Legs { tree });
        return 0;
    }
    let intention = soldier_at(l, 1);
    if with_soldier(intention, |soldier| soldier.group.is_some()) == Some(true) {
        foundation::lua::raise_where(l, "the soldier already runs a group's tree".into());
    }
    let tree = new_tree(entity + PLAYER_INEXTBOT_OFFSET);
    let action = new_action(l, 2, me).cast::<Action>();
    *(tree.behavior.cast::<u8>().add(BEHAVIOR_ACTION) as *mut *mut Action) = action;
    with_soldier(intention, |soldier| soldier.group = Some(tree));
    0
}

/// engine.EndGroup(bot)
///
/// Ends an actor's legs while the actor is whole and lets them go, so that `engine.InsertGroup` may give
/// it others, as a soldier's next life does. A CLuaNextBot's intention is GMod's own again. An actor
/// without legs is left as it is. It is never called from inside the legs' own hooks, which run on
/// the tree it deletes.
///
/// @param bot Entity A NextBot or a bot player.
/// @return nil
pub(crate) unsafe extern "C-unwind" fn end_group(l: L) -> c_int {
    let (entity, _) = entity_at(l, 1);
    if entity == 0 {
        return 0;
    }
    let vtable = *(entity as *const usize);
    if vtable == binding().bot_vtable {
        let intention = intention_of(entity + INEXTBOT_OFFSET);
        if intention != 0 {
            main_nextbot::detach(intention);
        }
    } else if vtable == binding().player_vtable {
        let intention = intention_of(entity + PLAYER_INEXTBOT_OFFSET);
        // taken out first: its actions' OnEnd may ask of the soldier
        if let Some(tree) = with_soldier(intention, |s| s.group.take()).flatten() {
            release_tree(tree);
        }
    }
    0
}

/// engine.GroupPush(bot)
///
/// Says which way a bot player's group pushes it apart from its teammates, as a vector across the
/// ground from 0 to 1 long. A bot player without legs is pushed nowhere.
///
/// @param bot Entity A bot player made by `player.CreateNextBot2`; for any other the push is 0, 0.
/// @return number x The push along x.
/// @return number y The push along y.
pub(crate) unsafe extern "C-unwind" fn group_push(l: L) -> c_int {
    let api = api();
    let (entity, _) = entity_at(l, 1);
    let mut push = [0.0, 0.0];
    if entity != 0 && *(entity as *const usize) == binding().player_vtable {
        let intention = intention_of(entity + PLAYER_INEXTBOT_OFFSET);
        if let Some(pushed) = with_soldier(intention, |soldier| soldier.push) {
            push = pushed;
        }
    }
    (api.pushnumber)(l, push[0] as f64);
    (api.pushnumber)(l, push[1] as f64);
    2
}

/// engine.GroupSpacing()
///
/// Gives the distance within which a teammate pushes a bot player away.
///
/// @return number spacing The distance, in units.
unsafe extern "C-unwind" fn group_spacing(l: L) -> c_int {
    (api().pushnumber)(l, group::SPACING as f64);
    1
}

/// The point `{ x, y, z }` at `index` (an absolute index).
unsafe fn point_at(l: L, index: c_int) -> [f32; 3] {
    [
        number_field(l, index, c"x"),
        number_field(l, index, c"y"),
        number_field(l, index, c"z"),
    ]
}

/// engine.Separation(me, others, tie)
///
/// Works out the push `engine.GroupPush` gives, for a point among others, for whoever has no tree of
/// the engine's to run it. The nearer a point stands, the harder it pushes.
///
/// @param me table The point pushed, `{ x, y, z }`.
/// @param others table The points that push it, a list of `{ x, y, z }`.
/// @param tie number A whole number that tells apart points standing exactly together, which no direction separates otherwise.
/// @return number x The push along x.
/// @return number y The push along y.
unsafe extern "C-unwind" fn separation(l: L) -> c_int {
    let api = api();
    (api.settop)(l, 3);
    (api.checktype)(l, 1, TTABLE);
    (api.checktype)(l, 2, TTABLE);
    let me = point_at(l, 1);
    let tie = (api.checknumber)(l, 3) as u32;
    let others: Vec<[f32; 3]> = (1..=(api.objlen)(l, 2) as c_int)
        .map(|i| {
            (api.rawgeti)(l, 2, i);
            let point = point_at(l, 4);
            (api.settop)(l, 3);
            point
        })
        .collect();
    let push = group::separation(me, &others, tie);
    (api.pushnumber)(l, push[0] as f64);
    (api.pushnumber)(l, push[1] as f64);
    2
}

/// engine.GroupStack(bot)
///
/// Lists the actions of an actor's legs, as `engine.Stack` lists those of its main tree. An actor without
/// legs has none, so the debug layer may ask it of any actor it shows.
///
/// @param bot Entity A NextBot or a bot player.
/// @return table frames The frames, outermost first; an empty list for an actor without legs.
pub(crate) unsafe extern "C-unwind" fn group_stack(l: L) -> c_int {
    let api = api();
    (api.settop)(l, 1);
    let (entity, _) = entity_at(l, 1);
    (api.createtable)(l, 0, 0);
    // its Behavior's address, copied out: pushing frames calls into Lua
    let behavior = if entity == 0 {
        None
    } else if *(entity as *const usize) == binding().player_vtable {
        let intention = intention_of(entity + PLAYER_INEXTBOT_OFFSET);
        with_soldier(intention, |s| s.group.as_ref().map(|tree| tree.behavior)).flatten()
    } else if *(entity as *const usize) == binding().bot_vtable {
        let intention = intention_of(entity + INEXTBOT_OFFSET);
        binding()
            .npc_legs
            .borrow()
            .get(&intention)
            .map(|legs| legs.tree.behavior)
    } else {
        None
    };
    let Some(behavior) = behavior else {
        return 1;
    };
    let frames = (api.gettop)(l);
    let mut count = 0;
    push_frames(l, root_of(behavior.cast()), 1.0, frames, &mut count);
    1
}

/// engine.IsNextBotPlayer(ply)
///
/// Says whether the entity is a NextBot player: one GMod's `player.CreateNextBot` made or one
/// `player.CreateNextBot2` made, and no engine bot player (the `bot` command), human, other entity or
/// `NULL`. It is read from the entity's class, the same check
/// `player.CreateNextBot2` makes of the player it is given. Nothing in GMod's Lua tells such a
/// player from an engine bot player (`.workbench/experiments/gmod-nextbot-players`). A value that is
/// no entity is refused.
///
/// @param ply Entity The entity to ask about.
/// @return boolean nextbot True where it is a NextBot player.
unsafe extern "C-unwind" fn is_next_bot_player(l: L) -> c_int {
    let api = api();
    (api.settop)(l, 1);
    if (api.type_of)(l, 1) != foundation::lua::TUSERDATA {
        foundation::lua::raise_where(l, "engine.IsNextBotPlayer takes an entity".into());
    }
    let (entity, _) = entity_at(l, 1);
    let vtable = if entity == 0 {
        0
    } else {
        *(entity as *const usize)
    };
    (api.pushboolean)(
        l,
        c_int::from(crate::nb_player::kind::is_next_bot_player(
            vtable,
            binding().player_vtable,
        )),
    );
    1
}

/// The intention of the soldier the player at `index` is (what `with_soldier` takes), or a
/// Lua error.
unsafe fn soldier_at(l: L, index: c_int) -> usize {
    let (entity, entindex) = entity_at(l, index);
    let intention = if entity != 0 && *(entity as *const usize) == binding().player_vtable {
        intention_of(entity + PLAYER_INEXTBOT_OFFSET)
    } else {
        0
    };
    if !binding().soldiers.borrow().contains_key(&intention) {
        foundation::lua::raise_where(l, format!("entity {entindex} is no NextSoldier"));
    }
    intention
}

unsafe fn number_field(l: L, table: c_int, name: &CStr) -> f32 {
    let api = api();
    (api.getfield)(l, table, name.as_ptr());
    if (api.type_of)(l, -1) != foundation::lua::TNUMBER {
        foundation::lua::raise_where(l, format!("Look needs {} a number", name.to_string_lossy()));
    }
    let value = (api.tonumber)(l, -1) as f32;
    (api.settop)(l, -2);
    value
}

unsafe fn text_field(l: L, table: c_int, name: &CStr) -> String {
    let api = api();
    (api.getfield)(l, table, name.as_ptr());
    let Some(text) = foundation::lua::string_at(l, -1) else {
        foundation::lua::raise_where(l, format!("Look needs {} a string", name.to_string_lossy()));
    };
    let text = String::from_utf8_lossy(text).into_owned();
    (api.settop)(l, -2);
    text
}

/// One of a config's sources, the table on the stack's top. Anything else is refused,
/// so what the model holds is valid.
unsafe fn read_source(l: L) -> Source {
    let table = (api().gettop)(l);
    let priority = text_field(l, table, c"priority");
    let Some(priority) = Priority::parse(&priority) else {
        foundation::lua::raise_where(l, format!("Look has no priority {priority}"));
    };
    let kind = text_field(l, table, c"kind");
    let kind = match kind.as_str() {
        "BodyFacing" => SourceKind::BodyFacing,
        "Friend" => SourceKind::Friend {
            range: number_field(l, table, c"range"),
            every: number_field(l, table, c"every"),
        },
        "Asked" => SourceKind::Asked,
        other => foundation::lua::raise_where(l, format!("Look has no source kind {other}")),
    };
    Source {
        reason: text_field(l, table, c"reason"),
        priority,
        seconds: number_field(l, table, c"seconds"),
        kind,
    }
}

/// engine.SetupLook(bot, config)
///
/// Hands a bot player's head to the binary from now on. Lua configures it here, once, and is asked
/// nothing after.
///
/// @param bot Player A bot player made by `player.CreateNextBot2`; any other is refused with a Lua error.
/// @param config table The head's config: `settle`, `steady_rate`, `turn_rate` and `interval` (numbers), and `sources`, a list of `{ kind, priority, reason, seconds }`, where `kind` is "BodyFacing", "Friend" (which also takes `range` and `every`) or "Asked". A field missing or of another type is refused with a Lua error.
/// @return nil
unsafe extern "C-unwind" fn look_config(l: L) -> c_int {
    let api = api();
    (api.settop)(l, 2);
    (api.checktype)(l, 2, TTABLE);
    let tuning = Tuning {
        settle: number_field(l, 2, c"settle"),
        steady_rate: number_field(l, 2, c"steady_rate"),
        turn_rate: number_field(l, 2, c"turn_rate"),
    };
    let interval = number_field(l, 2, c"interval");
    (api.getfield)(l, 2, c"sources".as_ptr());
    (api.checktype)(l, 3, TTABLE);
    let mut sources = Vec::new();
    loop {
        (api.rawgeti)(l, 3, sources.len() as c_int + 1);
        if (api.type_of)(l, -1) != TTABLE {
            break;
        }
        sources.push(read_source(l));
        (api.settop)(l, 3);
    }
    let intention = soldier_at(l, 1);
    with_soldier(intention, |soldier| {
        let mut look = Look::new(sources, tuning);
        // its first look round phased by its address, one of eight shares of its interval
        look.phase_friend(((soldier.entity >> 4) % 8) as f32 / 8.0);
        soldier.head = Some(Head {
            look,
            now: 0.0,
            interval,
        })
    });
    0
}

/// `f` on the head of the soldier at `index` (which must not call into Lua or the engine),
/// or a Lua error, raised once nothing is held.
unsafe fn with_head<R>(l: L, index: c_int, f: impl FnOnce(&mut Head) -> R) -> R {
    let intention = soldier_at(l, index);
    match with_soldier(intention, |soldier| soldier.head.as_mut().map(f)).flatten() {
        Some(value) => value,
        None => foundation::lua::raise_where(l, "this soldier's head has no config".into()),
    }
}

/// engine.LookWatch(bot, on)
///
/// Says whether a bot player's head keeps a log, which the debug layer's `LOOK_AT` draws.
///
/// @param bot Player A bot player whose head `engine.SetupLook` configured.
/// @param on boolean True to keep the log.
/// @return nil
unsafe extern "C-unwind" fn look_watch(l: L) -> c_int {
    let on = (api().toboolean)(l, 2) != 0;
    with_head(l, 1, |head| head.look.watch(on));
    0
}

/// engine.LookClock(bot)
///
/// Gives the time of a bot player's head, as far as its ticks have taken it.
///
/// @param bot Player A bot player whose head `engine.SetupLook` configured.
/// @return number now The head's time, in seconds.
unsafe extern "C-unwind" fn look_clock(l: L) -> c_int {
    let now = with_head(l, 1, |head| head.now);
    (api().pushnumber)(l, now as f64);
    1
}

/// engine.LookLines(bot, name, now)
///
/// Gives the lines the debug layer's `LOOK_AT` draws for a bot player's head.
///
/// @param bot Player A bot player whose head `engine.SetupLook` configured.
/// @param name string The bot player's name, as the lines show it.
/// @param now number The game's time, which the lines are written in.
/// @return table lines The lines, in order.
unsafe extern "C-unwind" fn look_lines(l: L) -> c_int {
    let api = api();
    let name = foundation::lua::string_at(l, 2)
        .map(|text| String::from_utf8_lossy(text).into_owned())
        .unwrap_or_default();
    let game_now = (api.tonumber)(l, 3) as f32;
    let lines = with_head(l, 1, |head| head.look.lines(&name, game_now - head.now));
    (api.createtable)(l, lines.len() as c_int, 0);
    for (place, line) in lines.iter().enumerate() {
        foundation::lua::push_str(l, line);
        (api.rawseti)(l, -2, place as c_int + 1);
    }
    1
}

const FUNCTIONS: &[(&CStr, CFunction)] = &[
    (c"SetManualUpdate", pace),
    (c"Update", update_now),
    (c"InsertGroup", insert_group),
    (c"EndGroup", end_group),
    (c"GroupStack", group_stack),
    (c"GroupPush", group_push),
    (c"GroupSpacing", group_spacing),
    (c"Separation", separation),
    (c"SetupLook", look_config),
    (c"LookWatch", look_watch),
    (c"LookClock", look_clock),
    (c"LookLines", look_lines),
    (c"Insert", insert),
    (c"SetupNextBot2", adopt),
    (c"IsNextBot2", adopted),
    (c"IsNextBotPlayer", is_next_bot_player),
    (c"Command", command),
    (c"Event", event),
    (c"End", end),
    (c"Query", query),
    (c"Stack", stack),
    (c"ShouldHurry", query_hurry),
    (c"GetActionCount", live),
    (c"DrainPanicPool", panics),
    (c"SetDefaultHooks", defaults),
    (c"SetActionObserver", observe_with),
    (
        c"OverrideComponent",
        crate::nb_player::override_bind::override_component,
    ),
    (
        c"RestoreComponent",
        crate::nb_player::override_bind::restore_component,
    ),
    (c"SetupVision", crate::engine::nextbot_bind::vision),
    (c"SetupBody", crate::engine::nextbot_bind::body),
    (c"SetupFlight", crate::engine::nextbot_bind::adopt_flight),
    (c"NodeRoutes", crate::engine::flight_bind::node_routes),
    (c"SetFactions", crate::engine::nextbot_bind::set_factions),
    (
        c"SetCullByPVS",
        crate::engine::nextbot_bind::set_cull_by_pvs,
    ),
    (c"AddVisibleBody", crate::engine::nextbot_bind::sight_keep),
    (
        c"RemoveVisibleBody",
        crate::engine::nextbot_bind::sight_leave,
    ),
    (c"TraceLine", crate::engine::nextbot_bind::trace_line),
    (c"InPVS", crate::engine::nextbot_bind::in_pvs),
    (
        c"OverriddenComponents",
        crate::nb_player::override_bind::overridden_components,
    ),
    (
        c"DispatchVInputs",
        crate::nb_player::vinputs_bind::dispatch_vinputs,
    ),
    (
        c"StopDispatchingVInputs",
        crate::nb_player::vinputs_bind::stop_dispatching_vinputs,
    ),
    (c"SetBodyMeasures", crate::nb_player::vinputs_bind::body),
    (
        c"VInputsReport",
        crate::nb_player::vinputs_bind::vinputs_report,
    ),
    (c"PathOutcome", crate::nb_player::vinputs_bind::path_outcome),
    (c"VInputCmd", crate::nb_player::vinputs_bind::vinput_cmd),
    (
        c"LettingGoOfLadder",
        crate::nb_player::vinputs_bind::letting_go_of_ladder,
    ),
    (c"SetButtonScale", set_button_scale),
    #[cfg(feature = "probe")]
    (c"ProbeResponder", probe_responder),
    #[cfg(feature = "probe")]
    (c"ProbeQuery", crate::engine::actor_bind::probe_query),
    #[cfg(feature = "probe")]
    (
        c"ProbeComponent",
        crate::engine::components_bind::probe_component,
    ),
    #[cfg(feature = "probe")]
    (
        c"ProbeComponentTally",
        crate::engine::components_bind::probe_component_tally,
    ),
    #[cfg(feature = "probe")]
    (
        c"ProbeComponentsRelease",
        crate::engine::components_bind::probe_components_release,
    ),
];

// The interface ------------------------------------------------------------------------
//
// What `nextbot2_api::engine::interface::Engine` hands a binary adding kinds: each function the
// engine's own helper, over the C ABI. A binary's hook calls them while the engine is bound;
// `register_kind` and `close` are also safe to call when it is not.

/// `Engine::register_kind`.
unsafe extern "C-unwind" fn interface_register_kind(kind: *const Kind) -> c_int {
    guard(
        "register_kind",
        || kinds::register_raw(binding_open().map(|b| &b.natives), kind),
        || UNBOUND,
    )
}

/// `Engine::keep_panic`.
unsafe extern "C-unwind" fn interface_keep_panic(line: *const u8, len: usize) {
    let line = std::slice::from_raw_parts(line, len);
    crate::memory::hook::keep_line(String::from_utf8_lossy(line).into_owned());
}

/// `Engine::push_config`.
unsafe extern "C-unwind" fn interface_push_config(l: L, this: *mut LuaAction) {
    push_table(l, this.cast());
}

/// `Engine::action_from_top`.
unsafe extern "C-unwind" fn interface_action_from_top(l: L, this: *mut LuaAction) -> *mut Action {
    action_from_top(l, this)
}

/// `Engine::call_with_me`.
unsafe extern "C-unwind" fn interface_call_with_me(l: L, this: *mut LuaAction) -> bool {
    call_with_me(l, this, |_| 0)
}

/// `Engine::call_with_config`.
unsafe extern "C-unwind" fn interface_call_with_config(
    l: L,
    this: *mut LuaAction,
    config: c_int,
) -> bool {
    call_with_config(l, this, config)
}

/// `Engine::intention_answer`.
unsafe extern "C-unwind" fn interface_intention_answer(me: *mut u8, slot: usize) -> i32 {
    intention_answer(me, slot)
}

/// `Engine::intern`.
unsafe extern "C-unwind" fn interface_intern(bytes: *const u8, len: usize) -> *const c_char {
    intern(std::slice::from_raw_parts(bytes, len)).as_ptr()
}

/// `Engine::close`: unbinds now, while every binary's code is loaded; then nothing to do.
unsafe extern "C-unwind" fn interface_close() {
    if (*std::ptr::addr_of!(BINDING)).is_none() {
        return;
    }
    guard("close", || unbind(), || ());
    // SAFETY: Lua's one thread; nothing of the binding is borrowed once unbind has returned
    *std::ptr::addr_of_mut!(BINDING) = None;
}

/// The interface over the open binding, put in the registry under `KEY` and adopted by this
/// binary's own lifting, so its kinds reach the engine as another binary's do.
unsafe fn publish_interface(l: L, b: &Binding) {
    let interface = std::ptr::addr_of_mut!(INTERFACE);
    *interface = Some(Engine {
        version: interface::VERSION,
        size: std::mem::size_of::<Engine>() as u32,
        lua: l,
        action: ActionFields {
            query: b.action.query,
            actor: b.action.actor,
            tail: b.action.tail(),
        },
        register_kind: interface_register_kind,
        keep_panic: interface_keep_panic,
        push_config: interface_push_config,
        action_from_top: interface_action_from_top,
        call_with_me: interface_call_with_me,
        call_with_config: interface_call_with_config,
        intention_answer: interface_intention_answer,
        intern: interface_intern,
        close: interface_close,
    });
    let engine: *const Engine = (*interface).as_ref().map_or(std::ptr::null(), |e| e);
    // a userdata holding the pointer: foundation's Lua API has no lua_pushlightuserdata
    let block = (api().newuserdata)(l, std::mem::size_of::<*const Engine>());
    block.cast::<*const Engine>().write(engine);
    (api().setfield)(l, REGISTRY, KEY.as_ptr());
    lift::adopt(engine);
}

// Open and close -------------------------------------------------------------------

/// Where a gamedata file moving Action's fields lies, in GMod's DATA path (action_layout).
const ACTION_GAMEDATA: &CStr = c"nextsoldier/action_layout.json";

/// The gamedata file's text, through GMod's own file.Read; None where there is none.
unsafe fn read_gamedata(l: L, path: &CStr) -> Option<String> {
    let api = api();
    let top = (api.gettop)(l);
    (api.getfield)(l, GLOBALSINDEX, c"file".as_ptr());
    if (api.type_of)(l, -1) != TTABLE {
        (api.settop)(l, top);
        return None;
    }
    (api.getfield)(l, -1, c"Read".as_ptr());
    push_str(l, &path.to_string_lossy());
    push_str(l, "DATA");
    let read = (api.pcall)(l, 2, 1, 0) == 0;
    let text = if read {
        string_at(l, -1).map(|bytes| String::from_utf8_lossy(bytes).into_owned())
    } else {
        None
    };
    (api.settop)(l, top);
    text
}

/// The layout the binding reads Actions by: compiled, or as the gamedata file moves it. A file
/// that does not fit refuses the binding, saying why: an Action read at wrong offsets corrupts
/// the engine's, which is worse than no binding.
unsafe fn action_layout(l: L) -> Result<ActionLayout, String> {
    match read_gamedata(l, ACTION_GAMEDATA) {
        Some(text) => ActionLayout::with_gamedata(&text)
            .map_err(|why| format!("data/{}: {why}", ACTION_GAMEDATA.to_string_lossy())),
        None => Ok(ActionLayout::COMPILED),
    }
}

/// Reads and checks the running binary: the classes, their shapes.
unsafe fn bind(l: L) -> Result<Binding, String> {
    let fields = action_layout(l)?;
    let server = Library::find(module::SERVER)?;
    let image = server.image()?;
    let base = server.base as u64;
    let classes = image.classes(&[
        ACTION_CLASS,
        ROOT_CLASS,
        BOT_CLASS,
        INTENTION_CLASS,
        ENTITY_LIST_CLASS,
        PLAYER_CLASS,
        BASE_INTENTION_CLASS,
        BEHAVIOR_CLASS,
        WORLD_CLASS,
        FUNC_BRUSH_CLASS,
        FUNC_WALL_CLASS,
    ]);
    let tables = |name: &str| -> Result<&Vec<(usize, usize)>, String> {
        classes
            .get(name)
            .ok_or_else(|| format!("{name} is not in server.dll"))
    };
    let vtable = |name: &str, at: usize| -> Result<usize, String> {
        tables(name)?
            .get(at)
            .map(|t| t.0)
            .ok_or_else(|| format!("{name} has no vtable {at}"))
    };
    let action = tables(ACTION_CLASS)?;
    if action.len() != 2 || action[1].1 != 8 {
        return Err("Action<CLuaNextBot> is not an event responder and a query at +8".into());
    }
    let primary = image.slots(action[0].0);
    let query = image.slots(action[1].0);
    if primary.len() != ACTION_SLOTS || query.len() != QUERY_SLOTS {
        return Err(format!(
            "Action<CLuaNextBot> has {} and {} slots",
            primary.len(),
            query.len()
        ));
    }
    let root_rva = vtable(ROOT_CLASS, 0)?;
    let root_slots = image.slots(root_rva);
    let plain = crate::nb_intention::root::destroys_as_action(&image, &primary, &root_slots);
    let folded = crate::nb_intention::root::folded(&image, &primary, &root_slots);
    crate::nb_intention::root::check(&primary, &folded, plain)?;
    let intention = vtable(INTENTION_CLASS, 0)?;
    let reset = image.slots(intention)[INTENTION_RESET];
    if !image.loads_address(reset, RESET_SCAN, root_rva) {
        return Err("CLuaNextBotIntention's Reset no longer builds a CLuaBehaviour".into());
    }
    let first = image.slots(intention)[FIRST_CONTAINED];
    if !image.is_only(first, &[&x86::load_qword(INTENTION_BEHAVIOR)]) {
        return Err("CLuaNextBotIntention no longer holds its Behavior at +0x28".into());
    }
    let bots = tables(BOT_CLASS)?;
    if bots.get(1).map(|t| t.1) != Some(INEXTBOT_OFFSET) {
        return Err("CLuaNextBot no longer holds its INextBot at +0x2240".into());
    }
    let list_table = vtable(ENTITY_LIST_CLASS, 0)?;
    let list = image.pointer_to(list_table).ok_or("no CGlobalEntityList")?;

    let players = tables(PLAYER_CLASS)?;
    if !players.iter().any(|t| t.1 == PLAYER_INEXTBOT_OFFSET) {
        return Err("NextBotPlayer no longer holds its INextBot at +0x32c0".into());
    }
    let base_intention = tables(BASE_INTENTION_CLASS)?;
    let base_slots = image.slots(base_intention[0].0);
    if base_slots.len() != INTENTION_SLOTS
        || !image.is_only(
            base_slots[COMPONENT_GET_BOT],
            &[&x86::load_qword(COMPONENT_BOT)],
        )
    {
        return Err("IIntention is not as it was read".into());
    }
    let intention_tables = tables(INTENTION_CLASS)?;
    if intention_tables.get(1).map(|t| t.1) != Some(INTENTION_QUERY) {
        return Err("CLuaNextBotIntention no longer holds its query at +0x20".into());
    }
    let behaviors = tables(BEHAVIOR_CLASS)?;
    if behaviors.len() != 2 || behaviors[1].1 != 8 {
        return Err("Behavior<CLuaNextBot> is not an event responder and a query at +8".into());
    }
    let intention_update = base as usize + image.slots(intention)[INTENTION_UPDATE];
    let mut npc_intention: Box<[usize]> = image
        .slots(intention)
        .iter()
        .map(|rva| base as usize + rva)
        .collect();
    if npc_intention.len() != INTENTION_SLOTS {
        return Err(format!(
            "CLuaNextBotIntention has {} slots, not {INTENTION_SLOTS}",
            npc_intention.len()
        ));
    }
    let intention_destructor = Destructors::of(&npc_intention);
    main_nextbot::install(&mut npc_intention);

    let absolute_slots =
        |slots: &[usize]| -> Box<[usize]> { slots.iter().map(|rva| base as usize + rva).collect() };
    let mut primary = absolute_slots(&primary);
    let mut query = absolute_slots(&query);
    let original_destructor = primary[DESTRUCTOR];
    // each native kind's start from the base Action's, our destructor and name in them, and
    // the engine's own queries, not the Lua ones: a native kind's config has no hooks
    let mut native_primary = primary.clone();
    install_destructor!(native_primary, destructor, *mut LuaAction);
    native_primary[GET_NAME] = get_name as *const () as usize;
    let natives = RefCell::new(Kinds::new(native_primary, query.clone()));
    install_destructor!(primary, destructor, *mut LuaAction);
    primary[GET_NAME] = get_name as *const () as usize;
    primary[ON_START] = on_start as *const () as usize;
    primary[UPDATE] = update as *const () as usize;
    primary[ON_END] = on_end as *const () as usize;
    primary[ON_SUSPEND] = on_suspend as *const () as usize;
    primary[ON_RESUME] = on_resume as *const () as usize;
    primary[INITIAL_CONTAINED] = initial_contained as *const () as usize;
    primary[ON_STUCK] = on_stuck as *const () as usize;
    for (slot, hook) in [
        (ON_MOVE_TO_SUCCESS, on_move_to_success as *const () as usize),
        (ON_MOVE_TO_FAILURE, on_move_to_failure as *const () as usize),
        (ON_PICK_UP, on_pick_up as *const () as usize),
        (ON_DROP, on_drop as *const () as usize),
    ] {
        primary[slot] = hook;
    }
    primary[ON_INJURED] = on_injured as *const () as usize;
    primary[ON_COMMAND_STRING] = on_command_string as *const () as usize;
    primary[GET_NAME] = get_name as *const () as usize;
    let mut root_primary = crate::nb_intention::root::compose(
        &absolute_slots(&root_slots),
        &[
            (GET_NAME, get_name as *const () as usize),
            (ON_START, on_start as *const () as usize),
            (UPDATE, update as *const () as usize),
            (ON_END, on_end as *const () as usize),
            (ON_SUSPEND, on_suspend as *const () as usize),
            (ON_RESUME, on_resume as *const () as usize),
            (INITIAL_CONTAINED, initial_contained as *const () as usize),
            (ON_COMMAND_STRING, on_command_string as *const () as usize),
        ],
    );
    install_destructor!(root_primary, destructor, *mut LuaAction);
    query[SHOULD_PICK_UP] = should_pick_up as *const () as usize;
    query[SHOULD_HURRY] = should_hurry as *const () as usize;
    query[SHOULD_RETREAT] = should_retreat as *const () as usize;
    query[SHOULD_ATTACK] = should_attack as *const () as usize;
    query[IS_HINDRANCE] = is_hindrance as *const () as usize;
    let mut player_intention = absolute_slots(&base_slots);
    let base_intention_destructor = Destructors::of(&player_intention);
    main_nextbotplayer::install(&mut player_intention);
    let reach = crate::nb_body::reach::read(&image)?;
    let components =
        crate::memory::actor_layout::read(&image).map(|c| base as usize + c.lua_vision);
    let overridden = crate::nb_player::override_bind::read(&image, base);
    let player_input = crate::nb_player::input::read(&image).map(|rva| base as usize + rva);
    // a path's native cost reads the engine's areas directly where their layout is as read
    let area_layout = crate::memory::area_layout::read(&image);
    let mesh_layout = area_layout
        .clone()
        .and_then(|layout| crate::memory::area_layout::read_mesh(&image, &layout));
    crate::nb_locomotion::path_cost_bind::set_direct(base as usize, area_layout);
    let still_brush = |name: &str| vtable(name, 0).map(|table| base as usize + table);
    let still_brushes = || {
        Ok(crate::engine::world::BrushClasses::new([
            still_brush(WORLD_CLASS)?,
            still_brush(FUNC_BRUSH_CLASS)?,
            still_brush(FUNC_WALL_CLASS)?,
        ]))
    };
    let world = crate::engine::world::open();
    let debug = crate::engine::nextbot_debug_bind::Output::open(&world);
    let clearance =
        crate::nb_locomotion::clearance_bind::State::new(&world, still_brushes(), mesh_layout);
    let path_compute = crate::nb_locomotion::path_compute::read(&image);
    let path_type = path_compute.as_ref().map(|layout| layout.path_type);
    let path_held = path_type
        .map_err(Clone::clone)
        .and_then(|path_type| path_follow::layout_held(&image, path_type).map(|()| path_type));
    // a followed path's ladders are read where GMod's own cost reads a ladder's length
    // (`nb_player::ladder`): a binary reading it elsewhere follows no path
    let ladder_held = || match path_compute.as_ref().map(|layout| layout.ladder_length) {
        Ok(crate::nb_player::ladder::LADDER_LENGTH) => Ok(()),
        Ok(at) => Err(format!(
            "a nav ladder's length is read at {at:#x}, not {:#x}",
            crate::nb_player::ladder::LADDER_LENGTH
        )),
        Err(why) => Err(why.clone()),
    };
    // each refusal says which of the three was not read as the follower needs it
    crate::nb_player::follow_bind::set_update(
        path_held
            .clone()
            .map_err(|why| format!("a path's layout is not read: {why}"))
            .and_then(|path_type| ladder_held().map(|()| path_type))
            .and_then(|path_type| {
                path_follow::read(&image, path_type)
                    .map_err(|why| format!("PathFollower::Update is not read: {why}"))
            }),
    );
    crate::nb_locomotion::path_fit_bind::set_layout(path_held.map(|_| ()));
    crate::nb_locomotion::path_compute_bind::set_layout(base as usize, path_compute);
    Ok(Binding {
        lua: l,
        primary,
        query,
        root_primary,
        natives,
        original_destructor,
        bot_vtable: base as usize + bots[0].0,
        root_vtable: base as usize + root_rva,
        intention_vtable: base as usize + intention,
        components,
        player_input,
        entity_list: base as usize + list,
        next_id: Cell::new(0),
        free_ids: RefCell::new(Vec::new()),
        live: RefCell::new(HashSet::new()),
        reasons: RefCell::new(HashMap::new()),
        observing: Cell::new(false),
        player_vtable: base as usize + players[0].0,
        base_intention_vtable: base as usize + base_intention[0].0,
        base_intention_destructor,
        player_intention,
        intention_update,
        set_eye_angles: base as usize + reach.set_eye_angles,
        calc_abs_velocity: base as usize + reach.calc_abs_velocity,
        alive_is_field: reach.alive_is_field,
        player_vtables: reach
            .player_vtables
            .iter()
            .map(|table| base as usize + table)
            .collect(),
        intention_query_vtable: base as usize + intention_tables[1].0,
        intention_reset: base as usize + reset,
        behavior_vtables: (
            base as usize + behaviors[0].0,
            base as usize + behaviors[1].0,
        ),
        soldiers: RefCell::new(HashMap::new()),
        npc_legs: RefCell::new(HashMap::new()),
        npc_intention,
        intention_destructor,
        adopted: RefCell::new(HashSet::new()),
        roster: RefCell::new(crate::utils::roster::Roster::default()),
        event: RefCell::new(None),
        releasing: Cell::new(None),
        action: fields,
        overridden: RefCell::new(overridden),
        npc_parts: RefCell::new(HashMap::new()),
        factions: std::rc::Rc::new(RefCell::new(
            crate::nb_vision::relations::Factions::default(),
        )),
        cull_by_pvs: Cell::new(true),
        world,
        debug,
        last_area: crate::memory::last_area::read(&image, bots[0].0),
        clearance,
        physics: crate::engine::physics::open(),
        snapshot: RefCell::new(crate::engine::world::Snapshot::empty()),
        sight: RefCell::new(crate::nb_vision::bodies::Roster::new()),
    })
}

/// GMod's entry point: `nextbot2.engine`, or a message saying why it did not bind, leaving
/// the engine as it was; and the interface (`KEY`) for the binaries that add kinds to it.
#[no_mangle]
pub unsafe extern "C-unwind" fn gmod13_open(l: L) -> c_int {
    if foundation::lua::open_or_raise(l).is_none() {
        return 0;
    }
    let api = api();
    let bound = bind(l);
    (api.createtable)(
        l,
        0,
        (FUNCTIONS.len() + 2 * BUTTON_FUNCTIONS.len()) as c_int,
    );
    match bound {
        Ok(binding) => {
            BINDING = Some(binding);
            publish_interface(l, crate::engine::binding());
            (api.createtable)(l, 0, 0);
            (api.setfield)(l, REGISTRY, ACTIONS.as_ptr());
            (api.getfield)(l, GLOBALSINDEX, c"debug".as_ptr());
            (api.getfield)(l, -1, c"traceback".as_ptr());
            (api.setfield)(l, REGISTRY, TRACEBACK.as_ptr());
            (api.settop)(l, -2);
            crate::nb_player::override_bind::open(l);
            crate::nb_player::follow_bind::open(l);
            crate::engine::components_bind::publish(l);
            crate::nb_player::override_bind::publish_refusal(
                l,
                &crate::engine::binding().overridden.borrow(),
            );
            for (name, function) in FUNCTIONS {
                set_function(l, name, *function);
            }
            // Why `engine.DispatchVInputs` takes no `path` in its commands, where it takes none:
            // GMod's `Path:Update`, or on linux64 a path's layout, was not found in the running
            // server as the binary expects it, or its path cost reads a nav ladder's length
            // elsewhere than a climb reads it. It refuses only the path: commands with a `target`
            // are still dispatched. While it is set, no bot player is made.
            if let Some(why) = crate::nb_player::follow_bind::refused() {
                foundation::lua::push_str(l, &why);
                (api.setfield)(l, -2, c"DispatchVInputsPathRefused".as_ptr());
            }
            let bound = crate::nb_player::input::BOUND_BUTTONS
                .iter()
                .zip(BUTTON_FUNCTIONS);
            for (button, (press, release)) in bound {
                set_function(l, &button.press_name(), press);
                set_function(l, &button.release_name(), release);
            }
            #[cfg(feature = "probe")]
            if let Err(why) = crate::debug::probe_bind::register(l, (api.gettop)(l)) {
                push_str(l, &why);
                (api.setfield)(l, -2, c"refused".as_ptr());
            }
            crate::engine::actor_bind::provide(l);
            crate::nb_locomotion::path_compute_bind::provide(l);
            crate::nb_locomotion::clearance_bind::provide(l);
            crate::debug::timers_bind::provide(l);
            (api.getfield)(l, GLOBALSINDEX, c"player".as_ptr());
            set_function(l, c"CreateNextBot2", create_next_bot2);
            (api.settop)(l, -2);
            (api.getfield)(l, GLOBALSINDEX, c"hook".as_ptr());
            (api.getfield)(l, -1, c"Add".as_ptr());
            push_str(l, "EntityRemoved");
            push_str(l, "nextbot2.engine");
            (api.pushcclosure)(l, entity_removed, 0);
            (api.call)(l, 3, 0);
            (api.settop)(l, -2);
        }
        // Why the engine did not bind, where it did not: the server is no build the binary reads
        // (only win64 and linux64 are), or a part of it was not found. Where it is set, the
        // engine's functions are absent.
        Err(why) => {
            push_str(l, &why);
            (api.setfield)(l, -2, c"refused".as_ptr());
        }
    }
    foundation::module::provide(l, Some(c"nextbot2"), c"engine");
    crate::nb_attention::attention_bind::provide(l);
    crate::nb_locomotion::path_cost_bind::provide(l);
    0
}

/// The code the engine's Actions point at is about to unload: every NextSoldier's
/// intention goes back as it was, every adopted bot gets a CLuaBehaviour back through its
/// intention's own Reset, and every Action of ours goes, through the engine's own
/// destructors, each one a tree's top, and every component another binary installed is
/// released with its implementation. Then the components' registration is taken out, and the path
/// pricers other binaries registered are released, while those binaries are loaded.
#[no_mangle]
pub unsafe extern "C-unwind" fn gmod13_close(l: L) -> c_int {
    interface_close();
    if foundation::lua::open().is_ok() {
        crate::engine::components_bind::close(l);
    }
    crate::nb_locomotion::path_pricer_bind::close(l);
    0
}

/// Every swap put back and every action of ours deleted, while their code is loaded.
unsafe fn unbind() {
    let b = binding();
    crate::engine::nextbot_bind::close(b);
    crate::nb_player::override_bind::close(b);
    crate::nb_locomotion::path_compute_bind::close();
    let intentions: Vec<usize> = b.soldiers.borrow().keys().copied().collect();
    for intention in intentions {
        let soldier = b.soldiers.borrow_mut().remove(&intention);
        if let Some(mut soldier) = soldier {
            if let Some(driven) = soldier.vinputs.as_mut() {
                driven.let_go_path();
            }
            release_soldier(soldier);
        }
        b.player_swap().restore(intention);
    }
    // every CLuaNextBot's legs, its intention GMod's again, while the code they point at is here
    let legged: Vec<usize> = b.npc_legs.borrow().keys().copied().collect();
    for intention in legged {
        let behavior = b
            .npc_legs
            .borrow()
            .get(&intention)
            .map(|legs| legs.tree.behavior);
        if let Some(behavior) = behavior {
            mark_ended(root_of(behavior.cast()));
        }
        main_nextbot::detach(intention);
    }
    // an adopted root has no parent for the loop below to find it by; Reset deletes the
    // Behavior through the destructors still loaded and builds its own with the engine's
    // allocator, which is the only one a CLuaBehaviour may come from
    let reset: unsafe extern "C" fn(usize) = std::mem::transmute(b.intention_reset);
    let adopted = std::mem::take(&mut *b.adopted.borrow_mut());
    for entity in adopted {
        if *(entity as *const usize) != b.bot_vtable {
            continue;
        }
        let intention = intention_of(entity + INEXTBOT_OFFSET);
        if intention == 0 || *(intention as *const usize) != b.intention_vtable {
            continue;
        }
        let root = root_of(*((intention + INTENTION_BEHAVIOR) as *const *mut u8));
        if !root.is_null() && (*root).vtable == b.root_primary.as_ptr() {
            mark_ended(root);
            reset(intention);
        }
    }
    // each tree's top, found in one pass: tops share no subtree (a buried action has its
    // cover, so is no top), and deleting one takes its subtree out of `live` with it
    loop {
        let tops: Vec<*mut LuaAction> = binding()
            .live
            .borrow()
            .iter()
            .copied()
            .filter(|&a| {
                let parent = parent_of(a.cast());
                !parent.is_null() && !ours(parent) && covering_of(a.cast()).is_null()
            })
            .collect();
        if tops.is_empty() {
            break;
        }
        for top in tops {
            let live = binding().live.borrow().contains(&top);
            if live {
                destroy_action(top, 1);
            }
        }
    }
    // no action of any kind is left to point at their vtables
    b.natives.borrow_mut().clear();
}

#[cfg(test)]
mod tests {
    use super::{query_result, BUTTON_FUNCTIONS, FUNCTIONS};
    use crate::memory::layout::{ANSWER_NO, ANSWER_UNDEFINED, ANSWER_YES};
    use crate::nb_player::input::BOUND_BUTTONS;
    use std::error::Error;
    use std::ffi::CStr;
    use std::path::Path;
    use std::process::Command;

    /// This file, from the repository's root, as the reference's pages name it.
    const BINDING: &str = "native/src/engine/binding.rs";

    /// The functions the reference reader reads this file to register in this build: `TABLE`'s
    /// rows, or with none those registered one by one (`.workbench/bin/reference_tool.py
    /// --names`), a row under a `#[cfg(...)]` kept where it holds here. The reader is run, not a
    /// copy of its list kept, so there is no file to fall out of date.
    fn read_reference_functions(table: Option<&str>) -> Result<Vec<String>, Box<dyn Error>> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let output = Command::new("python3")
            .arg(root.join(".workbench/bin/reference_tool.py"))
            .arg("--root")
            .arg(&root)
            .args(["--names", BINDING])
            .args(table)
            .output()?;
        if !output.status.success() {
            return Err(format!(
                "reference_tool.py --names {BINDING} failed: {}",
                String::from_utf8_lossy(&output.stderr)
            )
            .into());
        }
        let mut functions = Vec::new();
        for line in String::from_utf8(output.stdout)?.lines() {
            let Some(function) = line.strip_prefix("function ") else {
                continue;
            };
            match function.split_once(" cfg(") {
                None => functions.push(function.to_owned()),
                Some((name, condition)) => {
                    if holds(condition.trim_end_matches(')'))? {
                        functions.push(name.to_owned());
                    }
                }
            }
        }
        Ok(functions)
    }

    /// The functions and fields the reference reader reads `file` (from the repository's root) to
    /// set one by one on a table.
    fn read_reference_names(file: &str) -> Result<Vec<String>, Box<dyn Error>> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let output = Command::new("python3")
            .arg(root.join(".workbench/bin/reference_tool.py"))
            .arg("--root")
            .arg(&root)
            .args(["--names", file])
            .output()?;
        if !output.status.success() {
            return Err(format!(
                "reference_tool.py --names {file} failed: {}",
                String::from_utf8_lossy(&output.stderr)
            )
            .into());
        }
        Ok(String::from_utf8(output.stdout)?
            .lines()
            .filter_map(|line| {
                line.strip_prefix("function ")
                    .or_else(|| line.strip_prefix("field "))
            })
            .map(|name| name.split(' ').next().unwrap_or(name).to_owned())
            .collect())
    }

    /// Whether a row's `#[cfg(...)]` holds in this build: the conditions this file registers
    /// under, each answered by the compiler; another is this test's to learn.
    fn holds(condition: &str) -> Result<bool, String> {
        match condition {
            r#"feature = "probe""# => Ok(cfg!(feature = "probe")),
            other => Err(format!(
                "a row under cfg({other}), which this test cannot judge"
            )),
        }
    }

    fn text(name: &CStr) -> String {
        name.to_string_lossy().into_owned()
    }

    #[test]
    fn test_functions_match_the_reference_reader() -> Result<(), Box<dyn Error>> {
        let registered: Vec<String> = FUNCTIONS.iter().map(|(name, _)| text(name)).collect();
        assert_eq!(read_reference_functions(Some("FUNCTIONS"))?, registered);
        Ok(())
    }

    /// Every name a bound `gmod13_open` sets on `nextbot2.engine`, as the reference reader reads
    /// them: `FUNCTIONS`, then the fields it sets itself (`DispatchVInputsPathRefused`), then each
    /// file it calls that sets a name on the table itself.
    fn read_engine_names() -> Result<Vec<String>, Box<dyn Error>> {
        let mut names = read_reference_functions(Some("FUNCTIONS"))?;
        for file in [
            "native/src/engine/binding.rs",
            "native/src/engine/actor_bind.rs",
            "native/src/nb_player/override_bind.rs",
            "native/src/debug/timers_bind.rs",
        ] {
            names.extend(read_reference_names(file)?);
        }
        Ok(names)
    }

    /// B15's renames (`.workbench/artifacts/api-plan/engine-names.md`) and the VInputs family's
    /// after it: each old name, and the name the engine table gives it now.
    const RENAMED: &[(&str, &str)] = &[
        ("Adopt", "SetupNextBot2"),
        ("Adopted", "IsNextBot2"),
        ("AdoptFlight", "SetupFlight"),
        ("Undrive", "StopDispatchingVInputs"),
        ("Drive", "DispatchVInputs"),
        ("StopDriving", "StopDispatchingVInputs"),
        ("DriveReport", "VInputsReport"),
        ("DrivePathRefused", "DispatchVInputsPathRefused"),
        ("DispatchVInputsRefused", "DispatchVInputsPathRefused"),
        ("Panics", "DrainPanicPool"),
        ("PathTimers", "FreePathClocks"),
        ("Live", "GetActionCount"),
        ("Defaults", "SetDefaultHooks"),
        ("NextBotVision", "SetupVision"),
        ("NextBotBody", "SetupBody"),
        ("Pace", "SetManualUpdate"),
        ("Look", "SetupLook"),
        ("Body", "SetBodyMeasures"),
        ("Observe", "SetActionObserver"),
        ("Actor", "OverrideComponent"),
        ("Unactor", "RestoreComponent"),
        ("Actors", "OverriddenComponents"),
        ("SightKeep", "AddVisibleBody"),
        ("SightLeave", "RemoveVisibleBody"),
        ("componentsRefused", "ComponentsRefused"),
        ("actor_refused", "OverrideComponentRefused"),
    ];

    #[test]
    fn test_engine_names_are_the_renamed_ones() -> Result<(), Box<dyn Error>> {
        let names = read_engine_names()?;
        for (old, new) in RENAMED {
            assert!(names.iter().any(|name| name == new), "{new} is registered");
            assert!(
                !names.iter().any(|name| name == old),
                "{old} is not registered"
            );
        }
        Ok(())
    }

    #[test]
    fn test_engine_names_keep_the_sdk_terms() -> Result<(), Box<dyn Error>> {
        let names = read_engine_names()?;
        for kept in ["Update", "TraceLine", "Stack", "Components"] {
            assert!(names.iter().any(|name| name == kept), "{kept} is kept");
        }
        Ok(())
    }

    #[test]
    fn test_engine_names_include_is_next_bot_player() -> Result<(), Box<dyn Error>> {
        let names = read_engine_names()?;
        assert!(names.iter().any(|name| name == "IsNextBotPlayer"));
        Ok(())
    }

    #[test]
    fn test_intention_handle_names_its_manual_update_as_the_engine_does() {
        use crate::engine::actor_bind::CLuaIntention;
        use foundation::userdata::Native;
        let methods: Vec<String> = CLuaIntention::METHODS
            .iter()
            .map(|(name, _)| text(name))
            .collect();
        assert!(methods.iter().any(|name| name == "SetManualUpdate"));
        assert!(!methods.iter().any(|name| name == "Pace"));
    }

    #[test]
    fn test_bound_buttons_match_the_reference_reader() -> Result<(), Box<dyn Error>> {
        // gmod13_open's loop: each bound button's press, then its release
        let registered: Vec<String> = BOUND_BUTTONS
            .iter()
            .zip(BUTTON_FUNCTIONS)
            .flat_map(|(button, _)| [text(&button.press_name()), text(&button.release_name())])
            .collect();
        let is_button = |name: &String| {
            (name.starts_with("Press") || name.starts_with("Release")) && name.ends_with("Button")
        };
        let read: Vec<String> = read_reference_functions(None)?
            .into_iter()
            .filter(is_button)
            .collect();
        assert_eq!(read, registered);
        Ok(())
    }

    #[test]
    fn test_query_result_yes_and_no_are_answers() {
        assert_eq!(query_result(Some(ANSWER_YES as f64)), ANSWER_YES);
        assert_eq!(query_result(Some(ANSWER_NO as f64)), ANSWER_NO);
    }

    #[test]
    fn test_query_result_undefined_and_nil_are_no_opinion() {
        assert_eq!(
            query_result(Some(ANSWER_UNDEFINED as f64)),
            ANSWER_UNDEFINED
        );
        assert_eq!(query_result(None), ANSWER_UNDEFINED, "nil, or not a number");
    }

    #[test]
    fn test_query_result_another_number_is_no_opinion() {
        // the engine compares with ANSWER_YES and ANSWER_UNDEFINED: 7 would be neither
        assert_eq!(query_result(Some(7.0)), ANSWER_UNDEFINED);
        assert_eq!(query_result(Some(-1.0)), ANSWER_UNDEFINED);
        assert_eq!(
            query_result(Some(1.5)),
            ANSWER_UNDEFINED,
            "not truncated to yes"
        );
        assert_eq!(query_result(Some(f64::NAN)), ANSWER_UNDEFINED);
    }
}
