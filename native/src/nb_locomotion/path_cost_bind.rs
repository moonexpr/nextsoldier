//! `nextbot2.locomotion.path_cost`, native: the cost function `Path:Compute` calls for each
//! link it expands, priced as base_nextbot2's Lua composition prices it (`ENT:GetPathGenerator`,
//! its twin and oracle), with no Lua run per link once the hull's clearance is known.
//!
//!   nextbot2.locomotion.path_cost.New(spec) -> cost(area, fromArea, ladder, elevator, length)
//!   nextbot2.locomotion.path_cost.Direct     whether it reads the engine's areas directly
//!   nextbot2.locomotion.path_cost.DirectRefused   why not, where the binding said
//!
//! `spec` (read once, at New):
//!   bound            a route dearer than this is refused (nil: none)
//!   links            the most links one search prices: past it each is refused, so the
//!                    engine builds its path to the closest area reached (nil: no limit)
//!   clearance        the hull's clearance (nav_clearance): its memo tables `areas[id]` and
//!                    `links[fromId][toId]` read directly; a miss asks its `Area`/`Link`, which
//!                    fill them (nil: every move fits)
//!   cost             the mode's strategy, called (area, fromArea, ladder, elevator, length,
//!                    fits) in place of the base rule below (nil: the base rule)
//!   jumpHeight, deathDropHeight
//!                    the base rule's walkable rise (required without `cost`)
//!   sprints          the laid sprint jumps, a plain table `sprints[fromId][toId]` (navmesh's
//!                    GetSprintLinks), read raw (nil: none)
//!   sprintJump       (fromId, toId) -> whether the bot makes that sprint jump, asked once a
//!                    link and remembered (nil: it makes none, and a laid one is refused)
//!   extra            (fromArea, area, ladder) -> what its class adds to a move, or below 0 to
//!                    refuse it (`OnComputePath`; nil: nothing)
//!   annotations      what the annotations binding the bot say (`info_annotator`'s For):
//!                    `closed[id]` refuses the area, `factors[id]` scales a step into it; read
//!                    raw. The base rule's alone: a spec with `cost` prices its own (nil: none)
//!   passBeside       the obstacles' tops the walker goes round, not over: `passBeside[id]` the
//!                    way round's length past the link's, for a rise past its jump into that
//!                    area; read raw. The base rule's (nil: none)
//!   pricer           a path pricer's handle, which the binary registering the pricer gives
//!                    (`nextbot2_api`'s `path_pricer`): it prices each move in place of the base
//!                    rule, native to native (`path_cost::price_link`), and every move is
//!                    refused once it has been released; `cost` with it is refused (nil: the
//!                    base rule)
//!   pricerTwin       the pricer's Lua twin, which the Lua twin of this prices by
//!                    (`PricedInLua`): never read here, and refused without `pricer`
//!   rooms            the spawn rooms a pricer is told of, `rooms[id]` the team whose room the
//!                    area is; read raw (nil: none)
//!   uncrossable      the floor links refused under a pricer, `uncrossable[fromId][toId]`; read
//!                    raw (nil: none)
//!
//! Under a pricer the base rule's `jumpHeight`, `deathDropHeight`, `sprints`, `extra` and
//! `passBeside` are not read, as under `cost`: the pricer holds its own limits.
//!
//! An area is read one of two ways. Direct, where the binding read GMod's NavArea layout at bind
//! (`area_layout`, win64's): GMod's own getter gives the CNavArea at the stack index, its id,
//! cost so far and centre are read as fields, and the rise is the engine's own
//! `ComputeAdjacentConnectionHeightChange`. Else through the area's methods, as the Lua twin asks
//! them: what every other build does, the tests' fake areas among them. Asked through the C API,
//! the methods cost more a link than the twin (live, 4.6 against 4.0 us), so the base takes the
//! native only Direct.

use crate::memory::area_layout::AreaLayout;
use crate::nb_locomotion::path_cost::{
    base_price, link_length, past_bound, price_link, rise_extra, Limits, LinkFacts, IMPASSABLE,
};
use crate::nb_locomotion::path_pricer_bind::{self, handle_at};
use crate::nb_locomotion::path_pricers::{self, Handle};
use foundation::lua::{
    api, push_str, raise_where, CFunction, GLOBALSINDEX, L, TBOOLEAN, TFUNCTION, TNIL, TNUMBER,
    TTABLE,
};
use foundation::module;
use nextbot2_api::nb_locomotion::path_pricer::NO_ROOM;
use std::ffi::{c_int, CStr};
use std::sync::OnceLock;

