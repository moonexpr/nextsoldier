//! `engine.Actor`: a bot player's `ILocomotion`, `IBody` or `IVision` answering from a
//! `component::Actor`, through a copy of its vtable with the slots the actor answers taken
//! (`actor`). What a CLuaNextBotPlayer (nextsoldier.player) gives its components, as the
//! binding gives a NextSoldier's intention its Behavior.
//!
//! This is the lifting only. Each slot an actor may take has a hook of its own, an instance
//! of its shape's generic function named by its place in `actors::SLOTS`: it turns what the
//! engine passed into a `component::Call`, asks the actor (`Actor::dispatch`, the
//! component's typed method) and answers what it answered. None, or a panic (`hook::guard`),
//! leaves the call to the component's own slot.
//!
//! A Lua table is one kind of actor (`LuaActor`): it answers every slot by name, calling the
//! table's method protected with the table, the player, then the call's arguments; nil (for a
//! slot returning nothing: anything but true), a failure or a method gone is None. The
//! actors are the binding's shared state's, borrowed only to clone one out, never across a
//! call into it.
//!
//! On Linux only a CLuaNextBot's parts are taken yet (`adopt`, `engine.NextBotVision`,
//! `engine.NextBotBody`: slice 4 of `docs/nextbot2-linux-plan.md`); `engine.Actor` and a bot
//! player's components are slice 5's, refused until then (`ActorRefused`).
// The Lua actors and the bot players' adoption are unread on Linux until slice 5 binds them.
#![cfg_attr(target_os = "linux", allow(dead_code))]

use crate::engine::{binding, entity_at, push_entity, push_vector, Binding};
use crate::memory::abi::{self, Abi, Destructors, HostRtti, Teardown};
use crate::memory::hook::guard;
use crate::memory::image::Image;
use crate::memory::layout::COMPONENT_INTERVAL;
use crate::memory::rtti::Rtti;
use crate::nb_player::actors::{self, Kind, Shape, Slot, KINDS};
use crate::nb_player::component::{self, Actor, Call, Entity, Reply, Returned, Vector, Want};
use foundation::lua::{api, push_str, raise_where, string_at, L, TFUNCTION, TNIL, TNUMBER, TTABLE};
use std::collections::HashMap;
use std::ffi::{c_char, c_int, CStr};
use std::rc::Rc;

const REGISTRY: c_int = -10000;
/// The actors' Lua tables and players, two to an id, in the registry.
const ACTORS: &CStr = c"nextbot2.engine.actors";

/// A component taken by an actor.
struct Entry {
    /// Its Lua table's id in the registry; none for a component in Rust.
    id: Option<u32>,
    kind: Kind,
    /// The player it belongs to.
    entity: usize,
    /// Its vtable while an actor answers for it; the component points at it.
    vtable: Box<[usize]>,
    /// The component's own slots: what its class's vtable held, for the slots it left alone.
    base: Box<[usize]>,
    /// The vtable it points at again when it is its own: its class's.
    restore: usize,
    /// The methods it took, in vtable order.
    names: Vec<&'static str>,
    /// What answers them.
    actor: Actor,
}

/// The binding's actors: by kind, its class's own slots as the running binary has them (or why
/// that kind has no actor) and its vtable's address; and the components taken, by address.
pub(crate) struct Actors {
    tables: [Result<Box<[usize]>, String>; 3],
    vtable: [usize; 3],
    /// A CLuaNextBot's body and vision (`CLuaNextBotBody`, `CLuaNextBotVision`), as a bot
    /// player's `tables` and `vtable` are its: their own class, so their own slots.
    npc_tables: [Result<Box<[usize]>, String>; 3],
    npc_vtable: [usize; 3],
    entries: HashMap<usize, Entry>,
    next_id: u32,
    free_ids: Vec<u32>,
}

