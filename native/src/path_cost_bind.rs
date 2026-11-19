//! `nextsoldier.locomotion.path_cost`, native: the cost function `Path:Compute` calls for each
//! link it expands, priced as base_nextbot2's Lua composition prices it (`ENT:GetPathGenerator`,
//! its twin and oracle), with no Lua run per link once the hull's clearance is known.
//!
//!   nextsoldier.locomotion.path_cost.New(spec) -> cost(area, fromArea, ladder, elevator, length)
//!
//! `spec` (read once, at New):
//!   bound            a route dearer than this is refused (nil: none)
//!   clearance        the hull's clearance (nav_clearance): its memo tables `areas[id]` and
//!                    `links[fromId][toId]` read directly; a miss asks its `Area`/`Link`, which
//!                    fill them (nil: every move fits)
//!   cost             the mode's strategy, called (area, fromArea, ladder, elevator, length,
//!                    fits) in place of the base rule below (nil: the base rule)
//!   jumpHeight, deathDropHeight
//!                    the base rule's walkable rise (required without `cost`)
//!   sprints          the laid sprint jumps, an object answering `Get(fromId, toId)` (nil: none)
//!   sprintJump       (fromId, toId) -> whether the bot makes that sprint jump, asked once a
//!                    link and remembered (nil: it makes none, and a laid one is refused)
//!   extra            (fromArea, area, ladder) -> what its class adds to a move, or below 0 to
//!                    refuse it (`OnComputePath`; nil: nothing)
//!
//! The engine's areas, ladders and vectors are asked through their own methods (`IsValid`,
//! `GetCostSoFar`, `GetID`, `ComputeAdjacentConnectionHeightChange`, `GetLength`, `GetCenter`,
//! `Distance`): C functions on a server, read by no offset of ours.

use crate::path_cost::{base_price, link_length, past_bound, Limits, IMPASSABLE};
use foundation::lua::{
    api, raise_where, CFunction, GLOBALSINDEX, L, TBOOLEAN, TFUNCTION, TNIL, TNUMBER, TTABLE,
};
use foundation::module;
use std::ffi::{c_int, CStr};

/// What `New` read of its spec, kept in the cost function's first upvalue.
#[derive(Clone, Copy)]
struct Spec {
    bound: f64,
    limits: Option<Limits>,
    clearance: bool,
    cost: bool,
    sprints: bool,
    sprint_jump: bool,
    extra: bool,
}

/// The cost function's upvalues: its Spec, the spec table, the sprint jumps it has been told.
const SPEC: c_int = GLOBALSINDEX - 1;
const TABLE: c_int = GLOBALSINDEX - 2;
const SPRINTS_TOLD: c_int = GLOBALSINDEX - 3;

/// The cost function's arguments, as `Path:Compute` passes them.
const AREA: c_int = 1;
const FROM: c_int = 2;
const LADDER: c_int = 3;
const LENGTH: c_int = 5;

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

/// Whether the spec's field `name` is given, held to `kinds` (nil is always allowed).
unsafe fn spec_given(l: L, name: &CStr, kinds: &[c_int], what: &str) -> bool {
    let kind = kind_of(l, 1, name);
    if kind == TNIL {
        return false;
    }
    if !kinds.contains(&kind) {
        raise_where(
            l,
            format!("path_cost.New: spec.{} is {what}", name.to_string_lossy()),
        );
    }
    true
}

