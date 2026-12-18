//! `engine.ComputePath(path, bot, goal, spec) -> found`: a PathFollower computed by the engine's
//! own search, priced by an `IPathCost` of ours (`path_compute`'s layout, GMod's `Path:Compute`
//! read from its code), so no Lua runs a link: the link's areas read as fields
//! (`area_layout`), the hull's clearance out of the binary's own memo (`clearance_bind`: a move
//! not yet measured is taken as the mesh has it), the sprint links from their Lua table through
//! the C API, the rise as the engine computes it. Lua is called only for a laid sprint jump the
//! bot was not asked of before (`sprintJump`, of a spec that has one), and only protected: an
//! error must not unwind through the engine's frames, so it refuses the link and is raised once
//! the search is done. Before the search, a bot player's position and, where its last known area
//! is stale (`path_start`: in water, off the mesh), the area nearest it are asked of Lua too
//! (`GetPos`, `navmesh.GetNearestNavArea`), that area its last known one for the search alone.
//!
//! The spec is `nextbot2.locomotion.path_cost`'s, without `cost` or `extra`: what calls Lua a
//! link is the Lua cost's to price (`Path:Compute` with path_cost or its twin), refused here.
//! `spec.annotations` (the annotations binding the bot) is read raw, as path_cost reads it: a
//! closed area refused, a step into a factored one scaled. `spec.pricer` (the handle of a pricer
//! another binary registered, `nextbot2_api`'s `path_pricer`) prices each move in place of the
//! base rule, native to native, by `path_cost::price_link`, the function `path_cost`'s prices
//! by, over `spec.rooms` and `spec.uncrossable`, read raw.
//! `spec.fit` (a bot player's measures, `engine.SetBodyMeasures`'s) has the computed path laid
//! where that body fits before anything follows it (`path_fit_bind`).
//! `spec.parts` (the props' parts, docs/navgenplus-obstacles-plan.md §3) is refused, here and
//! by `engine.Travel`: their rule judges a move out of an area by the link it was entered by, its
//! parent in the search, which path_cost reads through the area's Lua methods, and here no area
//! is a Lua value. Read as fields (`m_parent`, `m_parentHow`) it would need their offsets found
//! in server.dll and held live against `GetParent`/`GetParentHow`; until then a compute with
//! parts is path_cost's (base_nextbot2's GetNativePathSpec gives none).
//! As GMod's own method does, it refuses a path already computing, marks it computing, calls the
//! path's method after, and deletes it then where Lua deleted it meanwhile.
//!
//! How the engine comes to ask our cost is each build's own (`gmod`). MSVC's has a
//! `Path::Compute` that takes any IPathCost, so it is called with ours. GCC inlined it into
//! GMod's Lua method, which builds its own cost: there the one slot of that cost's vtable holds
//! an operator of ours for as long as the binding is open (`hook::Patch`: a word of the
//! engine's read-only data, written once, put back as the module closes), and ComputePath calls
//! GMod's method in its own Lua frame. The operator prices in Rust the cost object the search
//! ComputePath started asks through (`Search::claims`), and hands every other one on to GMod's
//! operator, so `Path:Compute` with a Lua generator, or with none, runs as it did.

use crate::debug::timers::{Span, TIMERS};
use crate::engine::{binding, entity_at, Binding};
use crate::memory::hook::guard;
use crate::memory::layout::{INEXTBOT_OFFSET, PLAYER_INEXTBOT_OFFSET};
use crate::nb_locomotion::clearance::Area;
use crate::nb_locomotion::clearance::HullId;
use crate::nb_locomotion::clearance_bind;
use crate::nb_locomotion::path_compute::ComputeLayout;
use crate::nb_locomotion::path_cost::{
    base_price, link_length, past_bound, price_link, rise_extra, Limits, LinkFacts, IMPASSABLE,
};
use crate::nb_locomotion::path_cost_bind::{direct, Direct};
use crate::nb_locomotion::path_fit_bind;
use crate::nb_locomotion::path_pricer_bind::{self, handle_at};
use crate::nb_locomotion::path_pricers;
use crate::nb_locomotion::path_start;
use crate::nb_locomotion::travel::{self, Walks};
use crate::nb_player::measures::Measures;
use crate::nb_player::vinputs_bind::measures_at;
use foundation::lua::{
    api, push_str, raise_where, tostring, GLOBALSINDEX, L, TBOOLEAN, TFUNCTION, TNIL, TNUMBER,
    TTABLE,
};
use nextbot2_api::nb_locomotion::path_pricer::{PathPricer, NO_ROOM};
use std::collections::HashMap;
use std::ffi::{c_int, c_void, CStr};
use std::sync::OnceLock;

type GetUserdata = unsafe extern "C" fn(*const c_void, c_int) -> *mut u8;
type GetVector = unsafe extern "C" fn(c_int) -> *const [f32; 3];
type Operator =
    unsafe extern "C" fn(*mut NativeCost, *const u8, *const u8, *const u8, *const u8, f32) -> f32;

/// GMod's Path:Compute as the binding read it.
struct Engine {
    get_userdata: GetUserdata,
    path_type: *const c_void,
    get_vector: GetVector,
    layout: ComputeLayout,
    /// What this build's search needs over that.
    own: gmod::Own,
}

// SAFETY: the addresses are server.dll's, read once at bind and only called on the game's thread.
unsafe impl Send for Engine {}
unsafe impl Sync for Engine {}

static ENGINE: OnceLock<Result<Engine, String>> = OnceLock::new();

/// The binding's word on GMod's Path:Compute (`path_compute::read` over server.dll at `base`).
///
/// # Safety
/// `base` is server.dll's load address, the layout read from that same image.
pub(crate) unsafe fn set_layout(base: usize, layout: Result<ComputeLayout, String>) {
    let engine = layout.and_then(|layout| {
        Ok(Engine {
            get_userdata: std::mem::transmute::<usize, GetUserdata>(base + layout.get_userdata),
            path_type: (base + layout.path_type) as *const c_void,
            get_vector: std::mem::transmute::<usize, GetVector>(base + layout.get_vector),
            own: gmod::open(base, &layout)?,
            layout,
        })
    });
    let _ = ENGINE.set(engine);
}

/// The PathFollower at `index` of the running Lua function's stack, as GMod's own methods take
/// it; null for anything else, or why paths are not read from this binary.
///
/// # Safety
/// Called from a Lua C function on the game's thread.
pub(crate) unsafe fn path_at(index: c_int) -> Result<*mut u8, String> {
    match ENGINE.get() {
        Some(Ok(engine)) => Ok((engine.get_userdata)(engine.path_type, index)),
        Some(Err(why)) => Err(why.clone()),
        None => Err("Path:Compute was not read".to_owned()),
    }
}

