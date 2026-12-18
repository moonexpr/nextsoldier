//! The engine's own trace and PVS, called with no Lua in between: `IEngineTrace::TraceRay` and
//! `IVEngineServer`'s `GetClusterForOrigin` and `GetPVSForCluster`, which a bot's sight
//! (`nextbot::vision`) asks through `EngineWorld`.
//!
//! The interfaces come from `engine.dll`'s `CreateInterface`, as a module's (holylib's) do:
//! `EngineTraceServer003` and `VEngineServer021`, which GMod's build names. Each is held to
//! the engine's own class (its vtable is the RTTI-named class's, and its slots are as many as
//! the SDK header's), so a build that has moved them is refused at bind, not called wrong.
//! The slots are one number for both engines: neither interface declares a virtual destructor
//! or an overload before a slot called here, so GCC's order is MSVC's, and linux64's
//! `engine.so` was read to hold them (the filter's three virtuals too, at +0, +8 and +0x10).
//!
//! Compute: a look makes one PVS (a cluster and its bytes), then tests each candidate with a
//! cluster lookup and a bit; it traces with one filter, a static vtable and a pointer, and a
//! 256-byte buffer on the stack. What it reads of an entity is not read here: the bodies come
//! once a game tick, shared by every bot (`Snapshot`).

use crate::debug::nextbot_debug;
use crate::engine::binding;
use crate::engine::component_world::{Body, Pvs, World};
use crate::engine::module::{self, Library};
use crate::engine::trace::{Ray, Trace, MASK_SHOT};
use crate::nb_player::component::{Entity, Vector};
use std::cell::Cell;
use std::ffi::{c_char, c_int, CStr};
use std::rc::Rc;

const TRACE_VERSION: &CStr = c"EngineTraceServer003";
const SERVER_VERSION: &CStr = c"VEngineServer021";
// The engine's interfaces, the built engine's column of `layout.toml`'s
// [world] (build.rs).
include!(concat!(env!("OUT_DIR"), "/world.rs"));

/// `IEngineTrace`'s slots, in the SDK's order: `TraceRay` is the fifth (after `GetPointContents`,
/// `GetPointContents_Collideable`, `ClipRayToEntity` and `ClipRayToCollideable`). GMod's class
/// has more slots than the SDK's 18, after them.
const TRACE_RAY: usize = 4;
const TRACE_SLOTS_AT_LEAST: usize = 18;
/// `IVEngineServer`'s: GMod's header has 132, as its class has.
const CLUSTER_FOR_ORIGIN: usize = 11;
const PVS_FOR_CLUSTER: usize = 12;
const CLUSTER_COUNT: usize = 114;
const IS_DEDICATED_SERVER: usize = 2;
const SERVER_SLOTS: usize = 132;
/// The most a PVS takes, in bytes: a map of 65536 clusters.
const PVS_BYTES_MOST: usize = 8192;

/// The engine's interfaces for sight, held to the build.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Engine {
    trace: usize,
    server: usize,
}

/// Takes the interfaces and holds them to the engine's own classes; the reason when it
/// cannot.
pub(crate) unsafe fn open() -> Result<Engine, String> {
    let engine = Library::find(module::ENGINE)?;
    let create = engine.export(c"CreateInterface")?;
    let create: unsafe extern "C" fn(*const c_char, *mut c_int) -> usize =
        std::mem::transmute(create);
    let trace = create(TRACE_VERSION.as_ptr(), std::ptr::null_mut());
    let server = create(SERVER_VERSION.as_ptr(), std::ptr::null_mut());
    if trace == 0 || server == 0 {
        return Err(format!(
            "{} has no {} or {}",
            module::ENGINE,
            TRACE_VERSION.to_string_lossy(),
            SERVER_VERSION.to_string_lossy()
        ));
    }
    let image = engine.image()?;
    let base = engine.base;
    let checks = [
        (TRACE_CLASS, trace, TRACE_SLOTS_AT_LEAST, false),
        (SERVER_CLASS, server, SERVER_SLOTS, true),
    ];
    for (class, object, slots, exactly) in checks {
        let table = class_table(&image, class, slots, exactly)?;
        if *(object as *const usize) != base + table {
            return Err(format!("the interface is not a {class}"));
        }
    }
    Ok(Engine { trace, server })
}

