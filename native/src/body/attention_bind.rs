//! nextsoldier.body.attention, native: the bridge between Lua and `attention.rs`.
//! Every argument is parsed here, once; the model takes only what is valid.
//!
//!   nextsoldier.body.attention.New() -> attention
//!   attention:Track(now, key, x, y, z, priority, seconds)
//!   attention:Forget(key)
//!   attention:Focus(now) -> key, x, y, z, or nothing

use super::attention::{Attention, Lifetime};
use foundation::lua::{api, raise_where, CFunction, GLOBALSINDEX, L, TNUMBER, TTABLE};
use foundation::module;
use foundation::userdata::{self, Native};
use std::ffi::{c_int, CStr};

pub struct AttentionData {
    model: Attention,
}

impl Native for AttentionData {
    const NAME: &'static CStr = c"nextsoldier.body.attention";
    const METHODS: &'static [(&'static CStr, CFunction)] =
        &[(c"Track", track), (c"Forget", forget), (c"Focus", focus)];
}

/// The number at `index`, or the caller's error naming `what`.
unsafe fn number(l: L, index: c_int, what: &str) -> f64 {
    let api = api();
    if (api.type_of)(l, index) != TNUMBER {
        raise_where(l, format!("attention: {what} is a number"));
    }
    (api.tonumber)(l, index)
}

/// A key (what is looked at: an entity's index), a whole number from 0.
unsafe fn key_at(l: L, index: c_int) -> u32 {
    let key = number(l, index, "a key");
    if key.fract() != 0.0 || key < 0.0 || key > f64::from(u32::MAX) {
        raise_where(
            l,
            format!("attention: a key is a whole number from 0, not {key}"),
        );
    }
    key as u32
}

unsafe extern "C-unwind" fn new(l: L) -> c_int {
    userdata::push(
        l,
        AttentionData {
            model: Attention::new(),
        },
    );
    1
}

unsafe extern "C-unwind" fn track(l: L) -> c_int {
    let now = number(l, 2, "now");
    let key = key_at(l, 3);
    let point = [number(l, 4, "x"), number(l, 5, "y"), number(l, 6, "z")];
    let priority = number(l, 7, "a priority");
    if priority.fract() != 0.0 || priority < f64::from(i32::MIN) || priority > f64::from(i32::MAX) {
        raise_where(
            l,
            format!("attention: a priority is a whole number, not {priority}"),
        );
    }
    let seconds = number(l, 8, "a lifetime");
    let Some(lifetime) = Lifetime::new(seconds) else {
        raise_where(
            l,
            format!("attention: a lifetime is more than 0 seconds, not {seconds}"),
        );
    };
    userdata::check::<AttentionData>(l, 1)
        .model
        .track(now, key, point, priority as i32, lifetime);
    0
}

unsafe extern "C-unwind" fn forget(l: L) -> c_int {
    let key = key_at(l, 2);
    userdata::check::<AttentionData>(l, 1).model.forget(key);
    0
}

unsafe extern "C-unwind" fn focus(l: L) -> c_int {
    let now = number(l, 2, "now");
    let chosen = userdata::check::<AttentionData>(l, 1).model.focus(now);
    let Some((key, [x, y, z])) = chosen else {
        return 0;
    };
    let api = api();
    (api.pushnumber)(l, f64::from(key));
    (api.pushnumber)(l, x);
    (api.pushnumber)(l, y);
    (api.pushnumber)(l, z);
    4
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

/// Publishes the module at `nextsoldier.body.attention` (the tables made when
/// absent), before NextSoldier's Lua loads: its sh_init.lua then keeps it in
/// place of the Lua twin.
///
/// # Safety
/// `l` is a live state, after `lua::open`.
pub unsafe fn provide(l: L) {
    let api = api();
    (api.pushvalue)(l, GLOBALSINDEX);
    subtable(l, c"nextsoldier");
    subtable(l, c"body");
    module::push(l, &[(c"New", new)], None);
    (api.setfield)(l, -2, c"attention".as_ptr());
    (api.settop)(l, -4);
}