/// The engine's functions as the binding calls them: win64's ABI where there is a binding; a
/// stand-in elsewhere, where none is ever set.
#[cfg(all(windows, target_arch = "x86_64"))]
mod abi {
    pub type GetArea = unsafe extern "win64" fn(std::ffi::c_int) -> *const u8;
    pub type HeightChange = unsafe extern "win64" fn(*const u8, *const u8) -> f32;
}
#[cfg(not(all(windows, target_arch = "x86_64")))]
mod abi {
    pub type GetArea = unsafe extern "C" fn(std::ffi::c_int) -> *const u8;
    pub type HeightChange = unsafe extern "C" fn(*const u8, *const u8) -> f32;
}

/// The engine's areas as the binding read them: GMod's getter, the engine's rise, the fields.
#[cfg_attr(not(all(windows, target_arch = "x86_64")), allow(dead_code))]
pub(crate) struct Direct {
    get_area: abi::GetArea,
    pub(crate) height_change: abi::HeightChange,
    pub(crate) layout: AreaLayout,
}

/// Set once, by the binding, before the module is published: the layout, or why not.
static DIRECT: OnceLock<Result<Direct, String>> = OnceLock::new();

/// The binding's word on the areas (`area_layout::read` over the running server.dll, at
/// `base`): read directly from now on, or the reason it is not.
///
/// # Safety
/// `base` is server.dll's load address, the layout read from that same image.
#[cfg_attr(not(all(windows, target_arch = "x86_64")), allow(dead_code))]
pub(crate) unsafe fn set_direct(base: usize, layout: Result<AreaLayout, String>) {
    let direct = layout.map(|layout| Direct {
        get_area: std::mem::transmute::<usize, abi::GetArea>(base + layout.get_area),
        height_change: std::mem::transmute::<usize, abi::HeightChange>(base + layout.height_change),
        layout,
    });
    let _ = DIRECT.set(direct);
}

pub(crate) fn direct() -> Option<&'static Direct> {
    DIRECT.get().and_then(|direct| direct.as_ref().ok())
}

/// What `New` read of its spec, kept in the cost function's first upvalue.
#[derive(Clone, Copy)]
struct Spec {
    bound: f64,
    /// Links still to be priced before each is refused (f64: nil is infinity).
    links: f64,
    limits: Option<Limits>,
    clearance: bool,
    cost: bool,
    sprints: bool,
    sprint_jump: bool,
    extra: bool,
    annotations: bool,
    pass_beside: bool,
    /// The registered pricer that prices each move in place of the base rule (its handle, kept
    /// alive in the PRICER upvalue).
    pricer: Option<Handle>,
    rooms: bool,
    uncrossable: bool,
}

/// The cost function's upvalues: its Spec, the spec table, the sprint jumps it has been told,
/// its pricer's handle (nil where it has none).
const SPEC: c_int = GLOBALSINDEX - 1;
const TABLE: c_int = GLOBALSINDEX - 2;
const SPRINTS_TOLD: c_int = GLOBALSINDEX - 3;

/// The cost function's arguments, as `Path:Compute` passes them.
const AREA: c_int = 1;
const FROM: c_int = 2;
const LADDER: c_int = 3;
const LENGTH: c_int = 5;

/// Lua 5.1's LUA_REGISTRYINDEX: indices at or below it are pseudo-indices.
const REGISTRYINDEX: c_int = -10000;

unsafe fn kind_of(l: L, table: c_int, name: &CStr) -> c_int {
    let api = api();
    (api.getfield)(l, table, name.as_ptr());
    let kind = (api.type_of)(l, -1);
    (api.settop)(l, -2);
    kind
}