/// What the binding changed of the engine to compute paths, put back while its code is loaded.
///
/// # Safety
/// Called on the game's thread, no search of ours running.
pub(crate) unsafe fn close() {
    if let Some(Ok(engine)) = ENGINE.get() {
        gmod::close(&engine.own);
    }
}

/// MSVC's build: `Path::Compute` is a function, called with our cost.
#[cfg(not(engine = "linux64"))]
mod gmod {
    use super::{field, ComputeLayout, Engine, NativeCost, L};
    use std::ffi::c_int;

    type Compute =
        unsafe extern "C" fn(*mut u8, *mut u8, *const [f32; 3], *mut NativeCost, f32, bool) -> bool;

    pub(super) struct Own {
        compute: Compute,
    }

    pub(super) unsafe fn open(base: usize, layout: &ComputeLayout) -> Result<Own, String> {
        Ok(Own {
            compute: std::mem::transmute::<usize, Compute>(base + layout.compute),
        })
    }

    pub(super) unsafe fn close(_own: &Own) {}

    /// The path computed to `goal` for `bot`, priced by `cost`: whether it found the goal.
    pub(super) unsafe fn search(
        _l: L,
        engine: &Engine,
        path: *mut u8,
        bot: *mut u8,
        goal: *const [f32; 3],
        cost: &mut NativeCost,
    ) -> bool {
        let layout = engine.layout;
        path.add(layout.computing)
            .cast::<f32>()
            .write_unaligned(1.0);
        let found = (engine.own.compute)(path, bot, goal, cost, 0.0, true);
        // laid to fit its bot before the path's own method hears it is computed
        super::fit_path(path, cost);
        path.add(layout.computing)
            .cast::<f32>()
            .write_unaligned(0.0);
        let vtable = *(path as *const *const usize);
        let after: unsafe extern "C" fn(*mut u8) =
            std::mem::transmute(*vtable.add(layout.after / 8));
        after(path);
        if field::<f32>(path, layout.doomed) != 0.0 {
            let delete: unsafe extern "C" fn(*mut u8, c_int) = std::mem::transmute(*vtable);
            delete(path, 1);
        }
        found
    }
}

/// GCC's build: GMod's own method is called, its cost's one vtable slot ours meanwhile.
#[cfg(engine = "linux64")]
mod gmod {
    use super::{api, operator, ComputeLayout, Engine, NativeCost, L};
    use crate::memory::hook::{page, Patch};
    use std::ffi::c_int;
    use std::ptr::null_mut;
    use std::sync::atomic::{AtomicPtr, AtomicUsize, Ordering::Relaxed};

    type Method = unsafe extern "C-unwind" fn(L) -> c_int;
    type Original =
        unsafe extern "C" fn(*const u8, *const u8, *const u8, *const u8, *const u8, f32) -> f32;

    pub(super) struct Own {
        method: Method,
        patch: Patch,
    }

    /// GMod's operator(), which every cost not ours goes on to. Set before the slot is ours.
    static ORIGINAL: AtomicUsize = AtomicUsize::new(0);

    /// The search ComputePath is running (null: none): on the stack of its `search`.
    static SEARCH: AtomicPtr<Search> = AtomicPtr::new(null_mut());

    /// A search ComputePath started: the cost of ours that prices it, and the engine's cost
    /// object it asks through, known from its first question.
    pub(super) struct Search {
        cost: *mut NativeCost,
        asked_through: *const u8,
    }

    impl Search {
        pub(super) fn new(cost: *mut NativeCost) -> Self {
            Search {
                cost,
                asked_through: std::ptr::null(),
            }
        }

        /// Whether the engine's cost object `this` is this search's. The first to ask is:
        /// GMod's method runs no Lua between its entry and its search. One asking after
        /// through another object is another search's, begun by Lua this one called (a
        /// sprint jump), and GMod's to price.
        pub(super) fn claims(&mut self, this: *const u8) -> bool {
            if self.asked_through.is_null() {
                self.asked_through = this;
            }
            self.asked_through == this
        }
    }

    /// Puts the search that was running back as this one ends, however it ends.
    struct Running(*mut Search);

    impl Drop for Running {
        fn drop(&mut self) {
            SEARCH.store(self.0, Relaxed);
        }
    }

    /// The operator() in GMod's cost's vtable: ours for the search ComputePath runs, GMod's
    /// own for every other.
    unsafe extern "C" fn hooked(
        this: *const u8,
        area: *const u8,
        from: *const u8,
        ladder: *const u8,
        elevator: *const u8,
        length: f32,
    ) -> f32 {
        let search = SEARCH.load(Relaxed);
        if !search.is_null() && (*search).claims(this) {
            return operator((*search).cost, area, from, ladder, elevator, length);
        }
        let original: Original = std::mem::transmute(ORIGINAL.load(Relaxed));
        original(this, area, from, ladder, elevator, length)
    }

    pub(super) unsafe fn open(base: usize, layout: &ComputeLayout) -> Result<Own, String> {
        let patch = Patch {
            at: base + layout.cost_vtable,
            original: base + layout.operator,
            ours: hooked as *const () as usize,
        };
        ORIGINAL.store(patch.original, Relaxed);
        if !patch.install(page)? {
            return Err("GMod's IPathCost is asked through another operator() than read".into());
        }
        Ok(Own {
            method: std::mem::transmute::<usize, Method>(base + layout.method),
            patch,
        })
    }

    pub(super) unsafe fn close(own: &Own) {
        // a slot something else has written since is left as it is, as a Swap leaves an object
        let _ = own.patch.restore(page);
    }

    /// The path computed by GMod's own method in this frame (the path at 1, the bot at 2, the
    /// goal at 3, and at 4 the spec: no function, so GMod builds the cost of no generator),
    /// priced by `cost`: whether it found the goal. The caller has held 1 to 3 to what the
    /// method takes, so it raises nothing; what it refuses it says in the console, answering
    /// nothing.
    pub(super) unsafe fn search(
        l: L,
        engine: &Engine,
        _path: *mut u8,
        _bot: *mut u8,
        _goal: *const [f32; 3],
        cost: &mut NativeCost,
    ) -> bool {
        let mut search = Search::new(cost);
        let running = Running(SEARCH.swap(&mut search, Relaxed));
        let answers = (engine.own.method)(l);
        drop(running);
        if answers == 0 {
            if cost.error.is_none() {
                cost.error = Some("GMod's Path:Compute refused it (its console says why)".into());
            }
            return false;
        }
        (api().toboolean)(l, -1) != 0
    }

    #[cfg(test)]
    mod tests {
        use super::Search;
        use std::ptr::null_mut;

