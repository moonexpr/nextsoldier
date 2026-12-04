//! What the binding reads of an entity, on both ABIs: its eyes, team, life, footing and velocity
//! where `reach` read them (win64's `nb_body::reach`, linux64's `reach_itanium`); the players of
//! this tick (`teammates`, the roster); an entity by its address as Lua has it (`push_entity`);
//! and the factions each entity is in (`engine.SetFactions`), every vision's one book.
//!
//! On Linux a bot's sight (slice 4 of `docs/nextbot2-linux-plan.md`) reads its body and the
//! factions; the players' footing, velocity and roster are bot players' (slice 5), read until then
//! only by the `probe` build, to check them live (`engine._ReadEntity`, `_Teammates`).

use super::*;
use crate::nb_body::look::{Angles, Point};
use crate::nb_body::reach::Reach;
use crate::nb_vision::relations::Faction;
use crate::utils::types::Entity;
use foundation::lua::{raise_where, TNIL, TSTRING};

/// The eye position of the entity: CBaseEntity::EyePosition, a Vector returned through a buffer
/// after `this` (MSVC).
#[cfg(windows)]
pub(crate) unsafe fn eye_position(entity: usize) -> Point {
    let get: unsafe extern "C" fn(usize, *mut Point) -> *mut Point =
        std::mem::transmute(virtual_at(entity, EYE_POSITION));
    let mut at = [0.0; 3];
    get(entity, &mut at);
    at
}

/// A Vector as System V returns a small all-float class: x and y in `xmm0`, z in `xmm1`.
#[cfg(target_os = "linux")]
#[repr(C)]
struct Returned {
    x: f32,
    y: f32,
    z: f32,
}

/// The eye position of the entity: CBaseEntity::EyePosition, a Vector returned in registers
/// (Itanium), as GMod's own EyePos reads it (`movq [rbp-0x10], xmm0; movss [rbp-8], xmm1`).
#[cfg(target_os = "linux")]
pub(crate) unsafe fn eye_position(entity: usize) -> Point {
    let get: unsafe extern "C" fn(usize) -> Returned =
        std::mem::transmute(virtual_at(entity, EYE_POSITION));
    let at = get(entity);
    [at.x, at.y, at.z]
}

/// The entity's eye angles: CBaseEntity::EyeAngles, a `const QAngle&`.
pub(crate) unsafe fn eye_angles(entity: usize) -> Angles {
    let angles = *eye_angles_at(entity);
    Angles {
        pitch: angles[0],
        yaw: angles[1],
    }
}

/// Where the entity's eye angles are: pitch, yaw, roll.
unsafe fn eye_angles_at(entity: usize) -> *const [f32; 3] {
    let get: unsafe extern "C" fn(usize) -> *const [f32; 3] =
        std::mem::transmute(virtual_at(entity, EYE_ANGLES));
    get(entity)
}

/// m_fFlags' FL_NOTARGET (GMod's, `1 << 16`): nothing may target it.
const FL_NOTARGET: u32 = 1 << 16;

