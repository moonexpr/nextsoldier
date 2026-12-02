//! The engine's own trace and PVS, called with no Lua in between: `IEngineTrace::TraceRay` and
//! `IVEngineServer`'s `GetClusterForOrigin` and `GetPVSForCluster`, which a bot's sight
//! (`nextbot::vision`) asks through `EngineWorld`.
//!
//! The interfaces come from `engine.dll`'s `CreateInterface`, as a module's (holylib's) do:
//! `EngineTraceServer003` and `VEngineServer021`, which GMod's build names. Each is held to
//! the engine's own class (its vtable is the RTTI-named class's, and its slots are as many as
//! the SDK header's), so a build that has moved them is refused at bind, not called wrong.
//!
//! Compute: a look makes one PVS (a cluster and its bytes), then tests each candidate with a
//! cluster lookup and a bit; it traces with one filter, a static vtable and a pointer, and a
//! 256-byte buffer on the stack. What it reads of an entity is not read here: the bodies come
//! once a game tick, shared by every bot (`Snapshot`).

use crate::engine::binding;
use crate::engine::component_world::{Body, Pvs, World};
use crate::engine::trace::{Ray, Trace, MASK_SHOT};
use crate::memory::image::Image;
use crate::nb_player::component::{Entity, Vector};
use std::cell::Cell;
use std::ffi::{c_char, c_int, c_void, CStr};
use std::rc::Rc;

extern "system" {
    fn GetModuleHandleA(name: *const c_char) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
}

const TRACE_VERSION: &CStr = c"EngineTraceServer003";
const SERVER_VERSION: &CStr = c"VEngineServer021";
const TRACE_CLASS: &str = ".?AVCEngineTraceServer@@";
const SERVER_CLASS: &str = ".?AVCVEngineServer@@";

/// `IEngineTrace`'s slots, in the SDK's order: `TraceRay` is the fifth (after `GetPointContents`,
/// `GetPointContents_Collideable`, `ClipRayToEntity` and `ClipRayToCollideable`). GMod's class
/// has more slots than the SDK's 18, after them.
const TRACE_RAY: usize = 4;
const TRACE_SLOTS_AT_LEAST: usize = 18;
/// `IVEngineServer`'s: GMod's header has 132, as its class has.
const CLUSTER_FOR_ORIGIN: usize = 11;
const PVS_FOR_CLUSTER: usize = 12;
const CLUSTER_COUNT: usize = 114;
const SERVER_SLOTS: usize = 132;
/// The most a PVS takes, in bytes: a map of 65536 clusters.
const PVS_BYTES_MOST: usize = 8192;

/// The engine's interfaces for sight, held to the build.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Engine {
    trace: usize,
    server: usize,
}

/// `engine.dll`'s mapped bytes and base.
unsafe fn engine_bytes<'a>(module: *mut c_void) -> Option<(&'a [u8], u64)> {
    let base = module.cast::<u8>();
    let pe = *base.add(0x3C).cast::<u32>() as usize;
    let size = *base.add(pe + 24 + 56).cast::<u32>() as usize;
    Some((std::slice::from_raw_parts(base, size), base as u64))
}

/// Takes the interfaces and holds them to the engine's own classes; the reason when it
/// cannot.
pub(crate) unsafe fn open() -> Result<Engine, String> {
    let module = GetModuleHandleA(c"engine.dll".as_ptr());
    if module.is_null() {
        return Err("engine.dll is not loaded".into());
    }
    let create = GetProcAddress(module, c"CreateInterface".as_ptr());
    if create.is_null() {
        return Err("engine.dll has no CreateInterface".into());
    }
    let create: unsafe extern "win64" fn(*const c_char, *mut c_int) -> usize =
        std::mem::transmute(create);
    let trace = create(TRACE_VERSION.as_ptr(), std::ptr::null_mut());
    let server = create(SERVER_VERSION.as_ptr(), std::ptr::null_mut());
    if trace == 0 || server == 0 {
        return Err(format!(
            "engine.dll has no {} or {}",
            TRACE_VERSION.to_string_lossy(),
            SERVER_VERSION.to_string_lossy()
        ));
    }
    let (bytes, base) = engine_bytes(module).ok_or("engine.dll is not mapped")?;
    let image = Image::parse(bytes, Some(base)).map_err(|e| format!("engine.dll: {e:?}"))?;
    let checks = [
        (TRACE_CLASS, trace, TRACE_SLOTS_AT_LEAST, false),
        (SERVER_CLASS, server, SERVER_SLOTS, true),
    ];
    for (class, object, slots, exactly) in checks {
        let table = image
            .vtables(class)
            .map_err(|_| format!("{class} is not in engine.dll"))?
            .first()
            .map(|t| t.0)
            .ok_or_else(|| format!("{class} has no vtable"))?;
        if *(object as *const usize) != base as usize + table {
            return Err(format!("the interface is not a {class}"));
        }
        let have = image.slots(table).len();
        if (exactly && have != slots) || have < slots {
            return Err(format!("{class} has {have} slots, not {slots}"));
        }
    }
    Ok(Engine { trace, server })
}