        #[test]
        fn test_claims_takes_the_first_cost_to_ask_and_no_other() {
            let (first, other) = (0x1000 as *const u8, 0x2000 as *const u8);
            let mut search = Search::new(null_mut());
            assert!(search.claims(first));
            assert!(!search.claims(other));
            assert!(search.claims(first));
        }
    }
}

/// What prices a link: the base rule within the walkable rise, or a pricer another binary
/// registered (registered for the whole search: the spec on the stack holds its handle).
enum Pricing {
    Base(Limits),
    Pricer(PathPricer),
}

/// Our IPathCost: the vtable the engine calls through, then what pricing a link needs.
#[repr(C)]
struct NativeCost {
    vtable: *const Operator,
    l: L,
    direct: &'static Direct,
    ladder_length: usize,
    bound: f64,
    /// Links still to be priced before each is refused (spec.links; nil: no limit).
    links: f64,
    pricing: Pricing,
    /// The hull whose clearance the moves are held to (spec.clearance).
    hull: Option<HullId>,
    /// Absolute stack indices, resolved once a search (0: none): the spec, the sprint jumps
    /// the bot was asked of, the laid sprint links.
    spec: c_int,
    told: c_int,
    sprints: c_int,
    /// The annotations binding the bot (spec.annotations): its closed areas and its factors.
    closed: c_int,
    factors: c_int,
    /// The obstacles' tops the bot goes round, not over (spec.passBeside): the way round.
    beside: c_int,
    /// The spawn rooms a pricer is told of (spec.rooms) and the floor links refused under one
    /// (spec.uncrossable).
    rooms: c_int,
    uncrossable: c_int,
    sprint_jump: bool,
    /// This search's own: whether an area leaves by any laid sprint jump (by id: 0 unasked, 1
    /// none, 2 some).
    sprint_from: Vec<u8>,
    /// The first error Lua gave, or the engine's refusal: raised once the search is done.
    error: Option<String>,
    /// The bot player the path is laid to fit once computed (`spec.fit`), and its measures.
    fit: Option<(usize, Measures)>,
    /// How many points that moved, or why the path was left as the engine laid it.
    fitted: Option<Result<usize, String>>,
}

static VTABLE: [Operator; 1] = [operator];

/// The engine's call: `operator()(area, fromArea, ladder, elevator, length)`.
unsafe extern "C" fn operator(
    this: *mut NativeCost,
    area: *const u8,
    from: *const u8,
    ladder: *const u8,
    _elevator: *const u8,
    length: f32,
) -> f32 {
    guard(
        "ComputePath cost",
        || price(&mut *this, area, from, ladder, length) as f32,
        || IMPASSABLE as f32,
    )
}

unsafe fn field<T: Copy>(object: *const u8, at: usize) -> T {
    object.add(at).cast::<T>().read_unaligned()
}

/// Pushes `table[key]` raw, `table` an absolute index.
unsafe fn raw_number(l: L, table: c_int, key: f64) {
    (api().pushnumber)(l, key);
    (api().rawget)(l, table);
}

unsafe fn raw_string(l: L, table: c_int, key: &CStr) {
    let api = api();
    (api.pushlstring)(l, key.as_ptr(), key.to_bytes().len());
    (api.rawget)(l, table);
}

/// Calls the function under `args` + 1 at the top, protected; its one result left on the stack,
/// or the error kept on `cost` and false.
unsafe fn protected(l: L, cost: &mut NativeCost, args: c_int) -> bool {
    let api = api();
    if (api.pcall)(l, args, 1, 0) == 0 {
        return true;
    }
    if cost.error.is_none() {
        cost.error = Some(foundation::lua::tostring(l, -1));
    }
    (api.settop)(l, -2);
    false
}

/// Whether the bot's hull makes the move from `from` into `to`, as far as its clearance is known
/// (spec.clearance; none: every move fits). By a ladder, the area it leads to alone.
unsafe fn hull_admits(cost: &NativeCost, from: u32, to: u32, ladder: bool) -> bool {
    cost.hull
        .is_none_or(|hull| clearance_bind::admits(hull, from, to, !ladder))
}

/// Whether the bot takes the link as far as sprint jumps go; None when Lua failed.
unsafe fn sprint_allowed(l: L, cost: &mut NativeCost, from: u32, to: u32) -> Option<bool> {
    let api = api();
    let at = from as usize;
    if cost.sprint_from.get(at) == Some(&1) {
        return Some(true);
    }
    let top = (api.gettop)(l);
    raw_number(l, cost.sprints, f64::from(from));
    let leaves = (api.type_of)(l, -1) == TTABLE;
    if cost.sprint_from.len() <= at {
        cost.sprint_from.resize(at + 1, 0);
    }
    cost.sprint_from[at] = if leaves { 2 } else { 1 };
    let laid = leaves && {
        raw_number(l, (api.gettop)(l), f64::from(to));
        (api.toboolean)(l, -1) != 0
    };
    (api.settop)(l, top);
    if !laid {
        return Some(true);
    }
    if !cost.sprint_jump {
        return Some(false);
    }
    let (from, to) = (f64::from(from), f64::from(to));
    raw_number(l, cost.told, from);
    if (api.type_of)(l, -1) != TTABLE {
        (api.settop)(l, top);
        (api.createtable)(l, 0, 4);
        (api.pushnumber)(l, from);
        (api.pushvalue)(l, -2);
        (api.rawset)(l, cost.told);
    }
    let told = (api.gettop)(l);
    raw_number(l, told, to);
    if (api.type_of)(l, -1) == TBOOLEAN {
        let allowed = (api.toboolean)(l, -1) != 0;
        (api.settop)(l, top);
        return Some(allowed);
    }
    (api.settop)(l, told);
    raw_string(l, cost.spec, c"sprintJump");
    (api.pushnumber)(l, from);
    (api.pushnumber)(l, to);
    if !protected(l, cost, 2) {
        (api.settop)(l, top);
        return None;
    }
    let allowed = (api.toboolean)(l, -1) != 0;
    (api.settop)(l, told);
    (api.pushnumber)(l, to);
    (api.pushboolean)(l, allowed as c_int);
    (api.rawset)(l, told);
    (api.settop)(l, top);
    Some(allowed)
}

/// The price of moving from `from` into `area`, or IMPASSABLE, as the engine's search asks it:
/// what it has spent read off `from`.
unsafe fn price(
    cost: &mut NativeCost,
    area: *const u8,
    from: *const u8,
    ladder: *const u8,
    length: f32,
) -> f64 {
    if from.is_null() {
        return 0.0;
    }
    let so_far = f64::from(field::<f32>(from, cost.direct.layout.cost_so_far));
    price_from(cost, so_far, area, from, ladder, length)
}