impl Actors {
    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// The server's binary, as the binding's refusals name it.
#[cfg(windows)]
const SERVER: &str = "server.dll";
/// The server's binary, as the binding's refusals name it.
#[cfg(not(windows))]
const SERVER: &str = "server.so";

/// Why a bot player's components have no actor on Linux yet: their slots are slice 5's.
#[cfg(not(windows))]
const PLAYERS_UNBOUND: &str = "a bot player's components: not bound on Linux yet (slice 5 of \
     addons/nextsoldier/docs/nextbot2-linux-plan.md)";

/// Reads each kind's class from the binary: a kind not yet read from it (`Kind::verified`), or
/// whose slot count is not its kind's, is refused on its own, with the reason; the binding
/// binds either way. On Linux a bot player's are refused (slice 5); a CLuaNextBot's body and
/// vision are read by the host's type information as on win64.
pub(crate) fn read(image: &Image, base: u64) -> Actors {
    let mut vtable = [0; 3];
    let tables = KINDS.map(|kind| {
        if let Some(why) = kind.unverified() {
            return Err(why.to_string());
        }
        #[cfg(not(windows))]
        if Abi::HOST == Abi::Itanium {
            return Err(PLAYERS_UNBOUND.to_string());
        }
        let found = HostRtti
            .vtables(image, kind.class())
            .map_err(|_| format!("{} is not in {SERVER}", kind.rtti()))?;
        let rva = found.first().map(|t| t.rva).ok_or("no vtable")?;
        let own = image.slots(rva);
        if own.len() != kind.slots() {
            return Err(format!(
                "{} has {} slots, not {}",
                kind.rtti(),
                own.len(),
                kind.slots()
            ));
        }
        vtable[kind.index()] = base as usize + rva;
        Ok(own.iter().map(|rva| base as usize + rva).collect())
    });
    let mut npc_vtable = [0; 3];
    let npc_tables = KINDS.map(|kind| {
        let (kind_class, slots) = kind.npc().ok_or("a CLuaNextBot's locomotion is its own")?;
        let class = HostRtti.name(kind_class);
        let found = HostRtti
            .vtables(image, kind_class)
            .map_err(|_| format!("{class} is not in {SERVER}"))?;
        let rva = found.first().map(|t| t.rva).ok_or("no vtable")?;
        let own = image.slots(rva);
        if own.len() != slots {
            return Err(format!("{class} has {} slots, not {slots}", own.len()));
        }
        npc_vtable[kind.index()] = base as usize + rva;
        Ok(own.iter().map(|rva| base as usize + rva).collect())
    });
    Actors {
        tables,
        vtable,
        npc_tables,
        npc_vtable,
        entries: HashMap::new(),
        next_id: 0,
        free_ids: Vec::new(),
    }
}

/// Keeps the Lua table at `table` and the entity at `player` in the registry, under an id of
/// their own, to be called (`ask`) until `unkeep`.
pub(crate) unsafe fn keep(l: L, table: c_int, player: c_int) -> u32 {
    let b = binding();
    let api = api();
    let id = {
        let mut actors = b.actors.borrow_mut();
        actors.free_ids.pop().unwrap_or_else(|| {
            actors.next_id += 1;
            actors.next_id
        })
    };
    let top = (api.gettop)(l);
    push_actors(l);
    (api.pushvalue)(l, table);
    (api.rawseti)(l, -2, id as c_int * 2);
    (api.pushvalue)(l, player);
    (api.rawseti)(l, -2, id as c_int * 2 + 1);
    (api.settop)(l, top);
    id
}

/// What `keep` kept under `id` is let go, as the binding closes or the entity is removed; a
/// call after the binding has gone does nothing.
pub(crate) unsafe fn unkeep(id: u32) {
    let Some(b) = crate::engine::binding_open() else {
        return;
    };
    let (l, api) = (b.lua, api());
    let top = (api.gettop)(l);
    push_actors(l);
    for at in [id * 2, id * 2 + 1] {
        (api.pushnil)(l);
        (api.rawseti)(l, -2, at as c_int);
    }
    (api.settop)(l, top);
    b.actors.borrow_mut().free_ids.push(id);
}

/// The registry's table of actors.
pub(crate) unsafe fn open(l: L) {
    (api().createtable)(l, 0, 0);
    (api().setfield)(l, REGISTRY, ACTORS.as_ptr());
}

unsafe fn push_actors(l: L) {
    (api().getfield)(l, REGISTRY, ACTORS.as_ptr());
}

// The hooks ------------------------------------------------------------------------------

fn slot_of(index: usize) -> &'static Slot {
    &actors::SLOTS[index]
}

/// The slot of the component at `this` as its class has it, to answer what its actor left
/// to it.
unsafe fn base_slot(slot: &Slot, this: usize) -> usize {
    let at = actors::index_for(Abi::HOST, slot);
    match binding().actors.borrow().entries.get(&this) {
        Some(entry) => match at.and_then(|at| entry.base.get(at)) {
            Some(own) => *own,
            None => unreachable!("a hook is installed only at a slot its class has"),
        },
        None => unreachable!("a hook is called only on a component taken by an actor"),
    }
}

/// A Lua table answering as a component (`engine.Actor`): by its id, its table and player
/// are in the registry; `defined`, the methods it had when it was made an actor.
struct LuaActor {
    id: u32,
    defined: Vec<&'static str>,
}

impl LuaActor {
    fn answers(&self, name: &str) -> bool {
        self.defined.contains(&name)
    }

    fn any(&self, name: &'static str, call: Call<'_>, want: Want) -> Option<Reply> {
        // SAFETY: an actor is asked only from a hook, on Lua's thread, while the binding is open.
        unsafe {
            ask(
                self.id,
                name,
                |l| push_call(l, call),
                |l| match want {
                    Want::Handled => truthy(l).filter(|done| *done).map(|_| Reply::Handled),
                    Want::Bool => truthy(l).map(Reply::Bool),
                    Want::Float => number(l).map(|n| Reply::Float(n as f32)),
                    Want::Int => number(l).map(|n| Reply::Int(n as i64 as i32)),
                },
            )
        }
    }
}

macro_rules! lua_component {
    ($($trait:ident)*) => {$(
        impl component::$trait for LuaActor {
            fn answers(&self, name: &str) -> bool {
                LuaActor::answers(self, name)
            }
            fn any(&self, name: &'static str, call: Call<'_>, want: Want) -> Option<Reply> {
                LuaActor::any(self, name, call, want)
            }
        }
    )*};
}
lua_component!(Locomotion Body Vision);

