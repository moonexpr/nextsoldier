//! `nextsoldier.engine.CreatePathWalker(model) -> handle`: a strategy's model read once
//! (`read_model`), made a `PathWalker` or refused by the field's name, and registered with
//! NextBot2's path pricers (`nextbot2_api`'s `path_pricer`), which hand back the handle a path
//! spec carries as `spec.pricer`. NextBot2 owns the walker from then, and frees it once; as this
//! binary closes it has NextBot2 release every walker still registered (`close`), while the
//! code that frees them is loaded.

use crate::nb_locomotion::path_walker::{Given, Model, PathWalker};
use foundation::lua::{field_truthy, raise_where, set_function, L, TNIL, TNUMBER, TTABLE};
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
    }
}

/// nextsoldier.engine.CreatePathWalker(model) -> the handle of the walker, registered.
unsafe extern "C-unwind" fn create_path_walker(l: L) -> c_int {
    if l.type_of(1) != TTABLE {
        raise_where(l, "CreatePathWalker: a walker model is a table".into());
    }
    let walker = PathWalker::from_model(&read_model(l, 1))
        .unwrap_or_else(|why| raise_where(l, format!("CreatePathWalker: {why}")));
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
/// Nothing to do where NextBot2 has closed already (it released them then).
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
}
