//! `nextsoldier.engine.CreatePathWalker(model) -> handle`: a strategy's model read once
//! (`read_model`), made a `PathWalker` or refused by the field's name, and registered with
//! NextBot2's path pricers (`nextbot2_api`'s `path_pricer`), which hand back the handle a path
//! spec carries as `spec.pricer`. NextBot2 owns the walker from then, and frees it once; as this
//! binary closes it has NextBot2 release every walker still registered (`close`), while the
//! code that frees them is loaded.
//!
//! `nextsoldier.engine.CreateSearchWalker(model) -> handle`: the same walker registered with
//! foundation's pricers (`foundation::meshsearch::pricer`), whose handle its route search and
//! calculator take as their pricer; owned and released by foundation the same way.

use crate::nb_locomotion::path_walker::{Given, Model, PathWalker};
use foundation::lua::{each, field_truthy, raise_where, set_function, L, TNIL, TNUMBER, TTABLE};
use foundation::meshsearch::pricer;
use nextbot2_api::nb_locomotion::path_pricer;
use std::ffi::{c_int, CStr};

/// The model's field `name` as it was given.
unsafe fn given(l: L, index: c_int, name: &CStr) -> Given {
    l.getfield(index, name);
    let kind = l.type_of(-1);
    let value = l.tonumber(-1);
    l.settop(-2);
    match kind {
        TNUMBER => Given::Number(value),
        TNIL => Given::Absent,
        _ => Given::Other,
    }
}

/// The ids `penalized` (the model's table, area id -> true) holds: its keys that are whole
/// numbers and whose value holds; none where it is not given, and `None` for a value that is no
/// table.
unsafe fn penalized(l: L, index: c_int) -> Option<Vec<u32>> {
    let mut ids = Vec::new();
    l.getfield(index, c"penalized");
    let kind = l.type_of(-1);
    if kind == TTABLE {
        let table = l.gettop();
        each(l, table, |l| {
            let id = l.tonumber(-2);
            let whole = l.type_of(-2) == TNUMBER
                && (0.0..=f64::from(u32::MAX)).contains(&id)
                && id.fract() == 0.0;
            if whole && l.toboolean(-1) != 0 {
                ids.push(id as u32);
            }
        });
    }
    l.settop(-2);
    (kind == TTABLE || kind == TNIL).then_some(ids)
}

/// The model table at `index`, each field as it was given.
unsafe fn read_model(l: L, index: c_int) -> Model {
    Model {
        step_height: given(l, index, c"stepHeight"),
        jump_height: given(l, index, c"jumpHeight"),
        death_drop_height: given(l, index, c"deathDropHeight"),
        crouches: field_truthy(l, index, c"crouches"),
        ladders: field_truthy(l, index, c"ladders"),
        jump_added: given(l, index, c"jumpAdded"),
        jump_scaled: given(l, index, c"jumpScaled"),
        attribute_rule: field_truthy(l, index, c"attributeRule"),
        rooms: field_truthy(l, index, c"rooms"),
        team: given(l, index, c"team"),
        winners: field_truthy(l, index, c"winners"),
        scatter: field_truthy(l, index, c"scatter"),
        ent_index: given(l, index, c"entIndex"),
        now: given(l, index, c"now"),
        lane_penalty: given(l, index, c"lanePenalty"),
        penalized: penalized(l, index),
    }
}

/// The walker the model table at 1 describes, or a Lua error naming `what` and the field.
unsafe fn walker_at(l: L, what: &str) -> PathWalker {
    if l.type_of(1) != TTABLE {
        raise_where(l, format!("{what}: a walker model is a table"));
    }
    PathWalker::from_model(&read_model(l, 1))
        .unwrap_or_else(|why| raise_where(l, format!("{what}: {why}")))
}

/// nextsoldier.engine.CreateSearchWalker(model)
///
/// Registers the walker a model describes with foundation's pricers, so that
/// `graph.meshsearch` prices each link of a route search natively. Foundation owns the walker
/// from then and releases it once. `nextsoldier.locomotion.path_walker.NewPricer` calls it.
///
/// @param model table The walker's model, as a path strategy's `WalkerModel` gives it, with the
/// same fields `CreatePathWalker` reads. A model that is no table, or a field given wrongly, is
/// refused with a Lua error naming the field.
/// @return userdata handle The walker's handle, which `graph.meshsearch` takes as its pricer.
unsafe extern "C-unwind" fn create_search_walker(l: L) -> c_int {
    let walker = walker_at(l, "CreateSearchWalker");
    let pricers =
        pricer::find(l).unwrap_or_else(|why| raise_where(l, format!("CreateSearchWalker: {why}")));
    pricer::push(l, pricers, walker);
    1
}

/// Puts `CreateSearchWalker` on the table at `table`, where foundation's pricers are found; or
/// why not.
///
/// # Safety
/// `l` is a live state, after `foundation::lua::open`; `table` an absolute index.
pub unsafe fn provide_search(l: L, table: c_int) -> Result<(), String> {
    pricer::find(l)?;
    l.pushvalue(table);
    set_function(l, c"CreateSearchWalker", create_search_walker);
    l.settop(-2);
    Ok(())
}

/// nextsoldier.engine.CreatePathWalker(model)
///
/// Registers the walker a model describes with NextBot2's path pricers, so that a path search
/// prices each link natively, calling no Lua for any link. NextBot2 owns the walker from then and
/// frees it once. `nextsoldier.locomotion.path_walker.New` calls it.
///
/// @param model table The walker's model, as a path strategy's `WalkerModel` gives it:
/// `stepHeight`, `jumpHeight` and `deathDropHeight` (required), exactly one of `jumpAdded` and
/// `jumpScaled`, and the optional `crouches`, `ladders`, `attributeRule`, `rooms` with `team` and
/// `winners`, `scatter` with `entIndex` and `now`, `lanePenalty` and `penalized`. A model that is
/// no table, or a field given wrongly, is refused with a Lua error naming the field.
/// @return userdata handle The walker's handle, which a path spec takes as its `pricer`.
unsafe extern "C-unwind" fn create_path_walker(l: L) -> c_int {
    let walker = walker_at(l, "CreatePathWalker");
    let pricers = path_pricer::find(l)
        .unwrap_or_else(|why| raise_where(l, format!("CreatePathWalker: {why}")));
    path_pricer::push(l, pricers, walker);
    1
}

/// Puts `CreatePathWalker` on the table at `table`, where NextBot2's path pricers are found;
/// or why not.
///
/// # Safety
/// `l` is a live state, after `foundation::lua::open`; `table` an absolute index.
pub unsafe fn provide(l: L, table: c_int) -> Result<(), String> {
    path_pricer::find(l)?;
    l.pushvalue(table);
    set_function(l, c"CreatePathWalker", create_path_walker);
    l.settop(-2);
    Ok(())
}

/// This binary closing: every walker still registered released, while its code is loaded.
/// Nothing to do where NextBot2, or foundation, has closed already (it released its own then).
///
/// # Safety
/// `l` is the live state GMod closes the module with.
pub unsafe fn close(l: L) {
    if foundation::lua::open().is_err() {
        return;
    }
    if let Ok(pricers) = path_pricer::find(l) {
        path_pricer::release_all::<PathWalker>(pricers);
    }
    if let Ok(pricers) = pricer::find(l) {
        pricer::release_all::<PathWalker>(pricers);
    }
}