/// The vtable (RVA) of the engine's `class`, held to `slots` slots: as many when `exactly`,
/// else at least; the reason when the image has no such class or it is another size.
pub(crate) fn class_table(
    image: &crate::memory::image::Image,
    class: &str,
    slots: usize,
    exactly: bool,
) -> Result<usize, String> {
    let table = image
        .vtables(class)
        .map_err(|_| format!("{class} is not in {}", module::ENGINE))?
        .first()
        .map(|t| t.0)
        .ok_or_else(|| format!("{class} has no vtable"))?;
    let have = image.slots(table).len();
    if (exactly && have != slots) || have < slots {
        return Err(format!("{class} has {have} slots, not {slots}"));
    }
    Ok(table)
}

pub(crate) unsafe fn slot<T>(object: usize, index: usize) -> T {
    let function = *(*(object as *const *const usize)).add(index);
    std::mem::transmute_copy(&function)
}

/// `ITraceFilter`: hits everything but the entity it passes, as `CTraceFilterSimple` with a
/// pass entity does for the contents the mask names.
#[repr(C)]
struct Filter {
    vtable: *const FilterTable,
    pass: usize,
}

/// Its vtable: `ShouldHitEntity` and `GetTraceType`, in the SDK's order, and slots after them
/// that answer no: GMod's `TraceRay` asks a third virtual of its filter (a bool, at +0x10, read
/// from its code in `engine.dll`), which the SDK's header does not have, and a yes adds a list to
/// what the engine searches (`or ebx, 8`), with which its search finds no entity at all: every
/// `func_brush`, shut door and prop of ctf_2fort was traced through with it, and none without.
/// Static props stop a trace either way. What more it asks is not known, so the table is padded.
#[repr(C)]
struct FilterTable([*const (); FILTER_SLOTS]);

const FILTER_SLOTS: usize = 8;
// SAFETY: it holds two code addresses and is never written
unsafe impl Sync for FilterTable {}

static FILTER: FilterTable = FilterTable([
    should_hit as *const (),
    trace_type as *const (),
    answers_no as *const (),
    answers_no as *const (),
    answers_no as *const (),
    answers_no as *const (),
    answers_no as *const (),
    answers_no as *const (),
]);

/// What a virtual of the filter that the SDK does not name is answered: no, and nothing done.
unsafe extern "C" fn answers_no(_this: *const Filter) -> usize {
    0
}

unsafe extern "C" fn should_hit(this: *const Filter, entity: usize, _mask: i32) -> bool {
    entity != (*this).pass
}

/// `TRACE_EVERYTHING`.
unsafe extern "C" fn trace_type(_this: *const Filter) -> i32 {
    0
}

/// `ITraceFilter` hitting everything but a list of entities: the `Filter` with more than one to
/// pass, for a trace made again past what it found passable.
#[repr(C)]
struct PassFilter {
    vtable: *const FilterTable,
    pass: *const usize,
    count: usize,
}

static PASS_FILTER: FilterTable = FilterTable([
    should_hit_none_of as *const (),
    trace_type as *const (),
    answers_no as *const (),
    answers_no as *const (),
    answers_no as *const (),
    answers_no as *const (),
    answers_no as *const (),
    answers_no as *const (),
]);

unsafe extern "C" fn should_hit_none_of(
    this: *const PassFilter,
    entity: usize,
    _mask: i32,
) -> bool {
    // SAFETY: `this` is the filter `trace_ray_passing` made on its stack for the one trace that
    // is asking, its list the caller's slice, borrowed for the call. Only addresses are compared:
    // the engine hands a static prop here too, which is no entity to read.
    !std::slice::from_raw_parts((*this).pass, (*this).count).contains(&entity)
}

/// The entities a hull's clearance is measured against, by class: the world and the brushes that
/// stay where they are, their objects' vtables. (A static prop stops a body too: the engine asks
/// no filter of one.)
#[derive(Clone, Copy, Debug)]
pub(crate) struct BrushClasses {
    vtables: [usize; 3],
}

impl BrushClasses {
    /// Of the objects with these vtables.
    pub(crate) fn new(vtables: [usize; 3]) -> BrushClasses {
        BrushClasses { vtables }
    }

    /// Whether an object with this vtable stops a body.
    fn stops(&self, vtable: usize) -> bool {
        self.vtables.contains(&vtable)
    }
}