/// The spec's number `name`; nil gives `absent`, anything else is the caller's mistake.
unsafe fn spec_number(l: L, name: &CStr, absent: Option<f64>) -> f64 {
    let api = api();
    (api.getfield)(l, 1, name.as_ptr());
    let kind = (api.type_of)(l, -1);
    let value = (api.tonumber)(l, -1);
    (api.settop)(l, -2);
    match (kind, absent) {
        (TNUMBER, _) => value,
        (TNIL, Some(absent)) => absent,
        _ => raise_where(
            l,
            format!("path_cost.New: spec.{} is a number", name.to_string_lossy()),
        ),
    }
}

/// Whether the spec's field `name` is given, held to `kind` (nil is always allowed).
unsafe fn spec_given(l: L, name: &CStr, kind: c_int, what: &str) -> bool {
    let given = kind_of(l, 1, name);
    if given == TNIL {
        return false;
    }
    if given != kind {
        raise_where(
            l,
            format!("path_cost.New: spec.{} is {what}", name.to_string_lossy()),
        );
    }
    true
}

/// nextbot2.locomotion.path_cost.New(spec) -> the cost function.
unsafe extern "C-unwind" fn new(l: L) -> c_int {
    let api = api();
    (api.checktype)(l, 1, TTABLE);
    let cost = spec_given(l, c"cost", TFUNCTION, "a function");
    (api.getfield)(l, 1, c"pricer".as_ptr());
    let pricer = handle_at(l, 2);
    let given = (api.type_of)(l, 2) != TNIL;
    (api.settop)(l, 1);
    if given && pricer.is_none() {
        raise_where(
            l,
            format!("path_cost.New: spec.pricer is {}", path_pricer_bind::WANTED),
        );
    }
    if pricer.is_some_and(|handle| path_pricers::get(handle).is_none()) {
        raise_where(l, path_pricer_bind::RELEASED.replace("{}", "path_cost.New"));
    }
    if kind_of(l, 1, c"pricerTwin") != TNIL && pricer.is_none() {
        raise_where(
            l,
            "path_cost.New: spec.pricerTwin is the Lua twin of spec.pricer, which this prices by: \
             give the handle too"
                .into(),
        );
    }
    if cost && pricer.is_some() {
        raise_where(
            l,
            "path_cost.New: spec.cost and spec.pricer are two prices of one move: give one".into(),
        );
    }
    let limits = if cost || pricer.is_some() {
        None
    } else {
        Some(Limits {
            jump_height: spec_number(l, c"jumpHeight", None),
            death_drop_height: spec_number(l, c"deathDropHeight", None),
        })
    };
    let spec = Spec {
        bound: spec_number(l, c"bound", Some(f64::INFINITY)),
        links: spec_number(l, c"links", Some(f64::INFINITY)),
        limits,
        clearance: spec_given(l, c"clearance", TTABLE, "a clearance"),
        cost,
        sprints: spec_given(l, c"sprints", TTABLE, "a table of tables"),
        sprint_jump: spec_given(l, c"sprintJump", TFUNCTION, "a function"),
        extra: spec_given(l, c"extra", TFUNCTION, "a function"),
        annotations: spec_given(l, c"annotations", TTABLE, "a table"),
        pass_beside: spec_given(l, c"passBeside", TTABLE, "a table"),
        pricer,
        rooms: spec_given(l, c"rooms", TTABLE, "a table"),
        uncrossable: spec_given(l, c"uncrossable", TTABLE, "a table of tables"),
    };
    if spec.cost && spec.annotations {
        raise_where(
            l,
            "path_cost.New: spec.annotations is the base rule's: a spec.cost prices its own".into(),
        );
    }
    (api.settop)(l, 1);
    let data = (api.newuserdata)(l, std::mem::size_of::<Spec>()).cast::<Spec>();
    // SAFETY: a fresh userdata of Spec's size; Lua aligns it for any number, as Spec needs.
    data.write(spec);
    (api.pushvalue)(l, 1);
    (api.createtable)(l, 0, 0);
    // the handle itself, so the pricer stays registered while this function is held
    (api.getfield)(l, 1, c"pricer".as_ptr());
    (api.pushcclosure)(l, price, 4);
    1
}

/// Calls `object:name(args...)`, the args pushed by `push`, and leaves its one result on the
/// stack. `object` is an absolute index.
unsafe fn method(l: L, object: c_int, name: &CStr, push: impl FnOnce() -> c_int) {
    let api = api();
    (api.getfield)(l, object, name.as_ptr());
    (api.pushvalue)(l, object);
    let args = push();
    (api.call)(l, args + 1, 1);
}

