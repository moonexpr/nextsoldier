//! `engine.ComputePath(path, bot, goal, spec) -> found`: a PathFollower computed by the engine's
//! own search, priced by an `IPathCost` of ours (`path_compute`'s layout, GMod's `Path:Compute`
//! read from its code), so no Lua runs a link: the link's areas read as fields
//! (`area_layout`), the hull's clearance and the sprint links from their Lua memo tables through
//! the C API, the rise as the engine computes it. Lua is called only where a memo has no verdict
//! yet (a clearance's `Area`/`Link`, the bot's `sprintJump`), and only protected: an error must
//! not unwind through the engine's frames, so it refuses the link and is raised once the search
//! is done.
//!
//! The spec is `nextbot2.locomotion.path_cost`'s, without `cost` or `extra`: what calls Lua a
//! link is the Lua cost's to price (`Path:Compute` with path_cost or its twin), refused here.
//! `spec.annotations` (the annotations binding the bot) is read raw, as path_cost reads it: a
//! closed area refused, a step into a factored one scaled.
//! As GMod's own method does, it refuses a path already computing, marks it computing, calls the
//! path's method after, and deletes it then where Lua deleted it meanwhile.
//!
//! On win64 the engine's `Path::Compute` is called. On linux64 GCC inlined it into GMod's method,
//! so the SDK's own is run (`path_compute::compute`) over the engine's parts
//! (`path_compute_itanium`), our cost handed to the engine's `NavAreaBuildPath` as GMod's
//! inlined code hands it Lua's.

use crate::engine::{binding, entity_at};
use crate::memory::hook::guard;
#[cfg(windows)]
use crate::memory::layout::{INEXTBOT_OFFSET, PLAYER_INEXTBOT_OFFSET};
#[cfg(windows)]
use crate::nb_locomotion::path_compute::ComputeLayout;
#[cfg(target_os = "linux")]
use crate::nb_locomotion::path_compute::{compute, ComputeLimits, PathEngine, PathResult};
#[cfg(target_os = "linux")]
use crate::nb_locomotion::path_compute_itanium::{
    ComputeItanium, NUM_TRAVERSE_TYPES, ON_GROUND, SEGMENT_AREA, SEGMENT_HOW, SEGMENT_LADDER,
    SEGMENT_POS, SEGMENT_TYPE,
};
use crate::nb_locomotion::path_cost::{
    base_price, link_length, past_bound, rise_extra, Limits, IMPASSABLE,
};
use crate::nb_locomotion::path_cost_bind::{direct, Direct};
use foundation::lua::{
    api, push_str, raise_where, GLOBALSINDEX, L, TBOOLEAN, TFUNCTION, TNIL, TNUMBER, TTABLE,
};
use std::ffi::{c_int, c_void, CStr};
use std::sync::OnceLock;

type GetUserdata = unsafe extern "C" fn(*const c_void, c_int) -> *mut u8;
type GetVector = unsafe extern "C" fn(c_int) -> *const [f32; 3];
#[cfg(windows)]
type Compute =
    unsafe extern "C" fn(*mut u8, *mut u8, *const [f32; 3], *mut NativeCost, f32, bool) -> bool;
type Operator =
    unsafe extern "C" fn(*mut NativeCost, *const u8, *const u8, *const u8, *const u8, f32) -> f32;

/// GMod's Path:Compute as the binding read it.
#[cfg(windows)]
struct Engine {
    get_userdata: GetUserdata,
    path_type: *const c_void,
    get_vector: GetVector,
    compute: Compute,
    layout: ComputeLayout,
}

// SAFETY: the addresses are the server binary's (either platform's Engine), read once at bind
// and only called on the game's thread.
unsafe impl Send for Engine {}
unsafe impl Sync for Engine {}

static ENGINE: OnceLock<Result<Engine, String>> = OnceLock::new();

/// The binding's word on GMod's Path:Compute (`path_compute::read` over server.dll at `base`).
///
/// # Safety
/// `base` is server.dll's load address, the layout read from that same image.
#[cfg(windows)]
pub(crate) unsafe fn set_layout(base: usize, layout: Result<ComputeLayout, String>) {
    let engine = layout.map(|layout| Engine {
        get_userdata: std::mem::transmute::<usize, GetUserdata>(base + layout.get_userdata),
        path_type: (base + layout.path_type) as *const c_void,
        get_vector: std::mem::transmute::<usize, GetVector>(base + layout.get_vector),
        compute: std::mem::transmute::<usize, Compute>(base + layout.compute),
        layout,
    });
    let _ = ENGINE.set(engine);
}

