//! `engine.OverrideComponent`: a bot player's `ILocomotion`, `IBody` or `IVision` answering from a
//! `component::Implementation`, through a copy of its vtable with the slots the implementation
//! answers taken (`override_component`). What a CLuaNextBotPlayer (nextbot2.player) gives its
//! components, as the binding gives a NextSoldier's intention its Behavior.
//!
//! This is the lifting only. Each slot an override may take has a hook of its own, an instance of
//! its shape's generic function named by its place in `component_slots::SLOTS`: it turns what the
//! engine passed into a `component::Call`, asks the implementation (`Implementation::dispatch`, the
//! component's typed method) and answers what it answered. None, or a panic (`hook::guard`), leaves
//! the call to the component's own slot.
//!
//! A Lua table is one kind of implementation (`LuaComponent`): it answers every slot by name,
//! calling the table's method protected with the table, the player, then the call's arguments;
//! nil (for a slot returning nothing: anything but true), a failure or a method gone is None.
//! The implementations are the binding's shared state's, borrowed only to clone one out, never
//! across a call into it.

use crate::engine::{binding, entity_at, push_entity, push_names, push_vector, Binding};
use crate::memory::hook::guard;
use crate::memory::image::Image;
use crate::memory::layout::{COMPONENT_INTERVAL, PLAYER_INEXTBOT_OFFSET};
use crate::nb_player::component::{
    self, Call, Entity, Implementation, Reply, Returned, Vector, Want,
};
use crate::nb_player::component_slots::{self, Kind, Shape, Slot, KINDS};
use foundation::lua::{api, push_str, raise_where, string_at, L, TFUNCTION, TNIL, TNUMBER, TTABLE};
use nextbot2_api::memory::platform::{self, Destructors};
use std::collections::HashMap;
use std::ffi::{c_char, c_int, CStr};
use std::rc::Rc;

const REGISTRY: c_int = -10000;
/// The overriding Lua tables and their players, two to an id, in the registry.
const COMPONENTS: &CStr = c"nextbot2.engine.components";

/// A component taken by an implementation.
struct Entry {
    /// Its Lua table's id in the registry; none for a component in Rust.
    id: Option<u32>,
    kind: Kind,
    /// The player it belongs to.
    entity: usize,
    /// Its vtable while an implementation answers for it; the component points at it.
    vtable: Box<[usize]>,
    /// The component's own slots: what its class's vtable held, for the slots it left alone.
    base: Box<[usize]>,
    /// The vtable it points at again when it is its own: its class's.
    restore: usize,
    /// The methods it took, in vtable order.
    names: Vec<&'static str>,
    /// What answers them.
    implementation: Implementation,
    /// The destructor of the component in another binary answering them, by address
    /// (`engine::components_bind`); none for Lua's and this binary's own.
    owner: Option<usize>,
}

/// The binding's implementations: by kind, its class's own slots as the running binary has them (or
/// why that kind has no implementation) and its vtable's address; and the components taken, by
/// address.
pub(crate) struct Overridden {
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

impl Overridden {
    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// A bot player's plain component's own code for the slot at `place` of its vtable, whoever
    /// answers for the component now; none where the kind was not read or has no such slot.
    pub(crate) fn class_slot(&self, kind: Kind, place: usize) -> Option<usize> {
        self.tables[kind.index()].as_ref().ok()?.get(place).copied()
    }
}

/// Reads each kind's class from the binary: a kind not yet read from it (`Kind::verified`), or
/// whose slot count is not its kind's, is refused on its own, with the reason; the binding
/// binds either way.
pub(crate) fn read(image: &Image, base: u64) -> Overridden {
    let mut vtable = [0; 3];
    let tables = KINDS.map(|kind| {
        if let Some(why) = kind.unverified() {
            return Err(why.to_string());
        }
        let found = image
            .vtables(kind.class())
            .map_err(|_| format!("{} is not in server.dll", kind.class()))?;
        let rva = found.first().map(|t| t.0).ok_or("no vtable")?;
        let own = image.slots(rva);
        if own.len() != kind.slots() {
            return Err(format!(
                "{} has {} slots, not {}",
                kind.class(),
                own.len(),
                kind.slots()
            ));
        }
        vtable[kind.index()] = base as usize + rva;
        Ok(own.iter().map(|rva| base as usize + rva).collect())
    });
    let mut npc_vtable = [0; 3];
    let npc_tables = KINDS.map(|kind| {
        if let Some(why) = kind.unverified() {
            return Err(why.to_string());
        }
        let (class, slots) = kind.npc().ok_or("a CLuaNextBot has no class read for it")?;
        let found = image
            .vtables(class)
            .map_err(|_| format!("{class} is not in server.dll"))?;
        let rva = found.first().map(|t| t.0).ok_or("no vtable")?;
        let own = image.slots(rva);
        if own.len() != slots {
            return Err(format!("{class} has {} slots, not {slots}", own.len()));
        }
        npc_vtable[kind.index()] = base as usize + rva;
        Ok(own.iter().map(|rva| base as usize + rva).collect())
    });
    Overridden {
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
        let mut overridden = b.overridden.borrow_mut();
        overridden.free_ids.pop().unwrap_or_else(|| {
            overridden.next_id += 1;
            overridden.next_id
        })
    };
    let top = (api.gettop)(l);
    push_overridden(l);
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
    push_overridden(l);
    for at in [id * 2, id * 2 + 1] {
        (api.pushnil)(l);
        (api.rawseti)(l, -2, at as c_int);
    }
    (api.settop)(l, top);
    b.overridden.borrow_mut().free_ids.push(id);
}

/// The registry's table of implementations.
pub(crate) unsafe fn open(l: L) {
    (api().createtable)(l, 0, 0);
    (api().setfield)(l, REGISTRY, COMPONENTS.as_ptr());
}

unsafe fn push_overridden(l: L) {
    (api().getfield)(l, REGISTRY, COMPONENTS.as_ptr());
}

// The hooks ------------------------------------------------------------------------------

fn slot_of(index: usize) -> &'static Slot {
    &component_slots::SLOTS[index]
}