/// Pops the number at the top, or the caller's error naming what gave something else.
unsafe fn pop_number(l: L, what: &str) -> f64 {
    let api = api();
    if (api.type_of)(l, -1) != TNUMBER {
        raise_where(l, format!("path_cost: {what} is not a number"));
    }
    let value = (api.tonumber)(l, -1);
    (api.settop)(l, -2);
    value
}

/// Pops the value at the top as Lua's truth.
unsafe fn pop_truth(l: L) -> bool {
    let api = api();
    let truth = (api.toboolean)(l, -1) != 0;
    (api.settop)(l, -2);
    truth
}

/// Whether the argument at `index` is an object and valid (Lua's IsValid, without its frame):
/// nil and false are not; anything else answers its own IsValid.
unsafe fn valid(l: L, index: c_int) -> bool {
    let api = api();
    match (api.type_of)(l, index) {
        TNIL => false,
        TBOOLEAN => (api.toboolean)(l, index) != 0,
        _ => {
            method(l, index, c"IsValid", || 0);
            pop_truth(l)
        }
    }
}

/// Pushes `table[key]`, raw. `table` may be relative: it is made absolute before the key is
/// pushed over it. Pseudo-indices (upvalues, the globals) stay as they are.
unsafe fn memo(l: L, table: c_int, key: f64) {
    let api = api();
    let table = if table < 0 && table > REGISTRYINDEX {
        (api.gettop)(l) + table + 1
    } else {
        table
    };
    (api.pushnumber)(l, key);
    (api.rawget)(l, table);
}

/// The two areas of a move, read directly or through their methods.
enum Areas {
    Direct {
        from: *const u8,
        to: *const u8,
        direct: &'static Direct,
    },
    Methods,
}

impl Areas {
    /// The areas at FROM and AREA, directly where the binding reads them and GMod's getter
    /// knows both; else through their methods.
    unsafe fn of(_l: L) -> Areas {
        if let Some(direct) = direct() {
            let from = (direct.get_area)(FROM);
            let to = (direct.get_area)(AREA);
            if !from.is_null() && !to.is_null() {
                return Areas::Direct { from, to, direct };
            }
        }
        Areas::Methods
    }

    unsafe fn field<T: Copy>(area: *const u8, at: usize) -> T {
        area.add(at).cast::<T>().read_unaligned()
    }

    unsafe fn so_far(&self, l: L) -> f64 {
        match self {
            Areas::Direct { from, direct, .. } => {
                f64::from(Self::field::<f32>(*from, direct.layout.cost_so_far))
            }
            Areas::Methods => {
                method(l, FROM, c"GetCostSoFar", || 0);
                pop_number(l, "an area's GetCostSoFar")
            }
        }
    }

    /// The ids of the area moved from and into.
    unsafe fn ids(&self, l: L) -> (f64, f64) {
        match self {
            Areas::Direct { from, to, direct } => (
                f64::from(Self::field::<u32>(*from, direct.layout.id)),
                f64::from(Self::field::<u32>(*to, direct.layout.id)),
            ),
            Areas::Methods => {
                method(l, FROM, c"GetID", || 0);
                let from = pop_number(l, "an area's GetID");
                method(l, AREA, c"GetID", || 0);
                (from, pop_number(l, "an area's GetID"))
            }
        }
    }

    /// The NAV_MESH_* attributes of the area moved into.
    unsafe fn attributes(&self, l: L) -> u32 {
        match self {
            Areas::Direct { to, direct, .. } => Self::field::<u32>(*to, direct.layout.attributes),
            Areas::Methods => {
                method(l, AREA, c"GetAttributes", || 0);
                pop_number(l, "an area's GetAttributes") as u32
            }
        }
    }

    /// The height the link changes by, as the engine computes it.
    unsafe fn rise(&self, l: L) -> f64 {
        match self {
            Areas::Direct { from, to, direct } => f64::from((direct.height_change)(*from, *to)),
            Areas::Methods => {
                let api = api();
                method(l, FROM, c"ComputeAdjacentConnectionHeightChange", || {
                    (api.pushvalue)(l, AREA);
                    1
                });
                pop_number(l, "ComputeAdjacentConnectionHeightChange")
            }
        }
    }