/// The price of moving from `from`, reached at `so_far`, into `area`: what was spent and the
/// move, or IMPASSABLE. The engine's search and a walk (`travel`) both price by it.
unsafe fn price_from(
    cost: &mut NativeCost,
    so_far: f64,
    area: *const u8,
    from: *const u8,
    ladder: *const u8,
    length: f32,
) -> f64 {
    let l = cost.l;
    let layout = cost.direct.layout;
    if cost.links < 1.0 {
        return IMPASSABLE;
    }
    cost.links -= 1.0;
    if past_bound(so_far, cost.bound) {
        return IMPASSABLE;
    }
    let (from_id, to_id) = (field::<u32>(from, layout.id), field::<u32>(area, layout.id));
    let limits = match &cost.pricing {
        Pricing::Pricer(pricer) => {
            let pricer = *pricer;
            let mut facts = ComputeFacts {
                cost,
                area,
                from,
                ladder,
                length,
                ids: (from_id, to_id),
            };
            // SAFETY: registered when the search began and until it ends, its handle held by
            // the spec on the stack: its binary is loaded and its state not freed.
            let price = |step: &_| unsafe { pricer.price(step) };
            return price_link(pricer.attributes, price, so_far, &mut facts);
        }
        Pricing::Base(limits) => *limits,
    };
    if !hull_admits(cost, from_id, to_id, !ladder.is_null()) {
        return IMPASSABLE;
    }
    let rise = if ladder.is_null() {
        let beside = (cost.beside != 0).then(|| detour(l, cost, to_id)).flatten();
        match rise_extra(
            f64::from((cost.direct.height_change)(from, area)),
            &limits,
            beside,
        ) {
            Some(rise) => rise,
            None => return IMPASSABLE,
        }
    } else {
        0.0
    };
    if cost.sprints != 0 && sprint_allowed(l, cost, from_id, to_id) != Some(true) {
        return IMPASSABLE;
    }
    let factor = match annotated(l, cost, to_id) {
        Some(factor) => factor,
        None => return IMPASSABLE,
    };
    let ladder_length =
        (!ladder.is_null()).then(|| f64::from(field::<f32>(ladder, cost.ladder_length)));
    let link = link_length(ladder_length, Some(f64::from(length)), || {
        let a: [f32; 3] = field(from, layout.center);
        let b: [f32; 3] = field(area, layout.center);
        let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        f64::from(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
    });
    base_price(so_far, link + rise, None, factor)
}

/// A move's facts as the engine's search hands them: its areas read as fields, the spec's
/// tables raw through the slots `compute_path` resolved.
struct ComputeFacts<'a> {
    cost: &'a mut NativeCost,
    area: *const u8,
    from: *const u8,
    ladder: *const u8,
    length: f32,
    ids: (u32, u32),
}

/// The value at `table[key]` (an absolute index, 0: none), raw: whether it is truthy.
unsafe fn raw_truthy(l: L, table: c_int, key: f64) -> bool {
    if table == 0 {
        return false;
    }
    let api = api();
    raw_number(l, table, key);
    let truthy = (api.toboolean)(l, -1) != 0;
    (api.settop)(l, -2);
    truthy
}

/// The number at `table[key]` (an absolute index, 0: none), raw, or None.
unsafe fn raw_number_at(l: L, table: c_int, key: f64) -> Option<f64> {
    if table == 0 {
        return None;
    }
    let api = api();
    raw_number(l, table, key);
    let value = ((api.type_of)(l, -1) == TNUMBER).then(|| (api.tonumber)(l, -1));
    (api.settop)(l, -2);
    value
}

impl LinkFacts for ComputeFacts<'_> {
    fn ids(&mut self) -> (u32, u32) {
        self.ids
    }

    fn ladder(&mut self) -> bool {
        !self.ladder.is_null()
    }

    fn closed(&mut self, to: u32) -> bool {
        // SAFETY: the slot is the spec's closed table or 0, on the stack for the search.
        unsafe { raw_truthy(self.cost.l, self.cost.closed, f64::from(to)) }
    }

    fn uncrossable(&mut self, from: u32, to: u32) -> bool {
        if self.cost.uncrossable == 0 {
            return false;
        }
        let l = self.cost.l;
        // SAFETY: the slot is the spec's uncrossable table, on the stack for the search; the
        // stack put back as it was.
        unsafe {
            let api = api();
            let top = (api.gettop)(l);
            raw_number(l, self.cost.uncrossable, f64::from(from));
            let refused = (api.type_of)(l, -1) == TTABLE && raw_truthy(l, top + 1, f64::from(to));
            (api.settop)(l, top);
            refused
        }
    }

    fn fits(&mut self, from: u32, to: u32, ladder: bool) -> bool {
        // SAFETY: a search of ours, on the game's thread while the binding is open.
        unsafe { hull_admits(self.cost, from, to, ladder) }
    }

    fn room(&mut self, to: u32) -> i32 {
        // SAFETY: the slot is the spec's rooms table or 0, on the stack for the search.
        unsafe { raw_number_at(self.cost.l, self.cost.rooms, f64::from(to)) }
            .map_or(NO_ROOM, |room| room as i32)
    }

    fn attributes(&mut self) -> u32 {
        // SAFETY: the engine's area, its layout read from the running binary.
        unsafe { field::<u32>(self.area, self.cost.direct.layout.attributes) }
    }

    fn rise(&mut self) -> f64 {
        // SAFETY: the engine's two adjacent areas, as its search passed them.
        unsafe { f64::from((self.cost.direct.height_change)(self.from, self.area)) }
    }

    fn length(&mut self) -> f64 {
        let layout = self.cost.direct.layout;
        // SAFETY: the engine's ladder (when not null) and areas, their layouts read from the
        // running binary.
        unsafe {
            let ladder_length = (!self.ladder.is_null())
                .then(|| f64::from(field::<f32>(self.ladder, self.cost.ladder_length)));
            link_length(ladder_length, Some(f64::from(self.length)), || {
                let a: [f32; 3] = field(self.from, layout.center);
                let b: [f32; 3] = field(self.area, layout.center);
                let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
                f64::from(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
            })
        }
    }

    fn factor(&mut self, to: u32) -> Option<f64> {
        // SAFETY: the slot is the spec's factors table or 0, on the stack for the search.
        unsafe { raw_number_at(self.cost.l, self.cost.factors, f64::from(to)) }
    }
}

/// The way round the top `to` (spec.passBeside), or None where it names none. Read raw.
unsafe fn detour(l: L, cost: &NativeCost, to: u32) -> Option<f64> {
    let api = api();
    let top = (api.gettop)(l);
    raw_number(l, cost.beside, f64::from(to));
    let detour = ((api.type_of)(l, -1) == TNUMBER).then(|| (api.tonumber)(l, -1));
    (api.settop)(l, top);
    detour
}