/// A Lua table as the actor of a component of `kind`.
fn lua_actor(kind: Kind, id: u32, defined: Vec<&'static str>) -> Actor {
    let table = Rc::new(LuaActor { id, defined });
    match kind {
        Kind::Locomotion => Actor::Locomotion(table),
        Kind::Body => Actor::Body(table),
        Kind::Vision => Actor::Vision(table),
    }
}

/// Pushes a call's arguments, as the engine passed them; how many.
unsafe fn push_call(l: L, call: Call<'_>) -> c_int {
    match call {
        Call::Nothing => 0,
        Call::Float(value) => {
            push_number(l, value as f64);
            1
        }
        Call::Int(value) => {
            push_number(l, value as f64);
            1
        }
        Call::Vector(at) => {
            push_vector(l, &at.0);
            1
        }
        Call::VectorFloat(at, value) => {
            push_vector(l, &at.0);
            push_number(l, value as f64);
            2
        }
        Call::Entity(entity) => {
            push_entity(l, entity.map_or(0, Entity::raw));
            1
        }
        Call::EntityInt(entity, value) => {
            push_entity(l, entity.map_or(0, Entity::raw));
            push_number(l, value as f64);
            2
        }
        Call::IntUint(a, b) => {
            push_number(l, a as f64);
            push_number(l, b as f64);
            2
        }
        Call::AimEntity(subject, priority, duration, reason) => {
            push_entity(l, subject.map_or(0, Entity::raw));
            1 + push_aim(l, priority, duration, reason)
        }
        Call::AimVector(at, priority, duration, reason) => {
            push_vector(l, &at.0);
            1 + push_aim(l, priority, duration, reason)
        }
    }
}

/// Calls the method `name` of the Lua actor `id`, protected, with `args` pushed after the
/// table and the player; then `read` reads its answer, nil being None. None as well when the
/// method is gone or it failed (reported).
pub(crate) unsafe fn ask<R>(
    id: u32,
    name: &str,
    args: impl FnOnce(L) -> c_int,
    read: impl FnOnce(L) -> Option<R>,
) -> Option<R> {
    let id = id as c_int;
    let (l, api) = (binding().lua, api());
    let top = (api.gettop)(l);
    (api.getfield)(l, foundation::lua::GLOBALSINDEX, c"debug".as_ptr());
    (api.getfield)(l, -1, c"traceback".as_ptr());
    (api.remove)(l, -2);
    let handler = (api.gettop)(l);
    push_actors(l);
    (api.rawgeti)(l, -1, id * 2);
    let table = (api.gettop)(l);
    push_str(l, name);
    (api.gettable)(l, table);
    if (api.type_of)(l, -1) != TFUNCTION {
        (api.settop)(l, top);
        return None;
    }
    (api.pushvalue)(l, table);
    (api.rawgeti)(l, table - 1, id * 2 + 1);
    let count = args(l);
    let answer = if (api.pcall)(l, count + 2, 1, handler) != 0 {
        (api.getfield)(l, foundation::lua::GLOBALSINDEX, c"ErrorNoHalt".as_ptr());
        (api.pushvalue)(l, -2);
        push_str(l, "\n");
        (api.call)(l, 2, 0);
        None
    } else if (api.type_of)(l, -1) == TNIL {
        None
    } else {
        read(l)
    };
    (api.settop)(l, top);
    answer
}

/// The actor of the component at `this`, asked `call` for `slot`: cloned out of the actors
/// first, so a component answering may re-enter the binding. None when it has none.
unsafe fn dispatch<R: Returned>(this: usize, slot: &Slot, call: Call<'_>) -> Option<R> {
    let actor = binding().actors.borrow().entries.get(&this)?.actor.clone();
    actor.dispatch(slot.index, call).and_then(R::from_reply)
}

/// What a hook answers: its actor's (`asked`), else the component's own (`own`), which also
/// answers for a panic.
unsafe fn answer<R>(
    slot: &'static Slot,
    asked: impl FnOnce() -> Option<R>,
    own: impl Fn() -> R,
) -> R {
    guard(slot.name, || asked().unwrap_or_else(&own), &own)
}

pub(crate) fn truthy(l: L) -> Option<bool> {
    // SAFETY: called by ask on Lua's thread, with the answer at the top
    Some(unsafe { (api().toboolean)(l, -1) } != 0)
}

pub(crate) fn number(l: L) -> Option<f64> {
    // SAFETY: called by ask on Lua's thread, with the answer at the top
    unsafe { ((api().type_of)(l, -1) == TNUMBER).then(|| (api().tonumber)(l, -1)) }
}

unsafe fn push_number(l: L, n: f64) {
    (api().pushnumber)(l, n);
}

unsafe extern "C" fn void<const I: usize>(this: usize) {
    let slot = slot_of(I);
    let call = if slot.index == actors::UPDATE {
        // what INextBot::Update computed for the component
        Call::Float(*((this + COMPONENT_INTERVAL) as *const f32))
    } else {
        Call::Nothing
    };
    let own = || {
        let own: unsafe extern "C" fn(usize) = std::mem::transmute(base_slot(slot, this));
        own(this)
    };
    answer(slot, || dispatch::<()>(this, slot, call), own)
}