    /// The distance between the two areas' centres.
    unsafe fn centres(&self, l: L) -> f64 {
        match self {
            Areas::Direct { from, to, direct } => {
                let at = direct.layout.center;
                let a: [f32; 3] = Self::field(*from, at);
                let b: [f32; 3] = Self::field(*to, at);
                let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
                f64::from(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
            }
            Areas::Methods => {
                let api = api();
                method(l, AREA, c"GetCenter", || 0);
                let centre = (api.gettop)(l);
                method(l, centre, c"Distance", || {
                    method(l, FROM, c"GetCenter", || 0);
                    1
                });
                let distance = pop_number(l, "a centre's Distance");
                (api.settop)(l, centre - 1);
                distance
            }
        }
    }
}

/// Whether the hull fits the area `to` (the clearance's `areas[to]`, else its `Area`).
unsafe fn area_fits(l: L, clearance: c_int, to: f64) -> bool {
    let api = api();
    let top = (api.gettop)(l);
    (api.getfield)(l, clearance, c"areas".as_ptr());
    if (api.type_of)(l, -1) == TTABLE {
        memo(l, -1, to);
        if (api.type_of)(l, -1) == TBOOLEAN {
            let fits = (api.toboolean)(l, -1) != 0;
            (api.settop)(l, top);
            return fits;
        }
    }
    (api.settop)(l, top);
    method(l, clearance, c"Area", || {
        (api.pushvalue)(l, AREA);
        1
    });
    pop_truth(l)
}

/// Whether the hull crosses from `from` into `to` (the clearance's `links[from][to]`, else its
/// `Link`).
unsafe fn link_fits(l: L, clearance: c_int, (from, to): (f64, f64)) -> bool {
    let api = api();
    let top = (api.gettop)(l);
    (api.getfield)(l, clearance, c"links".as_ptr());
    if (api.type_of)(l, -1) == TTABLE {
        memo(l, -1, from);
        if (api.type_of)(l, -1) == TTABLE {
            memo(l, -1, to);
            if (api.type_of)(l, -1) == TBOOLEAN {
                let fits = (api.toboolean)(l, -1) != 0;
                (api.settop)(l, top);
                return fits;
            }
        }
    }
    (api.settop)(l, top);
    method(l, clearance, c"Link", || {
        (api.pushvalue)(l, FROM);
        (api.pushvalue)(l, AREA);
        2
    });
    pop_truth(l)
}

/// Whether the bot may take the link from `from` into `to` as far as sprint jumps go: a link
/// that is no laid sprint jump is taken; one that is, only where the bot makes it.
unsafe fn sprint_allowed(l: L, spec: &Spec, (from, to): (f64, f64)) -> bool {
    let api = api();
    let top = (api.gettop)(l);
    (api.getfield)(l, TABLE, c"sprints".as_ptr());
    memo(l, -1, from);
    let laid = if (api.type_of)(l, -1) == TTABLE {
        memo(l, -1, to);
        !matches!((api.type_of)(l, -1), TNIL) && (api.toboolean)(l, -1) != 0
    } else {
        false
    };
    (api.settop)(l, top);
    if !laid {
        return true;
    }
    if !spec.sprint_jump {
        return false;
    }
    // told once a link: the bot's verdict for (from, to)
    memo(l, SPRINTS_TOLD, from);
    if (api.type_of)(l, -1) != TTABLE {
        (api.settop)(l, top);
        (api.createtable)(l, 0, 4);
        (api.pushnumber)(l, from);
        (api.pushvalue)(l, -2);
        (api.rawset)(l, SPRINTS_TOLD);
    }
    let told = (api.gettop)(l);
    memo(l, told, to);
    if (api.type_of)(l, -1) == TBOOLEAN {
        let allowed = (api.toboolean)(l, -1) != 0;
        (api.settop)(l, top);
        return allowed;
    }
    (api.settop)(l, told);
    (api.getfield)(l, TABLE, c"sprintJump".as_ptr());
    (api.pushnumber)(l, from);
    (api.pushnumber)(l, to);
    (api.call)(l, 2, 1);
    let allowed = (api.toboolean)(l, -1) != 0;
    (api.settop)(l, told);
    (api.pushnumber)(l, to);
    (api.pushboolean)(l, allowed as c_int);
    (api.rawset)(l, told);
    (api.settop)(l, top);
    allowed
}

unsafe fn answer(l: L, cost: f64) -> c_int {
    (api().pushnumber)(l, cost);
    1
}

/// The cost function: the price of moving from `fromArea` into `area`, or IMPASSABLE.
unsafe extern "C-unwind" fn price(l: L) -> c_int {
    let api = api();
    (api.settop)(l, 5);
    let held = (api.touserdata)(l, SPEC).cast::<Spec>();
    let spec = *held;
    if (api.type_of)(l, FROM) == TNIL {
        return answer(l, 0.0);
    }
    let areas = Areas::of(l);
    if matches!(areas, Areas::Methods) && !valid(l, FROM) {
        return answer(l, 0.0);
    }
    if spec.links < 1.0 {
        return answer(l, IMPASSABLE);
    }
    (*held).links = spec.links - 1.0;
    let so_far = areas.so_far(l);
    if past_bound(so_far, spec.bound) {
        return answer(l, IMPASSABLE);
    }
    if let Some(handle) = spec.pricer {
        // released (its binary closed): it prices nothing
        let Some(pricer) = path_pricers::get(handle) else {
            return answer(l, IMPASSABLE);
        };
        let mut facts = BindFacts {
            l,
            spec: &spec,
            areas: &areas,
        };
        // SAFETY: registered still, so its binary is loaded and its state not freed.
        let price = |step: &_| unsafe { pricer.price(step) };
        return answer(l, price_link(pricer.attributes, price, so_far, &mut facts));
    }
    let ladder = valid(l, LADDER);
    let ids = if spec.clearance
        || spec.annotations
        || spec.pass_beside
        || (spec.sprints && spec.cost.eq(&false))
    {
        Some(areas.ids(l))
    } else {
        None
    };
    let mut fits = None;
    if let (true, Some(ids)) = (spec.clearance, ids) {
        (api.getfield)(l, TABLE, c"clearance".as_ptr());
        let clearance = (api.gettop)(l);
        let mut verdict = area_fits(l, clearance, ids.1);
        if verdict && !ladder {
            verdict = link_fits(l, clearance, ids);
        }
        (api.settop)(l, clearance - 1);
        fits = Some(verdict);
    }
    if spec.cost {
        (api.getfield)(l, TABLE, c"cost".as_ptr());
        for arg in 1..=5 {
            (api.pushvalue)(l, arg);
        }
        match fits {
            Some(fits) => (api.pushboolean)(l, fits as c_int),
            None => (api.pushnil)(l),
        }
        (api.call)(l, 6, 1);
        return 1;
    }
    if fits == Some(false) {
        return answer(l, IMPASSABLE);
    }
    let Some(limits) = spec.limits else {
        return answer(l, IMPASSABLE);
    };
    let rise = if ladder {
        0.0
    } else {
        let beside = match (spec.pass_beside, ids) {
            (true, Some((_, to))) => beside(l, to),
            _ => None,
        };
        match rise_extra(areas.rise(l), &limits, beside) {
            Some(rise) => rise,
            None => return answer(l, IMPASSABLE),
        }
    };
    if let (true, Some(ids)) = (spec.sprints, ids) {
        if !sprint_allowed(l, &spec, ids) {
            return answer(l, IMPASSABLE);
        }
    }
    let factor = match (spec.annotations, ids) {
        (true, Some((_, to))) => match annotated(l, to) {
            Annotated::Closed => return answer(l, IMPASSABLE),
            Annotated::Factor(factor) => factor,
        },
        _ => 1.0,
    };
    let extra = if spec.extra {
        (api.getfield)(l, TABLE, c"extra".as_ptr());
        (api.pushvalue)(l, FROM);
        (api.pushvalue)(l, AREA);
        (api.pushvalue)(l, LADDER);
        (api.call)(l, 3, 1);
        if (api.type_of)(l, -1) == TNUMBER {
            Some(pop_number(l, "extra"))
        } else {
            (api.settop)(l, -2);
            None
        }
    } else {
        None
    };
    let ladder_length = if ladder {
        method(l, LADDER, c"GetLength", || 0);
        Some(pop_number(l, "a ladder's GetLength"))
    } else {
        None
    };
    let length = ((api.type_of)(l, LENGTH) == TNUMBER).then(|| (api.tonumber)(l, LENGTH));
    let link = link_length(ladder_length, length, || areas.centres(l));
    answer(l, base_price(so_far, link + rise, extra, factor))
}

/// A move's facts as `path_cost`'s function reads them: the areas on its stack (directly or
/// through their methods) and the spec table in its upvalue, raw.
struct BindFacts<'a> {
    l: L,
    spec: &'a Spec,
    areas: &'a Areas,
}