/// The annotations' word on the area `to`: its factor (1: none), or None where it is closed.
/// Read raw.
unsafe fn annotated(l: L, cost: &NativeCost, to: u32) -> Option<f64> {
    let api = api();
    let top = (api.gettop)(l);
    let mut factor = 1.0;
    if cost.closed != 0 {
        raw_number(l, cost.closed, f64::from(to));
        let closed = (api.toboolean)(l, -1) != 0;
        (api.settop)(l, top);
        if closed {
            return None;
        }
    }
    if cost.factors != 0 {
        raw_number(l, cost.factors, f64::from(to));
        if (api.type_of)(l, -1) == TNUMBER {
            factor = (api.tonumber)(l, -1);
        }
        (api.settop)(l, top);
    }
    Some(factor)
}

/// The spec's number `name` (the spec at 4); nil gives `absent`.
unsafe fn spec_number(l: L, who: &str, name: &CStr, absent: Option<f64>) -> f64 {
    let api = api();
    (api.getfield)(l, 4, name.as_ptr());
    let kind = (api.type_of)(l, -1);
    let value = (api.tonumber)(l, -1);
    (api.settop)(l, -2);
    match (kind, absent) {
        (TNUMBER, _) => value,
        (TNIL, Some(absent)) => absent,
        _ => raise_where(
            l,
            format!("{who}: spec.{} is a number", name.to_string_lossy()),
        ),
    }
}

unsafe fn spec_kind(l: L, spec: c_int, name: &CStr) -> c_int {
    let api = api();
    (api.getfield)(l, spec, name.as_ptr());
    let kind = (api.type_of)(l, -1);
    (api.settop)(l, -2);
    kind
}

/// The path just computed laid to fit the bot player `cost.fit` names, if it names one: what
/// came of it kept on the cost. A panic leaves the path as the engine laid it.
///
/// # Safety
/// `path` is the live PathFollower the search just computed, on the game's thread.
unsafe fn fit_path(path: *mut u8, cost: &mut NativeCost) {
    let Some((entity, measures)) = cost.fit.take() else {
        return;
    };
    cost.fitted = Some(TIMERS.time(Span::Fit, || {
        guard(
            "ComputePath's fit",
            || path_fit_bind::fit(path, entity, measures),
            || Err("it failed".to_owned()),
        )
    }));
}

/// `spec.fit`: the measures of the bot player at 2 its path is laid to fit, or none.
unsafe fn fit_at(l: L) -> Option<(usize, Measures)> {
    let api = api();
    (api.getfield)(l, 4, c"fit".as_ptr());
    let kind = (api.type_of)(l, -1);
    if kind == TNIL {
        (api.settop)(l, -2);
        return None;
    }
    let (entity, entindex) = entity_at(l, 2);
    if kind != TTABLE || entity == 0 || *(entity as *const usize) != binding().player_vtable {
        raise_where(
            l,
            format!("ComputePath: spec.fit is a bot player's measures, and entity {entindex} or it is none"),
        );
    }
    let measures = measures_at(l, (api.gettop)(l));
    (api.settop)(l, -2);
    Some((entity, measures))
}

/// The bot at `index`: its INextBot, a CLuaNextBot's or a NextBot player's.
unsafe fn next_bot(l: L, index: c_int) -> *mut u8 {
    let (entity, entindex) = entity_at(l, index);
    let b = binding();
    if entity == 0 {
        raise_where(
            l,
            format!("ComputePath: entity {entindex} is not a NextBot"),
        );
    }
    match *(entity as *const usize) {
        vtable if vtable == b.bot_vtable => (entity + INEXTBOT_OFFSET) as *mut u8,
        vtable if vtable == b.player_vtable => (entity + PLAYER_INEXTBOT_OFFSET) as *mut u8,
        _ => raise_where(
            l,
            format!("ComputePath: entity {entindex} is not a NextBot"),
        ),
    }
}

/// The cost a search or a walk prices by, read from the spec at 4 (the bot at 2, `spec.fit`'s
/// player), its tables resolved raw onto the stack at 5 to 11; a Lua error naming `who` for a
/// spec that is not one.
unsafe fn read_cost(l: L, engine: &Engine, direct: &'static Direct, who: &str) -> NativeCost {
    let api = api();
    let layout = engine.layout;
    if spec_kind(l, 4, c"parts") != TNIL {
        raise_where(
            l,
            format!(
                "{who}: spec.parts reads each area's parent: price it with path_cost or its twin"
            ),
        );
    }
    for name in [c"cost", c"extra"] {
        if spec_kind(l, 4, name) != TNIL {
            raise_where(
                l,
                format!(
                    "{who}: spec.{} calls Lua a link: price it with path_cost or its twin",
                    name.to_string_lossy()
                ),
            );
        }
    }
    let sprints = spec_kind(l, 4, c"sprints");
    let sprint_jump = spec_kind(l, 4, c"sprintJump");
    let annotated = spec_kind(l, 4, c"annotations");
    let beside = spec_kind(l, 4, c"passBeside");
    let rooms = spec_kind(l, 4, c"rooms");
    let uncrossable = spec_kind(l, 4, c"uncrossable");
    if !matches!(sprints, TNIL | TTABLE)
        || !matches!(annotated, TNIL | TTABLE)
        || !matches!(beside, TNIL | TTABLE)
        || !matches!(rooms, TNIL | TTABLE)
        || !matches!(uncrossable, TNIL | TTABLE)
        || !matches!(sprint_jump, TNIL | TFUNCTION)
    {
        raise_where(
            l,
            format!(
                "{who}: spec.sprints, spec.annotations, spec.passBeside, \
                 spec.rooms and spec.uncrossable are tables, spec.sprintJump a function"
            ),
        );
    }
    raw_string(l, 4, c"clearance");
    let hull = clearance_bind::hull_at(l, 5, &format!("{who}: spec.clearance"));
    (api.settop)(l, 4);
    let fit = fit_at(l);
    let bound = spec_number(l, who, c"bound", Some(f64::INFINITY));
    let links = spec_number(l, who, c"links", Some(f64::INFINITY));
    raw_string(l, 4, c"pricer");
    let given = (api.type_of)(l, 5) != TNIL;
    let handle = handle_at(l, 5);
    (api.settop)(l, 4);
    if given && handle.is_none() {
        raise_where(
            l,
            format!("{who}: spec.pricer is {}", path_pricer_bind::WANTED),
        );
    }
    if handle.is_none() && spec_kind(l, 4, c"pricerTwin") != TNIL {
        raise_where(
            l,
            format!(
                "{who}: spec.pricerTwin is the Lua twin of spec.pricer, which this prices by: \
                 give the handle too"
            ),
        );
    }
    let pricing = if let Some(handle) = handle {
        let Some(pricer) = path_pricers::get(handle) else {
            raise_where(l, path_pricer_bind::RELEASED.replace("{}", who));
        };
        Pricing::Pricer(pricer)
    } else {
        Pricing::Base(Limits {
            jump_height: spec_number(l, who, c"jumpHeight", None),
            death_drop_height: spec_number(l, who, c"deathDropHeight", None),
        })
    };
    // resolved once a search: 5 the sprint jumps told (the bot's own, kept across its searches:
    // spec.sprintTold; else this search's), 6 the laid sprint links (nil where absent)
    raw_string(l, 4, c"sprintTold");
    if (api.type_of)(l, 5) != TTABLE {
        (api.settop)(l, 4);
        (api.createtable)(l, 0, 0);
    }
    raw_string(l, 4, c"sprints");
    // 7 and 8: the annotations' closed areas and factors (nil where absent)
    raw_string(l, 4, c"annotations");
    let annotations = (api.gettop)(l);
    if (api.type_of)(l, annotations) == TTABLE {
        raw_string(l, annotations, c"closed");
        raw_string(l, annotations, c"factors");
    } else {
        (api.pushnil)(l);
        (api.pushnil)(l);
    }
    (api.remove)(l, annotations);
    // 9: the tops gone round, 10 the spawn rooms, 11 the refused links (nil where absent)
    raw_string(l, 4, c"passBeside");
    raw_string(l, 4, c"rooms");
    raw_string(l, 4, c"uncrossable");
    let slot = |index: c_int| {
        if (api.type_of)(l, index) == TTABLE {
            index
        } else {
            0
        }
    };
    NativeCost {
        vtable: VTABLE.as_ptr(),
        l,
        direct,
        ladder_length: layout.ladder_length,
        bound,
        links,
        pricing,
        hull,
        spec: 4,
        told: 5,
        sprints: slot(6),
        closed: slot(7),
        factors: slot(8),
        beside: slot(9),
        rooms: slot(10),
        uncrossable: slot(11),
        sprint_jump: sprint_jump == TFUNCTION,
        sprint_from: Vec::new(),
        error: None,
        fit,
        fitted: None,
    }
}