unsafe extern "C" fn boolean<const I: usize>(this: usize) -> bool {
    let slot = slot_of(I);
    let own = || {
        let own: unsafe extern "C" fn(usize) -> bool = std::mem::transmute(base_slot(slot, this));
        own(this)
    };
    answer(slot, || dispatch(this, slot, Call::Nothing), own)
}

unsafe extern "C" fn float<const I: usize>(this: usize) -> f32 {
    let slot = slot_of(I);
    let own = || {
        let own: unsafe extern "C" fn(usize) -> f32 = std::mem::transmute(base_slot(slot, this));
        own(this)
    };
    answer(slot, || dispatch(this, slot, Call::Nothing), own)
}

unsafe extern "C" fn int<const I: usize>(this: usize) -> i32 {
    let slot = slot_of(I);
    let own = || {
        let own: unsafe extern "C" fn(usize) -> i32 = std::mem::transmute(base_slot(slot, this));
        own(this)
    };
    answer(slot, || dispatch(this, slot, Call::Nothing), own)
}

unsafe extern "C" fn void_float<const I: usize>(this: usize, value: f32) {
    let slot = slot_of(I);
    let own = || {
        let own: unsafe extern "C" fn(usize, f32) = std::mem::transmute(base_slot(slot, this));
        own(this, value)
    };
    answer(slot, || dispatch::<()>(this, slot, Call::Float(value)), own)
}

unsafe extern "C" fn void_int<const I: usize>(this: usize, value: i32) {
    let slot = slot_of(I);
    let own = || {
        let own: unsafe extern "C" fn(usize, i32) = std::mem::transmute(base_slot(slot, this));
        own(this, value)
    };
    answer(slot, || dispatch::<()>(this, slot, Call::Int(value)), own)
}

unsafe extern "C" fn void_vector<const I: usize>(this: usize, at: *const [f32; 3]) {
    let slot = slot_of(I);
    let own = || {
        let own: unsafe extern "C" fn(usize, *const [f32; 3]) =
            std::mem::transmute(base_slot(slot, this));
        own(this, at)
    };
    answer(
        slot,
        || dispatch::<()>(this, slot, Call::Vector(Vector(*at))),
        own,
    )
}

unsafe extern "C" fn void_vector_float<const I: usize>(
    this: usize,
    at: *const [f32; 3],
    value: f32,
) {
    let slot = slot_of(I);
    let own = || {
        let own: unsafe extern "C" fn(usize, *const [f32; 3], f32) =
            std::mem::transmute(base_slot(slot, this));
        own(this, at, value)
    };
    answer(
        slot,
        || dispatch::<()>(this, slot, Call::VectorFloat(Vector(*at), value)),
        own,
    )
}

unsafe extern "C" fn bool_vector<const I: usize>(this: usize, at: *const [f32; 3]) -> bool {
    let slot = slot_of(I);
    let own = || {
        let own: unsafe extern "C" fn(usize, *const [f32; 3]) -> bool =
            std::mem::transmute(base_slot(slot, this));
        own(this, at)
    };
    answer(
        slot,
        || dispatch(this, slot, Call::Vector(Vector(*at))),
        own,
    )
}

/// One entity, and a pointer after it that an actor is not told (`visibleSpot`), passed on as
/// it came: a slot without it ignores the register.
unsafe extern "C" fn bool_entity<const I: usize>(this: usize, entity: usize, extra: usize) -> bool {
    let slot = slot_of(I);
    let own = || {
        let own: unsafe extern "C" fn(usize, usize, usize) -> bool =
            std::mem::transmute(base_slot(slot, this));
        own(this, entity, extra)
    };
    answer(
        slot,
        || dispatch(this, slot, Call::Entity(Entity::from_raw(entity))),
        own,
    )
}

unsafe extern "C" fn bool_entity_int<const I: usize>(
    this: usize,
    entity: usize,
    value: i32,
) -> bool {
    let slot = slot_of(I);
    let own = || {
        let own: unsafe extern "C" fn(usize, usize, i32) -> bool =
            std::mem::transmute(base_slot(slot, this));
        own(this, entity, value)
    };
    answer(
        slot,
        || dispatch(this, slot, Call::EntityInt(Entity::from_raw(entity), value)),
        own,
    )
}

unsafe extern "C" fn bool_int_int<const I: usize>(this: usize, a: i32, b: u32) -> bool {
    let slot = slot_of(I);
    let own = || {
        let own: unsafe extern "C" fn(usize, i32, u32) -> bool =
            std::mem::transmute(base_slot(slot, this));
        own(this, a, b)
    };
    answer(slot, || dispatch(this, slot, Call::IntUint(a, b)), own)
}

unsafe extern "C" fn bool_int<const I: usize>(this: usize, value: i32) -> bool {
    let slot = slot_of(I);
    let own = || {
        let own: unsafe extern "C" fn(usize, i32) -> bool =
            std::mem::transmute(base_slot(slot, this));
        own(this, value)
    };
    answer(slot, || dispatch(this, slot, Call::Int(value)), own)
}