/// Pushes `TABLE[name][key]` raw, nil where `TABLE[name]` is no table; returns the top before.
unsafe fn spec_entry(l: L, name: &CStr, key: f64) -> c_int {
    let api = api();
    let top = (api.gettop)(l);
    (api.getfield)(l, TABLE, name.as_ptr());
    if (api.type_of)(l, -1) == TTABLE {
        memo(l, -1, key);
    } else {
        (api.pushnil)(l);
    }
    top
}

impl LinkFacts for BindFacts<'_> {
    fn ids(&mut self) -> (u32, u32) {
        // SAFETY: the cost function's stack, as `price` was called with it.
        let (from, to) = unsafe { self.areas.ids(self.l) };
        (from as u32, to as u32)
    }

    fn ladder(&mut self) -> bool {
        // SAFETY: the cost function's stack, LADDER its argument.
        unsafe { valid(self.l, LADDER) }
    }

    fn closed(&mut self, to: u32) -> bool {
        // SAFETY: the cost function's stack and upvalues.
        self.spec.annotations
            && matches!(
                unsafe { annotated(self.l, f64::from(to)) },
                Annotated::Closed
            )
    }

    fn uncrossable(&mut self, from: u32, to: u32) -> bool {
        if !self.spec.uncrossable {
            return false;
        }
        let l = self.l;
        // SAFETY: the cost function's stack and upvalues; the stack put back as it was.
        unsafe {
            let api = api();
            let top = spec_entry(l, c"uncrossable", f64::from(from));
            let refused = (api.type_of)(l, -1) == TTABLE && {
                memo(l, -1, f64::from(to));
                (api.toboolean)(l, -1) != 0
            };
            (api.settop)(l, top);
            refused
        }
    }

    fn fits(&mut self, from: u32, to: u32, ladder: bool) -> bool {
        if !self.spec.clearance {
            return true;
        }
        let l = self.l;
        // SAFETY: the cost function's stack and upvalues; the stack put back as it was.
        unsafe {
            let api = api();
            (api.getfield)(l, TABLE, c"clearance".as_ptr());
            let clearance = (api.gettop)(l);
            let mut fits = area_fits(l, clearance, f64::from(to));
            if fits && !ladder {
                fits = link_fits(l, clearance, (f64::from(from), f64::from(to)));
            }
            (api.settop)(l, clearance - 1);
            fits
        }
    }

    fn room(&mut self, to: u32) -> i32 {
        if !self.spec.rooms {
            return NO_ROOM;
        }
        let l = self.l;
        // SAFETY: the cost function's stack and upvalues; the stack put back as it was.
        unsafe {
            let api = api();
            let top = spec_entry(l, c"rooms", f64::from(to));
            let room = if (api.type_of)(l, -1) == TNUMBER {
                (api.tonumber)(l, -1) as i32
            } else {
                NO_ROOM
            };
            (api.settop)(l, top);
            room
        }
    }

    fn attributes(&mut self) -> u32 {
        // SAFETY: the cost function's stack, its areas read as `Areas::of` found them.
        unsafe { self.areas.attributes(self.l) }
    }

    fn rise(&mut self) -> f64 {
        // SAFETY: the cost function's stack, its areas read as `Areas::of` found them.
        unsafe { self.areas.rise(self.l) }
    }

    fn length(&mut self) -> f64 {
        let l = self.l;
        // SAFETY: the cost function's stack, LADDER and LENGTH its arguments.
        unsafe {
            let api = api();
            let ladder_length = if valid(l, LADDER) {
                method(l, LADDER, c"GetLength", || 0);
                Some(pop_number(l, "a ladder's GetLength"))
            } else {
                None
            };
            let length = ((api.type_of)(l, LENGTH) == TNUMBER).then(|| (api.tonumber)(l, LENGTH));
            link_length(ladder_length, length, || self.areas.centres(l))
        }
    }

    fn factor(&mut self, to: u32) -> Option<f64> {
        if !self.spec.annotations {
            return None;
        }
        let l = self.l;
        // SAFETY: the cost function's stack and upvalues; the stack put back as it was.
        unsafe {
            let api = api();
            let top = (api.gettop)(l);
            (api.getfield)(l, TABLE, c"annotations".as_ptr());
            (api.pushlstring)(l, c"factors".as_ptr(), c"factors".to_bytes().len());
            (api.rawget)(l, -2);
            let factor = if (api.type_of)(l, -1) == TTABLE {
                memo(l, -1, f64::from(to));
                ((api.type_of)(l, -1) == TNUMBER).then(|| (api.tonumber)(l, -1))
            } else {
                None
            };
            (api.settop)(l, top);
            factor
        }
    }
}