/// The slot of the component at `this` as its class has it, to answer what its implementation left
/// to it.
unsafe fn base_slot(slot: &Slot, this: usize) -> usize {
    match binding().overridden.borrow().entries.get(&this) {
        Some(entry) => entry.base[slot.place()],
        None => unreachable!("a hook is called only on a component overridden"),
    }
}

/// A Lua table answering as a component (`engine.OverrideComponent`): by its id, its table and
/// player are in the registry; `defined`, the methods it had when it was made an implementation.
struct LuaComponent {
    id: u32,
    defined: Vec<&'static str>,
}

impl LuaComponent {
    fn answers(&self, name: &str) -> bool {
        self.defined.contains(&name)
    }

    fn any(&self, name: &'static str, call: Call<'_>, want: Want) -> Option<Reply> {
        // SAFETY: an implementation is asked only from a hook, on Lua's thread, while the binding
        // is open.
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
                    // a table has no vector that outlives the call: the component's own
                    Want::Fixed => None,
                },
            )
        }
    }
}

macro_rules! lua_component {
    ($($trait:ident)*) => {$(
        impl component::$trait for LuaComponent {
            fn answers(&self, name: &str) -> bool {
                LuaComponent::answers(self, name)
            }
            fn any(&self, name: &'static str, call: Call<'_>, want: Want) -> Option<Reply> {
                LuaComponent::any(self, name, call, want)
            }
        }
    )*};
}
lua_component!(Locomotion Body Vision);

/// A Lua table as the implementation of a component of `kind`.
fn lua_component(kind: Kind, id: u32, defined: Vec<&'static str>) -> Implementation {
    let table = Rc::new(LuaComponent { id, defined });
    match kind {
        Kind::Locomotion => Implementation::Locomotion(table),
        Kind::Body => Implementation::Body(table),
        Kind::Vision => Implementation::Vision(table),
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
        Call::VectorVector(a, b) => {
            push_vector(l, &a.0);
            push_vector(l, &b.0);
            2
        }
        Call::VectorVectorEntity(a, b, entity) => {
            push_vector(l, &a.0);
            push_vector(l, &b.0);
            push_entity(l, entity.map_or(0, Entity::raw));
            3
        }
        // Lua has no value for an engine's ladder or area by its address: told nothing of which
        Call::Ladder(_, _) => 0,
    }
}

/// Calls the method `name` of the Lua component `id`, protected, with `args` pushed after the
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
    push_overridden(l);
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

/// The implementation of the component at `this`, asked `call` for `slot`: cloned out of the
/// overrides first, so a component answering may re-enter the binding. None when it has none.
unsafe fn dispatch<R: Returned>(this: usize, slot: &Slot, call: Call<'_>) -> Option<R> {
    let implementation = binding()
        .overridden
        .borrow()
        .entries
        .get(&this)?
        .implementation
        .clone();
    implementation
        .dispatch(slot.index, call)
        .and_then(R::from_reply)
}

