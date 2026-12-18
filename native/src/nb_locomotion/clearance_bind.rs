//! A hull's clearance in Lua and over the engine (`clearance`'s, its sweeps the engine's own
//! traces of the world and its still brush entities). Lua says what is measured, and when:
//!
//!   engine.HullClearance(mins, maxs, mask[, crouchHeight[, climb]]) -> a clearance
//!                    the hull's: one memo for every body of the same measures. `crouchHeight`:
//!                    how tall it is crouched, where it crouches; `climb`: how high it climbs,
//!                    where it does
//!   engine.ReadNavAreas(areas)
//!                    the mesh as it is now, `navmesh.GetAllNavAreas()`: at first, and whenever
//!                    its areas or links have changed. What is as it was keeps its verdicts
//!   engine.MeasureClearances(seconds) -> left, outdated
//!                    measures for as long as `seconds` last (at least one area or link while
//!                    any is left), what searches asked for first: how many are left, and
//!                    whether a search met a move the mesh as read does not have (read it again)
//!   engine.ForgetClearances()
//!                    every verdict dropped: the brushes they were measured against have moved
//!   engine.HullClearanceRefused   why there are none of these, where the binary cannot measure
//!
//!   clearance:Area(area) -> fits, measured      as a search is answered: what is not measured
//!   clearance:Link(from, to) -> fits, measured  yet fits, and is measured next
//!   clearance:IsWarm() -> whether every area and link of the mesh is measured
//!
//! A search (`path_compute_bind`) reads the memo itself. Nothing but `MeasureClearances` sweeps.
//! The memos are the binding's (`Binding::clearances`), so they go with the map.

use crate::debug::timers::{Span, TIMERS};
use crate::engine::binding;
use crate::engine::flight_bind::point_at;
use crate::engine::trace::Ray;
use crate::engine::world::{BrushClasses, Engine};
use crate::memory::area_layout::{MeshLayout, CONNECTIONS_AT, CONNECTION_SIZE};
use crate::nb_locomotion::clearance::{
    Area, Brushes, Clearances, Hull, HullId, Mesh, Sweep, Swept, SIDES,
};
use crate::nb_locomotion::path_cost_bind::{direct, Direct};
use foundation::lua::{
    api, push_str, raise_where, set_function, CFunction, L, TNIL, TNUMBER, TTABLE, TUSERDATA,
};
use foundation::userdata::{self, Native};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{c_int, CStr};
use std::time::{Duration, Instant};

/// What measuring needs of the engine, and every hull's clearance.
pub(crate) struct State {
    engine: Engine,
    brushes: BrushClasses,
    direct: &'static Direct,
    layout: MeshLayout,
    clearances: RefCell<Clearances>,
}

impl State {
    /// The state over what the binding read, or why a clearance cannot be measured.
    pub(crate) fn new(
        world: &Result<Engine, String>,
        brushes: Result<BrushClasses, String>,
        layout: Result<MeshLayout, String>,
    ) -> Result<State, String> {
        Ok(State {
            engine: world.clone()?,
            brushes: brushes?,
            direct: direct().ok_or("the areas are not read directly (path_cost.DirectRefused)")?,
            layout: layout?,
            clearances: RefCell::default(),
        })
    }
}

impl Brushes for State {
    fn sweep(&self, sweep: &Sweep) -> Swept {
        let ray = Ray::hull(sweep.from, sweep.to, sweep.mins, sweep.maxs);
        // SAFETY: the game's one thread, in a Lua call, the engine's interfaces held to their
        // classes when the binding opened and live while it is.
        let trace = unsafe { self.engine.trace_brushes(ray, &self.brushes, sweep.mask) };
        Swept {
            hit: trace.fraction() < 1.0 || trace.all_solid() || trace.start_solid(),
            start_solid: trace.start_solid(),
            end_z: trace.end_position()[2],
        }
    }
}