/// The way round the top `to` past the link (spec.passBeside), or None where it names none.
/// Read raw.
unsafe fn beside(l: L, to: f64) -> Option<f64> {
    let api = api();
    let top = (api.gettop)(l);
    (api.getfield)(l, TABLE, c"passBeside".as_ptr());
    (api.pushnumber)(l, to);
    (api.rawget)(l, -2);
    let detour = ((api.type_of)(l, -1) == TNUMBER).then(|| (api.tonumber)(l, -1));
    (api.settop)(l, top);
    detour
}

/// What the annotations say of the area a move enters.
enum Annotated {
    Closed,
    Factor(f64),
}

/// The spec's annotations on the area `to`: closed, else its factor (1: none). Read raw.
unsafe fn annotated(l: L, to: f64) -> Annotated {
    let api = api();
    let top = (api.gettop)(l);
    (api.getfield)(l, TABLE, c"annotations".as_ptr());
    let annotations = (api.gettop)(l);
    let seen = |name: &CStr| {
        (api.pushlstring)(l, name.as_ptr(), name.to_bytes().len());
        (api.rawget)(l, annotations);
        if (api.type_of)(l, -1) != TTABLE {
            return false;
        }
        (api.pushnumber)(l, to);
        (api.rawget)(l, -2);
        true
    };
    let closed = seen(c"closed") && (api.toboolean)(l, -1) != 0;
    (api.settop)(l, annotations);
    let factor = if seen(c"factors") && (api.type_of)(l, -1) == TNUMBER {
        (api.tonumber)(l, -1)
    } else {
        1.0
    };
    (api.settop)(l, top);
    if closed {
        Annotated::Closed
    } else {
        Annotated::Factor(factor)
    }
}