/// Where the bot at 2 is a bot player whose last known area is stale (`path_start`), the
/// area nearest it written as its last known one for the search to start from, the area it
/// held put back as what this answers is dropped. The engine's own count of the bots in each
/// area (`IncrementPlayerCount`) is left as it was, since the area is back before its next
/// update. Nothing where the area holds, no area is near, or the start is not read on this
/// server (`engine.PathStartRefused`, published by `provide`); a Lua call that raised, or an
/// area that could not be read, is an error naming why.
///
/// # Safety
/// Called by `ComputePath` on the game's thread, the entity at 2 alive while what this answers
/// is held, `engine` and `direct` the bound engine's; what it answers is dropped before
/// `ComputePath` returns.
unsafe fn start_area(
    l: L,
    engine: &Engine,
    direct: &Direct,
) -> Result<Option<path_start::Substituted<*const u8>>, String> {
    let api = api();
    let (entity, _) = entity_at(l, 2);
    let b = binding();
    if *(entity as *const usize) != b.player_vtable {
        return Ok(None);
    }
    let Some(last_area) = start_read(b) else {
        return Ok(None);
    };
    let field = (entity + last_area.field) as *mut *const u8;
    let top = (api.gettop)(l);
    let started = start_from(l, engine, direct, *field, top);
    (api.settop)(l, top);
    // SAFETY: `field` is the player's CBaseCombatCharacter::m_lastNavArea, a pointer, found
    // through NextBot:GetLastKnownArea in each binary (`memory::last_area`, held to both by its
    // tests); the player is alive until `ComputePath` drops what this answers, before it returns
    Ok(started?.map(|nearest| path_start::Substituted::write(field, nearest)))
}

/// Where a bot player's last known area is, with what copies an area for `path_start` to
/// measure, or nothing where either was not read on this server.
fn start_read(b: &Binding) -> Option<&crate::memory::last_area::LastArea> {
    b.clearance.as_ref().ok()?;
    b.last_area.as_ref().ok()
}

/// Why a bot player's search starts where the engine says, however stale its last known area:
/// the field was not read, or an area is not copied as a hull's clearance copies it.
fn start_refused(b: &Binding) -> Option<String> {
    let why = b.last_area.as_ref().err().or(b.clearance.as_ref().err())?;
    Some(format!("searches start from the last known area: {why}"))
}

/// The area the search from the bot at 2 starts from in place of `last`, its last known area
/// (null for none), or nothing where `last` holds or no area is near. What it pushed is left
/// above `top`.
///
/// # Safety
/// As `start_area`, `last` null or a live CNavArea.
unsafe fn start_from(
    l: L,
    engine: &Engine,
    direct: &Direct,
    last: *const u8,
    top: c_int,
) -> Result<Option<*const u8>, String> {
    let feet = feet_of(l, engine)?;
    let last = if last.is_null() {
        None
    } else {
        Some(clearance_bind::around(last)?.0)
    };
    let nearest = || nearest_area(l, direct, top + 1).transpose();
    path_start::start(last.as_ref(), feet, nearest).transpose()
}

/// The feet of the entity at 2 (`GetPos`), its Vector left at the top.
///
/// # Safety
/// `l` is the game's Lua state, in a call whose argument 2 is an entity, and `engine` the bound
/// engine's (its `get_vector` reads a Vector off the stack).
unsafe fn feet_of(l: L, engine: &Engine) -> Result<[f64; 3], String> {
    let api = api();
    (api.getfield)(l, 2, c"GetPos".as_ptr());
    (api.pushvalue)(l, 2);
    if (api.pcall)(l, 1, 1, 0) != 0 {
        let why = tostring(l, -1);
        return Err(format!("the bot's GetPos raised: {why}"));
    }
    let at = (engine.get_vector)((api.gettop)(l));
    if at.is_null() {
        let answer = tostring(l, -1);
        return Err(format!("the bot's GetPos answered {answer}, not a Vector"));
    }
    let at = *at;
    Ok([f64::from(at[0]), f64::from(at[1]), f64::from(at[2])])
}