unsafe extern "C" fn float_int<const I: usize>(this: usize, value: i32) -> f32 {
    let slot = slot_of(I);
    let own = || {
        let own: unsafe extern "C" fn(usize, i32) -> f32 =
            std::mem::transmute(base_slot(slot, this));
        own(this, value)
    };
    answer(slot, || dispatch(this, slot, Call::Int(value)), own)
}

/// The aim's priority, duration and reason after what it aims at. A reply the caller waits on
/// is the component's own to give: an actor that handles the aim gives none.
unsafe fn push_aim(l: L, priority: i32, duration: f32, reason: Option<&CStr>) -> c_int {
    push_number(l, priority as f64);
    push_number(l, duration as f64);
    match reason {
        Some(reason) => push_str(l, &reason.to_string_lossy()),
        None => (api().pushnil)(l),
    }
    3
}

/// The engine's reason, which may be none.
unsafe fn reason_at<'a>(reason: *const c_char) -> Option<&'a CStr> {
    (!reason.is_null()).then(|| CStr::from_ptr(reason))
}

unsafe extern "C" fn aim_entity<const I: usize>(
    this: usize,
    subject: usize,
    priority: i32,
    duration: f32,
    reply: usize,
    reason: *const c_char,
) {
    let slot = slot_of(I);
    let call = Call::AimEntity(
        Entity::from_raw(subject),
        priority,
        duration,
        reason_at(reason),
    );
    let own = || {
        let own: unsafe extern "C" fn(usize, usize, i32, f32, usize, *const c_char) =
            std::mem::transmute(base_slot(slot, this));
        own(this, subject, priority, duration, reply, reason)
    };
    answer(slot, || dispatch::<()>(this, slot, call), own)
}

unsafe extern "C" fn aim_vector<const I: usize>(
    this: usize,
    at: *const [f32; 3],
    priority: i32,
    duration: f32,
    reply: usize,
    reason: *const c_char,
) {
    let slot = slot_of(I);
    let call = Call::AimVector(Vector(*at), priority, duration, reason_at(reason));
    let own = || {
        let own: unsafe extern "C" fn(usize, *const [f32; 3], i32, f32, usize, *const c_char) =
            std::mem::transmute(base_slot(slot, this));
        own(this, at, priority, duration, reply, reason)
    };
    answer(slot, || dispatch::<()>(this, slot, call), own)
}

/// The hook for the slot at `I` in `actors::SLOTS`, by its shape.
fn hook<const I: usize>() -> usize {
    match actors::SLOTS[I].shape {
        Shape::Void => void::<I> as *const () as usize,
        Shape::Bool => boolean::<I> as *const () as usize,
        Shape::Float => float::<I> as *const () as usize,
        Shape::Int => int::<I> as *const () as usize,
        Shape::VoidFloat => void_float::<I> as *const () as usize,
        Shape::VoidInt => void_int::<I> as *const () as usize,
        Shape::VoidVector => void_vector::<I> as *const () as usize,
        Shape::VoidVectorFloat => void_vector_float::<I> as *const () as usize,
        Shape::BoolVector => bool_vector::<I> as *const () as usize,
        Shape::BoolEntity => bool_entity::<I> as *const () as usize,
        Shape::BoolEntityInt => bool_entity_int::<I> as *const () as usize,
        Shape::BoolIntInt => bool_int_int::<I> as *const () as usize,
        Shape::FloatInt => float_int::<I> as *const () as usize,
        Shape::BoolInt => bool_int::<I> as *const () as usize,
        Shape::AimEntity => aim_entity::<I> as *const () as usize,
        Shape::AimVector => aim_vector::<I> as *const () as usize,
    }
}

macro_rules! hooks {
    ($($i:literal)*) => { [$(hook::<$i> as fn() -> usize),*] };
}

/// Every slot's hook, by its place in `actors::SLOTS`.
const HOOKS: [fn() -> usize; 71] = hooks!(
    0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 32 33
    34 35 36 37 38 39 40 41 42 43 44 45 46 47 48 49 50 51 52 53 54 55 56 57 58 59 60 61 62 63 64
    65 66 67 68 69 70
);
const _: () = assert!(HOOKS.len() == actors::SLOTS.len());

/// The component at `this` is being destroyed (~INextBot deletes its components): its actor
/// goes, and its own destructor runs, as `how` asks, the host's way.
unsafe fn destroy_component(this: usize, how: Teardown) -> usize {
    let b = binding();
    let own = b
        .actors
        .borrow()
        .entries
        .get(&this)
        .and_then(|entry| Destructors::host(&entry.base));
    guard("actor destructor", || release(b, this), || ());
    let Some(own) = own else {
        unreachable!("a destructor hook is called only on a component taken by an actor")
    };
    abi::destroy(Abi::HOST, this, own, how)
}

/// MSVC's scalar deleting destructor: `flags` say whether to free.
unsafe extern "C" fn destructor(this: usize, flags: u32) -> usize {
    destroy_component(this, Teardown::from_flags(flags))
}

/// Itanium's complete destructor (D1).
unsafe extern "C" fn destructor_in_place(this: usize) {
    destroy_component(this, Teardown::InPlace);
}

/// Itanium's deleting destructor (D0).
unsafe extern "C" fn destructor_and_free(this: usize) {
    destroy_component(this, Teardown::AndFree);
}