unsafe fn slot<T>(object: usize, index: usize) -> T {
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
/// from its code in `engine.dll`), which the SDK's header does not have. What more it asks is
/// not known, so the table is padded.
#[repr(C)]
struct FilterTable([*const (); FILTER_SLOTS]);

const FILTER_SLOTS: usize = 8;
// SAFETY: it holds two code addresses and is never written
unsafe impl Sync for FilterTable {}

static FILTER: FilterTable = FilterTable([
    should_hit as *const (),
    trace_type as *const (),
    answers_yes as *const (),
    answers_no as *const (),
    answers_no as *const (),
    answers_no as *const (),
    answers_no as *const (),
    answers_no as *const (),
]);

/// The filter's third virtual, which `TraceRay` turns into a flag (`or ebx, 8`) for what the
/// engine traces against: yes, for what a bullet is stopped by includes the static props.
unsafe extern "win64" fn answers_yes(_this: *const Filter) -> usize {
    1
}

/// What a virtual of the filter that the SDK does not name is answered: no, and nothing done.
unsafe extern "win64" fn answers_no(_this: *const Filter) -> usize {
    0
}

unsafe extern "win64" fn should_hit(this: *const Filter, entity: usize, _mask: i32) -> bool {
    entity != (*this).pass
}

/// `TRACE_EVERYTHING`.
unsafe extern "win64" fn trace_type(_this: *const Filter) -> i32 {
    0
}

impl Engine {
    /// The line from `from` to `to`, traced for what stops a bullet, with `pass` not in the way.
    ///
    /// # Safety
    /// Lua's one thread, while the engine's interfaces are live.
    pub(crate) unsafe fn trace_line(&self, from: [f32; 3], to: [f32; 3], pass: usize) -> Trace {
        self.trace_line_masked(from, to, pass, MASK_SHOT)
    }

    /// As `trace_line`, for the contents `mask` names.
    ///
    /// # Safety
    /// As `trace_line`.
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
    /// As `trace_line`.
    pub(crate) unsafe fn trace_ray(&self, ray: Ray, pass: usize, mask: u32) -> Trace {
        let mut filter = Filter {
            vtable: &FILTER,
            pass,
        };
        let mut trace = Trace::default();
        let trace_ray: unsafe extern "win64" fn(usize, *const Ray, u32, *mut Filter, *mut Trace) =
            slot(self.trace, TRACE_RAY);
        trace_ray(self.trace, &ray, mask, &mut filter, &mut trace);
        trace
    }

    /// The cluster of the map `at` stands in; negative outside it.
    ///
    /// # Safety
    /// As `trace_line`.
    pub(crate) unsafe fn cluster_of(&self, at: [f32; 3]) -> i32 {
        let cluster: unsafe extern "win64" fn(usize, *const [f32; 3]) -> i32 =
            slot(self.server, CLUSTER_FOR_ORIGIN);
        cluster(self.server, &at)
    }

    /// The PVS of `cluster`: a bit a cluster. None for a cluster outside the map, or a map the
    /// engine has not loaded.
    ///
    /// # Safety
    /// As `trace_line`.
    pub(crate) unsafe fn pvs_of(&self, cluster: i32) -> Option<Pvs> {
        let count: unsafe extern "win64" fn(usize) -> i32 = slot(self.server, CLUSTER_COUNT);
        let clusters = usize::try_from(count(self.server)).ok()?;
        let bytes = clusters.div_ceil(8);
        if cluster < 0 || bytes == 0 || bytes > PVS_BYTES_MOST {
            return None;
        }
        let mut pvs = vec![0u8; bytes];
        let fill: unsafe extern "win64" fn(usize, i32, i32, *mut u8) -> i32 =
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
}

impl EngineWorld {
    pub(crate) fn new() -> EngineWorld {
        EngineWorld {
            now: Cell::new(0.0),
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
            engine
                .trace_line(from.0, to.0, viewer.raw())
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
}