/// `CNavMesh::GetNearestNavArea(this, pos, anyZ, maxDist, checkLOS, checkGround, team)`.
#[cfg(target_os = "linux")]
type Nearest =
    unsafe extern "C" fn(*mut u8, *const [f32; 3], bool, f32, bool, bool, c_int) -> *mut u8;
/// `CNavArea::GetZ(this, x, y)`.
#[cfg(target_os = "linux")]
type GetZ = unsafe extern "C" fn(*const u8, f32, f32) -> f32;
/// `CNavMesh::GetGroundHeight(this, pos, height, normal)`.
#[cfg(target_os = "linux")]
type GroundHeight = unsafe extern "C" fn(*mut u8, *const [f32; 3], *mut f32, *mut [f32; 3]) -> bool;
/// `CBaseEntity::GetTeamNumber(this)`.
#[cfg(target_os = "linux")]
type TeamNumber = unsafe extern "C" fn(*mut u8) -> c_int;
/// `NavAreaBuildPath<IPathCost>(start, goalArea, goalPos, costFunc, closest, maxPathLength,
/// teamID, ignoreNavBlockers)`.
#[cfg(target_os = "linux")]
type BuildPath = unsafe extern "C" fn(
    *mut u8,
    *mut u8,
    *const [f32; 3],
    *mut NativeCost,
    *mut *mut u8,
    f32,
    c_int,
    bool,
) -> bool;
/// `Path::BuildTrivialPath(this, bot, goal)` and `Path::ComputePathDetails(this, bot, start)`.
#[cfg(target_os = "linux")]
type PathTo = unsafe extern "C" fn(*mut u8, *mut u8, *const [f32; 3]) -> bool;
/// `Path::Optimize(this, bot)`.
#[cfg(target_os = "linux")]
type Optimize = unsafe extern "C" fn(*mut u8, *mut u8);
/// `Path::PostProcess(this)`, and the virtuals taking the object alone.
#[cfg(target_os = "linux")]
type Method = unsafe extern "C" fn(*mut u8);
/// The virtuals answering a pointer: `INextBot::GetPosition`, `INextBot::GetEntity`,
/// `CBaseCombatCharacter::GetLastKnownArea`.
#[cfg(target_os = "linux")]
type Getter = unsafe extern "C" fn(*mut u8) -> *mut u8;
/// `Path::OnPathChanged(this, bot, result)`.
#[cfg(target_os = "linux")]
type OnPathChanged = unsafe extern "C" fn(*mut u8, *mut u8, c_int);

/// GMod's Path:Compute and the parts of the SDK's Path::Compute it inlined, as the binding read
/// them, absolute.
#[cfg(target_os = "linux")]
struct Engine {
    get_userdata: GetUserdata,
    path_type: *const c_void,
    get_vector: GetVector,
    /// `TheNavMesh`: the static holding the mesh, read each search.
    nav_mesh: *const *mut u8,
    nearest: Nearest,
    get_z: GetZ,
    ground_height: GroundHeight,
    team_number: TeamNumber,
    build_path: BuildPath,
    build_trivial_path: PathTo,
    compute_details: PathTo,
    optimize: Optimize,
    post_process: Method,
    layout: ComputeItanium,
}