/// The hooks a component's destructor slots take, the host's (`actors::destructors_for`).
fn destructor_hooks() -> Vec<(usize, usize)> {
    let hooks: &[usize] = match Abi::HOST {
        Abi::Msvc => &[destructor as *const () as usize],
        Abi::Itanium => &[
            destructor_in_place as *const () as usize,
            destructor_and_free as *const () as usize,
        ],
    };
    actors::destructors_for(Abi::HOST)
        .iter()
        .copied()
        .zip(hooks.iter().copied())
        .collect()
}

/// Each planned slot's hook at its slot in the host's vtable, then the destructors'.
fn hooks_for(planned: &[&'static Slot]) -> Vec<(usize, usize)> {
    let mut hooks: Vec<(usize, usize)> = planned
        .iter()
        .filter_map(|slot| {
            let at = actors::SLOTS.iter().position(|s| s == *slot)?;
            Some((actors::index_for(Abi::HOST, slot)?, HOOKS[at]()))
        })
        .collect();
    hooks.extend(destructor_hooks());
    hooks
}

/// The component at `this` is its own again, its Lua table and player let go.
unsafe fn release(b: &Binding, this: usize) {
    let Some(entry) = b.actors.borrow_mut().entries.remove(&this) else {
        return;
    };
    *(this as *mut usize) = entry.restore;
    let Some(id) = entry.id else {
        return;
    };
    let (l, api) = (b.lua, api());
    let top = (api.gettop)(l);
    push_actors(l);
    for at in [id * 2, id * 2 + 1] {
        (api.pushnil)(l);
        (api.rawseti)(l, -2, at as c_int);
    }
    (api.settop)(l, top);
    b.actors.borrow_mut().free_ids.push(id);
}

/// A player is removed: its components are their own again before ~INextBot runs.
pub(crate) unsafe fn entity_removed(b: &Binding, entity: usize) {
    let taken: Vec<usize> = b
        .actors
        .borrow()
        .entries
        .iter()
        .filter(|(_, e)| e.entity == entity)
        .map(|(&at, _)| at)
        .collect();
    for at in taken {
        release(b, at);
    }
}

/// The code the hooks point at is about to unload: every component its own again.
pub(crate) unsafe fn close(b: &Binding) {
    let taken: Vec<usize> = b.actors.borrow().entries.keys().copied().collect();
    for at in taken {
        release(b, at);
    }
}

// What Lua calls -------------------------------------------------------------------------

/// The player at 1's component of the kind named at 2, and the kind: a Lua error naming what
/// did not check out.
unsafe fn component_at(l: L) -> (usize, usize, Kind) {
    let b = binding();
    let Some(kind) = string_at(l, 2).and_then(Kind::parse) else {
        raise_where(
            l,
            "an actor is \"locomotion\", \"body\" or \"vision\"".into(),
        )
    };
    let refused = b.actors.borrow().tables[kind.index()]
        .as_ref()
        .err()
        .cloned();
    if let Some(why) = refused {
        raise_where(
            l,
            format!(
                "a bot player's {} has no actor on this binary: {why}",
                kind.name()
            ),
        );
    }
    let (entity, entindex) = entity_at(l, 1);
    if entity == 0 || *(entity as *const usize) != b.player_vtable {
        raise_where(
            l,
            format!("entity {entindex} is not a bot player (NextBotPlayer)"),
        );
    }
    let nextbot = entity + b.player_nextbot_offset;
    let get: unsafe extern "C" fn(usize) -> usize =
        std::mem::transmute(*(*(nextbot as *const *const usize)).add(kind.accessor()));
    let component = get(nextbot);
    let vtable = if component == 0 {
        0
    } else {
        *(component as *const usize)
    };
    let actors = b.actors.borrow();
    let ours = actors
        .entries
        .get(&component)
        .is_some_and(|e| e.vtable.as_ptr() as usize == vtable);
    let plain = vtable == actors.vtable[kind.index()];
    drop(actors);
    if !plain && !ours {
        raise_where(
            l,
            format!(
                "player {entindex}'s {} is not a plain {}",
                kind.name(),
                kind.rtti()
            ),
        );
    }
    (entity, component, kind)
}

unsafe fn push_names(l: L, names: &[&str]) {
    (api().createtable)(l, names.len() as c_int, 0);
    for (place, name) in names.iter().enumerate() {
        push_str(l, name);
        (api().rawseti)(l, -2, place as c_int + 1);
    }
}

/// engine.Actor(ply, kind, table) -> the names it took: the bot player's component of `kind`
/// ("locomotion", "body", "vision") answers from `table` (`actors::SLOTS`), whose methods are
/// called (table, ply, ...). Only the methods `table` defines now are taken: actor it again
/// after adding one. Giving it an actor again replaces its actor. A kind this binary has no
/// actor for is refused, saying why (`engine.actor_refused`).
pub(crate) unsafe extern "C-unwind" fn actor(l: L) -> c_int {
    let api = api();
    (api.settop)(l, 3);
    (api.checktype)(l, 3, TTABLE);
    let (entity, component, kind) = component_at(l);
    let b = binding();
    release(b, component);
    let planned = actors::plan(kind, |name| {
        push_str(l, name);
        (api.gettable)(l, 3);
        let defined = (api.type_of)(l, -1) == TFUNCTION;
        (api.settop)(l, 3);
        defined
    });
    let hooks = hooks_for(&planned);
    let composed = match &b.actors.borrow().tables[kind.index()] {
        Ok(table) => actors::compose(kind, table, &hooks).map(|vtable| (vtable, table.clone())),
        Err(_) => None,
    };
    let Some((vtable, base)) = composed else {
        raise_where(l, format!("{}'s vtable is not as read", kind.rtti()))
    };
    let restore = b.actors.borrow().vtable[kind.index()];
    let id = {
        let mut actors = b.actors.borrow_mut();
        actors.free_ids.pop().unwrap_or_else(|| {
            actors.next_id += 1;
            actors.next_id
        })
    };
    push_actors(l);
    (api.pushvalue)(l, 3);
    (api.rawseti)(l, -2, id as c_int * 2);
    (api.pushvalue)(l, 1);
    (api.rawseti)(l, -2, id as c_int * 2 + 1);
    (api.settop)(l, 3);
    let names: Vec<&'static str> = planned.iter().map(|s| s.name).collect();
    *(component as *mut usize) = vtable.as_ptr() as usize;
    b.actors.borrow_mut().entries.insert(
        component,
        Entry {
            id: Some(id),
            kind,
            entity,
            vtable,
            base,
            restore,
            names: names.clone(),
            actor: lua_actor(kind, id, names.clone()),
        },
    );
    push_names(l, &names);
    1
}

/// A CLuaNextBot's body or vision, at `component` (`entity`'s `GetBodyInterface` or
/// `GetVisionInterface`), answers from `actor`, a component in Rust, in every slot it answers;
/// the rest stay the class's own (`CLuaNextBotBody`, `CLuaNextBotVision`). The names it took.
/// Refused, saying why, when the kind is not read from this binary, the component is not the
/// class's plain one, or the actor is of another kind.
///
/// # Safety
/// `component` must be the live component of `kind` of the CLuaNextBot at `entity`, on Lua's
/// thread; the actor is let go with the entity (`entity_removed`) or unload (`close`).
pub(crate) unsafe fn adopt(
    b: &Binding,
    entity: usize,
    kind: Kind,
    component: usize,
    actor: Actor,
) -> Result<Vec<&'static str>, String> {
    if actor.kind() != kind {
        return Err(format!(
            "a {} actor cannot answer a {}",
            actor.kind().name(),
            kind.name()
        ));
    }
    let (base, restore) = {
        let actors = b.actors.borrow();
        let table = actors.npc_tables[kind.index()]
            .as_ref()
            .map_err(Clone::clone)?;
        (table.clone(), actors.npc_vtable[kind.index()])
    };
    let vtable = *(component as *const usize);
    let ours = b
        .actors
        .borrow()
        .entries
        .get(&component)
        .is_some_and(|e| e.vtable.as_ptr() as usize == vtable);
    if vtable != restore && !ours {
        return Err(format!(
            "the bot's {} is not a plain CLuaNextBot{}",
            kind.name(),
            kind.npc_name()
        ));
    }
    release(b, component);
    let planned = actors::plan(kind, |name| actor.answers(name));
    let hooks = hooks_for(&planned);
    let (_, slots) = kind.npc().ok_or("a CLuaNextBot's locomotion is its own")?;
    let composed = actors::compose_over(&base, slots, &hooks)
        .ok_or_else(|| format!("CLuaNextBot{}'s vtable is not as read", kind.npc_name()))?;
    let names: Vec<&'static str> = planned.iter().map(|s| s.name).collect();
    *(component as *mut usize) = composed.as_ptr() as usize;
    b.actors.borrow_mut().entries.insert(
        component,
        Entry {
            id: None,
            kind,
            entity,
            vtable: composed,
            base,
            restore,
            names: names.clone(),
            actor,
        },
    );
    Ok(names)
}