/// The state, or a Lua error saying why there is none.
unsafe fn state(l: L) -> &'static State {
    match &binding().clearance {
        Ok(state) => state,
        Err(why) => raise_where(l, format!("no hull's clearance is measured: {why}")),
    }
}

// Reading the mesh --------------------------------------------------------------------

/// The most connections a side may have: past it the count is no count.
const CONNECTIONS_MOST: i32 = 1024;

unsafe fn field<T: Copy>(object: *const u8, at: usize) -> T {
    object.add(at).cast::<T>().read_unaligned()
}

/// The areas an area connects to over a side, as the engine's pointers.
///
/// # Safety
/// `area` is a live CNavArea, `layout` read from the running binary.
unsafe fn connected(
    area: *const u8,
    side: usize,
    layout: &MeshLayout,
) -> Result<Vec<usize>, String> {
    let list: *const u8 = field(area, layout.connections + side * size_of::<usize>());
    if list.is_null() {
        return Ok(Vec::new());
    }
    let count: i32 = field(list, 0);
    if !(0..=CONNECTIONS_MOST).contains(&count) {
        return Err(format!("an area has {count} connections over a side"));
    }
    Ok((0..count as usize)
        .map(|i| field(list, CONNECTIONS_AT + i * CONNECTION_SIZE))
        .collect())
}

/// An area as its clearance reads it, copied out of the engine.
///
/// # Safety
/// `area` is a live CNavArea, on the game's thread.
unsafe fn copy_area(area: *const u8, state: &State) -> Area {
    let (layout, mesh) = (&state.direct.layout, &state.layout);
    Area {
        id: field(area, layout.id),
        attributes: field(area, layout.attributes),
        nw: field(area, mesh.nw),
        se: field(area, mesh.se),
        ne_z: field(area, mesh.ne_z),
        sw_z: field(area, mesh.sw_z),
        center: field(area, layout.center),
    }
}

/// An area as its clearance reads it, and the areas it connects to over its sides (each once),
/// as the engine's pointers: what a walk over the live mesh reads (`travel_bind`); or why the
/// mesh's layout is not known.
///
/// # Safety
/// `area` is a live CNavArea, on the game's thread, the binding open.
pub(crate) unsafe fn around(area: *const u8) -> Result<(Area, Vec<*const u8>), String> {
    let state = binding().clearance.as_ref().map_err(Clone::clone)?;
    let mut next: Vec<*const u8> = Vec::new();
    for side in 0..SIDES {
        for other in connected(area, side, &state.layout)? {
            let other = other as *const u8;
            if !next.contains(&other) {
                next.push(other);
            }
        }
    }
    Ok((copy_area(area, state), next))
}

/// The mesh of these areas, copied out of the engine.
///
/// # Safety
/// Each of `areas` is a live CNavArea, on the game's thread.
unsafe fn read_mesh(areas: &[*const u8], state: &State) -> Result<Mesh, String> {
    let (layout, mesh) = (&state.direct.layout, &state.layout);
    let ids: HashMap<usize, u32> = areas
        .iter()
        .map(|&area| (area as usize, field(area, layout.id)))
        .collect();
    let read = |&area: &*const u8| {
        let copy = copy_area(area, state);
        let mut sides: [Vec<u32>; SIDES] = Default::default();
        for (side, others) in sides.iter_mut().enumerate() {
            for other in connected(area, side, mesh)? {
                // only compared: one the mesh does not have is never read
                let id = ids
                    .get(&other)
                    .ok_or_else(|| format!("area {} connects to no area of the mesh", copy.id))?;
                others.push(*id);
            }
        }
        Ok((copy, sides))
    };
    Mesh::new(areas.iter().map(read).collect::<Result<_, String>>()?)
}