/// The binding's word on GMod's Path:Compute and the parts it inlined
/// (`path_compute_itanium::read` over server.so at `base`).
///
/// # Safety
/// `base` is server.so's load address, the layout read from that same image.
#[cfg(target_os = "linux")]
pub(crate) unsafe fn set_layout(base: usize, layout: Result<ComputeItanium, String>) {
    let engine = layout.map(|layout| Engine {
        get_userdata: std::mem::transmute::<usize, GetUserdata>(base + layout.get_userdata),
        path_type: (base + layout.path_type) as *const c_void,
        get_vector: std::mem::transmute::<usize, GetVector>(base + layout.get_vector),
        nav_mesh: (base + layout.nav_mesh) as *const *mut u8,
        nearest: std::mem::transmute::<usize, Nearest>(base + layout.nearest),
        get_z: std::mem::transmute::<usize, GetZ>(base + layout.get_z),
        ground_height: std::mem::transmute::<usize, GroundHeight>(base + layout.ground_height),
        team_number: std::mem::transmute::<usize, TeamNumber>(base + layout.team_number),
        build_path: std::mem::transmute::<usize, BuildPath>(base + layout.build_path),
        build_trivial_path: std::mem::transmute::<usize, PathTo>(base + layout.build_trivial_path),
        compute_details: std::mem::transmute::<usize, PathTo>(base + layout.compute_details),
        optimize: std::mem::transmute::<usize, Optimize>(base + layout.optimize),
        post_process: std::mem::transmute::<usize, Method>(base + layout.post_process),
        layout,
    });
    let _ = ENGINE.set(engine);
}

/// The virtual at byte offset `offset` of `object`'s vtable.
///
/// # Safety
/// `object` is a live polymorphic object whose vtable reaches `offset`.
#[cfg(target_os = "linux")]
unsafe fn virtual_at(object: *mut u8, offset: usize) -> usize {
    *(*(object as *const *const u8)).add(offset).cast::<usize>()
}

/// One search's path, bot and cost: what the SDK's Path::Compute runs on (`path_compute`),
/// each step the engine's own part.
#[cfg(target_os = "linux")]
struct ItaniumPath<'a> {
    engine: &'a Engine,
    path: *mut u8,
    bot: *mut u8,
    cost: *mut NativeCost,
}

#[cfg(target_os = "linux")]
impl ItaniumPath<'_> {
    /// `bot->GetEntity()`.
    fn entity(&mut self) -> *mut u8 {
        // SAFETY: `bot` is the live INextBot `next_bot` found; `get_entity` its vtable's offset.
        unsafe {
            let get: Getter =
                std::mem::transmute(virtual_at(self.bot, self.engine.layout.get_entity));
            get(self.bot)
        }
    }

    /// The path's segment `i`, under `max_segments` (`compute` stops the chain short of it).
    fn segment(&self, i: usize) -> *mut u8 {
        let layout = &self.engine.layout;
        debug_assert!(i < layout.max_segments);
        // SAFETY: `path` is a live Path; segment `i` lies within its `m_path` array.
        unsafe { self.path.add(layout.segments + i * layout.stride) }
    }

    /// `mesh` the nav mesh, TheNavMesh read now.
    fn mesh(&self) -> *mut u8 {
        // SAFETY: `nav_mesh` is server.so's static, set once the mesh exists, before any bot.
        unsafe { *self.engine.nav_mesh }
    }
}

