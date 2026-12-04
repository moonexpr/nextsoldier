//! The binding: finds the classes in the running server (win64's server.dll, linux64's
//! server.so), clones Action<CLuaNextBot>'s vtable with hooks that call Lua, and links Actions
//! under a bot's CLuaBehaviour, or puts one of ours in its place (`engine.Adopt`, `root`). No
//! engine code or shared vtable is written: what changes is one link on a NextBot, one
//! intention's vtable pointer on a NextSoldier, and an actor's component's vtable pointer on
//! a bot player (`engine.Actor`, `actors_bind`).
//!
//! The engine's frames do not expect a Lua error to pass through them, so each
//! hook is a pcall: a hook that fails is reported and answers as if undefined. Nor a Rust
//! panic: each hook runs under `hook::guard`, which answers as if undefined and keeps the
//! panic for engine.Panics(). The binding's state is shared (`binding()` is `&Binding`) and
//! what changes is behind a `Cell` or `RefCell`, borrowed only between calls into Lua or the
//! engine, never across one: a hook that re-enters the binding (a Lua hook calling
//! engine.Event) finds nothing held.
//!
//! This file is the core both ABIs bind: an action's hooks, the engine's stacks, the root a
//! NextBot adopts, the natives' interface; with `groups`, a CLuaNextBot's legs; with `entities`,
//! what it reads of an entity (`reach`), the roster and the factions; with `players`, bot players
//! (NextSoldiers, their head, buttons, actors and drive); a CLuaNextBot's components
//! (`actor_bind`, `nextbot_bind`) and the engine's world they see by (`world`) on both. What each
//! ABI reads its own way (its reach, the components' classes, `engine.TraceLine`, path costs and
//! compute) is its `parts`, `win64` or `linux`, each part published refused as `<Part>Refused`
//! where it does not read (`docs/nextbot2-linux-plan.md`).

mod entities;
mod groups;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as parts;
mod players;
#[cfg(windows)]
mod win64;
pub(crate) use groups::{end_group, group_push, group_stack, insert_group};
// what reads an entity, for the parts outside the binding (the components, a bot's sight)
pub(crate) use entities::*;
pub(crate) use groups::{new_tree, release_tree, Tree};
pub(crate) use players::{pace, update_now, with_soldier};
#[cfg(windows)]
use win64 as parts;

use crate::engine::server::{self, Server};
use crate::memory::abi::{self, Abi, Destructors, Teardown};
use crate::memory::action_layout::ActionLayout;
use crate::memory::hook::guard;
use crate::memory::layout::*;
use crate::nb_intention::kinds::{self, Kinds};
use crate::nb_intention::outcome::{Made, Outcome, Reason};
use crate::nb_locomotion::group;
use foundation::lua::{
    api, push_str, set_function, string_at, CFunction, GLOBALSINDEX, L, TFUNCTION, TTABLE,
};
use nextbot2_api::engine::interface::{
    self, ActionFields, Engine, Kind, EVENT_MARK, KEY, NATIVE_KIND, REGISTRY, UNBOUND,
};
use nextbot2_api::engine::lift;
use nextbot2_api::sret_hook;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::ptr::null_mut;