/// `ITraceFilter` hitting the still brushes alone.
#[repr(C)]
struct BrushFilter {
    vtable: *const FilterTable,
    classes: *const BrushClasses,
}

static BRUSH_FILTER: FilterTable = FilterTable([
    should_hit_brush as *const (),
    trace_type as *const (),
    answers_no as *const (),
    answers_no as *const (),
    answers_no as *const (),
    answers_no as *const (),
    answers_no as *const (),
    answers_no as *const (),
]);

unsafe extern "C" fn should_hit_brush(this: *const BrushFilter, entity: usize, _mask: i32) -> bool {
    // SAFETY: `this` is the filter `trace_brushes` made on its stack for the one trace that is
    // asking, its classes the caller's, borrowed for the call. What the engine hands is an
    // IHandleEntity of a live entity: an object, its first word its vtable.
    entity != 0 && (*(*this).classes).stops(*(entity as *const usize))
}

impl Engine {
    /// Traces `ray` for the contents `mask` names against the still brushes.
    ///
    /// # Safety
    /// As `trace_line_masked`.
    pub(crate) unsafe fn trace_brushes(
        &self,
        ray: Ray,
        classes: &BrushClasses,
        mask: u32,
    ) -> Trace {
        let mut filter = BrushFilter {
            vtable: &BRUSH_FILTER,
            classes,
        };
        let mut trace = Trace::default();
        let trace_ray: unsafe extern "C" fn(usize, *const Ray, u32, *mut BrushFilter, *mut Trace) =
            slot(self.trace, TRACE_RAY);
        trace_ray(self.trace, &ray, mask, &mut filter, &mut trace);
        trace
    }

    /// Traces `ray` for the contents `mask` names, none of `pass` in the way.
    ///
    /// # Safety
    /// As `trace_line_masked`.
    pub(crate) unsafe fn trace_ray_passing(&self, ray: Ray, pass: &[usize], mask: u32) -> Trace {
        let mut filter = PassFilter {
            vtable: &PASS_FILTER,
            pass: pass.as_ptr(),
            count: pass.len(),
        };
        let mut trace = Trace::default();
        let trace_ray: unsafe extern "C" fn(usize, *const Ray, u32, *mut PassFilter, *mut Trace) =
            slot(self.trace, TRACE_RAY);
        trace_ray(self.trace, &ray, mask, &mut filter, &mut trace);
        trace
    }

    /// The line from `from` to `to`, traced for the contents `mask` names, with `pass` not in the
    /// way.
    ///
    /// # Safety
    /// Lua's one thread, while the engine's interfaces are live.
    pub(crate) unsafe fn trace_line_masked(
        &self,
        from: [f32; 3],
        to: [f32; 3],
        pass: usize,
        mask: u32,
    ) -> Trace {
        self.trace_ray(Ray::line(from, to), pass, mask)
    }

    /// Traces `ray` for the contents `mask` names, `pass` not in the way.
    ///
    /// # Safety
    /// As `trace_line_masked`.
    pub(crate) unsafe fn trace_ray(&self, ray: Ray, pass: usize, mask: u32) -> Trace {
        let mut filter = Filter {
            vtable: &FILTER,
            pass,
        };
        let mut trace = Trace::default();
        let trace_ray: unsafe extern "C" fn(usize, *const Ray, u32, *mut Filter, *mut Trace) =
            slot(self.trace, TRACE_RAY);
        trace_ray(self.trace, &ray, mask, &mut filter, &mut trace);
        trace
    }

    /// `IVEngineServer::IsDedicatedServer`: a server with no host playing on it, where the
    /// engine's debug overlay draws nothing (`NDebugOverlay`'s own check, by its listen host).
    ///
    /// # Safety
    /// As `trace_line_masked`.
    pub(crate) unsafe fn is_dedicated(&self) -> bool {
        let dedicated: unsafe extern "C" fn(usize) -> bool = slot(self.server, IS_DEDICATED_SERVER);
        dedicated(self.server)
    }

    /// The cluster of the map `at` stands in; negative outside it.
    ///
    /// # Safety
    /// As `trace_line_masked`.
    pub(crate) unsafe fn cluster_of(&self, at: [f32; 3]) -> i32 {
        let cluster: unsafe extern "C" fn(usize, *const [f32; 3]) -> i32 =
            slot(self.server, CLUSTER_FOR_ORIGIN);
        cluster(self.server, &at)
    }