#[cfg(target_os = "linux")]
impl PathEngine for ItaniumPath<'_> {
    type Position = *const [f32; 3];

    fn invalidate(&mut self) {
        // SAFETY: `path` is the live Path GMod's userdata held; `invalidate` its vtable's offset.
        unsafe {
            let call: Method =
                std::mem::transmute(virtual_at(self.path, self.engine.layout.invalidate));
            call(self.path);
        }
    }

    fn position(&mut self) -> Self::Position {
        // SAFETY: `bot` is the live INextBot; `get_position` its vtable's offset.
        unsafe {
            let get: Getter =
                std::mem::transmute(virtual_at(self.bot, self.engine.layout.get_position));
            get(self.bot) as *const [f32; 3]
        }
    }

    fn start_area(&mut self) -> Option<usize> {
        let entity = self.entity();
        // SAFETY: `entity` is the bot's own, a CBaseCombatCharacter; `last_known_area` its
        // vtable's offset.
        let area = unsafe {
            let get: Getter =
                std::mem::transmute(virtual_at(entity, self.engine.layout.last_known_area));
            get(entity)
        };
        (!area.is_null()).then_some(area as usize)
    }

    fn nearest_area(&mut self, goal: &[f32; 3], reach: f32) -> Option<usize> {
        // SAFETY: the mesh is live and `nearest` its GetNearestNavArea, called as GMod's
        // inlined code calls it: any z, line of sight and ground checked, any team (-2).
        let area = unsafe { (self.engine.nearest)(self.mesh(), goal, true, reach, true, true, -2) };
        (!area.is_null()).then_some(area as usize)
    }

    fn build_trivial_path(&mut self, goal: &[f32; 3]) {
        // SAFETY: `path` and `bot` are live; the function is Path::BuildTrivialPath.
        unsafe { (self.engine.build_trivial_path)(self.path, self.bot, goal) };
    }

    fn z_at(&mut self, area: usize, x: f32, y: f32) -> f32 {
        // SAFETY: `area` is the mesh's, as GetNearestNavArea answered it.
        unsafe { (self.engine.get_z)(area as *const u8, x, y) }
    }

    fn ground_height(&mut self, pos: &mut [f32; 3]) {
        let pos: *mut [f32; 3] = pos;
        // SAFETY: the mesh is live; its height written to the position's own z, no normal, as
        // GMod's inlined code passes them.
        unsafe {
            (self.engine.ground_height)(
                self.mesh(),
                pos,
                pos.cast::<f32>().add(2),
                std::ptr::null_mut(),
            )
        };
    }

    fn team(&mut self) -> i32 {
        let entity = self.entity();
        // SAFETY: `entity` is the bot's own; the function is CBaseEntity::GetTeamNumber.
        unsafe { (self.engine.team_number)(entity) }
    }

    fn build_path(
        &mut self,
        start: usize,
        goal_area: Option<usize>,
        goal: &[f32; 3],
        team: i32,
    ) -> (bool, Option<usize>) {
        let mut closest = std::ptr::null_mut();
        let goal_area = goal_area.map_or(std::ptr::null_mut(), |area| area as *mut u8);
        // SAFETY: the areas are the mesh's; `cost` our live IPathCost, its vtable first; no
        // length limit and nav blockers heeded, as GMod's inlined code calls it.
        let found = unsafe {
            (self.engine.build_path)(
                start as *mut u8,
                goal_area,
                goal,
                self.cost,
                &mut closest,
                0.0,
                team,
                false,
            )
        };
        (found, (!closest.is_null()).then_some(closest as usize))
    }

    fn parent(&mut self, area: usize) -> Option<usize> {
        // SAFETY: `area` is the mesh's; `parent` its m_parent.
        let parent: usize = unsafe { field(area as *const u8, self.engine.layout.parent) };
        (parent != 0).then_some(parent)
    }

    fn parent_how(&mut self, area: usize) -> i32 {
        // SAFETY: `area` is the mesh's; `parent_how` its m_parentHow.
        unsafe { field(area as *const u8, self.engine.layout.parent_how) }
    }

    fn set_segment_count(&mut self, count: usize) {
        // SAFETY: `path` is live; `segment_count` its m_segmentCount, an int.
        unsafe {
            self.path
                .add(self.engine.layout.segment_count)
                .cast::<c_int>()
                .write_unaligned(count as c_int)
        };
    }

    fn set_area_segment(&mut self, i: usize, area: usize, how: i32) {
        let segment = self.segment(i);
        // SAFETY: `segment` is within the path's array; the fields the SDK's Segment's.
        unsafe {
            segment
                .add(SEGMENT_AREA)
                .cast::<usize>()
                .write_unaligned(area);
            segment.add(SEGMENT_HOW).cast::<i32>().write_unaligned(how);
            segment
                .add(SEGMENT_TYPE)
                .cast::<i32>()
                .write_unaligned(ON_GROUND);
        }
    }

    fn set_goal_segment(&mut self, i: usize, area: usize, pos: [f32; 3]) {
        let segment = self.segment(i);
        // SAFETY: as `set_area_segment`.
        unsafe {
            segment
                .add(SEGMENT_AREA)
                .cast::<usize>()
                .write_unaligned(area);
            segment
                .add(SEGMENT_POS)
                .cast::<[f32; 3]>()
                .write_unaligned(pos);
            segment
                .add(SEGMENT_LADDER)
                .cast::<usize>()
                .write_unaligned(0);
            segment
                .add(SEGMENT_HOW)
                .cast::<i32>()
                .write_unaligned(NUM_TRAVERSE_TYPES);
            segment
                .add(SEGMENT_TYPE)
                .cast::<i32>()
                .write_unaligned(ON_GROUND);
        }
    }

    fn compute_details(&mut self, start: Self::Position) -> bool {
        // SAFETY: `path` and `bot` are live; `start` the bot's own position.
        unsafe { (self.engine.compute_details)(self.path, self.bot, start) }
    }

    fn optimize(&mut self) {
        // SAFETY: `path` and `bot` are live; the function is Path::Optimize.
        unsafe { (self.engine.optimize)(self.path, self.bot) };
    }

    fn post_process(&mut self) {
        // SAFETY: `path` is live; the function is Path::PostProcess.
        unsafe { (self.engine.post_process)(self.path) };
    }

    fn on_path_changed(&mut self, result: PathResult) {
        // SAFETY: `path` and `bot` are live; `on_path_changed` the path's vtable's offset.
        unsafe {
            let call: OnPathChanged =
                std::mem::transmute(virtual_at(self.path, self.engine.layout.on_path_changed));
            call(self.path, self.bot, result as c_int);
        }
    }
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
    limits: Limits,
    /// Absolute stack indices, resolved once a search (0: none): the spec, the sprint jumps
    /// the bot was asked of, the clearance and its two memos, the laid sprint links.
    spec: c_int,
    told: c_int,
    clearance: c_int,
    areas_memo: c_int,
    links_memo: c_int,
    sprints: c_int,
    /// The annotations binding the bot (spec.annotations): its closed areas and its factors.
    closed: c_int,
    factors: c_int,
    /// The obstacles' tops the walker goes round, not over (spec.passBeside): the way round.
    beside: c_int,
    sprint_jump: bool,
    /// This search's own: whether the hull fits an area (by id: 0 unasked, 1 fits, 2 not), and
    /// whether an area leaves by any laid sprint jump (0 unasked, 1 none, 2 some).
    area_fits: Vec<u8>,
    sprint_from: Vec<u8>,
    /// The first error Lua gave: raised once the search is done.
    error: Option<String>,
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

