//! The engine's own trace and PVS, called with no Lua in between: `IEngineTrace::TraceRay` and
//! `IVEngineServer`'s `GetClusterForOrigin` and `GetPVSForCluster`, which a bot's sight
//! (`nextbot::vision`) asks through `EngineWorld`.
//!
//! The interfaces come from the engine binary's `CreateInterface` (win64's `engine.dll`, linux64's
//! `engine.so`), as a module's (holylib's) do: `EngineTraceServer003` and `VEngineServer021`,
//! which GMod's build names. Each is held to the engine's own class (its vtable is the class the
//! host's type information names, and its slots are as many as the SDK header's:
//! `memory::engine_layout`), so a build that has moved them is refused at bind, not called wrong.
//! Their slots are the same on both ABIs (no destructor, no overload before them).
//!
//! Compute: a look makes one PVS (a cluster and its bytes), then tests each candidate with a
//! cluster lookup and a bit; it traces with one filter, a static vtable and a pointer, and a
//! 256-byte buffer on the stack. What it reads of an entity is not read here: the bodies come
//! once a game tick, shared by every bot (`Snapshot`).

use crate::engine::binding;
use crate::engine::component_world::{Body, Pvs, World};
use crate::engine::trace::{line_mask, Ray, Trace, MASK_SHOT};
use crate::memory::abi::HostRtti;
use crate::memory::engine_layout;
use crate::memory::image::Image;
use crate::memory::layout::{
    ENGINE_CLUSTER_COUNT, ENGINE_CLUSTER_FOR_ORIGIN, ENGINE_PVS_FOR_CLUSTER, ENGINE_TRACE_RAY,
};
use crate::memory::rtti::{Class, Rtti};
use crate::nb_player::component::{Entity, Vector};
use std::cell::Cell;
use std::ffi::{c_char, c_int, c_void, CStr};
use std::rc::Rc;

const TRACE_VERSION: &CStr = c"EngineTraceServer003";
const SERVER_VERSION: &CStr = c"VEngineServer021";
/// The most a PVS takes, in bytes: a map of 65536 clusters.
const PVS_BYTES_MOST: usize = 8192;

/// The engine's binary: win64's engine.dll.
#[cfg(windows)]
const ENGINE: &CStr = c"engine.dll";
/// The engine's binary: linux64's engine.so.
#[cfg(target_os = "linux")]
const ENGINE: &CStr = c"engine.so";

/// The engine's binary as mapped, its sections (a PE) or segments (an ELF) where its headers say.
#[cfg(windows)]
unsafe fn engine_image() -> Result<Image<'static>, String> {
    let module = crate::sys::windows::loaded(ENGINE).map_err(|e| e.to_string())?;
    crate::memory::pe::parse(module.bytes, Some(module.base))
        .map_err(|e| format!("{}: {e:?}", ENGINE.to_string_lossy()))
}

/// The engine's binary as mapped, its sections (a PE) or segments (an ELF) where its headers say.
#[cfg(target_os = "linux")]
unsafe fn engine_image() -> Result<Image<'static>, String> {
    let module = crate::sys::linux::loaded(ENGINE).map_err(|e| e.to_string())?;
    Ok(crate::memory::elf::from_segments(module.base, module.parts))
}

/// The engine's `CreateInterface`.
unsafe fn create_interface() -> Result<usize, String> {
    #[cfg(windows)]
    let found = crate::sys::windows::symbol(ENGINE, c"CreateInterface");
    #[cfg(target_os = "linux")]
    let found = crate::sys::linux::symbol(ENGINE, c"CreateInterface");
    found.map_err(|e| e.to_string())
}

/// The engine's interfaces for sight, held to the build.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Engine {
    trace: usize,
    server: usize,
}

/// What `util.TraceLine` does past the engine's TraceRay, which `engine.TraceLine` repeats: on
/// linux64, GMod's own UTIL_ClipTraceToPlayers in the running server.so; on win64 nothing read
/// yet. Apart from the `Engine`, so sight and the PVS bind without it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct UtilLine {
    /// Where util.TraceLine's clip to the players is (absolute).
    #[cfg(target_os = "linux")]
    clip_to_players: usize,
}