/// What the engine says of a body this tick, for every bot's sight: its eye position and eye
/// angles; none while it may not be looked at (dead, or not to be targeted), and none where the
/// entity's fields and eyes were not held to the binary (`reach` refused).
pub(crate) unsafe fn read_body(entity: usize) -> Option<crate::nb_vision::bodies::Reading> {
    let reach = binding().reach.as_ref().ok()?;
    if !is_alive(entity) || *((entity + reach.fields.flags) as *const u32) & FL_NOTARGET != 0 {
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
#[cfg_attr(target_os = "linux", allow(dead_code))] // read on Linux from slice 5 (bot players)
pub(crate) unsafe fn on_ground<H>(reach: &Reach<H>, entity: usize) -> bool {
    *((entity + reach.fields.flags) as *const u8) & FL_ONGROUND != 0
}

/// The entity's velocity in the world, as GetVelocity reads it: m_vecAbsVelocity, brought up to
/// date first when m_iEFlags says it is dirty.
#[cfg_attr(target_os = "linux", allow(dead_code))] // read on Linux from slice 5 (bot players)
pub(crate) unsafe fn abs_velocity<H>(reach: &Reach<H>, entity: usize) -> Point {
    if *((entity + reach.fields.eflags) as *const u32) & EFL_DIRTY_ABSVELOCITY != 0 {
        let calc: unsafe extern "C" fn(usize) = std::mem::transmute(reach.calc_abs_velocity);
        calc(entity);
    }
    *((entity + reach.fields.abs_velocity) as *const Point)
}

/// Whether the entity lives: m_lifeState read as a field where IsAlive was checked to be that
/// read at bind (reach), else the virtual (PERFORMANCE §2.2 #8).
pub(crate) unsafe fn is_alive(entity: usize) -> bool {
    if let Ok(reach) = &binding().reach {
        if reach.alive_is_field {
            return *((entity + reach.fields.life_state) as *const u8) == 0;
        }
    }
    let get: unsafe extern "C" fn(usize) -> bool =
        std::mem::transmute(virtual_at(entity, IS_ALIVE));
    get(entity)
}

/// Whether the entity is a player: its vtable one of GMod's player classes' where they checked
/// out at bind, else the virtual.
#[cfg_attr(target_os = "linux", allow(dead_code))] // read on Linux from slice 5 (bot players)
unsafe fn is_player(entity: usize) -> bool {
    if let Ok(reach) = &binding().reach {
        if !reach.player_vtables.is_empty() {
            return reach.player_vtables.contains(&*(entity as *const usize));
        }
    }
    let get: unsafe extern "C" fn(usize) -> bool =
        std::mem::transmute(virtual_at(entity, IS_PLAYER));
    get(entity)
}

/// The entity's team, m_iTeamNum.
#[cfg_attr(target_os = "linux", allow(dead_code))] // read on Linux from slice 5 (bot players)
unsafe fn team_of<H>(reach: &Reach<H>, entity: usize) -> i32 {
    *((entity + reach.fields.team) as *const i32)
}

/// The live players in the engine's entity list now, each with its team and eyes.
#[cfg_attr(target_os = "linux", allow(dead_code))] // read on Linux from slice 5 (bot players)
unsafe fn read_members<H>(reach: &Reach<H>) -> Vec<crate::utils::roster::Member> {
    let list = binding().entity_list + ENTITY_LIST_ENTRIES;
    (1..=MAX_PLAYERS)
        .map(|index| *((list + index * ENTITY_INFO_SIZE) as *const usize))
        .filter(|&other| other != 0 && is_player(other) && is_alive(other))
        .map(|other| crate::utils::roster::Member {
            entity: other,
            team: team_of(reach, other),
            eye: eye_position(other),
        })
        .collect()
}

/// Where the eyes of the other live players of `me`'s team are: from this tick's roster, read
/// the first time a tick asks (`roster.rs`), one walk of the player slots for every soldier.
#[cfg_attr(target_os = "linux", allow(dead_code))] // read on Linux from slice 5 (bot players)
pub(crate) unsafe fn teammates<H>(reach: &Reach<H>, me: usize) -> Vec<Point> {
    let b = binding();
    if b.roster.borrow().stale() {
        let members = read_members(reach);
        b.roster.borrow_mut().fill(members);
    }
    let team = team_of(reach, me);
    b.roster.borrow().teammates(me, team)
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

// The factions ---------------------------------------------------------------------------

/// A global function called with the value at `index` (absolute): its answer's truth.
pub(crate) unsafe fn global_says(l: L, name: &CStr, index: c_int) -> bool {
    l.getfield(GLOBALSINDEX, name);
    l.pushvalue(index);
    l.call(1, 1);
    let says = l.toboolean(-1) != 0;
    l.settop(-2);
    says
}

/// The valid entity at `index` (absolute), or none for anything else: a NULL, a Vector, nil.
pub(crate) unsafe fn entity_here(l: L, index: c_int) -> Option<Entity> {
    if !global_says(l, c"isentity", index) || !global_says(l, c"IsValid", index) {
        return None;
    }
    Entity::from_raw(entity_at(l, index).0)
}

/// An entity argument at `index`: a valid one, or a Lua error.
pub(crate) unsafe fn entity_arg(l: L, index: c_int) -> Entity {
    match entity_here(l, index) {
        Some(entity) => entity,
        None => raise_where(l, format!("argument {index} is not a valid entity")),
    }
}

/// The faction named at `index`: a string that is not empty, else a Lua error.
pub(crate) unsafe fn faction_arg(l: L, index: c_int) -> Faction {
    let name = (l.type_of(index) == TSTRING).then(|| {
        CStr::from_ptr(l.tolstring(index, null_mut()))
            .to_string_lossy()
            .into_owned()
    });
    match name.as_deref().and_then(Faction::new) {
        Some(faction) => faction,
        None => raise_where(l, format!("argument {index} is not a faction's name")),
    }
}

/// engine.SetFactions(ent, { faction, ... } | nil): the factions `ent` is in, and no other, as
/// every vision reads them; nil: none. Its mode says so for anyone that is not a soldier (a
/// soldier's are its own `Join` and `Leave`); forgotten when it is removed.
pub(crate) unsafe extern "C-unwind" fn set_factions(l: L) -> c_int {
    let who = entity_arg(l, 1);
    let mut factions = std::collections::BTreeSet::new();
    match l.type_of(2) {
        TNIL => {}
        TTABLE => {
            for i in 1..=l.objlen(2) as c_int {
                l.rawgeti(2, i);
                let top = l.gettop();
                factions.insert(faction_arg(l, top));
                l.settop(-2);
            }
        }
        _ => raise_where(l, "argument 2 is not a list of factions' names".into()),
    }
    binding().factions.borrow_mut().set(who, factions);
    0
}

/// The entity at `entity` is removed: it is in no faction any more.
pub(super) fn forget_factions(b: &Binding, entity: usize) {
    if let Some(gone) = Entity::from_raw(entity) {
        b.factions.borrow_mut().remove(gone);
    }
}

// What the probe build reads, to check it live ----------------------------------------------

/// The reach the probe reads with, or a Lua error saying why there is none.
#[cfg(feature = "probe")]
unsafe fn probe_reach(l: L) -> &'static Reach<parts::ReachHead> {
    match &binding().reach {
        Ok(reach) => reach,
        Err(why) => raise_where(l, format!("reach is not bound: {why}")),
    }
}

/// engine._ReadEntity(ent) -> { team, alive, onGround, player, velocity, eye, eyeAngles }: what
/// the binding reads of `ent`, to set beside GMod's own Team, Alive, IsOnGround, IsPlayer,
/// GetVelocity, EyePos and EyeAngles. The probe build's only.
#[cfg(feature = "probe")]
pub(crate) unsafe extern "C-unwind" fn read_entity(l: L) -> c_int {
    let entity = entity_arg(l, 1).raw();
    let reach = probe_reach(l);
    let api = api();
    (api.createtable)(l, 0, 7);
    (api.pushnumber)(l, team_of(reach, entity) as f64);
    (api.setfield)(l, -2, c"team".as_ptr());
    (api.pushboolean)(l, c_int::from(is_alive(entity)));
    (api.setfield)(l, -2, c"alive".as_ptr());
    (api.pushboolean)(l, c_int::from(on_ground(reach, entity)));
    (api.setfield)(l, -2, c"onGround".as_ptr());
    (api.pushboolean)(l, c_int::from(is_player(entity)));
    (api.setfield)(l, -2, c"player".as_ptr());
    push_vector(l, &abs_velocity(reach, entity));
    (api.setfield)(l, -2, c"velocity".as_ptr());
    push_vector(l, &eye_position(entity));
    (api.setfield)(l, -2, c"eye".as_ptr());
    push_vector(l, eye_angles_at(entity));
    (api.setfield)(l, -2, c"eyeAngles".as_ptr());
    1
}

/// engine._Teammates(ent) -> { members = { player, ... }, eyes = { Vector, ... } }: the live
/// players the roster reads now, each pushed from its address, and the eyes of `ent`'s teammates
/// among them. The probe build's only.
#[cfg(feature = "probe")]
pub(crate) unsafe extern "C-unwind" fn probe_teammates(l: L) -> c_int {
    let me = entity_arg(l, 1).raw();
    let reach = probe_reach(l);
    let members = read_members(reach);
    let entities: Vec<usize> = members.iter().map(|m| m.entity).collect();
    binding().roster.borrow_mut().fill(members);
    let eyes = teammates(reach, me);
    let api = api();
    (api.createtable)(l, 0, 2);
    (api.createtable)(l, entities.len() as c_int, 0);
    for (i, entity) in entities.iter().enumerate() {
        push_entity(l, *entity);
        (api.rawseti)(l, -2, i as c_int + 1);
    }
    (api.setfield)(l, -2, c"members".as_ptr());
    (api.createtable)(l, eyes.len() as c_int, 0);
    for (i, eye) in eyes.iter().enumerate() {
        push_vector(l, eye);
        (api.rawseti)(l, -2, i as c_int + 1);
    }
    (api.setfield)(l, -2, c"eyes".as_ptr());
    1
}

/// engine._Factions(ent) -> the names of the factions the book has `ent` in, sorted. The probe
/// build's only.
#[cfg(feature = "probe")]
pub(crate) unsafe extern "C-unwind" fn probe_factions(l: L) -> c_int {
    let who = entity_arg(l, 1);
    let names: Vec<String> = binding()
        .factions
        .borrow()
        .of(who)
        .iter()
        .map(|f| f.name().to_owned())
        .collect();
    let api = api();
    (api.createtable)(l, names.len() as c_int, 0);
    for (i, name) in names.iter().enumerate() {
        push_str(l, name);
        (api.rawseti)(l, -2, i as c_int + 1);
    }
    1
}