const ACTIONS: &CStr = c"nextbot2.engine.actions";
/// `debug.traceback` as it was at load, in the registry: a hook's error handler, found by one
/// lookup on every call into Lua instead of two (PERFORMANCE §3.1 #5).
const TRACEBACK: &CStr = c"nextbot2.engine.traceback";
/// The hooks an action's class inherits without defining (engine.Defaults: the Lua twin's
/// own, generator.state_chart's), in the registry: a hook that is one of these is no hook of
/// the class's, so the engine answers it as if undefined rather than calling into Lua.
const DEFAULTS: &CStr = c"nextbot2.engine.defaults";
/// The function engine.Observe was given, in the registry: told each action's start, end,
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
    /// Action<CLuaNextBot>'s own destructors, which ours end by.
    original_destructor: Destructors,
    pub(crate) bot_vtable: usize,
    /// Where a CLuaNextBot holds its INextBot: win64's compiled offset, checked; linux64's read
    /// from the binary (`engine::server`).
    pub(crate) nextbot_offset: usize,
    root_vtable: usize,
    pub(crate) intention_vtable: usize,
    entity_list: usize,
    next_id: Cell<u32>,
    free_ids: RefCell<Vec<u32>>,
    live: RefCell<HashSet<*mut LuaAction>>,
    reasons: RefCell<HashMap<Vec<u8>, &'static CStr>>,
    /// Whether engine.Observe holds a function: the hooks call nothing into Lua unless so.
    observing: Cell<bool>,
    pub(crate) player_vtable: usize,
    /// Where a NextBotPlayer<CGMOD_Player> holds its INextBot, as `nextbot_offset` is read.
    pub(crate) player_nextbot_offset: usize,
    /// CLuaNextBotIntention::Reset, which builds a Behavior over a fresh CLuaBehaviour.
    intention_reset: usize,
    /// The CLuaNextBots whose root is one of ours (`engine.Adopt`), by address, until removed:
    /// what unloading gives a CLuaBehaviour back.
    adopted: RefCell<HashSet<usize>>,
    event: RefCell<Option<EventCall>>,
    /// Where an Action's fields are: compiled, or as a gamedata file moves them (action_layout).
    pub(crate) action: ActionLayout,
    /// CLuaNextBotIntention's IContextualQuery vtable, a tree's shadow's (`new_tree`).
    intention_query_vtable: usize,
    /// Behavior<CLuaNextBot>'s two vtables, a tree's beside the main one (`new_tree`).
    behavior_vtables: (usize, usize),
    /// A CLuaNextBot's legs, the tree beside its main one, by its intention's address: its
    /// intention runs them (main_nextbot), released by engine.EndGroup or its removal.
    pub(crate) npc_legs: RefCell<HashMap<usize, crate::nb_intention::main_nextbot::Legs>>,
    /// CLuaNextBotIntention's slots with the legs' over them (main_nextbot::install).
    npc_intention: Box<[usize]>,
    /// CLuaNextBotIntention's own destructors, which a bot with legs ends by.
    pub(crate) intention_destructor: Destructors,
    /// What the binding reads of an entity and a soldier's head reaches in the engine
    /// (`nb_body::reach` on win64, `reach_itanium` on linux64), its addresses absolute; or why
    /// not, published as `ReachRefused`, its functions (win64's `REACH_FUNCTIONS`,
    /// `player.CreateNextBot2`) left unset. A part of the binding that refuses alone.
    pub(crate) reach: Result<crate::nb_body::reach::Reach<usize>, String>,
    /// The live players of this tick, read once for every soldier (`teammates`).
    pub(crate) roster: RefCell<crate::utils::roster::Roster>,
    /// The factions each entity is in, every vision's one book (`engine.SetFactions`, a
    /// vision's `Join` and `Leave`), each forgotten as it is removed.
    pub(crate) factions: std::rc::Rc<RefCell<crate::nb_vision::relations::Factions>>,
    /// CLuaNextBotVision's vtable, the one vision with a range to set; or why the
    /// components' slots did not check out, which refuses only engine.Components.
    pub(crate) components: Result<usize, String>,
    // Bot players (`players`) ----------------------------------------------------------------
    /// A NextBot player's INextBotPlayerInput, its vtable absolute, held to the binary at bind
    /// (`input::check`, `input::check_itanium`); or why not, which refuses only the buttons.
    pub(crate) player_input: Result<crate::nb_player::input::Input, String>,
    /// The plain IIntention's vtable, a bot player's own.
    pub(crate) base_intention_vtable: usize,
    /// The plain IIntention's own destructors, which a soldier's intention ends by.
    pub(crate) base_intention_destructor: Destructors,
    /// The plain IIntention's slots with a soldier's over them (`main_nextbotplayer::install`).
    pub(crate) player_intention: Box<[usize]>,
    /// CLuaNextBotIntention::Update, which runs a Behavior's tree: the legs' (main_nextbot) and a
    /// NextSoldier's main tree and group's (`main_nextbotplayer`, `engine.Update`).
    pub(crate) intention_update: usize,
    /// The NextSoldiers, by their intention's address.
    pub(crate) soldiers: RefCell<HashMap<usize, crate::nb_intention::main_nextbotplayer::Soldier>>,
    /// A bot player's components answering from Lua (`engine.Actor`).
    pub(crate) actors: RefCell<crate::nb_player::actors_bind::Actors>,
    /// A CLuaNextBot's vision and body in Rust (`engine.NextBotVision`, `engine.NextBotBody`),
    /// by its address, until it is removed.
    pub(crate) npc_parts: RefCell<HashMap<usize, crate::engine::nextbot_bind::Parts>>,
    /// Whether every bot's looks may cull by the PVS (`engine.SetCullByPVS`); true until said.
    pub(crate) cull_by_pvs: Cell<bool>,
    /// The engine's own trace and PVS for a bot's sight (`engine_world`); or why not, which
    /// refuses engine.NextBotVision.
    pub(crate) world: Result<crate::engine::world::Engine, String>,
    /// What `util.TraceLine` does past the engine's TraceRay (`engine_world::util_line`); or why
    /// not, which refuses engine.TraceLine alone (`TraceLineRefused` on Linux), never sight.
    pub(crate) util_line: Result<crate::engine::world::UtilLine, String>,
    /// The bodies of this game time, shared by every bot that looks in it.
    pub(crate) snapshot: RefCell<crate::engine::world::Snapshot>,
    /// The bodies any bot may look at, as Lua keeps them (`engine.SightKeep`, `SightLeave`).
    pub(crate) sight: RefCell<crate::nb_vision::bodies::Roster>,
}