    /// The PVS of `cluster`: a bit a cluster. None for a cluster outside the map, or a map the
    /// engine has not loaded.
    ///
    /// # Safety
    /// As `trace_line_masked`.
    pub(crate) unsafe fn pvs_of(&self, cluster: i32) -> Option<Pvs> {
        let count: unsafe extern "C" fn(usize) -> i32 = slot(self.server, CLUSTER_COUNT);
        let clusters = usize::try_from(count(self.server)).ok()?;
        let bytes = clusters.div_ceil(8);
        if cluster < 0 || bytes == 0 || bytes > PVS_BYTES_MOST {
            return None;
        }
        let mut pvs = vec![0u8; bytes];
        let fill: unsafe extern "C" fn(usize, i32, i32, *mut u8) -> i32 =
            slot(self.server, PVS_FOR_CLUSTER);
        fill(self.server, cluster, bytes as i32, pvs.as_mut_ptr());
        Some(Pvs(pvs))
    }
}

/// The bodies of this game time, built once for every bot that looks in it.
pub(crate) struct Snapshot {
    at: f64,
    bodies: Rc<[Body]>,
}

impl Snapshot {
    pub(crate) fn empty() -> Snapshot {
        Snapshot {
            at: f64::NEG_INFINITY,
            bodies: Rc::from(Vec::new()),
        }
    }
}

/// What a bot's sight asks of the world, answered by the engine: the bodies of this game time
/// from the snapshot (made once a tick), the PVS and the traces by the engine's own, and
/// whether looks cull by the PVS as `engine.SetCullByPVS` last said, for every bot.
pub(crate) struct EngineWorld {
    /// The game time it last asked for: what the snapshot is of.
    now: Cell<f64>,
    /// Whether a change of sight is told to the looker's own INextBot: an NPC's vision, in the
    /// engine's place.
    tells: bool,
}

impl EngineWorld {
    pub(crate) fn new() -> EngineWorld {
        EngineWorld {
            now: Cell::new(0.0),
            tells: false,
        }
    }

    /// The world of a vision in the engine's place, which tells the engine what it sees.
    pub(crate) fn telling() -> EngineWorld {
        EngineWorld {
            tells: true,
            ..EngineWorld::new()
        }
    }
}

impl World for EngineWorld {
    fn now(&self) -> f64 {
        // SAFETY: Lua's one thread, while the binding is open
        let now = unsafe { crate::engine::nextbot_bind::cur_time() };
        self.now.set(now);
        now
    }

    fn bodies(&self) -> Rc<[Body]> {
        // SAFETY: as `now`
        unsafe {
            let b = binding();
            let now = self.now.get();
            if b.snapshot.borrow().at == now {
                return Rc::clone(&b.snapshot.borrow().bodies);
            }
            let bodies: Rc<[Body]> = b
                .sight
                .borrow()
                .bodies(|who| crate::engine::read_body(who.raw()))
                .into();
            *b.snapshot.borrow_mut() = Snapshot {
                at: now,
                bodies: Rc::clone(&bodies),
            };
            bodies
        }
    }

    fn line_clear(&self, from: Vector, to: Vector, viewer: Entity, target: Option<Entity>) -> bool {
        // SAFETY: as `now`; the world opened or no bot has this
        unsafe {
            let Ok(engine) = &binding().world else {
                return false;
            };
            // no body hides another, as in NextBot's own sight (NextBotVisionTraceFilter passes
            // every combat character): what stands still and what shuts does
            let mut pass: Vec<usize> = self.bodies().iter().map(|body| body.who.raw()).collect();
            pass.push(viewer.raw());
            engine
                .trace_ray_passing(Ray::line(from.0, to.0), &pass, MASK_SHOT)
                .reached(target.map_or(0, Entity::raw))
        }
    }

    fn pvs_from(&self, eye: Vector) -> Option<Pvs> {
        // SAFETY: as `now`
        unsafe {
            let engine = binding().world.as_ref().ok()?;
            engine.pvs_of(engine.cluster_of(eye.0))
        }
    }

    fn in_pvs(&self, pvs: &Pvs, point: Vector) -> bool {
        // SAFETY: as `now`
        unsafe {
            binding()
                .world
                .as_ref()
                .is_ok_and(|engine| pvs.sees(engine.cluster_of(point.0)))
        }
    }

