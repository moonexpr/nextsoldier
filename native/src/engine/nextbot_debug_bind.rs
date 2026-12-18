//! What `debug::nextbot_debug` asks of the engine, answered by it: an actor's own INextBot (its
//! `IsDebugging` and `GetDebugIdentifier`, and the `OnSight` and `OnLostSight` an NPC's vision
//! tells it), an entity's class name and index, tier0's `ConColorMsg`, and the engine's debug
//! overlay (`VDebugOverlay003`), which draws where the stock's `NDebugOverlay` does: not on a
//! dedicated server, which has no host to see it.
//!
//! Compute: nothing until a sight changes or a head is asked to look; then one virtual call
//! (`IsDebugging`), and the rest only under `nb_debug`.

use crate::debug::nextbot_debug::{Debugger, Rgba};
use crate::engine::binding;
use crate::engine::module::{self, Library};
use crate::engine::world::{slot, Engine};
use crate::memory::layout::{
    ENTITY_CLASSNAME, INEXTBOT_OFFSET, NEXTBOT_DEBUG_IDENTIFIER, NEXTBOT_IS_DEBUGGING,
    ON_LOST_SIGHT, ON_SIGHT, PLAYER_INEXTBOT_OFFSET,
};
use crate::nb_player::component::{Entity, Vector};
use nextbot2_api::memory::action_layout::RESPONDER_TO_ACTION;
use std::ffi::{c_char, c_int, CStr, CString};

/// tier0's `void ConColorMsg(const Color &, const char *, ...)`, by its mangled name.
#[cfg(engine = "win64")]
const CON_COLOR_MSG: &CStr = c"?ConColorMsg@@YAXAEBVColor@@PEBDZZ";
#[cfg(engine = "linux64")]
const CON_COLOR_MSG: &CStr = c"_Z11ConColorMsgRK5ColorPKcz";

const OVERLAY_VERSION: &CStr = c"VDebugOverlay003";
/// `IVDebugOverlay`'s slots, in the SDK's order (it declares no destructor):
/// `AddEntityTextOverlay`, `AddBoxOverlay`, `AddTriangleOverlay`, `AddLineOverlay`. The stock
/// `NDebugOverlay::Line` calls the fourth (`call [rax+0x18]` in server.dll).
const ADD_TRIANGLE: usize = 2;
const ADD_LINE: usize = 3;
const OVERLAY_SLOTS_AT_LEAST: usize = 4;

type ColorMsg = unsafe extern "C" fn(*const Rgba, *const c_char, ...);

/// The console and the overlay, as found at bind.
pub(crate) struct Output {
    /// `ConColorMsg`; none where tier0 does not export it, which prints nothing.
    print: Option<ColorMsg>,
    /// The overlay; none on a dedicated server or an engine without one, which draws nothing.
    overlay: Option<usize>,
}

impl Output {
    /// Finds them; what it does not find, it goes without.
    ///
    /// # Safety
    /// At bind, on Lua's one thread, with `world` opened on the loaded engine.
    pub(crate) unsafe fn open(world: &Result<Engine, String>) -> Output {
        // SAFETY: as the function's: tier0 stays loaded, and the export is the function its
        // mangled name says, whose signature `ColorMsg` is
        let print = unsafe {
            Library::find(module::TIER0)
                .and_then(|tier0| tier0.export(CON_COLOR_MSG))
                .ok()
                .map(|address| std::mem::transmute::<usize, ColorMsg>(address))
        };
        // SAFETY: `world` is the engine's own, held to its class at bind
        let dedicated = world
            .as_ref()
            .map_or(true, |engine| unsafe { engine.is_dedicated() });
        // SAFETY: as the function's
        let overlay = (!dedicated).then(|| unsafe { overlay() }.ok()).flatten();
        Output { print, overlay }
    }
}

/// The engine's overlay, held to its class; or why not (linux64's engine.so gives none).
///
/// # Safety
/// As `Output::open`.
unsafe fn overlay() -> Result<usize, String> {
    use crate::engine::world::{class_table, OVERLAY_CLASS};
    // SAFETY: the engine stays loaded; CreateInterface is `void *(const char *, int *)`, and
    // the object it gives is read for its vtable only once it is not null
    unsafe {
        let engine = Library::find(module::ENGINE)?;
        let create: unsafe extern "C" fn(*const c_char, *mut c_int) -> usize =
            std::mem::transmute(engine.export(c"CreateInterface")?);
        let overlay = create(OVERLAY_VERSION.as_ptr(), std::ptr::null_mut());
        if overlay == 0 {
            return Err(format!("{} has no {OVERLAY_VERSION:?}", module::ENGINE));
        }
        let table = class_table(
            &engine.image()?,
            OVERLAY_CLASS,
            OVERLAY_SLOTS_AT_LEAST,
            false,
        )?;
        if *(overlay as *const usize) != engine.base + table {
            return Err(format!("the overlay is not a {OVERLAY_CLASS}"));
        }
        Ok(overlay)
    }
}

/// The INextBot of `entity`, a CLuaNextBot or a bot player; none for anything else.
///
/// # Safety
/// `entity` is a live entity, on Lua's one thread with the binding open.
unsafe fn nextbot_of(entity: usize) -> Option<usize> {
    // SAFETY: as the function's: a live entity's first word is its vtable
    let (vtable, b) = unsafe { (*(entity as *const usize), binding()) };
    if vtable == b.bot_vtable {
        Some(entity + INEXTBOT_OFFSET)
    } else if vtable == b.player_vtable {
        Some(entity + PLAYER_INEXTBOT_OFFSET)
    } else {
        None
    }
}