/// An event from Lua on its way through the engine's OnCommandString, which carries its
/// priorities and pending results: its name, and where its arguments lie on the stack.
struct EventCall {
    name: CString,
    first: c_int,
    last: c_int,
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
/// answering leaves for it (what engine.Observe's observer is told).
unsafe fn remember_reasons(owner: *mut LuaAction, outcome: Outcome) {
    if let Some(reason) = outcome.leaving() {
        tail(owner).leaving = reason;
    }
    if let Some((made, reason)) = outcome.entering() {
        tail(made.as_ptr().cast()).entered = reason;
    }
}

/// Tells engine.Observe's observer that `this` did `event` ("start", "end", "suspend",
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
    push_str(l, &frame_name(this.cast()));
    match reason.text() {
        Some(text) => push_str(l, &text.to_string_lossy()),
        None => (api.pushnil)(l),
    }
    if other.is_null() {
        (api.pushnil)(l);
    } else {
        push_str(l, &frame_name(other));
    }
    if (api.pcall)(l, 5, 0, handler) != 0 {
        (api.getfield)(l, GLOBALSINDEX, c"ErrorNoHalt".as_ptr());
        (api.pushvalue)(l, -2);
        push_str(l, "\n");
        (api.call)(l, 2, 0);
    }
    (api.settop)(l, top);
}