/// The area nearest the Vector at `feet` on the ground within `NEAREST_AREA_REACH`
/// (`navmesh.GetNearestNavArea`), or nothing where none is. What it pushed is left on the stack.
///
/// # Safety
/// `l` is the game's Lua state, `feet` a Vector's index on its stack, and `direct` the bound
/// engine's (its `get_area` reads a nav area off the stack).
unsafe fn nearest_area(l: L, direct: &Direct, feet: c_int) -> Result<Option<*const u8>, String> {
    let api = api();
    (api.getfield)(l, GLOBALSINDEX, c"navmesh".as_ptr());
    if (api.type_of)(l, -1) != TTABLE {
        return Err("there is no navmesh library".to_owned());
    }
    (api.getfield)(l, -1, c"GetNearestNavArea".as_ptr());
    (api.pushvalue)(l, feet);
    (api.pushboolean)(l, 0);
    (api.pushnumber)(l, path_start::NEAREST_AREA_REACH);
    (api.pushboolean)(l, 0);
    (api.pushboolean)(l, 1);
    if (api.pcall)(l, 5, 1, 0) != 0 {
        let why = tostring(l, -1);
        return Err(format!("navmesh.GetNearestNavArea raised: {why}"));
    }
    if (api.type_of)(l, -1) == TNIL {
        return Ok(None);
    }
    let area = (direct.get_area)((api.gettop)(l));
    if area.is_null() {
        let answer = tostring(l, -1);
        return Err(format!(
            "navmesh.GetNearestNavArea answered {answer}, not a nav area"
        ));
    }
    Ok(Some(area))
}

/// engine.ComputePath(path, bot, goal, spec)
///
/// Computes a path with the engine's own search, priced by `spec` with no call into Lua for a link.
/// The search starts from the actor's last known area. For a bot player whose last known area is gone,
/// or more than 100 units from its feet (in water, or carried off the mesh), it starts from the area
/// nearest the actor within 500 units, and the last known area is put back after, even where the
/// search raises an error. Where `engine.PathStartRefused` is set, the last known area was not
/// found in this server and every search starts from it, however stale. Where the actor's `GetPos`
/// or `navmesh.GetNearestNavArea` raises, or answers neither a Vector nor a nav area (nil, for no
/// area near, is an answer), this raises a Lua error naming why.
/// `nextbot2.locomotion.path_cost` describes the spec.
///
/// @param path PathFollower The path to lay; one computing already is refused with a Lua error.
/// @param bot Entity A NextBot or a bot player.
/// @param goal Vector Where the path goes.
/// @param spec table How each link is priced, `nextbot2.locomotion.path_cost`'s spec.
/// @return boolean found Whether it found the goal.
/// @return number|string fitted Where `spec.fit` asked for the path laid to fit a bot player, how many points that moved, or why none was.
unsafe extern "C-unwind" fn compute_path(l: L) -> c_int {
    let api = api();
    let (Some(Ok(engine)), Some(direct)) = (ENGINE.get(), direct()) else {
        raise_where(l, "ComputePath: not bound".into());
    };
    (api.settop)(l, 4);
    (api.checktype)(l, 4, TTABLE);
    let path = (engine.get_userdata)(engine.path_type, 1);
    if path.is_null() {
        raise_where(l, "ComputePath: argument 1 is not a PathFollower".into());
    }
    let layout = engine.layout;
    if field::<f32>(path, layout.computing) != 0.0 {
        raise_where(l, "ComputePath: the path is computing already".into());
    }
    let bot = next_bot(l, 2);
    let goal = (engine.get_vector)(3);
    if goal.is_null() {
        raise_where(l, "ComputePath: argument 3 is not a Vector".into());
    }
    let mut cost = read_cost(l, engine, direct, "ComputePath");
    let started = match start_area(l, engine, direct) {
        Ok(started) => started,
        Err(why) => raise_where(l, format!("ComputePath: {why}")),
    };
    let found = TIMERS.time(Span::Search, || {
        gmod::search(l, engine, path, bot, goal, &mut cost)
    });
    // the bot's own last known area, as the engine keeps it, back for its next update (dropped
    // as well where the search raised, as the error unwinds through this frame)
    drop(started);
    // where the search itself does not lay the path to fit (linux64's, GMod's whole method), it
    // is laid here
    fit_path(path, &mut cost);
    if let Some(error) = cost.error {
        raise_where(l, format!("ComputePath: {error}"));
    }
    (api.pushboolean)(l, found as c_int);
    match cost.fitted {
        Some(Ok(moved)) => (api.pushnumber)(l, moved as f64),
        Some(Err(why)) => push_str(l, &why),
        None => (api.pushnil)(l),
    }
    2
}

/// The live mesh as a walk reads it (`travel::Walks`): each area by its id, its pointer and its
/// copy kept as the walk meets it, each move priced by `price_from`, as the engine's search
/// prices it. A ladder is not walked: the areas' connections are their sides'.
struct LiveMesh<'a> {
    cost: &'a mut NativeCost,
    areas: HashMap<u32, (*const u8, Area)>,
    /// Why the mesh could not be read, raised once the walk is done.
    error: Option<String>,
}

impl LiveMesh<'_> {
    /// Keeps `area` by its id, read with what it connects to; its id, and those it leads to.
    unsafe fn meet(&mut self, area: *const u8) -> Result<(u32, Vec<*const u8>), String> {
        let (copy, next) = clearance_bind::around(area)?;
        self.areas.insert(copy.id, (area, copy));
        Ok((copy.id, next))
    }
}

impl Walks for LiveMesh<'_> {
    fn neighbors(&mut self, from: u32, out: &mut Vec<u32>) {
        let Some(&(area, _)) = self.areas.get(&from) else {
            return;
        };
        // SAFETY: an area of the engine's mesh, met this walk, on the game's thread in a Lua call.
        let next = match unsafe { clearance_bind::around(area) } {
            Ok((_, next)) => next,
            Err(why) => {
                self.error.get_or_insert(why);
                return;
            }
        };
        for other in next {
            // SAFETY: as above: the engine's own connection.
            match unsafe { self.meet(other) } {
                Ok((id, _)) => out.push(id),
                Err(why) => {
                    self.error.get_or_insert(why);
                }
            }
        }
    }

    fn price(&mut self, so_far: f64, from: u32, to: u32) -> f64 {
        let (Some(&(from, _)), Some(&(area, _))) = (self.areas.get(&from), self.areas.get(&to))
        else {
            return IMPASSABLE;
        };
        let cost = &mut *self.cost;
        guard(
            "Travel cost",
            // SAFETY: two adjacent areas of the engine's mesh; the spec's tables on the stack.
            || unsafe { price_from(cost, so_far, area, from, std::ptr::null(), 0.0) },
            || IMPASSABLE,
        )
    }
}