/// Pushes the Lua area of id `id` (`navmesh.GetNavAreaByID`), or false.
unsafe fn push_area(l: L, cost: &mut NativeCost, id: f64) -> bool {
    let api = api();
    (api.getfield)(l, GLOBALSINDEX, c"navmesh".as_ptr());
    (api.getfield)(l, -1, c"GetNavAreaByID".as_ptr());
    (api.remove)(l, -2);
    (api.pushnumber)(l, id);
    protected(l, cost, 1)
}

/// Asks the clearance's `method` of the areas with ids `areas`, protected: its verdict, which
/// it also keeps in its memo; None when Lua failed.
unsafe fn ask_clearance(l: L, cost: &mut NativeCost, method: &CStr, areas: &[f64]) -> Option<bool> {
    let api = api();
    let top = (api.gettop)(l);
    raw_string(l, cost.clearance, method);
    (api.pushvalue)(l, cost.clearance);
    for id in areas {
        if !push_area(l, cost, *id) {
            (api.settop)(l, top);
            return None;
        }
    }
    let asked = protected(l, cost, areas.len() as c_int + 1);
    let fits = asked && (api.toboolean)(l, -1) != 0;
    (api.settop)(l, top);
    asked.then_some(fits)
}

/// Whether the hull fits the area `id`: this search's, else the clearance's memo, else asked.
unsafe fn area_fits(l: L, cost: &mut NativeCost, id: u32) -> Option<bool> {
    let at = id as usize;
    if let Some(&known @ 1..=2) = cost.area_fits.get(at) {
        return Some(known == 1);
    }
    let api = api();
    let mut fits = None;
    if cost.areas_memo != 0 {
        raw_number(l, cost.areas_memo, f64::from(id));
        if (api.type_of)(l, -1) == TBOOLEAN {
            fits = Some((api.toboolean)(l, -1) != 0);
        }
        (api.settop)(l, -2);
    }
    let fits = match fits {
        Some(fits) => fits,
        None => ask_clearance(l, cost, c"Area", &[f64::from(id)])?,
    };
    if cost.area_fits.len() <= at {
        cost.area_fits.resize(at + 1, 0);
    }
    cost.area_fits[at] = if fits { 1 } else { 2 };
    Some(fits)
}