/// A bot player's component of `kind`, `entity`'s through its INextBot's getter: the engine
/// makes it the first time it is asked.
///
/// # Safety
/// `entity` must be a live NextBot player (`binding().player_vtable`), on Lua's thread.
pub(crate) unsafe fn player_component(entity: usize, kind: Kind) -> usize {
    let nextbot = entity + binding().player_nextbot_offset;
    let get: unsafe extern "C" fn(usize) -> usize =
        std::mem::transmute(*(*(nextbot as *const *const usize)).add(kind.accessor()));
    get(nextbot)
}

/// A bot player's component of `kind`, at `component`, answers from `actor`, a component in
/// Rust, in every slot it answers; the rest stay the plain component's own, as `engine.Actor`
/// gives it a Lua actor. The names it took. Refused, saying why, when the kind is not read from
/// this binary, the component is neither plain nor already ours, or the actor is of another
/// kind.
///
/// # Safety
/// `component` must be the live component of `kind` of the bot player at `entity`
/// (`player_component`), on Lua's thread; the actor is let go with the entity
/// (`entity_removed`), on unload (`close`) or `unadopt`.
pub(crate) unsafe fn adopt_player(
    b: &Binding,
    entity: usize,
    kind: Kind,
    component: usize,
    actor: Actor,
) -> Result<Vec<&'static str>, String> {
    if actor.kind() != kind {
        return Err(format!(
            "a {} actor cannot answer a {}",
            actor.kind().name(),
            kind.name()
        ));
    }
    let (base, restore) = {
        let actors = b.actors.borrow();
        let table = actors.tables[kind.index()].as_ref().map_err(Clone::clone)?;
        (table.clone(), actors.vtable[kind.index()])
    };
    let vtable = *(component as *const usize);
    let ours = b
        .actors
        .borrow()
        .entries
        .get(&component)
        .is_some_and(|e| e.vtable.as_ptr() as usize == vtable);
    if vtable != restore && !ours {
        return Err(format!(
            "the bot player's {} is not a plain {}",
            kind.name(),
            kind.rtti()
        ));
    }
    release(b, component);
    let planned = actors::plan(kind, |name| actor.answers(name));
    let hooks = hooks_for(&planned);
    let composed = actors::compose(kind, &base, &hooks)
        .ok_or_else(|| format!("{}'s vtable is not as read", kind.rtti()))?;
    let names: Vec<&'static str> = planned.iter().map(|s| s.name).collect();
    *(component as *mut usize) = composed.as_ptr() as usize;
    b.actors.borrow_mut().entries.insert(
        component,
        Entry {
            id: None,
            kind,
            entity,
            vtable: composed,
            base,
            restore,
            names: names.clone(),
            actor,
        },
    );
    Ok(names)
}