/// engine.ReadNavAreas(areas)
unsafe extern "C-unwind" fn read_nav_areas(l: L) -> c_int {
    let state = state(l);
    if l.type_of(1) != TTABLE {
        raise_where(l, "ReadNavAreas: the areas are not a list".into());
    }
    l.settop(1);
    let count = l.objlen(1);
    let mut areas = Vec::with_capacity(count);
    for i in 1..=count as c_int {
        l.rawgeti(1, i);
        let area = (state.direct.get_area)(2);
        l.settop(1);
        if area.is_null() {
            drop(areas);
            raise_where(l, format!("ReadNavAreas: entry {i} is no nav area"));
        }
        areas.push(area);
    }
    let mesh = read_mesh(&areas, state);
    drop(areas);
    match mesh {
        Ok(mesh) => state.clearances.borrow_mut().read(mesh),
        Err(why) => raise_where(l, format!("ReadNavAreas: {why}")),
    }
    0
}

// The clearance handle ----------------------------------------------------------------

/// One hull's clearance, as Lua holds it.
pub(crate) struct HullClearance(HullId);

/// The hull of the clearance at `index`; None for nil, and for anything else a Lua error naming
/// `what`.
///
/// # Safety
/// `l` is a live state, `index` absolute.
pub(crate) unsafe fn hull_at(l: L, index: c_int, what: &str) -> Option<HullId> {
    match l.type_of(index) {
        TNIL => None,
        TUSERDATA => Some(userdata::get::<HullClearance>(l, index).0),
        _ => raise_where(l, format!("{what} is not an engine.HullClearance")),
    }
}

/// Whether the hull makes a move from one area into another, as a search asks it.
///
/// # Safety
/// The game's thread, the binding open.
pub(crate) unsafe fn admits(hull: HullId, from: u32, to: u32, walks: bool) -> bool {
    match &binding().clearance {
        Ok(state) => state.clearances.borrow_mut().admits(hull, from, to, walks),
        // no handle is made without the state
        Err(_) => true,
    }
}

/// The number at `index`, or None for nil; a Lua error for anything else.
unsafe fn optional_number(l: L, index: c_int, what: &str) -> Option<f32> {
    match l.type_of(index) {
        TNIL => None,
        TNUMBER => Some(l.tonumber(index) as f32),
        _ => raise_where(l, format!("HullClearance: {what} is a number")),
    }
}

/// engine.HullClearance(mins, maxs, mask[, crouchHeight[, climb]]) -> clearance
unsafe extern "C-unwind" fn hull_clearance(l: L) -> c_int {
    let state = state(l);
    l.settop(5);
    let corner = |index: c_int, what: &str| match point_at(l, index) {
        Some(corner) => corner.0,
        None => raise_where(l, format!("HullClearance: {what} is a Vector")),
    };
    let hull = Hull {
        mins: corner(1, "mins"),
        maxs: corner(2, "maxs"),
        mask: l.checknumber(3) as i64 as u32,
        crouch_height: optional_number(l, 4, "crouchHeight"),
        climb: optional_number(l, 5, "climb"),
    };
    let id = state.clearances.borrow_mut().of(hull);
    userdata::push(l, HullClearance(id));
    1
}

/// The id of the nav area at `index`, or a Lua error.
unsafe fn area_id(l: L, state: &State, index: c_int) -> u32 {
    let area = (state.direct.get_area)(index);
    if area.is_null() {
        raise_where(l, format!("argument {index} is no nav area"));
    }
    field(area, state.direct.layout.id)
}

/// Returns a verdict as a search is answered, and whether it is measured.
unsafe fn answer(l: L, fits: bool, measured: Option<bool>) -> c_int {
    l.pushboolean(c_int::from(fits));
    l.pushboolean(c_int::from(measured.is_some()));
    2
}

