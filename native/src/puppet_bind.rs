//! `engine.Puppet`: a bot player's `ILocomotion`, `IBody` or `IVision` answering from a Lua
//! table, through a copy of its vtable with the slots the table defines taken (`puppet`).
//! What a CLuaNextBotPlayer (nextsoldier.player) gives its components, as the binding gives
//! a NextSoldier's intention its Behavior.
//!
//! Each slot a puppet may take has a hook of its own, an instance of its shape's generic
//! function named by its place in `puppet::SLOTS`: it calls the table's method protected,
//! with the table, the player, then what the engine passed, and answers what it answered; a
//! method that answers nil (one returning nothing: anything but true), fails or is gone
//! leaves the call to the component's own slot, as does a panic (`hook::guard`, the
//! component's own slot its fallback). The puppets are the binding's shared state's, borrowed
//! only between calls into Lua.

use crate::engine::{binding, entity_at, push_entity, push_vector, Binding};
use crate::hook::guard;
use crate::image::Image;
use crate::layout::{COMPONENT_INTERVAL, PLAYER_INEXTBOT_OFFSET};
use crate::puppet::{self, Kind, Shape, Slot, KINDS};
use foundation::lua::{api, push_str, raise_where, string_at, L, TFUNCTION, TNIL, TNUMBER, TTABLE};
use std::collections::HashMap;
use std::ffi::{c_char, c_int, CStr};

const REGISTRY: c_int = -10000;
/// The puppets' Lua tables and players, two to an id, in the registry.
const PUPPETS: &CStr = c"nextsoldier.engine.puppets";

/// A component taken by a puppet.
struct Entry {
    id: u32,
    kind: Kind,
    /// The player it belongs to.
    entity: usize,
    /// Its vtable while puppeted; the component points at it.
    vtable: Box<[usize]>,
    /// The methods it took, in vtable order.
    names: Vec<&'static str>,
}

/// The binding's puppets: by kind, its class's own slots as the running binary has them (or why
/// that kind is not puppeted) and its vtable's address; and the components taken, by address.
pub(crate) struct Puppets {
    tables: [Result<Box<[usize]>, String>; 3],
    vtable: [usize; 3],
    entries: HashMap<usize, Entry>,
    next_id: u32,
    free_ids: Vec<u32>,
}

impl Puppets {
    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Reads each kind's class from the binary: a kind not yet read from it (`Kind::verified`), or
/// whose slot count is not its kind's, is refused on its own, with the reason; the binding
/// binds either way.
pub(crate) fn read(image: &Image, base: u64) -> Puppets {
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
    Puppets {
        tables,
        vtable,
        entries: HashMap::new(),
        next_id: 0,
        free_ids: Vec::new(),
    }
}

/// The registry's table of puppets.
pub(crate) unsafe fn open(l: L) {
    (api().createtable)(l, 0, 0);
    (api().setfield)(l, REGISTRY, PUPPETS.as_ptr());
}

unsafe fn push_puppets(l: L) {
    (api().getfield)(l, REGISTRY, PUPPETS.as_ptr());
}

// The hooks ------------------------------------------------------------------------------

fn slot_of(index: usize) -> &'static Slot {
    &puppet::SLOTS[index]
}

/// The component's own slot, to answer what its puppet left to it.
unsafe fn base_slot(slot: &Slot) -> usize {
    match &binding().puppets.borrow().tables[slot.kind.index()] {
        Ok(table) => table[slot.index],
        Err(_) => unreachable!("a hook is installed only over a kind's table"),
    }
}