/// engine.Observe(fn) has fn(me, event, name, reason, other) told each action's start, end,
/// suspension and resumption (see observe); engine.Observe(nil) stops it.
unsafe extern "C-unwind" fn observe_with(l: L) -> c_int {
    let api = api();
    (api.settop)(l, 1);
    let kind = (api.type_of)(l, 1);
    if kind != TFUNCTION && kind != foundation::lua::TNIL {
        foundation::lua::raise_where(l, "engine.Observe takes a function, or nil to stop".into());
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

/// MSVC's scalar deleting destructor: `flags` say whether to free.
unsafe extern "C" fn destructor(this: *mut LuaAction, flags: u32) -> *mut LuaAction {
    let how = Teardown::from_flags(flags);
    guarded("Action destructor", || destroy_action(this, how), || this)
}

/// Itanium's complete destructor (D1): in place.
unsafe extern "C" fn complete_destructor(this: *mut LuaAction) {
    guarded(
        "Action destructor",
        || destroy_action(this, Teardown::InPlace),
        || this,
    );
}

/// Itanium's deleting destructor (D0): destroyed, then our memory freed, never by the engine's
/// `operator delete`.
unsafe extern "C" fn deleting_destructor(this: *mut LuaAction) {
    guarded(
        "Action destructor",
        || destroy_action(this, Teardown::AndFree),
        || this,
    );
}

/// The complete destructor through the action's IContextualQuery (Itanium's thunk: `this` is the
/// query subobject).
unsafe extern "C" fn query_complete_destructor(query: *mut u8) {
    complete_destructor(query.sub(binding().action.query).cast());
}

/// The deleting destructor through the action's IContextualQuery.
unsafe extern "C" fn query_deleting_destructor(query: *mut u8) {
    deleting_destructor(query.sub(binding().action.query).cast());
}

/// Our destructors over an action's primary table and, on Itanium, its IContextualQuery table's
/// two thunks (J4: win64's query table keeps the engine's thunk, as before): every way the engine
/// can destroy an action of ours leads to `destroy_action`. No query table for a primary whose
/// objects share one made so already (an adopted root's).
fn install_destructors(primary: &mut [usize], query: Option<&mut [usize]>) {
    let hooks = Destructors {
        in_place: complete_destructor as *const () as usize,
        and_free: deleting_destructor as *const () as usize,
    };
    let thunks = Destructors {
        in_place: query_complete_destructor as *const () as usize,
        and_free: query_deleting_destructor as *const () as usize,
    };
    match (Abi::HOST, query) {
        (Abi::Msvc, _) => abi::install_msvc_destructor(primary, destructor as *const () as usize),
        (Abi::Itanium, Some(query)) => {
            abi::install_itanium_destructors(primary, query, hooks, thunks)
        }
        (Abi::Itanium, None) => abi::install_itanium_primary_destructors(primary, hooks),
    }
}

/// Destroys one of our actions: the engine's Action destructor in place, its Lua slot let go,
/// and its memory freed when `how` says so (ours, a `Box`, never the engine's to free).
unsafe fn destroy_action(this: *mut LuaAction, how: Teardown) -> *mut LuaAction {
    let b = binding();
    abi::destroy(
        Abi::HOST,
        this as usize,
        b.original_destructor,
        Teardown::InPlace,
    );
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
    if how == Teardown::AndFree {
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

sret_hook! {
    unsafe fn on_start(this: *mut LuaAction, _me: *mut c_void, prior: *mut Action) -> ActionResult {
        guarded(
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
        )
    }
}

sret_hook! {
    unsafe fn update(this: *mut LuaAction, _me: *mut c_void, interval: f32) -> ActionResult {
        guarded(
            "Update",
            || {
                action_result(this, c"Update", |l| {
                    (api().pushnumber)(l, interval as f64);
                    1
                })
            },
            || Outcome::Continue.action_result(),
        )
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

sret_hook! {
    unsafe fn on_suspend(
        this: *mut LuaAction,
        _me: *mut c_void,
        other: *mut Action,
    ) -> ActionResult {
        guarded(
            "OnSuspend",
            || {
                observe(this, "suspend", tail(this).leaving, other);
                action_result(this, c"OnSuspend", |l| {
                    push_table(l, other);
                    1
                })
            },
            || Outcome::Continue.action_result(),
        )
    }
}

sret_hook! {
    unsafe fn on_resume(
        this: *mut LuaAction,
        _me: *mut c_void,
        other: *mut Action,
    ) -> ActionResult {
        guarded(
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
        )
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
        sret_hook! {
            #[allow(unused_variables)] // an event's arguments a hook is not told
            unsafe fn $hook(this: *mut LuaAction, _me: *mut c_void, $($arg: $ty),*) -> EventResult {
                let name = CStr::from_bytes_with_nul(concat!($name, "\0").as_bytes())
                    .unwrap_or(c"OnEvent");
                guarded(
                    $name,
                    || event_result(this, name, |$l| $push),
                    || Outcome::Continue.event_result(0),
                )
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
// mode's own (PERFORMANCE §2.2 #4). A Path is not told: its layout is held by no check.
event_hook!(on_move_to_success, "OnMoveToSuccess", (path: usize), |l| 0);
event_hook!(on_move_to_failure, "OnMoveToFailure", (path: usize, reason: i32), |l| {
    (api().pushnumber)(l, reason as f64);
    1
});
event_hook!(on_pick_up, "OnPickUp", (item: usize, giver: usize), |l| {
    push_entity_pointer(l, item) + push_entity_pointer(l, giver)
});
event_hook!(on_drop, "OnDrop", (item: usize), |l| push_entity_pointer(l, item));

sret_hook! {
    unsafe fn on_stuck(this: *mut LuaAction, _me: *mut c_void) -> EventResult {
        guarded(
            "OnStuck",
            || event_result(this, c"OnStuck", |_| 0),
            || Outcome::Continue.event_result(0),
        )
    }
}

sret_hook! {
    unsafe fn on_injured(
        this: *mut LuaAction,
        _me: *mut c_void,
        _info: *const c_void,
    ) -> EventResult {
        guarded(
            "OnInjured",
            || event_result(this, c"OnInjured", |_| 0),
            || Outcome::Continue.event_result(0),
        )
    }
}

/// IContextualQuery's slot: `this` is 8 into the action.
unsafe extern "C" fn should_hurry(this: *mut u8, _me: *const c_void) -> i32 {
    query_answer(this, c"ShouldHurry")
}

sret_hook! {
    unsafe fn on_command_string(
        this: *mut LuaAction,
        _me: *mut c_void,
        command: *const c_char,
    ) -> EventResult {
        guarded(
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
        )
    }
}

/// The answer a hook named `name` gives on the action at IContextualQuery's `this`.
unsafe fn query_answer(this: *mut u8, name: &CStr) -> i32 {
    guarded(
        "a query",
        || {
            let action = this.sub(binding().action.query).cast::<LuaAction>();
            let l = binding().lua;
            let top = (api().gettop)(l);
            let mut answer = ANSWER_UNDEFINED;
            if hook(l, action, name, |_| 0) && (api().type_of)(l, -1) == foundation::lua::TNUMBER {
                answer = (api().tonumber)(l, -1) as i32;
            }
            (api().settop)(l, top);
            answer
        },
        || ANSWER_UNDEFINED,
    )
}

unsafe extern "C" fn should_retreat(this: *mut u8, _me: *const c_void) -> i32 {
    query_answer(this, c"ShouldRetreat")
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
    let nextbot = me.add(binding().nextbot_offset);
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
        let intention = intention_of(entity + b.nextbot_offset);
        if intention == 0 || !is_bot_intention(intention) {
            foundation::lua::raise_where(
                l,
                format!("entity {entindex}'s intention is not CLuaNextBotIntention"),
            );
        }
        return (*((intention + INTENTION_BEHAVIOR) as *const *mut u8), true);
    }
    if vtable == b.player_vtable {
        let intention = intention_of(entity + b.player_nextbot_offset);
        if let Some(behavior) = players::soldier_behavior(b, intention) {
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
    vtable == b.intention_vtable || b.is_legged_intention(vtable)
}

/// The slot `slot` of the vtable of the object at `entity`.
pub(crate) unsafe fn virtual_at(entity: usize, slot: usize) -> usize {
    *(*(entity as *const *const usize)).add(slot)
}

/// EntityRemoved: an adopted bot's root forgotten, and what the parts keep of it let go while the
/// entity is still whole (a NextSoldier's actions end, its components are its own again).
unsafe extern "C-unwind" fn entity_removed(l: L) -> c_int {
    let b = binding();
    if b.adopted.borrow().is_empty()
        && b.factions.borrow().is_empty()
        && !players::holds_any(b)
        && b.npc_parts.borrow().is_empty()
        && !groups::holds_legs(b)
    {
        return 0;
    }
    let (entity, _) = entity_at(l, 1);
    // its root goes with it, by the engine's own destructors; a bot made later at the same
    // address is not taken for it
    b.adopted.borrow_mut().remove(&entity);
    entities::forget_factions(b, entity);
    crate::engine::nextbot_bind::entity_removed(b, entity);
    players::entity_removed(b, entity);
    groups::entity_removed(b, entity);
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
    let table = *(action as *const *const [usize; 2]);
    let own = Destructors::read(Abi::HOST, *table);
    abi::destroy(Abi::HOST, action as usize, own, Teardown::AndFree);
}

/// engine.Insert(bot, action[, me]): action, a table of hooks, runs from the bot's next
/// update: the engine starts it, and its hooks are given me (by default the bot). On a
/// NextBot it goes under its root, CLuaBehaviour or the one it adopted (engine.Adopt), from
/// its BehaveStart or later; on a NextSoldier it is the root.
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

/// engine.Adopt(bot, action[, me]): action, a table of hooks, takes CLuaBehaviour's place at
/// the root of the NextBot's Behavior, and runs from its next update: the engine starts it,
/// updates it, and gives it what it contains (its InitialContainedAction). Its hooks are given
/// me (by default the bot). The bot's `NEXTBOT` hooks (OnInjured, OnKilled, OnContact, ...)
/// still fire, CLuaBehaviour's own handlers kept on the root; its OnStart and Update are the
/// table's, which a substitute for CLuaBehaviour has call BehaveStart and BehaveUpdate.
/// engine.Insert puts an action under it, engine.End ends what it holds, as under a
/// CLuaBehaviour. Refused on a bot whose root is not a CLuaBehaviour (adopted already), on one
/// that runs actions under it (engine.Insert), and for a native kind's config. From the bot's
/// Initialize: CLuaNextBot::Spawn resets the intention before it calls Initialize, so the root
/// holds for the bot's life. Never from inside its BehaveStart, BehaveUpdate or NEXTBOT hooks:
/// they run on the root this replaces and deletes. A later Reset of the bot's intention puts a
/// CLuaBehaviour back (engine.Adopted says when).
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

/// engine.Adopted(bot) -> whether the NextBot's root is one of ours (engine.Adopt): false once a
/// Reset of its intention has put a CLuaBehaviour back.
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

/// An action's name in engine.Stack and engine.Observe: ours by its table's; the engine's own
/// (GMod's root) on win64 as it always was, "CLuaBehaviour", and on Itanium by its own GetName,
/// called through its vtable's GET_NAME slot (GMod's says "LuaBotBehaviour"): what proves that
/// slot live on linux64.
unsafe fn frame_name(action: *mut Action) -> String {
    let name = if ours(action) {
        get_name(action.cast())
    } else {
        match Abi::HOST {
            Abi::Msvc => return "CLuaBehaviour".to_owned(),
            Abi::Itanium => {
                let own: unsafe extern "C" fn(*mut Action) -> *const c_char =
                    std::mem::transmute(virtual_at(action as usize, GET_NAME));
                own(action)
            }
        }
    };
    if name.is_null() {
        return String::new();
    }
    CStr::from_ptr(name).to_string_lossy().into_owned()
}

unsafe fn push_frames(l: L, action: *mut Action, depth: f64, frames: c_int, count: &mut c_int) {
    let api = api();
    let mut at = action;
    while !at.is_null() {
        (api.createtable)(l, 0, 5);
        push_str(l, &frame_name(at));
        (api.setfield)(l, -2, c"name".as_ptr());
        (api.pushnumber)(l, depth);
        (api.setfield)(l, -2, c"depth".as_ptr());
        (api.pushboolean)(l, started_of(at) as c_int);
        (api.setfield)(l, -2, c"started".as_ptr());
        (api.pushboolean)(l, suspended_of(at) as c_int);
        (api.setfield)(l, -2, c"suspended".as_ptr());
        *count += 1;
        (api.rawseti)(l, frames, *count);
        push_frames(l, child_of(at), depth + 1.0, frames, count);
        at = buried_of(at);
    }
}

/// engine.Stack(bot) -> the actions the engine holds, read from its own objects.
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

/// engine.ShouldHurry(bot) -> the engine's own Behavior's answer, its walk from
/// the innermost action out.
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

/// Whether the function at the top of the stack is the default `name` engine.Defaults gave.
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

/// engine.Defaults{ name = function, ... }: the hooks every action inherits from the Lua twin
/// without its class defining them (nextsoldier.behavior.action gives them as it loads). The
/// engine answers those as undefined, with no call into Lua.
unsafe extern "C-unwind" fn defaults(l: L) -> c_int {
    let api = api();
    (api.settop)(l, 1);
    (api.checktype)(l, 1, TTABLE);
    (api.setfield)(l, REGISTRY, DEFAULTS.as_ptr());
    0
}

/// engine.Panics() -> the panics hooks caught since it was last asked (each "hook: message",
/// oldest first), and how many more were caught and not kept. A hook that panics answers as
/// if undefined; this is where it is seen.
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

/// engine.Live() -> how many Actions of ours the engine holds.
unsafe extern "C-unwind" fn live(l: L) -> c_int {
    (api().pushnumber)(l, binding().live.borrow().len() as f64);
    1
}

/// engine.Command(bot, text): the engine's own OnCommandString on the bot, as `nb_command`.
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
        b.nextbot_offset
    } else {
        b.player_nextbot_offset
    };
    let nextbot = entity + offset;
    let table = *(nextbot as *const *const usize);
    let send: unsafe extern "C" fn(usize, *const c_char) =
        std::mem::transmute(*table.add(RESPONDER_COMMAND_STRING));
    send(nextbot, command);
}

/// engine.ProbeResponder(bot, "OnSound" | "OnWeaponFired") (the `probe` feature): that event
/// sent to the bot through its own INextBot responder slot, as NextBotManager's fan-out would
/// (GMod's server never calls the manager's for these), with no source, weapon or keys and the
/// origin as the sound's position: what its components, intention, Behavior and every action
/// hear. For checking live that each event reaches its Action slot.
#[cfg(feature = "probe")]
pub(crate) unsafe extern "C-unwind" fn probe_responder(l: L) -> c_int {
    use crate::memory::act_layout::RESPONDER_TO_ACTION;
    let b = binding();
    let (entity, _) = entity_at(l, 1);
    let offset = if *(entity as *const usize) == b.bot_vtable {
        b.nextbot_offset
    } else {
        b.player_nextbot_offset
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

/// engine.Event(bot, name, ...): name, with these arguments, as the engine's own event: to
/// each action holding a hook of that name, its Try results stored and made at the next
/// update.
pub(crate) unsafe extern "C-unwind" fn event(l: L) -> c_int {
    let api = api();
    (api.checktype)(l, 2, foundation::lua::TSTRING);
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

/// engine.End(bot): its actions' OnEnd now, while the bot is whole. The engine would run
/// them from the bot's destructor, when an OnEnd could no longer use it. An adopted root, as a
/// CLuaBehaviour, is not ended: only what it holds, so it goes on calling the bot's
/// BehaveUpdate and holds what is inserted next.
pub(crate) unsafe extern "C-unwind" fn end(l: L) -> c_int {
    let root = root_of(behavior_of(l, 1).0);
    if !root.is_null() && (*root).vtable == binding().root_primary.as_ptr() {
        end_actions(l, child_of(root));
    } else {
        end_actions(l, root);
    }
    0
}

/// engine.Query(bot, name, ...) -> the first answer from the innermost action out, or nil.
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

/// engine.GroupSpacing() -> how near a teammate pushes.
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

/// engine.Separation(me, others, tie) -> x, y: what GroupPush holds for a soldier at the point
/// `me` among the list of points `others`, for whoever has no tree of the engine's to run it.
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

/// What both ABIs bind; `players::publish` adds bot players', `parts::publish` what each ABI reads
/// its own way, or refuses where it does not read.
const FUNCTIONS: &[(&CStr, CFunction)] = &[
    (c"NextBotVision", crate::engine::nextbot_bind::vision),
    (c"NextBotBody", crate::engine::nextbot_bind::body),
    (
        c"SetCullByPVS",
        crate::engine::nextbot_bind::set_cull_by_pvs,
    ),
    (c"SightKeep", crate::engine::nextbot_bind::sight_keep),
    (c"SightLeave", crate::engine::nextbot_bind::sight_leave),
    (c"InPVS", crate::engine::nextbot_bind::in_pvs),
    (c"GroupSpacing", group_spacing),
    (c"Separation", separation),
    (c"Insert", insert),
    (c"Adopt", adopt),
    (c"Adopted", adopted),
    (c"Command", command),
    (c"Event", event),
    (c"End", end),
    (c"Query", query),
    (c"Stack", stack),
    (c"ShouldHurry", query_hurry),
    (c"Live", live),
    (c"Panics", panics),
    (c"Defaults", defaults),
    (c"Observe", observe_with),
    (c"InsertGroup", groups::insert_group),
    (c"EndGroup", groups::end_group),
    (c"GroupStack", groups::group_stack),
    (c"GroupPush", groups::group_push),
    (c"SetFactions", entities::set_factions),
    #[cfg(feature = "probe")]
    (c"ProbeResponder", probe_responder),
    #[cfg(feature = "probe")]
    (c"_ReadEntity", entities::read_entity),
    #[cfg(feature = "probe")]
    (c"_Teammates", entities::probe_teammates),
    #[cfg(feature = "probe")]
    (c"_Factions", entities::probe_factions),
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

/// Reads and checks the running binary: the classes, their shapes (`engine::server`), then the
/// parts that refuse alone (the reach, the components, bot players' input and actors) and what
/// only win64 binds yet (`parts::read_paths`).
unsafe fn bind(l: L) -> Result<Binding, String> {
    let fields = action_layout(l)?;
    let image = parts::server_image()?;
    let base = image.base as usize;
    let server: Server = server::read(&image)?;
    let list =
        server::entity_list(&image, server.entity_list_table).ok_or("no CGlobalEntityList")?;
    let absolute_slots =
        |slots: &[usize]| -> Box<[usize]> { slots.iter().map(|rva| base + rva).collect() };
    let mut primary = absolute_slots(&server.action);
    let mut query = absolute_slots(&server.query);
    let original_destructor =
        Destructors::host(&primary).ok_or("Action<CLuaNextBot> has no destructor")?;
    // each native kind's start from the base Action's, our destructor and name in them, and
    // the engine's own queries, not the Lua ones: a native kind's config has no hooks
    let mut native_primary = primary.clone();
    let mut native_query = query.clone();
    install_destructors(&mut native_primary, Some(&mut native_query));
    native_primary[GET_NAME] = get_name as *const () as usize;
    let natives = RefCell::new(Kinds::new(native_primary, native_query));
    install_destructors(&mut primary, Some(&mut query));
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
    // an adopted root's IContextualQuery table is its actions' (`new_action` gives it `query`)
    let mut root_primary = crate::nb_intention::root::compose(
        &absolute_slots(&server.root_slots),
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
    install_destructors(&mut root_primary, None);
    query[SHOULD_HURRY] = should_hurry as *const () as usize;
    query[SHOULD_RETREAT] = should_retreat as *const () as usize;
    // a legged bot's intention: GMod's slots, the legs' over them (main_nextbot)
    let intention_update = base + server.intention_slots[INTENTION_UPDATE];
    let mut npc_intention = absolute_slots(&server.intention_slots);
    let intention_destructor =
        Destructors::host(&npc_intention).ok_or("CLuaNextBotIntention has no destructor")?;
    crate::nb_intention::main_nextbot::install(Abi::HOST, &mut npc_intention);
    let players = players::read(&image, &server)?;
    let reach = parts::read(&image);
    let components = parts::components(&image);
    let actors = crate::nb_player::actors_bind::read(&image, image.base);
    parts::read_paths(&image);
    Ok(Binding {
        lua: l,
        primary,
        query,
        root_primary,
        natives,
        original_destructor,
        bot_vtable: base + server.bot,
        nextbot_offset: server.nextbot_offset,
        root_vtable: base + server.root,
        intention_vtable: base + server.intention,
        entity_list: base + list,
        next_id: Cell::new(0),
        free_ids: RefCell::new(Vec::new()),
        live: RefCell::new(HashSet::new()),
        reasons: RefCell::new(HashMap::new()),
        observing: Cell::new(false),
        player_vtable: base + server.player,
        player_nextbot_offset: server.player_nextbot_offset,
        intention_reset: base + server.intention_reset(),
        adopted: RefCell::new(HashSet::new()),
        event: RefCell::new(None),
        action: fields,
        intention_query_vtable: base + server.intention_query,
        behavior_vtables: (base + server.behavior.0, base + server.behavior.1),
        npc_legs: RefCell::new(HashMap::new()),
        npc_intention,
        intention_destructor,
        intention_update,
        reach,
        roster: RefCell::new(crate::utils::roster::Roster::default()),
        factions: std::rc::Rc::new(RefCell::new(
            crate::nb_vision::relations::Factions::default(),
        )),
        components,
        player_input: players.player_input,
        base_intention_vtable: base + server.base_intention,
        base_intention_destructor: players.base_intention_destructor,
        player_intention: players.player_intention,
        soldiers: RefCell::new(HashMap::new()),
        actors: RefCell::new(actors),
        npc_parts: RefCell::new(HashMap::new()),
        cull_by_pvs: Cell::new(true),
        world: crate::engine::world::open(),
        #[cfg(windows)]
        util_line: crate::engine::world::util_line(),
        #[cfg(target_os = "linux")]
        util_line: crate::engine::world::util_line(&image),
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
        (FUNCTIONS.len() + players::PUBLISHED + parts::PUBLISHED + 1) as c_int,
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
            for (name, function) in FUNCTIONS {
                set_function(l, name, *function);
            }
            #[cfg(feature = "probe")]
            if let Err(why) = crate::debug::probe_bind::register(l, (api.gettop)(l)) {
                push_str(l, &why);
                (api.setfield)(l, -2, c"refused".as_ptr());
            }
            crate::nb_player::actors_bind::open(l);
            crate::engine::actor_bind::provide(l);
            players::publish(l);
            // what each ABI reads its own way, or each such part refused, saying why
            parts::publish(l);
            (api.getfield)(l, GLOBALSINDEX, c"hook".as_ptr());
            (api.getfield)(l, -1, c"Add".as_ptr());
            push_str(l, "EntityRemoved");
            push_str(l, "nextbot2.engine");
            (api.pushcclosure)(l, entity_removed, 0);
            (api.call)(l, 3, 0);
            (api.settop)(l, -2);
        }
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
/// destructors, each one a tree's top.
#[no_mangle]
pub unsafe extern "C-unwind" fn gmod13_close(_l: L) -> c_int {
    interface_close();
    0
}

/// Every swap put back and every action of ours deleted, while their code is loaded.
unsafe fn unbind() {
    let b = binding();
    // what the parts hold: components their own again, soldiers' and legs' trees let go
    crate::engine::nextbot_bind::close(b);
    players::unbind(b);
    groups::unbind(b);
    *b.factions.borrow_mut() = crate::nb_vision::relations::Factions::default();
    // an adopted root has no parent for the loop below to find it by; Reset deletes the
    // Behavior through the destructors still loaded and builds its own with the engine's
    // allocator, which is the only one a CLuaBehaviour may come from
    let reset: unsafe extern "C" fn(usize) = std::mem::transmute(b.intention_reset);
    let adopted = std::mem::take(&mut *b.adopted.borrow_mut());
    for entity in adopted {
        if *(entity as *const usize) != b.bot_vtable {
            continue;
        }
        let intention = intention_of(entity + b.nextbot_offset);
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
                destroy_action(top, Teardown::AndFree);
            }
        }
    }
    // no action of any kind is left to point at their vtables
    b.natives.borrow_mut().clear();
}