/// clearance:Area(area)
///
/// Whether the body stands in a nav area, answered as a search is answered: an area not measured
/// yet fits, and is measured first in the ticks after. Anything that is no nav area is refused
/// with a Lua error.
///
/// @param area CNavArea The area.
/// @return boolean fits Whether the body stands in it.
/// @return boolean measured Whether that has been measured yet.
unsafe extern "C-unwind" fn clearance_area(l: L) -> c_int {
    let state = state(l);
    let hull = userdata::get::<HullClearance>(l, 1).0;
    let id = area_id(l, state, 2);
    let mut clearances = state.clearances.borrow_mut();
    let (fits, measured) = (clearances.admits_area(hull, id), clearances.area(hull, id));
    drop(clearances);
    answer(l, fits, measured)
}

/// clearance:Link(from, to)
///
/// Whether the body crosses from one nav area into the next, answered as a search is answered: a
/// link not measured yet fits, and is measured first in the ticks after. Anything that is no nav
/// area is refused with a Lua error.
///
/// @param from CNavArea The area it leaves.
/// @param to CNavArea The area it enters.
/// @return boolean fits Whether the body crosses the link.
/// @return boolean measured Whether that has been measured yet.
unsafe extern "C-unwind" fn clearance_link(l: L) -> c_int {
    let state = state(l);
    let hull = userdata::get::<HullClearance>(l, 1).0;
    let (from, to) = (area_id(l, state, 2), area_id(l, state, 3));
    let mut clearances = state.clearances.borrow_mut();
    let fits = clearances.admits_link(hull, from, to);
    let measured = clearances.link(hull, from, to);
    drop(clearances);
    answer(l, fits, measured)
}

/// clearance:IsWarm()
///
/// Whether every area and link of the mesh has been measured for the body, so that a path found
/// now leads only where it fits.
///
/// @return boolean warm True once all are measured.
unsafe extern "C-unwind" fn clearance_is_warm(l: L) -> c_int {
    let hull = userdata::get::<HullClearance>(l, 1).0;
    let warm = state(l).clearances.borrow().is_warm(hull);
    l.pushboolean(c_int::from(warm));
    1
}

impl Native for HullClearance {
    const NAME: &'static CStr = c"HullClearance";
    const METHODS: &'static [(&'static CStr, CFunction)] = &[
        (c"Area", clearance_area),
        (c"Link", clearance_link),
        (c"IsWarm", clearance_is_warm),
    ];
}

// Measuring ---------------------------------------------------------------------------

/// engine.MeasureClearances(seconds) -> left, outdated
unsafe extern "C-unwind" fn measure_clearances(l: L) -> c_int {
    let state = state(l);
    let Ok(budget) = Duration::try_from_secs_f64(l.checknumber(1)) else {
        raise_where(l, "MeasureClearances: the budget is seconds".into());
    };
    let mut clearances = state.clearances.borrow_mut();
    if clearances.left() > 0 {
        TIMERS.time(Span::Clearance, || {
            let began = Instant::now();
            clearances.measure(state, &mut || began.elapsed() >= budget);
        });
    }
    let (left, outdated) = (clearances.left(), clearances.is_outdated());
    drop(clearances);
    l.pushnumber(left as f64);
    l.pushboolean(c_int::from(outdated));
    2
}

/// engine.ForgetClearances()
unsafe extern "C-unwind" fn forget_clearances(l: L) -> c_int {
    state(l).clearances.borrow_mut().forget();
    0
}

/// Puts the clearances' functions on the engine table at the top, or `HullClearanceRefused`
/// saying why not.
///
/// # Safety
/// `l` is a live state, the engine table at its top, the binding open.
pub(crate) unsafe fn provide(l: L) {
    if let Err(why) = &binding().clearance {
        push_str(l, why);
        (api().setfield)(l, -2, c"HullClearanceRefused".as_ptr());
        return;
    }
    set_function(l, c"HullClearance", hull_clearance);
    set_function(l, c"ReadNavAreas", read_nav_areas);
    set_function(l, c"MeasureClearances", measure_clearances);
    set_function(l, c"ForgetClearances", forget_clearances);
}