/// engine.Travel(start, bot, query, spec)
///
/// Walks the mesh from a nav area and lays no path. Each move is priced for the actor by its spec, as
/// `engine.ComputePath` prices it, and no ladder is walked. The walk is cut at `query.range` and at
/// `spec.bound`. `nextbot2.world.travel` calls it.
///
/// @param start CNavArea The area the walk starts from.
/// @param bot Entity The actor each move is priced for.
/// @param query table What is asked: `goal`, a nav area, for the cost of reaching it; `near`, a Vector, for the area reached nearest it; neither, for every area reached; and `range`, where the walk is cut, or nil for none.
/// @param spec table How each move is priced, as `engine.ComputePath` takes it.
/// @return any answer For `goal`, the cost of reaching it, or nil. For `near`, the id of the area reached nearest it, or nil where none was reached. For neither, a table of each area reached's cost by its id, the start's 0.
/// @return number cost For `near`, the cost of reaching that area.
/// @return number distance For `near`, how far that area's floor's nearest point is from `query.near`.
unsafe extern "C-unwind" fn travel(l: L) -> c_int {
    let api = api();
    let (Some(Ok(engine)), Some(direct)) = (ENGINE.get(), direct()) else {
        raise_where(l, "Travel: not bound".into());
    };
    (api.settop)(l, 4);
    (api.checktype)(l, 3, TTABLE);
    (api.checktype)(l, 4, TTABLE);
    let start = (direct.get_area)(1);
    if start.is_null() {
        raise_where(l, "Travel: argument 1 is not a nav area".into());
    }
    next_bot(l, 2);
    (api.getfield)(l, 3, c"range".as_ptr());
    let range = match (api.type_of)(l, -1) {
        TNIL => f64::INFINITY,
        TNUMBER => (api.tonumber)(l, -1),
        _ => raise_where(l, "Travel: query.range is a number".into()),
    };
    (api.settop)(l, 4);
    (api.getfield)(l, 3, c"goal".as_ptr());
    let goal_area = if (api.type_of)(l, -1) == TNIL {
        None
    } else {
        let area = (direct.get_area)((api.gettop)(l));
        if area.is_null() {
            raise_where(l, "Travel: query.goal is not a nav area".into());
        }
        Some(area)
    };
    (api.settop)(l, 4);
    (api.getfield)(l, 3, c"near".as_ptr());
    let near = if (api.type_of)(l, -1) == TNIL {
        None
    } else {
        let at = (engine.get_vector)((api.gettop)(l));
        if at.is_null() {
            raise_where(l, "Travel: query.near is not a Vector".into());
        }
        let at = *at;
        Some([f64::from(at[0]), f64::from(at[1]), f64::from(at[2])])
    };
    (api.settop)(l, 4);
    if goal_area.is_some() && near.is_some() {
        raise_where(
            l,
            "Travel: a query asks for a goal or for near, not both".into(),
        );
    }
    let mut cost = read_cost(l, engine, direct, "Travel");
    cost.fit = None;
    let mut mesh = LiveMesh {
        cost: &mut cost,
        areas: HashMap::new(),
        error: None,
    };
    let first = mesh.meet(start);
    let goal = match goal_area.map(|area| mesh.meet(area)) {
        Some(Ok((id, _))) => Some(id),
        Some(Err(why)) => raise_where(l, format!("Travel: {why}")),
        None => None,
    };
    let start = match first {
        Ok((id, _)) => id,
        Err(why) => raise_where(l, format!("Travel: {why}")),
    };
    let walked = TIMERS.time(Span::Search, || travel::walk(&mut mesh, start, range, goal));
    if let Some(why) = mesh.error.take() {
        raise_where(l, format!("Travel: {why}"));
    }
    let areas = std::mem::take(&mut mesh.areas);
    if let Some(why) = cost.error.take() {
        raise_where(l, format!("Travel: {why}"));
    }
    if let Some(goal) = goal {
        match walked.cost_of(goal) {
            Some(spent) => (api.pushnumber)(l, spent),
            None => (api.pushnil)(l),
        }
        return 1;
    }
    if let Some(at) = near {
        let away = |id: u32| {
            areas.get(&id).map_or(f64::NAN, |(_, area)| {
                let p = area.closest_point(at);
                ((p[0] - at[0]).powi(2) + (p[1] - at[1]).powi(2) + (p[2] - at[2]).powi(2)).sqrt()
            })
        };
        return match walked.nearest(away) {
            Some((id, spent, distance)) => {
                (api.pushnumber)(l, f64::from(id));
                (api.pushnumber)(l, spent);
                (api.pushnumber)(l, distance);
                3
            }
            None => {
                (api.pushnil)(l);
                1
            }
        };
    }
    (api.createtable)(l, 0, walked.reached.len() as c_int);
    for (id, spent) in walked.reached {
        (api.pushnumber)(l, f64::from(id));
        (api.pushnumber)(l, spent);
        (api.rawset)(l, -3);
    }
    1
}

/// Puts `ComputePath` on the engine table at the top, or `ComputePathRefused` saying why not.
///
/// # Safety
/// `l` is a live state, the engine table at its top.
pub(crate) unsafe fn provide(l: L) {
    let api = api();
    let refused = match (ENGINE.get(), direct()) {
        (Some(Ok(_)), Some(_)) => None,
        (Some(Err(why)), _) => Some(why.clone()),
        (None, _) => Some("Path:Compute was not read".to_owned()),
        (_, None) => Some("the areas are not read directly (path_cost.DirectRefused)".to_owned()),
    };
    match refused {
        None => {
            foundation::lua::set_function(l, c"ComputePath", compute_path);
            // Why a bot player's search starts from its last known area however stale: the
            // field was not found in this server, or an area is not copied as a hull's
            // clearance copies it.
            if let Some(why) = start_refused(binding()) {
                push_str(l, &why);
                (api.setfield)(l, -2, c"PathStartRefused".as_ptr());
            }
        }
        // Why there is no `engine.ComputePath`: GMod's `Path:Compute` was not read, or the areas
        // are not read directly (`nextbot2.locomotion.path_cost.DirectRefused`).
        Some(ref why) => {
            push_str(l, why);
            (api.setfield)(l, -2, c"ComputePathRefused".as_ptr());
        }
    }
    // a walk reads the areas' connections as a hull's clearance does
    let travel_refused = refused.or_else(|| binding().clearance.as_ref().err().cloned());
    match travel_refused {
        None => foundation::lua::set_function(l, c"Travel", travel),
        // Why there is no `engine.Travel`: as for `ComputePathRefused`, or the areas' connections
        // were not read as a hull's clearance reads them.
        Some(why) => {
            push_str(l, &format!("no walk over the mesh: {why}"));
            (api.setfield)(l, -2, c"TravelRefused".as_ptr());
        }
    }
}