/// Calls the puppet's method for `slot` on the component at `this`, protected, with `args`
/// pushed after the table and the player; then `read` reads its answer, nil being None. None
/// as well when the component has no puppet, the method is gone or it failed (reported).
unsafe fn ask<R>(
    this: usize,
    slot: &Slot,
    args: impl FnOnce(L) -> c_int,
    read: impl FnOnce(L) -> Option<R>,
) -> Option<R> {
    let b = binding();
    let id = b.puppets.borrow().entries.get(&this)?.id as c_int;
    let (l, api) = (b.lua, api());
    let top = (api.gettop)(l);
    (api.getfield)(l, foundation::lua::GLOBALSINDEX, c"debug".as_ptr());
    (api.getfield)(l, -1, c"traceback".as_ptr());
    (api.remove)(l, -2);
    let handler = (api.gettop)(l);
    push_puppets(l);
    (api.rawgeti)(l, -1, id * 2);
    let table = (api.gettop)(l);
    push_str(l, slot.name);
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

/// What a hook answers: its puppet's (`asked`), else the component's own (`own`), which also
/// answers for a panic.
unsafe fn answer<R>(
    slot: &'static Slot,
    asked: impl FnOnce() -> Option<R>,
    own: impl Fn() -> R,
) -> R {
    guard(slot.name, || asked().unwrap_or_else(&own), &own)
}

fn none(_: L) -> c_int {
    0
}

fn truthy(l: L) -> Option<bool> {
    // SAFETY: called by ask on Lua's thread, with the answer at the top
    Some(unsafe { (api().toboolean)(l, -1) } != 0)
}

fn number(l: L) -> Option<f64> {
    // SAFETY: called by ask on Lua's thread, with the answer at the top
    unsafe { ((api().type_of)(l, -1) == TNUMBER).then(|| (api().tonumber)(l, -1)) }
}

unsafe fn push_number(l: L, n: f64) {
    (api().pushnumber)(l, n);
}

/// A method returning nothing has done all of it when it answers true.
unsafe fn handled(this: usize, slot: &Slot, args: impl FnOnce(L) -> c_int) -> Option<()> {
    (ask(this, slot, args, truthy) == Some(true)).then_some(())
}

unsafe extern "win64" fn void<const I: usize>(this: usize) {
    let slot = slot_of(I);
    let args = |l: L| {
        if slot.index != puppet::UPDATE {
            return 0;
        }
        // what INextBot::Update computed for the component
        push_number(l, *((this + COMPONENT_INTERVAL) as *const f32) as f64);
        1
    };
    let own = || {
        let own: unsafe extern "win64" fn(usize) = std::mem::transmute(base_slot(slot));
        own(this)
    };
    answer(slot, || handled(this, slot, args), own)
}

unsafe extern "win64" fn boolean<const I: usize>(this: usize) -> bool {
    let slot = slot_of(I);
    let own = || {
        let own: unsafe extern "win64" fn(usize) -> bool = std::mem::transmute(base_slot(slot));
        own(this)
    };
    answer(slot, || ask(this, slot, none, truthy), own)
}

unsafe extern "win64" fn float<const I: usize>(this: usize) -> f32 {
    let slot = slot_of(I);
    let own = || {
        let own: unsafe extern "win64" fn(usize) -> f32 = std::mem::transmute(base_slot(slot));
        own(this)
    };
    answer(
        slot,
        || ask(this, slot, none, number).map(|n| n as f32),
        own,
    )
}

unsafe extern "win64" fn int<const I: usize>(this: usize) -> i32 {
    let slot = slot_of(I);
    let own = || {
        let own: unsafe extern "win64" fn(usize) -> i32 = std::mem::transmute(base_slot(slot));
        own(this)
    };
    answer(
        slot,
        || ask(this, slot, none, number).map(|n| n as i64 as i32),
        own,
    )
}

unsafe extern "win64" fn void_float<const I: usize>(this: usize, value: f32) {
    let slot = slot_of(I);
    let args = |l: L| {
        push_number(l, value as f64);
        1
    };
    let own = || {
        let own: unsafe extern "win64" fn(usize, f32) = std::mem::transmute(base_slot(slot));
        own(this, value)
    };
    answer(slot, || handled(this, slot, args), own)
}

unsafe extern "win64" fn void_int<const I: usize>(this: usize, value: i32) {
    let slot = slot_of(I);
    let args = |l: L| {
        push_number(l, value as f64);
        1
    };
    let own = || {
        let own: unsafe extern "win64" fn(usize, i32) = std::mem::transmute(base_slot(slot));
        own(this, value)
    };
    answer(slot, || handled(this, slot, args), own)
}

unsafe extern "win64" fn void_vector<const I: usize>(this: usize, at: *const [f32; 3]) {
    let slot = slot_of(I);
    let args = |l: L| {
        push_vector(l, at);
        1
    };
    let own = || {
        let own: unsafe extern "win64" fn(usize, *const [f32; 3]) =
            std::mem::transmute(base_slot(slot));
        own(this, at)
    };
    answer(slot, || handled(this, slot, args), own)
}

unsafe extern "win64" fn void_vector_float<const I: usize>(
    this: usize,
    at: *const [f32; 3],
    value: f32,
) {
    let slot = slot_of(I);
    let args = |l: L| {
        push_vector(l, at);
        push_number(l, value as f64);
        2
    };
    let own = || {
        let own: unsafe extern "win64" fn(usize, *const [f32; 3], f32) =
            std::mem::transmute(base_slot(slot));
        own(this, at, value)
    };
    answer(slot, || handled(this, slot, args), own)
}

unsafe extern "win64" fn bool_vector<const I: usize>(this: usize, at: *const [f32; 3]) -> bool {
    let slot = slot_of(I);
    let args = |l: L| {
        push_vector(l, at);
        1
    };
    let own = || {
        let own: unsafe extern "win64" fn(usize, *const [f32; 3]) -> bool =
            std::mem::transmute(base_slot(slot));
        own(this, at)
    };
    answer(slot, || ask(this, slot, args, truthy), own)
}

/// One entity, and a pointer after it that Lua is not told (`visibleSpot`), passed on as it
/// came: a slot without it ignores the register.
unsafe extern "win64" fn bool_entity<const I: usize>(
    this: usize,
    entity: usize,
    extra: usize,
) -> bool {
    let slot = slot_of(I);
    let args = |l: L| {
        push_entity(l, entity);
        1
    };
    let own = || {
        let own: unsafe extern "win64" fn(usize, usize, usize) -> bool =
            std::mem::transmute(base_slot(slot));
        own(this, entity, extra)
    };
    answer(slot, || ask(this, slot, args, truthy), own)
}

unsafe extern "win64" fn bool_entity_int<const I: usize>(
    this: usize,
    entity: usize,
    value: i32,
) -> bool {
    let slot = slot_of(I);
    let args = |l: L| {
        push_entity(l, entity);
        push_number(l, value as f64);
        2
    };
    let own = || {
        let own: unsafe extern "win64" fn(usize, usize, i32) -> bool =
            std::mem::transmute(base_slot(slot));
        own(this, entity, value)
    };
    answer(slot, || ask(this, slot, args, truthy), own)
}

unsafe extern "win64" fn bool_int_int<const I: usize>(this: usize, a: i32, b: u32) -> bool {
    let slot = slot_of(I);
    let args = |l: L| {
        push_number(l, a as f64);
        push_number(l, b as f64);
        2
    };
    let own = || {
        let own: unsafe extern "win64" fn(usize, i32, u32) -> bool =
            std::mem::transmute(base_slot(slot));
        own(this, a, b)
    };
    answer(slot, || ask(this, slot, args, truthy), own)
}

unsafe extern "win64" fn float_int<const I: usize>(this: usize, value: i32) -> f32 {
    let slot = slot_of(I);
    let args = |l: L| {
        push_number(l, value as f64);
        1
    };
    let own = || {
        let own: unsafe extern "win64" fn(usize, i32) -> f32 = std::mem::transmute(base_slot(slot));
        own(this, value)
    };
    answer(
        slot,
        || ask(this, slot, args, number).map(|n| n as f32),
        own,
    )
}

/// The aim's priority, duration and reason after what it aims at. A reply the caller waits on
/// is the component's own to give: a puppet that handles the aim gives none.
unsafe fn push_aim(l: L, priority: i32, duration: f32, reason: *const c_char) -> c_int {
    push_number(l, priority as f64);
    push_number(l, duration as f64);
    if reason.is_null() {
        (api().pushnil)(l);
    } else {
        push_str(l, &CStr::from_ptr(reason).to_string_lossy());
    }
    3
}

unsafe extern "win64" fn aim_entity<const I: usize>(
    this: usize,
    subject: usize,
    priority: i32,
    duration: f32,
    reply: usize,
    reason: *const c_char,
) {
    let slot = slot_of(I);
    let args = |l: L| {
        push_entity(l, subject);
        1 + push_aim(l, priority, duration, reason)
    };
    let own = || {
        let own: unsafe extern "win64" fn(usize, usize, i32, f32, usize, *const c_char) =
            std::mem::transmute(base_slot(slot));
        own(this, subject, priority, duration, reply, reason)
    };
    answer(slot, || handled(this, slot, args), own)
}

unsafe extern "win64" fn aim_vector<const I: usize>(
    this: usize,
    at: *const [f32; 3],
    priority: i32,
    duration: f32,
    reply: usize,
    reason: *const c_char,
) {
    let slot = slot_of(I);
    let args = |l: L| {
        push_vector(l, at);
        1 + push_aim(l, priority, duration, reason)
    };
    let own = || {
        let own: unsafe extern "win64" fn(usize, *const [f32; 3], i32, f32, usize, *const c_char) =
            std::mem::transmute(base_slot(slot));
        own(this, at, priority, duration, reply, reason)
    };
    answer(slot, || handled(this, slot, args), own)
}

/// The hook for the slot at `I` in `puppet::SLOTS`, by its shape.
fn hook<const I: usize>() -> usize {
    match puppet::SLOTS[I].shape {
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
        Shape::AimEntity => aim_entity::<I> as *const () as usize,
        Shape::AimVector => aim_vector::<I> as *const () as usize,
    }
}

macro_rules! hooks {
    ($($i:literal)*) => { [$(hook::<$i> as fn() -> usize),*] };
}

/// Every slot's hook, by its place in `puppet::SLOTS`.
const HOOKS: [fn() -> usize; 70] = hooks!(
    0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 32 33
    34 35 36 37 38 39 40 41 42 43 44 45 46 47 48 49 50 51 52 53 54 55 56 57 58 59 60 61 62 63 64
    65 66 67 68 69
);
const _: () = assert!(HOOKS.len() == puppet::SLOTS.len());

/// The component is being destroyed (~INextBot deletes its components): its puppet goes, and
/// its own destructor runs.
unsafe extern "win64" fn destructor<const K: usize>(this: usize, flags: u32) -> usize {
    let b = binding();
    guard("puppet destructor", || release(b, this), || ());
    let own = match &b.puppets.borrow().tables[K] {
        Ok(table) => table[puppet::DESTRUCTOR],
        Err(_) => unreachable!("a hook is installed only over a kind's table"),
    };
    let destroy: unsafe extern "win64" fn(usize, u32) -> usize = std::mem::transmute(own);
    destroy(this, flags)
}

const DESTRUCTORS: [unsafe extern "win64" fn(usize, u32) -> usize; 3] =
    [destructor::<0>, destructor::<1>, destructor::<2>];

/// The component at `this` is its own again, its Lua table and player let go.
unsafe fn release(b: &Binding, this: usize) {
    let (entry, vtable) = {
        let mut puppets = b.puppets.borrow_mut();
        let Some(entry) = puppets.entries.remove(&this) else {
            return;
        };
        let vtable = puppets.vtable[entry.kind.index()];
        (entry, vtable)
    };
    *(this as *mut usize) = vtable;
    let (l, api) = (b.lua, api());
    let top = (api.gettop)(l);
    push_puppets(l);
    for at in [entry.id * 2, entry.id * 2 + 1] {
        (api.pushnil)(l);
        (api.rawseti)(l, -2, at as c_int);
    }
    (api.settop)(l, top);
    b.puppets.borrow_mut().free_ids.push(entry.id);
}

/// A player is removed: its components are their own again before ~INextBot runs.
pub(crate) unsafe fn entity_removed(b: &Binding, entity: usize) {
    let taken: Vec<usize> = b
        .puppets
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
    let taken: Vec<usize> = b.puppets.borrow().entries.keys().copied().collect();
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
            "a puppet is \"locomotion\", \"body\" or \"vision\"".into(),
        )
    };
    let refused = b.puppets.borrow().tables[kind.index()]
        .as_ref()
        .err()
        .cloned();
    if let Some(why) = refused {
        raise_where(
            l,
            format!(
                "a bot player's {} is not puppeted on this binary: {why}",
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
    let get: unsafe extern "win64" fn(usize) -> usize =
        std::mem::transmute(*(*(nextbot as *const *const usize)).add(kind.accessor()));
    let component = get(nextbot);
    let vtable = if component == 0 {
        0
    } else {
        *(component as *const usize)
    };
    let puppets = b.puppets.borrow();
    let ours = puppets
        .entries
        .get(&component)
        .is_some_and(|e| e.vtable.as_ptr() as usize == vtable);
    let plain = vtable == puppets.vtable[kind.index()];
    drop(puppets);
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

unsafe fn push_names(l: L, names: &[&str]) {
    (api().createtable)(l, names.len() as c_int, 0);
    for (place, name) in names.iter().enumerate() {
        push_str(l, name);
        (api().rawseti)(l, -2, place as c_int + 1);
    }
}

/// engine.Puppet(ply, kind, table) -> the names it took: the bot player's component of `kind`
/// ("locomotion", "body", "vision") answers from `table` (`puppet::SLOTS`), whose methods are
/// called (table, ply, ...). Only the methods `table` defines now are taken: puppet it again
/// after adding one. Puppeting it again replaces its puppet. A kind this binary does not
/// puppet is refused, saying why (`engine.puppet_refused`).
pub(crate) unsafe extern "C-unwind" fn puppet(l: L) -> c_int {
    let api = api();
    (api.settop)(l, 3);
    (api.checktype)(l, 3, TTABLE);
    let (entity, component, kind) = component_at(l);
    let b = binding();
    release(b, component);
    let planned = puppet::plan(kind, |name| {
        push_str(l, name);
        (api.gettable)(l, 3);
        let defined = (api.type_of)(l, -1) == TFUNCTION;
        (api.settop)(l, 3);
        defined
    });
    let mut hooks: Vec<(usize, usize)> = planned
        .iter()
        .map(|slot| {
            let at = puppet::SLOTS
                .iter()
                .position(|s| s == *slot)
                .unwrap_or_default();
            (slot.index, HOOKS[at]())
        })
        .collect();
    hooks.push((puppet::DESTRUCTOR, DESTRUCTORS[kind.index()] as usize));
    let composed = match &b.puppets.borrow().tables[kind.index()] {
        Ok(table) => puppet::compose(kind, table, &hooks),
        Err(_) => None,
    };
    let Some(vtable) = composed else {
        raise_where(l, format!("{}'s vtable is not as read", kind.class()))
    };
    let id = {
        let mut puppets = b.puppets.borrow_mut();
        puppets.free_ids.pop().unwrap_or_else(|| {
            puppets.next_id += 1;
            puppets.next_id
        })
    };
    push_puppets(l);
    (api.pushvalue)(l, 3);
    (api.rawseti)(l, -2, id as c_int * 2);
    (api.pushvalue)(l, 1);
    (api.rawseti)(l, -2, id as c_int * 2 + 1);
    (api.settop)(l, 3);
    let names: Vec<&'static str> = planned.iter().map(|s| s.name).collect();
    *(component as *mut usize) = vtable.as_ptr() as usize;
    b.puppets.borrow_mut().entries.insert(
        component,
        Entry {
            id,
            kind,
            entity,
            vtable,
            names: names.clone(),
        },
    );
    push_names(l, &names);
    1
}

/// engine.Unpuppet(ply, kind) -> whether it had a puppet: the component answers for itself again.
pub(crate) unsafe extern "C-unwind" fn unpuppet(l: L) -> c_int {
    let (_, component, _) = component_at(l);
    let b = binding();
    let had = b.puppets.borrow().entries.contains_key(&component);
    release(b, component);
    (api().pushboolean)(l, had as c_int);
    1
}

/// engine.Puppets(ply) -> { locomotion = { names }, ... }: what each puppeted component of the
/// player's answers from Lua.
pub(crate) unsafe extern "C-unwind" fn puppets(l: L) -> c_int {
    let (entity, _) = entity_at(l, 1);
    let api = api();
    let taken: Vec<(Kind, Vec<&'static str>)> = binding()
        .puppets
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

/// On the engine table at the top: `puppet_refused`, by kind, why that kind is not puppeted on
/// this binary; absent when every kind is.
pub(crate) unsafe fn publish_refusal(l: L, puppets: &Puppets) {
    let api = api();
    let refused: Vec<(Kind, &str)> = KINDS
        .into_iter()
        .filter_map(|kind| {
            puppets.tables[kind.index()]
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
    (api.setfield)(l, -2, c"puppet_refused".as_ptr());
}