/// The component at `component` answers for itself again: its actor let go, if it has one.
///
/// # Safety
/// On Lua's thread, `component` a live component or one the binding no longer holds.
pub(crate) unsafe fn unadopt(b: &Binding, component: usize) {
    release(b, component);
}

/// engine.Unactor(ply, kind) -> whether it had an actor: the component answers for itself again.
pub(crate) unsafe extern "C-unwind" fn unactor(l: L) -> c_int {
    let (_, component, _) = component_at(l);
    let b = binding();
    let had = b.actors.borrow().entries.contains_key(&component);
    release(b, component);
    (api().pushboolean)(l, had as c_int);
    1
}

/// engine.Actors(ply) -> { locomotion = { names }, ... }: what each component with an actor of the
/// player's answers from Lua.
pub(crate) unsafe extern "C-unwind" fn actors(l: L) -> c_int {
    let (entity, _) = entity_at(l, 1);
    let api = api();
    let taken: Vec<(Kind, Vec<&'static str>)> = binding()
        .actors
        .borrow()
        .entries
        .values()
        .filter(|e| e.entity == entity)
        .map(|e| (e.kind, e.names.clone()))
        .collect();
    (api.createtable)(l, 0, 3);
    for (kind, names) in taken {
        push_str(l, kind.name());
        push_names(l, &names);
        (api.rawset)(l, -3);
    }
    1
}

/// On the engine table at the top: `actor_refused`, by kind, why that kind has no actor on
/// this binary; absent when every kind is.
pub(crate) unsafe fn publish_refusal(l: L, actors: &Actors) {
    let api = api();
    let refused: Vec<(Kind, &str)> = KINDS
        .into_iter()
        .filter_map(|kind| {
            actors.tables[kind.index()]
                .as_ref()
                .err()
                .map(|why| (kind, why.as_str()))
        })
        .collect();
    if refused.is_empty() {
        return;
    }
    (api.createtable)(l, 0, refused.len() as c_int);
    for (kind, why) in refused {
        push_str(l, why);
        (api.setfield)(
            l,
            -2,
            std::ffi::CString::new(kind.name())
                .unwrap_or_default()
                .as_ptr(),
        );
    }
    (api.setfield)(l, -2, c"actor_refused".as_ptr());
}

// the one test reads linux64's server.so
#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::error::Error;

    /// GMod's linux64 server.so, when NEXTSOLDIER_SERVER_SO names it: a CLuaNextBot's body and
    /// vision read by the host's type information, each with the host's slot count, and a bot
    /// player's components refused, naming the slice that binds them.
    #[test]
    fn test_read_server_so_reads_a_cluanextbots_parts_and_refuses_a_players(
    ) -> Result<(), Box<dyn Error>> {
        let Some(file) = crate::memory::image::server_so() else {
            return Ok(());
        };
        let image = crate::memory::elf::parse_file(&file)?;
        let actors = read(&image, 0);
        for kind in [Kind::Body, Kind::Vision] {
            let (_, slots) = kind.npc().ok_or("a CLuaNextBot part")?;
            let table = actors.npc_tables[kind.index()]
                .as_ref()
                .map_err(String::as_str)?;
            assert_eq!(table.len(), slots, "{}", kind.name());
            assert_ne!(actors.npc_vtable[kind.index()], 0);
        }
        assert!(actors.npc_tables[Kind::Locomotion.index()].is_err());
        for kind in KINDS {
            assert_eq!(
                actors.tables[kind.index()]
                    .as_ref()
                    .err()
                    .map(String::as_str),
                Some(PLAYERS_UNBOUND),
                "{}",
                kind.name()
            );
        }
        Ok(())
    }
}