/// Whether the hull crosses from `from` into `to`: the clearance's memo, else asked.
unsafe fn link_fits(l: L, cost: &mut NativeCost, from: u32, to: u32) -> Option<bool> {
    let api = api();
    if cost.links_memo != 0 {
        let top = (api.gettop)(l);
        raw_number(l, cost.links_memo, f64::from(from));
        if (api.type_of)(l, -1) == TTABLE {
            raw_number(l, (api.gettop)(l), f64::from(to));
            if (api.type_of)(l, -1) == TBOOLEAN {
                let fits = (api.toboolean)(l, -1) != 0;
                (api.settop)(l, top);
                return Some(fits);
            }
        }
        (api.settop)(l, top);
    }
    ask_clearance(l, cost, c"Link", &[f64::from(from), f64::from(to)])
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

/// The price of moving from `from` into `area`, or IMPASSABLE.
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
    let l = cost.l;
    let layout = cost.direct.layout;
    if cost.links < 1.0 {
        return IMPASSABLE;
    }
    cost.links -= 1.0;
    let so_far = f64::from(field::<f32>(from, layout.cost_so_far));
    if past_bound(so_far, cost.bound) {
        return IMPASSABLE;
    }
    let (from_id, to_id) = (field::<u32>(from, layout.id), field::<u32>(area, layout.id));
    if cost.clearance != 0 {
        if area_fits(l, cost, to_id) != Some(true) {
            return IMPASSABLE;
        }
        if ladder.is_null() && link_fits(l, cost, from_id, to_id) != Some(true) {
            return IMPASSABLE;
        }
    }
    let rise = if ladder.is_null() {
        let beside = (cost.beside != 0).then(|| detour(l, cost, to_id)).flatten();
        match rise_extra(
            f64::from((cost.direct.height_change)(from, area)),
            &cost.limits,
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

/// The spec's number `name` at the table `spec`; nil gives `absent`.
unsafe fn spec_number(l: L, spec: c_int, name: &CStr, absent: Option<f64>) -> f64 {
    let api = api();
    (api.getfield)(l, spec, name.as_ptr());
    let kind = (api.type_of)(l, -1);
    let value = (api.tonumber)(l, -1);
    (api.settop)(l, -2);
    match (kind, absent) {
        (TNUMBER, _) => value,
        (TNIL, Some(absent)) => absent,
        _ => raise_where(
            l,
            format!("ComputePath: spec.{} is a number", name.to_string_lossy()),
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
    #[cfg(windows)]
    let (bot_offset, player_offset) = (INEXTBOT_OFFSET, PLAYER_INEXTBOT_OFFSET);
    #[cfg(target_os = "linux")]
    let (bot_offset, player_offset) = (b.nextbot_offset, b.player_nextbot_offset);
    match *(entity as *const usize) {
        vtable if vtable == b.bot_vtable => (entity + bot_offset) as *mut u8,
        vtable if vtable == b.player_vtable => (entity + player_offset) as *mut u8,
        _ => raise_where(
            l,
            format!("ComputePath: entity {entindex} is not a NextBot"),
        ),
    }
}

/// The search: server.dll's own Path::Compute.
#[cfg(windows)]
unsafe fn run(
    engine: &Engine,
    path: *mut u8,
    bot: *mut u8,
    goal: *const [f32; 3],
    cost: &mut NativeCost,
) -> bool {
    (engine.compute)(path, bot, goal, cost, 0.0, true)
}

/// The search: the SDK's Path::Compute over server.so's parts (`ItaniumPath`).
#[cfg(target_os = "linux")]
unsafe fn run(
    engine: &Engine,
    path: *mut u8,
    bot: *mut u8,
    goal: *const [f32; 3],
    cost: &mut NativeCost,
) -> bool {
    let limits = ComputeLimits {
        max_segments: engine.layout.max_segments,
        reach: engine.layout.reach,
    };
    let mut steps = ItaniumPath {
        engine,
        path,
        bot,
        cost,
    };
    compute(&mut steps, &*goal, limits)
}

/// Deletes the path as Lua's delete would have: MSVC's scalar deleting destructor, slot 0,
/// told to free.
#[cfg(windows)]
unsafe fn delete(vtable: *const usize, path: *mut u8) {
    let delete: unsafe extern "C" fn(*mut u8, c_int) = std::mem::transmute(*vtable);
    delete(path, 1);
}

/// Deletes the path as Lua's delete would have: Itanium's deleting destructor (D0), slot 1,
/// as GMod's method calls it.
#[cfg(target_os = "linux")]
unsafe fn delete(vtable: *const usize, path: *mut u8) {
    let delete: unsafe extern "C" fn(*mut u8) = std::mem::transmute(*vtable.add(1));
    delete(path);
}

/// engine.ComputePath(path, bot, goal, spec) -> whether it found the goal.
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
    for name in [c"cost", c"extra"] {
        if spec_kind(l, 4, name) != TNIL {
            raise_where(
                l,
                format!(
                    "ComputePath: spec.{} calls Lua a link: price it with path_cost or its twin",
                    name.to_string_lossy()
                ),
            );
        }
    }
    let clearance = spec_kind(l, 4, c"clearance");
    let sprints = spec_kind(l, 4, c"sprints");
    let sprint_jump = spec_kind(l, 4, c"sprintJump");
    let annotated = spec_kind(l, 4, c"annotations");
    let beside = spec_kind(l, 4, c"passBeside");
    if !matches!(clearance, TNIL | TTABLE)
        || !matches!(sprints, TNIL | TTABLE)
        || !matches!(annotated, TNIL | TTABLE)
        || !matches!(beside, TNIL | TTABLE)
        || !matches!(sprint_jump, TNIL | TFUNCTION)
    {
        raise_where(
            l,
            "ComputePath: spec.clearance, spec.sprints, spec.annotations and spec.passBeside \
             are tables, spec.sprintJump a function"
                .into(),
        );
    }
    let bound = spec_number(l, 4, c"bound", Some(f64::INFINITY));
    let links = spec_number(l, 4, c"links", Some(f64::INFINITY));
    let limits = Limits {
        jump_height: spec_number(l, 4, c"jumpHeight", None),
        death_drop_height: spec_number(l, 4, c"deathDropHeight", None),
    };
    // resolved once a search: 5 the sprint jumps told (the bot's own, kept across its searches:
    // spec.sprintTold; else this search's), 6 the clearance, 7 and 8 its memos, 9 the laid
    // sprint links (nil where absent)
    raw_string(l, 4, c"sprintTold");
    if (api.type_of)(l, 5) != TTABLE {
        (api.settop)(l, 4);
        (api.createtable)(l, 0, 0);
    }
    raw_string(l, 4, c"clearance");
    for memo in [c"areas", c"links"] {
        if clearance == TTABLE {
            raw_string(l, 6, memo);
        } else {
            (api.pushnil)(l);
        }
    }
    raw_string(l, 4, c"sprints");
    // 10 and 11: the annotations' closed areas and factors (nil where absent)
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
    // 12: the tops gone round (nil where absent)
    raw_string(l, 4, c"passBeside");
    let slot = |index: c_int| {
        if (api.type_of)(l, index) == TTABLE {
            index
        } else {
            0
        }
    };
    let mut cost = NativeCost {
        vtable: VTABLE.as_ptr(),
        l,
        direct,
        ladder_length: layout.ladder_length,
        bound,
        links,
        limits,
        spec: 4,
        told: 5,
        clearance: slot(6),
        areas_memo: slot(7),
        links_memo: slot(8),
        sprints: slot(9),
        closed: slot(10),
        factors: slot(11),
        beside: slot(12),
        sprint_jump: sprint_jump == TFUNCTION,
        area_fits: Vec::new(),
        sprint_from: Vec::new(),
        error: None,
    };
    path.add(layout.computing)
        .cast::<f32>()
        .write_unaligned(1.0);
    let found = run(engine, path, bot, goal, &mut cost);
    path.add(layout.computing)
        .cast::<f32>()
        .write_unaligned(0.0);
    let vtable = *(path as *const *const usize);
    let after: unsafe extern "C" fn(*mut u8) = std::mem::transmute(*vtable.add(layout.after / 8));
    after(path);
    if field::<f32>(path, layout.doomed) != 0.0 {
        delete(vtable, path);
    }
    if let Some(error) = cost.error {
        raise_where(l, format!("ComputePath: {error}"));
    }
    (api.pushboolean)(l, found as c_int);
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
        None => foundation::lua::set_function(l, c"ComputePath", compute_path),
        Some(why) => {
            push_str(l, &why);
            (api.setfield)(l, -2, c"ComputePathRefused".as_ptr());
        }
    }
}