    fn culls_by_pvs(&self) -> bool {
        // SAFETY: Lua's one thread, while the binding is open
        unsafe { crate::engine::binding() }.cull_by_pvs.get()
    }

    fn tell_sight(&self, me: Entity, who: Entity, at: Option<Vector>) {
        if !self.tells {
            return;
        }
        // SAFETY: Lua's one thread, while the binding is open; `me` is looking and `who` is of
        // this tick's bodies (or was, and the engine keeps it until the frame ends); the vision
        // asks once nothing of it is borrowed
        unsafe {
            let debug = crate::engine::nextbot_debug_bind::debugger();
            let eye = || self.body_of(me).map(|body| body.eyes);
            nextbot_debug::tell_sight(&debug, self.now.get(), me, who, at, eye);
            crate::engine::nextbot_debug_bind::tell_sight(me, who, at.is_some());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With any but the first two answered yes, `TraceRay` looks for no entity: a shut door, a
    /// brush and a prop are all traced through.
    #[test]
    fn test_the_filters_answer_no_to_what_the_sdk_does_not_name() {
        for (name, table) in [
            ("the one-entity filter", &FILTER),
            ("the list's", &PASS_FILTER),
            ("the brushes'", &BRUSH_FILTER),
        ] {
            for (slot, answer) in table.0.iter().enumerate().skip(2) {
                assert_eq!(*answer, answers_no as *const (), "{name}, slot {slot}");
            }
        }
    }

    #[test]
    fn test_class_table_refuses_a_class_the_image_lacks_by_name() {
        let image = crate::memory::image::Image::new(0, crate::memory::image::Abi::Itanium, vec![]);
        let why = class_table(&image, SERVER_CLASS, SERVER_SLOTS, true).unwrap_err();
        assert!(why.contains(SERVER_CLASS), "{why}");
    }

    /// GMod's linux64 engine.so (build 27328237) has the classes with the slots the SDK's
    /// headers give them: neither interface has a virtual destructor or an overload before
    /// the slots called, so GCC numbers them as MSVC does.
    #[test]
    fn test_class_table_the_engines_binary_has_the_interfaces_as_the_sdk_declares_them() {
        let Some(file) = crate::memory::elf::engine_so() else {
            return;
        };
        let (elf, loaded) = crate::memory::elf::map(&file).expect("engine.so is an ELF");
        let image = elf.image(&loaded, crate::memory::elf::FILE_BASE);
        let server = class_table(&image, SERVER_CLASS, SERVER_SLOTS, true).unwrap();
        let trace = class_table(&image, TRACE_CLASS, TRACE_SLOTS_AT_LEAST, false).unwrap();
        assert_eq!(image.slots(trace).len(), 23, "the SDK's 18 and GMod's own");
        assert!(
            class_table(&image, SERVER_CLASS, SERVER_SLOTS + 1, true).is_err(),
            "a server interface of another size is refused"
        );
        // GetClusterCount reads the map's count and calls nothing; GetPVSForCluster rounds
        // the clusters up to bytes: `lea ebx, [rax + 7]; sar ebx, 3`
        let slots = image.slots(server);
        let count = image.code(slots[CLUSTER_COUNT], 0x24).unwrap();
        assert!(!count.contains(&0xE8), "GetClusterCount calls nothing");
        let fill = image.code(slots[PVS_FOR_CLUSTER], 0x40).unwrap();
        let to_bytes = [0x8D, 0x58, 0x07, 0xC1, 0xFB, 0x03];
        assert!(fill.windows(6).any(|w| w == to_bytes), "GetPVSForCluster");
    }

    #[test]
    fn test_stops_is_the_still_brushes_alone() {
        let (world, brush, wall, door) = (0x1100, 0x1200, 0x1300, 0x1400);
        let classes = BrushClasses::new([world, brush, wall]);
        assert!([world, brush, wall].iter().all(|&v| classes.stops(v)));
        assert!(!classes.stops(door), "an entity of another class");
    }

    #[test]
    fn test_open_is_not_refused_as_unported() {
        // with no engine loaded in a test process, it gets as far as looking for one
        let why = unsafe { open() }.unwrap_err();
        assert!(why.contains("is not loaded"), "{why}");
    }
}