/// The field `name` of the table at the top, made when absent; left on the stack.
unsafe fn subtable(l: L, name: &CStr) {
    let api = api();
    (api.getfield)(l, -1, name.as_ptr());
    if (api.type_of)(l, -1) != TTABLE {
        (api.settop)(l, -2);
        (api.createtable)(l, 0, 4);
        (api.pushvalue)(l, -1);
        (api.setfield)(l, -3, name.as_ptr());
    }
}

/// Publishes the module at `nextbot2.locomotion.path_cost` (the tables made when absent),
/// `Direct` as the binding left it (`set_direct`, before this), and the path pricers'
/// registration in the registry (`path_pricer_bind`).
///
/// # Safety
/// `l` is a live state, after `lua::open`.
pub unsafe fn provide(l: L) {
    let api = api();
    (api.pushvalue)(l, GLOBALSINDEX);
    subtable(l, c"nextbot2");
    subtable(l, c"locomotion");
    let functions: &[(&CStr, CFunction)] = &[(c"New", new)];
    module::push(l, functions, None);
    (api.pushboolean)(l, direct().is_some() as c_int);
    (api.setfield)(l, -2, c"Direct".as_ptr());
    if let Some(Err(why)) = DIRECT.get() {
        push_str(l, why);
        (api.setfield)(l, -2, c"DirectRefused".as_ptr());
    }
    (api.setfield)(l, -2, c"path_cost".as_ptr());
    (api.settop)(l, -4);
    path_pricer_bind::publish(l);
}