/// win64's: nothing past the TraceRay is read from server.dll's util.TraceLine yet.
#[cfg(windows)]
pub(crate) fn util_line() -> Result<UtilLine, String> {
    Ok(UtilLine {})
}

/// linux64's: the UTIL_ClipTraceToPlayers the running server.so's util.TraceLine calls
/// (`trace::clip_to_players`); the reason when it is not found, which refuses `engine.TraceLine`
/// alone.
#[cfg(target_os = "linux")]
pub(crate) fn util_line(server_so: &Image) -> Result<UtilLine, String> {
    crate::engine::trace::clip_to_players(server_so)
        .map(|rva| UtilLine {
            clip_to_players: server_so.base as usize + rva,
        })
        .map_err(|why| format!("util.TraceLine's clip to the players is not found: {why}"))
}

/// Takes the interfaces and holds them to the engine's own classes (`engine_layout`); the reason
/// when it cannot.
pub(crate) unsafe fn open() -> Result<Engine, String> {
    let create: unsafe extern "C" fn(*const c_char, *mut c_int) -> usize =
        std::mem::transmute(create_interface()? as *const c_void);
    let trace = create(TRACE_VERSION.as_ptr(), std::ptr::null_mut());
    let server = create(SERVER_VERSION.as_ptr(), std::ptr::null_mut());
    if trace == 0 || server == 0 {
        return Err(format!(
            "{} has no {} or {}",
            ENGINE.to_string_lossy(),
            TRACE_VERSION.to_string_lossy(),
            SERVER_VERSION.to_string_lossy()
        ));
    }
    let image = engine_image()?;
    let base = image.base as usize;
    let tables = engine_layout::read(&HostRtti, &image, &ENGINE.to_string_lossy())?;
    for (class, object, table) in [
        (Class::EngineTraceServer, trace, tables.trace),
        (Class::VEngineServer, server, tables.server),
    ] {
        if *(object as *const usize) != base + table {
            return Err(format!("the interface is not a {}", HostRtti.name(class)));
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

/// Its vtable: `ShouldHitEntity` and `GetTraceType`, in the SDK's order, and slots after them:
/// GMod's `TraceRay` asks a third virtual of its filter (a bool, at +0x10, read from its code in
/// `engine.dll` and `engine.so`), which the SDK's header does not have (`STATIC_PROPS`). What more it asks is
/// not known, so the table is padded.
#[repr(C)]
struct FilterTable([*const (); FILTER_SLOTS]);

const FILTER_SLOTS: usize = 8;
// SAFETY: it holds two code addresses and is never written
unsafe impl Sync for FilterTable {}

static FILTER: FilterTable = FilterTable([
    should_hit as *const (),
    trace_type as *const (),
    STATIC_PROPS as *const (),
    answers_no as *const (),
    answers_no as *const (),
    answers_no as *const (),
    answers_no as *const (),
    answers_no as *const (),
]);

/// The filter's third virtual, which `TraceRay` turns into a flag (`or ebx, 8`) for what the
/// engine traces against: yes on win64, for what a bullet is stopped by includes the static
/// props.
#[cfg(windows)]
unsafe extern "C" fn answers_yes(_this: *const Filter) -> usize {
    1
}

/// The third virtual's answer on win64: yes (`answers_yes`).
#[cfg(windows)]
const STATIC_PROPS: unsafe extern "C" fn(*const Filter) -> usize = answers_yes;
/// The third virtual's answer on linux64: no, as every filter there answers (engine.so's default,
/// server.so's `CTraceFilterSimple`, and `CTraceFilterLua`, util.TraceLine's own); there, yes
/// (`or edx, 8`: a partition list added to what engine.so's TraceRay hands
/// `EnumerateElementsAlongRay`) leaves the entities untraced, found live against `util.TraceLine`.
#[cfg(not(windows))]
const STATIC_PROPS: unsafe extern "C" fn(*const Filter) -> usize = answers_no;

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

impl Engine {
    /// The line from `from` to `to`, traced for what stops a bullet, with `pass` not in the way:
    /// a bot's sight, the engine's TraceRay alone (MASK_SHOT holds the hitboxes already; the clip
    /// to players `trace_line_masked` adds for `util.TraceLine`'s sake is not sight's).
    ///
    /// # Safety
    /// Lua's one thread, while the engine's interfaces are live.
    pub(crate) unsafe fn trace_line(&self, from: [f32; 3], to: [f32; 3], pass: usize) -> Trace {
        self.trace_ray(Ray::line(from, to), pass, MASK_SHOT)
    }

    /// The line from `from` to `to` as `util.TraceLine` traces it, `pass` not in the way: for the
    /// contents `mask` names, widened as it widens them (`trace::line_mask`: on linux64 the
    /// hitboxes, so a NextBot or a player stops the line where a bullet's would, whatever the
    /// mask); then, on linux64, unless it began in something solid, clipped to the players near
    /// it by GMod's own UTIL_ClipTraceToPlayers, which catches a hitbox reaching out of its
    /// player's collision box (`util`'s).
    ///
    /// # Safety
    /// As `trace_line`.
    pub(crate) unsafe fn trace_line_masked(
        &self,
        #[cfg_attr(windows, allow(unused_variables))] // win64's holds nothing to call yet
        util: UtilLine,
        from: [f32; 3],
        to: [f32; 3],
        pass: usize,
        mask: u32,
    ) -> Trace {
        let mask = line_mask(mask);
        let mut filter = Filter {
            vtable: &FILTER,
            pass,
        };
        #[cfg_attr(windows, allow(unused_mut))] // the clip after it is linux64's alone
        let mut trace = self.traced(&Ray::line(from, to), mask, &mut filter);
        #[cfg(target_os = "linux")]
        if !trace.start_solid() {
            // (start, end, mask, filter, trace), as util.TraceLine calls it
            let clip: unsafe extern "C" fn(
                *const [f32; 3],
                *const [f32; 3],
                u32,
                *mut Filter,
                *mut Trace,
            ) = std::mem::transmute(util.clip_to_players as *const ());
            clip(&from, &to, mask, &mut filter, &mut trace);
        }
        trace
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
        self.traced(&ray, mask, &mut filter)
    }

    /// The engine's TraceRay of `ray` for `mask`, through `filter`.
    unsafe fn traced(&self, ray: &Ray, mask: u32, filter: &mut Filter) -> Trace {
        let mut trace = Trace::default();
        let trace_ray: unsafe extern "C" fn(usize, *const Ray, u32, *mut Filter, *mut Trace) =
            slot(self.trace, ENGINE_TRACE_RAY);
        trace_ray(self.trace, ray, mask, filter, &mut trace);
        trace
    }

    /// The cluster of the map `at` stands in; negative outside it.
    ///
    /// # Safety
    /// As `trace_line`.
    pub(crate) unsafe fn cluster_of(&self, at: [f32; 3]) -> i32 {
        let cluster: unsafe extern "C" fn(usize, *const [f32; 3]) -> i32 =
            slot(self.server, ENGINE_CLUSTER_FOR_ORIGIN);
        cluster(self.server, &at)
    }

    /// The PVS of `cluster`: a bit a cluster. None for a cluster outside the map, or a map the
    /// engine has not loaded.
    ///
    /// # Safety
    /// As `trace_line`.
    pub(crate) unsafe fn pvs_of(&self, cluster: i32) -> Option<Pvs> {
        let count: unsafe extern "C" fn(usize) -> i32 = slot(self.server, ENGINE_CLUSTER_COUNT);
        let clusters = usize::try_from(count(self.server)).ok()?;
        let bytes = clusters.div_ceil(8);
        if cluster < 0 || bytes == 0 || bytes > PVS_BYTES_MOST {
            return None;
        }
        let mut pvs = vec![0u8; bytes];
        let fill: unsafe extern "C" fn(usize, i32, i32, *mut u8) -> i32 =
            slot(self.server, ENGINE_PVS_FOR_CLUSTER);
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The filter's third virtual, as `TraceRay` calls it.
    fn third() -> usize {
        // SAFETY: FILTER's third slot is one of the `extern "C" fn(*const Filter) -> usize`s
        // below, which read nothing of the filter.
        unsafe {
            let answer: unsafe extern "C" fn(*const Filter) -> usize =
                std::mem::transmute(FILTER.0[2]);
            answer(std::ptr::null())
        }
    }

    /// win64's: yes, as found live there.
    #[cfg(windows)]
    #[test]
    fn test_filter_third_virtual_answers_yes_on_win64() {
        assert_eq!(third(), 1);
    }

    /// linux64's: no, as every filter there answers (engine.so's default, server.so's
    /// CTraceFilterSimple); yes leaves the entities untraced.
    #[cfg(not(windows))]
    #[test]
    fn test_filter_third_virtual_answers_no_on_linux() {
        assert_eq!(third(), 0);
    }

    /// GMod's linux64 server.so, when NEXTSOLDIER_SERVER_SO names it: the filter util.TraceLine
    /// traces with (the vtable its body stores after the base constructor, `CTraceFilterLua`)
    /// answers no in its third slot, `xor eax, eax`, as ours does: the third virtual is not
    /// what parts the binding's trace from util.TraceLine's.
    #[cfg(target_os = "linux")]
    #[test]
    fn test_filter_server_so_util_trace_line_filter_answers_no_in_its_third_slot(
    ) -> Result<(), Box<dyn std::error::Error>> {
        use crate::memory::image::lea_targets;
        use crate::memory::x86;
        let Some(file) = crate::memory::image::server_so() else {
            return Ok(());
        };
        let image = crate::memory::elf::parse_file(&file)?;
        let body = crate::engine::trace::util_trace_line(&image)?;
        let code = image.code_upto(body, 0x200).ok_or("no code")?;
        let named = |table: usize| -> Option<bool> {
            let typeinfo = image.word(table.checked_sub(8)?)? as usize;
            let name = image.word(typeinfo + 8)? as usize;
            Some(image.code_upto(name, 18)? == b"15CTraceFilterLua\0")
        };
        let table = lea_targets(code, body)
            .into_iter()
            .find(|&t| !image.is_code(t) && named(t) == Some(true))
            .ok_or("no CTraceFilterLua vtable in util.TraceLine")?;
        let slot = *image.slots(table).get(2).ok_or("no third slot")?;
        let body =
            x86::decode(image.code_upto(slot, 16).ok_or("no code")?, slot).ok_or("not decoded")?;
        let body: Vec<_> = body.iter().filter(|i| !i.is_frame()).collect();
        assert_eq!(body[0].masked, [0x31, 0xC0], "xor eax, eax");
        assert_eq!(third(), 0);
        Ok(())
    }

    /// GMod's linux64 engine.so, when NEXTSOLDIER_ENGINE_SO names it: the filter TraceRay
    /// traces with when given none (its first `lea rax, [rip + disp32]`) answers no in its
    /// third slot, `xor eax, eax`, as ours does.
    #[cfg(not(windows))]
    #[test]
    fn test_filter_engine_so_default_filter_answers_no_in_its_third_slot(
    ) -> Result<(), Box<dyn std::error::Error>> {
        use crate::memory::x86;
        let Some(file) = crate::memory::image::engine_so() else {
            return Ok(());
        };
        let image = crate::memory::elf::parse_file(&file)?;
        let found = engine_layout::read(&crate::memory::rtti::Itanium, &image, "engine.so")?;
        let trace_ray = image.slots(found.trace)[ENGINE_TRACE_RAY];
        let code = image.code_upto(trace_ray, 0x100).ok_or("no code")?;
        let at = code
            .windows(3)
            .position(|w| w == [0x48, 0x8D, 0x05])
            .ok_or("no lea rax, [rip + disp32]")?;
        let disp = i32::from_le_bytes([code[at + 3], code[at + 4], code[at + 5], code[at + 6]]);
        let table = (trace_ray + at + 7).wrapping_add_signed(disp as isize);
        let slot = *image.slots(table).get(2).ok_or("no third slot")?;
        let body =
            x86::decode(image.code_upto(slot, 16).ok_or("no code")?, slot).ok_or("not decoded")?;
        let body: Vec<_> = body.iter().filter(|i| !i.is_frame()).collect();
        assert_eq!(body[0].masked, [0x31, 0xC0], "xor eax, eax");
        assert_eq!(third(), 0);
        Ok(())
    }
}