/// Tells `me`'s own INextBot that `who` came into its sight (`seen`) or left it: its
/// `OnSight` or `OnLostSight`, which the engine passes on to its components and down its
/// intention's actions, as the stock vision does once it recognizes or loses one.
///
/// # Safety
/// `me` and `who` are live entities of this game tick, on Lua's one thread with the binding
/// open, and nothing of `me`'s vision is borrowed: what hears it may ask the vision again.
pub(crate) unsafe fn tell_sight(me: Entity, who: Entity, seen: bool) {
    // SAFETY: as the function's
    let Some(nextbot) = (unsafe { nextbot_of(me.raw()) }) else {
        return;
    };
    let event = if seen { ON_SIGHT } else { ON_LOST_SIGHT };
    // SAFETY: an INextBot's responder slots are an Action's less RESPONDER_TO_ACTION
    // (`api/layout.toml`), each `void (INextBotEventResponder *, CBaseEntity *)` for these two;
    // the engine keeps a removed entity until the frame ends, so `who` is one still
    unsafe {
        let table = *(nextbot as *const *const usize);
        let tell: unsafe extern "C" fn(usize, usize) =
            std::mem::transmute(*table.add(event - RESPONDER_TO_ACTION));
        tell(nextbot, who.raw());
    }
}

/// The engine as `debug::nextbot_debug` asks it.
pub(crate) struct EngineDebugger(&'static Output);

/// The engine's debug output.
///
/// # Safety
/// On Lua's one thread with the binding open; the entities it is asked of are live.
pub(crate) unsafe fn debugger() -> EngineDebugger {
    // SAFETY: as the function's
    EngineDebugger(&unsafe { binding() }.debug)
}

fn text_of(text: *const c_char) -> String {
    if text.is_null() {
        return String::new();
    }
    // SAFETY: the engine's strings are null-terminated, and live while the entity is
    unsafe { CStr::from_ptr(text) }
        .to_string_lossy()
        .into_owned()
}

impl Debugger for EngineDebugger {
    fn is_debugging(&self, bot: Entity, kinds: u32) -> bool {
        // SAFETY: as `debugger`'s; `IsDebugging` is `bool (const INextBot *, unsigned int)` at
        // its layout slot, held to both binaries' stock vision
        unsafe {
            let Some(nextbot) = nextbot_of(bot.raw()) else {
                return false;
            };
            let asks: unsafe extern "C" fn(usize, u32) -> bool =
                slot(nextbot, NEXTBOT_IS_DEBUGGING);
            asks(nextbot, kinds)
        }
    }

    fn identifier(&self, bot: Entity) -> String {
        // SAFETY: as `is_debugging`'s; `GetDebugIdentifier` is `const char *(const INextBot *)`,
        // its text the INextBot's own buffer
        unsafe {
            let Some(nextbot) = nextbot_of(bot.raw()) else {
                return String::new();
            };
            let name: unsafe extern "C" fn(usize) -> *const c_char =
                slot(nextbot, NEXTBOT_DEBUG_IDENTIFIER);
            text_of(name(nextbot))
        }
    }

    fn classname(&self, entity: Entity) -> String {
        // SAFETY: as `debugger`'s; `m_iClassname` is a `const char *` at its layout offset in
        // every entity, null for none
        text_of(unsafe { *((entity.raw() + ENTITY_CLASSNAME) as *const *const c_char) })
    }

    fn index(&self, entity: Entity) -> i32 {
        // SAFETY: as `debugger`'s; the entity list is only read
        unsafe { crate::engine::index_of_entity(entity.raw()) }
            .and_then(|index| i32::try_from(index).ok())
            .unwrap_or(-1)
    }

    fn print(&self, color: Rgba, text: &str) {
        let Some(print) = self.0.print else {
            return;
        };
        let text = CString::new(text.replace('\0', "")).unwrap_or_default();
        // SAFETY: `ConColorMsg` reads the colour and formats "%s" with one string, both live
        // through the call
        unsafe { print(&color, c"%s".as_ptr(), text.as_ptr()) };
    }

    fn line(&self, from: Vector, to: Vector, color: Rgba, no_depth_test: bool, seconds: f32) {
        let Some(overlay) = self.0.overlay else {
            return;
        };
        let [r, g, b, _] = color.map(c_int::from);
        // SAFETY: the overlay was held to its class at bind; `AddLineOverlay` is `void (const
        // Vector &, const Vector &, int, int, int, bool, float)`
        unsafe {
            let add: unsafe extern "C" fn(
                usize,
                *const [f32; 3],
                *const [f32; 3],
                c_int,
                c_int,
                c_int,
                bool,
                f32,
            ) = slot(overlay, ADD_LINE);
            add(overlay, &from.0, &to.0, r, g, b, no_depth_test, seconds);
        }
    }

    fn triangle(&self, corners: [Vector; 3], color: Rgba, no_depth_test: bool, seconds: f32) {
        let Some(overlay) = self.0.overlay else {
            return;
        };
        let [r, g, b, a] = color.map(c_int::from);
        let [p1, p2, p3] = corners;
        // SAFETY: as `line`'s; `AddTriangleOverlay` is `void (const Vector &, const Vector &,
        // const Vector &, int, int, int, int, bool, float)`
        unsafe {
            #[allow(clippy::type_complexity)] // the engine's signature, as declared
            let add: unsafe extern "C" fn(
                usize,
                *const [f32; 3],
                *const [f32; 3],
                *const [f32; 3],
                c_int,
                c_int,
                c_int,
                c_int,
                bool,
                f32,
            ) = slot(overlay, ADD_TRIANGLE);
            add(
                overlay,
                &p1.0,
                &p2.0,
                &p3.0,
                r,
                g,
                b,
                a,
                no_depth_test,
                seconds,
            );
        }
    }
}