/// nextsoldier.locomotion.path_cost.New(spec) -> the cost function.
unsafe extern "C-unwind" fn new(l: L) -> c_int {
    let api = api();
    (api.checktype)(l, 1, TTABLE);
    let cost = spec_given(l, c"cost", &[TFUNCTION], "a function");
    let limits = if cost {
        None
    } else {
        Some(Limits {
            jump_height: spec_number(l, c"jumpHeight", None),
            death_drop_height: spec_number(l, c"deathDropHeight", None),
        })
    };
    let spec = Spec {
        bound: spec_number(l, c"bound", Some(f64::INFINITY)),
        limits,
        clearance: spec_given(l, c"clearance", &[TTABLE], "a clearance"),
        cost,
        sprints: spec_given(
            l,
            c"sprints",
            &[TTABLE, foundation::lua::TUSERDATA],
            "an object answering Get",
        ),
        sprint_jump: spec_given(l, c"sprintJump", &[TFUNCTION], "a function"),
        extra: spec_given(l, c"extra", &[TFUNCTION], "a function"),
    };
    (api.settop)(l, 1);
    let data = (api.newuserdata)(l, std::mem::size_of::<Spec>()).cast::<Spec>();
    data.write(spec);
    (api.pushvalue)(l, 1);
    (api.createtable)(l, 0, 0);
    (api.pushcclosure)(l, price, 3);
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

unsafe fn id_of(l: L, area: c_int) -> f64 {
    method(l, area, c"GetID", || 0);
    pop_number(l, "an area's GetID")
}

/// Pushes `table[key]`, raw (nil, true or false; a table for a nested memo). `table` may be
/// relative: it is made absolute before the key is pushed over it. Pseudo-indices (upvalues,
/// the globals) stay as they are.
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

/// Lua 5.1's LUA_REGISTRYINDEX: indices at or below it are pseudo-indices.
const REGISTRYINDEX: c_int = -10000;

/// Whether the hull fits `area` (the clearance's `areas[id]`, else its `Area`).
unsafe fn area_fits(l: L, clearance: c_int) -> bool {
    let api = api();
    let id = id_of(l, AREA);
    (api.getfield)(l, clearance, c"areas".as_ptr());
    if (api.type_of)(l, -1) == TTABLE {
        memo(l, -1, id);
        if (api.type_of)(l, -1) == TBOOLEAN {
            let fits = pop_truth(l);
            (api.settop)(l, -2);
            return fits;
        }
        (api.settop)(l, -3);
    } else {
        (api.settop)(l, -2);
    }
    method(l, clearance, c"Area", || {
        (api.pushvalue)(l, AREA);
        1
    });
    pop_truth(l)
}

/// Whether the hull crosses from `FROM` into `AREA` (the clearance's `links[from][to]`, else
/// its `Link`).
unsafe fn link_fits(l: L, clearance: c_int) -> bool {
    let api = api();
    let (from, to) = (id_of(l, FROM), id_of(l, AREA));
    let top = (api.gettop)(l);
    (api.getfield)(l, clearance, c"links".as_ptr());
    if (api.type_of)(l, -1) == TTABLE {
        memo(l, -1, from);
        if (api.type_of)(l, -1) == TTABLE {
            memo(l, -1, to);
            if (api.type_of)(l, -1) == TBOOLEAN {
                let fits = pop_truth(l);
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

/// Whether the bot may take the link from `FROM` into `AREA` as far as sprint jumps go: a link
/// that is no laid sprint jump is taken; one that is, only where the bot makes it.
unsafe fn sprint_allowed(l: L, spec: &Spec) -> bool {
    let api = api();
    let (from, to) = (id_of(l, FROM), id_of(l, AREA));
    (api.getfield)(l, TABLE, c"sprints".as_ptr());
    let sprints = (api.gettop)(l);
    method(l, sprints, c"Get", || {
        (api.pushnumber)(l, from);
        (api.pushnumber)(l, to);
        2
    });
    let laid = (api.type_of)(l, -1) != TNIL;
    (api.settop)(l, sprints - 1);
    if !laid {
        return true;
    }
    if !spec.sprint_jump {
        return false;
    }
    // told once a link: the bot's verdict for (from, to)
    memo(l, SPRINTS_TOLD, from);
    if (api.type_of)(l, -1) != TTABLE {
        (api.settop)(l, -2);
        (api.createtable)(l, 0, 4);
        (api.pushnumber)(l, from);
        (api.pushvalue)(l, -2);
        (api.rawset)(l, SPRINTS_TOLD);
    }
    let told = (api.gettop)(l);
    memo(l, told, to);
    if (api.type_of)(l, -1) == TBOOLEAN {
        let allowed = pop_truth(l);
        (api.settop)(l, told - 1);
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
    (api.settop)(l, told - 1);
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
    let spec = *(api.touserdata)(l, SPEC).cast::<Spec>();
    if !valid(l, FROM) {
        return answer(l, 0.0);
    }
    method(l, FROM, c"GetCostSoFar", || 0);
    let so_far = pop_number(l, "an area's GetCostSoFar");
    if past_bound(so_far, spec.bound) {
        return answer(l, IMPASSABLE);
    }
    let ladder = valid(l, LADDER);
    let mut fits = None;
    if spec.clearance {
        (api.getfield)(l, TABLE, c"clearance".as_ptr());
        let clearance = (api.gettop)(l);
        let mut verdict = area_fits(l, clearance);
        if verdict && !ladder {
            verdict = link_fits(l, clearance);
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
    if !ladder {
        method(l, FROM, c"ComputeAdjacentConnectionHeightChange", || {
            (api.pushvalue)(l, AREA);
            1
        });
        let rise = pop_number(l, "ComputeAdjacentConnectionHeightChange");
        if !limits.walkable(rise) {
            return answer(l, IMPASSABLE);
        }
    }
    if spec.sprints && !sprint_allowed(l, &spec) {
        return answer(l, IMPASSABLE);
    }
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
    let link = link_length(ladder_length, length, || {
        method(l, AREA, c"GetCenter", || 0);
        let centre = (api.gettop)(l);
        method(l, centre, c"Distance", || {
            method(l, FROM, c"GetCenter", || 0);
            1
        });
        let distance = pop_number(l, "a centre's Distance");
        (api.settop)(l, centre - 1);
        distance
    });
    answer(l, base_price(so_far, link, extra))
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

/// Publishes the module at `nextsoldier.locomotion.path_cost` (the tables made when absent).
///
/// # Safety
/// `l` is a live state, after `lua::open`.
pub unsafe fn provide(l: L) {
    let api = api();
    (api.pushvalue)(l, GLOBALSINDEX);
    subtable(l, c"nextsoldier");
    subtable(l, c"locomotion");
    let functions: &[(&CStr, CFunction)] = &[(c"New", new)];
    module::push(l, functions, None);
    (api.setfield)(l, -2, c"path_cost".as_ptr());
    (api.settop)(l, -4);
}