/// What a hook answers: its implementation's (`asked`), else the component's own (`own`), which
/// also answers for a panic.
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
    let call = if slot.index == component_slots::UPDATE {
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

/// One entity, and a pointer after it that an implementation is not told (`visibleSpot`), passed on
/// as it came: a slot without it ignores the register.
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
/// is the component's own to give: an implementation that handles the aim gives none.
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

/// A slot answering a reference: the implementation's fixed vector, else the component's own.
unsafe extern "C" fn vector_ref<const I: usize>(this: usize) -> *const [f32; 3] {
    let slot = slot_of(I);
    let own = || {
        let own: unsafe extern "C" fn(usize) -> *const [f32; 3] =
            std::mem::transmute(base_slot(slot, this));
        own(this)
    };
    let fixed = || {
        dispatch::<&'static Vector>(this, slot, Call::Nothing)
            .map(|vector| &vector.0 as *const [f32; 3])
    };
    answer(slot, fixed, own)
}

unsafe extern "C" fn void_vector_vector<const I: usize>(
    this: usize,
    a: *const [f32; 3],
    b: *const [f32; 3],
) {
    let slot = slot_of(I);
    let own = || {
        let own: unsafe extern "C" fn(usize, *const [f32; 3], *const [f32; 3]) =
            std::mem::transmute(base_slot(slot, this));
        own(this, a, b)
    };
    let call = Call::VectorVector(Vector(*a), Vector(*b));
    answer(slot, || dispatch::<()>(this, slot, call), own)
}

unsafe extern "C" fn bool_vector_vector_entity<const I: usize>(
    this: usize,
    a: *const [f32; 3],
    b: *const [f32; 3],
    entity: usize,
) -> bool {
    let slot = slot_of(I);
    let own = || {
        let own: unsafe extern "C" fn(usize, *const [f32; 3], *const [f32; 3], usize) -> bool =
            std::mem::transmute(base_slot(slot, this));
        own(this, a, b, entity)
    };
    let call = Call::VectorVectorEntity(Vector(*a), Vector(*b), Entity::from_raw(entity));
    answer(slot, || dispatch(this, slot, call), own)
}

/// A slot told of a ladder and an area (`ClimbLadder`, `DescendLadder`): the implementation's
/// answer, else the component's own.
///
/// # Safety
/// The engine calls it through the component's vtable, `this` a component an implementation took,
/// `ladder` and `area` the engine's (a `CNavLadder` and a `CNavArea`, or null), on the game's
/// thread.
unsafe extern "C" fn void_ladder<const I: usize>(this: usize, ladder: usize, area: usize) {
    let slot = slot_of(I);
    let own = || {
        // SAFETY: `base_slot` is the slot the component's class had at this place before the
        // implementation's hook took it, a `void (const CNavLadder *, const CNavArea *)` method
        // (the slot's shape, `Shape::VoidLadder`, held to both binaries by component_slots' tests),
        // called with the arguments the engine gave the hook
        let own: unsafe extern "C" fn(usize, usize, usize) =
            std::mem::transmute(base_slot(slot, this));
        own(this, ladder, area)
    };
    answer(
        slot,
        || dispatch::<()>(this, slot, Call::Ladder(ladder, area)),
        own,
    )
}

/// The hook for the slot at `I` in `component_slots::SLOTS`, by its shape.
fn hook<const I: usize>() -> usize {
    match component_slots::SLOTS[I].shape {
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
        Shape::VectorRef => vector_ref::<I> as *const () as usize,
        Shape::VoidVectorVector => void_vector_vector::<I> as *const () as usize,
        Shape::BoolVectorVectorEntity => bool_vector_vector_entity::<I> as *const () as usize,
        Shape::VoidLadder => void_ladder::<I> as *const () as usize,
    }
}

macro_rules! hooks {
    ($($i:literal)*) => { [$(hook::<$i> as fn() -> usize),*] };
}

/// Every slot's hook, by its place in `component_slots::SLOTS`.
const HOOKS: [fn() -> usize; 78] = hooks!(
    0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 32 33
    34 35 36 37 38 39 40 41 42 43 44 45 46 47 48 49 50 51 52 53 54 55 56 57 58 59 60 61 62 63 64
    65 66 67 68 69 70 71 72 73 74 75 76 77
);
const _: () = assert!(HOOKS.len() == component_slots::SLOTS.len());

/// The hooks of the slots `planned`, each at its place in the component's vtable.
fn hooks_for(planned: &[&'static Slot]) -> Vec<(usize, usize)> {
    let hooked = |slot: &&'static Slot| {
        let at = component_slots::SLOTS.iter().position(|s| s == *slot)?;
        Some((slot.place(), HOOKS[at]()))
    };
    planned.iter().filter_map(hooked).collect()
}

/// An override's vtable for a component whose class's own is at `class_vtable`: `composed`
/// with our destructor over the class's, behind the words the class's has before its slots.
unsafe fn override_vtable(class_vtable: usize, mut composed: Box<[usize]>) -> Box<[usize]> {
    nextbot2_api::install_destructor!(composed, destructor, usize);
    platform::headed(class_vtable, &composed)
}

/// The component is being destroyed (~INextBot deletes its components): its implementation goes,
/// and its own destructor runs, freeing it when `flags` says so.
unsafe fn destructor(this: usize, flags: u32) -> usize {
    let b = binding();
    let own = b
        .overridden
        .borrow()
        .entries
        .get(&this)
        .map(|entry| Destructors::of(&entry.base));
    guard("override destructor", || release(b, this), || ());
    let Some(own) = own else {
        unreachable!("a destructor hook is called only on a component overridden")
    };
    own.run(this, flags);
    this
}

/// The component at `this` is its own again, its Lua table and player let go.
unsafe fn release(b: &Binding, this: usize) {
    let Some(entry) = b.overridden.borrow_mut().entries.remove(&this) else {
        return;
    };
    *(this as *mut usize) = entry.restore;
    let Some(id) = entry.id else {
        return;
    };
    let (l, api) = (b.lua, api());
    let top = (api.gettop)(l);
    push_overridden(l);
    for at in [id * 2, id * 2 + 1] {
        (api.pushnil)(l);
        (api.rawseti)(l, -2, at as c_int);
    }
    (api.settop)(l, top);
    b.overridden.borrow_mut().free_ids.push(id);
}

/// A player is removed: its components are their own again before ~INextBot runs.
pub(crate) unsafe fn entity_removed(b: &Binding, entity: usize) {
    let taken: Vec<usize> = b
        .overridden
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
    let taken: Vec<usize> = b.overridden.borrow().entries.keys().copied().collect();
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
            "a component is \"locomotion\", \"body\" or \"vision\"".into(),
        )
    };
    let refused = b.overridden.borrow().tables[kind.index()]
        .as_ref()
        .err()
        .cloned();
    if let Some(why) = refused {
        raise_where(
            l,
            format!(
                "a bot player's {} cannot be overridden on this binary: {why}",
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
    let nextbot = entity + PLAYER_INEXTBOT_OFFSET;
    let get: unsafe extern "C" fn(usize) -> usize =
        std::mem::transmute(*(*(nextbot as *const *const usize)).add(kind.accessor()));
    let component = get(nextbot);
    let vtable = if component == 0 {
        0
    } else {
        *(component as *const usize)
    };
    let overridden = b.overridden.borrow();
    let ours = overridden
        .entries
        .get(&component)
        .is_some_and(|e| platform::first_slot(&e.vtable) == vtable);
    let plain = vtable == overridden.vtable[kind.index()];
    drop(overridden);
    if !plain && !ours {
        raise_where(
            l,
            format!(
                "player {entindex}'s {} is not a plain {}",
                kind.name(),
                kind.class()
            ),
        );
    }
    (entity, component, kind)
}

/// engine.OverrideComponent(ply, kind, table)
///
/// Has a bot player's component answer the engine from a Lua table, whose methods are called
/// `(table, ply, ...)`. Only the methods the table defines now are taken, so a method added after
/// needs the component overridden again. Overriding it again replaces the table.
///
/// @param ply Player A bot player.
/// @param kind string "locomotion", "body" or "vision". A kind this binary cannot override is refused with a Lua error saying why, as `engine.OverrideComponentRefused` does.
/// @param table table The table it answers from.
/// @return table names The names of the methods it took.
pub(crate) unsafe extern "C-unwind" fn override_component(l: L) -> c_int {
    let api = api();
    (api.settop)(l, 3);
    (api.checktype)(l, 3, TTABLE);
    let (entity, component, kind) = component_at(l);
    let b = binding();
    release(b, component);
    let planned = component_slots::plan(kind, |name| {
        push_str(l, name);
        (api.gettable)(l, 3);
        let defined = (api.type_of)(l, -1) == TFUNCTION;
        (api.settop)(l, 3);
        defined
    });
    let hooks = hooks_for(&planned);
    let composed = match &b.overridden.borrow().tables[kind.index()] {
        Ok(table) => {
            component_slots::compose(kind, table, &hooks).map(|vtable| (vtable, table.clone()))
        }
        Err(_) => None,
    };
    let Some((vtable, base)) = composed else {
        raise_where(l, format!("{}'s vtable is not as read", kind.class()))
    };
    let restore = b.overridden.borrow().vtable[kind.index()];
    let vtable = override_vtable(restore, vtable);
    let id = {
        let mut overridden = b.overridden.borrow_mut();
        overridden.free_ids.pop().unwrap_or_else(|| {
            overridden.next_id += 1;
            overridden.next_id
        })
    };
    push_overridden(l);
    (api.pushvalue)(l, 3);
    (api.rawseti)(l, -2, id as c_int * 2);
    (api.pushvalue)(l, 1);
    (api.rawseti)(l, -2, id as c_int * 2 + 1);
    (api.settop)(l, 3);
    let names: Vec<&'static str> = planned.iter().map(|s| s.name).collect();
    *(component as *mut usize) = platform::first_slot(&vtable);
    b.overridden.borrow_mut().entries.insert(
        component,
        Entry {
            id: Some(id),
            kind,
            entity,
            vtable,
            base,
            restore,
            names: names.clone(),
            implementation: lua_component(kind, id, names.clone()),
            owner: None,
        },
    );
    push_names(l, &names);
    1
}

/// A CLuaNextBot's body or vision, at `component` (`entity`'s `GetBodyInterface` or
/// `GetVisionInterface`), answers from `implementation`, a component in Rust, in every slot it
/// answers; the rest stay the class's own (`CLuaNextBotBody`, `CLuaNextBotVision`). The names it
/// took. Refused, saying why, when the kind is not read from this binary, the component is not the
/// class's plain one, or the implementation is of another kind.
///
/// # Safety
/// `component` must be the live component of `kind` of the CLuaNextBot at `entity`, on Lua's
/// thread; the implementation is let go with the entity (`entity_removed`) or unload (`close`).
pub(crate) unsafe fn adopt(
    b: &Binding,
    entity: usize,
    kind: Kind,
    component: usize,
    implementation: Implementation,
) -> Result<Vec<&'static str>, String> {
    if implementation.kind() != kind {
        return Err(format!(
            "a {} implementation cannot answer a {}",
            implementation.kind().name(),
            kind.name()
        ));
    }
    let (base, restore) = {
        let overridden = b.overridden.borrow();
        let table = overridden.npc_tables[kind.index()]
            .as_ref()
            .map_err(Clone::clone)?;
        (table.clone(), overridden.npc_vtable[kind.index()])
    };
    let vtable = *(component as *const usize);
    let ours = b
        .overridden
        .borrow()
        .entries
        .get(&component)
        .is_some_and(|e| platform::first_slot(&e.vtable) == vtable);
    if vtable != restore && !ours {
        return Err(format!(
            "the bot's {} is not a plain {}",
            kind.name(),
            kind.npc_class_name()
        ));
    }
    release(b, component);
    let planned = component_slots::plan(kind, |name| implementation.answers(name));
    let hooks = hooks_for(&planned);
    let (_, slots) = kind.npc().ok_or("a CLuaNextBot has no class read for it")?;
    let composed = component_slots::compose_over(&base, slots, &hooks)
        .ok_or_else(|| format!("{}'s vtable is not as read", kind.npc_class_name()))?;
    let names: Vec<&'static str> = planned.iter().map(|s| s.name).collect();
    let composed = override_vtable(restore, composed);
    *(component as *mut usize) = platform::first_slot(&composed);
    b.overridden.borrow_mut().entries.insert(
        component,
        Entry {
            id: None,
            kind,
            entity,
            vtable: composed,
            base,
            restore,
            names: names.clone(),
            implementation,
            owner: None,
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
    let nextbot = entity + PLAYER_INEXTBOT_OFFSET;
    let get: unsafe extern "C" fn(usize) -> usize =
        std::mem::transmute(*(*(nextbot as *const *const usize)).add(kind.accessor()));
    get(nextbot)
}

/// A bot player's component of `kind`, at `component`, answers from `implementation`, a component
/// in Rust, in every slot it answers; the rest stay the plain component's own, as
/// `engine.OverrideComponent` gives it a Lua component. `owner` is the destructor's address of a
/// component another binary installed (`engine::components_bind`), which `owned_by` finds it by;
/// none for this binary's own. The names it took. Refused, saying why, when the kind is not read
/// from this binary, the component is neither plain nor already ours, or the implementation is of
/// another kind.
///
/// # Safety
/// `component` must be the live component of `kind` of the bot player at `entity`
/// (`player_component`), on Lua's thread; the implementation is let go with the entity
/// (`entity_removed`), on unload (`close`) or `unadopt`.
pub(crate) unsafe fn adopt_player(
    b: &Binding,
    entity: usize,
    kind: Kind,
    component: usize,
    implementation: Implementation,
    owner: Option<usize>,
) -> Result<Vec<&'static str>, String> {
    if implementation.kind() != kind {
        return Err(format!(
            "a {} implementation cannot answer a {}",
            implementation.kind().name(),
            kind.name()
        ));
    }
    let (base, restore) = {
        let overridden = b.overridden.borrow();
        let table = overridden.tables[kind.index()]
            .as_ref()
            .map_err(Clone::clone)?;
        (table.clone(), overridden.vtable[kind.index()])
    };
    let vtable = *(component as *const usize);
    let ours = b
        .overridden
        .borrow()
        .entries
        .get(&component)
        .is_some_and(|e| platform::first_slot(&e.vtable) == vtable);
    if vtable != restore && !ours {
        return Err(format!(
            "the bot player's {} is not a plain {}",
            kind.name(),
            kind.class()
        ));
    }
    release(b, component);
    let planned = component_slots::plan(kind, |name| implementation.answers(name));
    let hooks = hooks_for(&planned);
    let composed = component_slots::compose(kind, &base, &hooks)
        .ok_or_else(|| format!("{}'s vtable is not as read", kind.class()))?;
    let names: Vec<&'static str> = planned.iter().map(|s| s.name).collect();
    let composed = override_vtable(restore, composed);
    *(component as *mut usize) = platform::first_slot(&composed);
    b.overridden.borrow_mut().entries.insert(
        component,
        Entry {
            id: None,
            kind,
            entity,
            vtable: composed,
            base,
            restore,
            names: names.clone(),
            implementation,
            owner,
        },
    );
    Ok(names)
}

/// The components whose implementations `owner` (a destructor's address, `adopt_player`'s)
/// installed.
pub(crate) fn owned_by(b: &Binding, owner: usize) -> Vec<usize> {
    b.overridden
        .borrow()
        .entries
        .iter()
        .filter(|(_, e)| e.owner == Some(owner))
        .map(|(&at, _)| at)
        .collect()
}

/// The component at `component` answers for itself again: its implementation let go, if it has one.
///
/// # Safety
/// On Lua's thread, `component` a live component or one the binding no longer holds.
pub(crate) unsafe fn unadopt(b: &Binding, component: usize) {
    release(b, component);
}

/// engine.RestoreComponent(ply, kind)
///
/// Has a bot player's component answer for itself again.
///
/// @param ply Player A bot player.
/// @param kind string "locomotion", "body" or "vision".
/// @return boolean overridden Whether a table answered for it.
pub(crate) unsafe extern "C-unwind" fn restore_component(l: L) -> c_int {
    let (_, component, _) = component_at(l);
    let b = binding();
    let had = b.overridden.borrow().entries.contains_key(&component);
    release(b, component);
    (api().pushboolean)(l, had as c_int);
    1
}

/// engine.OverriddenComponents(ply)
///
/// Lists what each overridden component of a bot player answers from Lua.
///
/// @param ply Player A bot player.
/// @return table names The names each component answers from Lua, by its kind: `{ locomotion = { names }, ... }`.
pub(crate) unsafe extern "C-unwind" fn overridden_components(l: L) -> c_int {
    let (entity, _) = entity_at(l, 1);
    let api = api();
    let taken: Vec<(Kind, Vec<&'static str>)> = binding()
        .overridden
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

/// On the engine table at the top: `OverrideComponentRefused`, by kind, why that kind cannot be
/// overridden on this binary; absent when every kind can.
pub(crate) unsafe fn publish_refusal(l: L, overridden: &Overridden) {
    let api = api();
    let refused: Vec<(Kind, &str)> = KINDS
        .into_iter()
        .filter_map(|kind| {
            overridden.tables[kind.index()]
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
    // By component kind, why this binary cannot override that kind; absent where it can override
    // every kind.
    (api.setfield)(l, -2, c"OverrideComponentRefused".as_ptr());
}
