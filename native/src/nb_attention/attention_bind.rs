//! nextbot2.body.attention, native: the bridge between Lua and `attention.rs`.
//! Every argument is parsed here, once; the model takes only what is valid.
//!
//! Each function's contract is its own doc comment; the Lua twin
//! (lua/nextbot2/body/attention.lua) keeps the same one.

use super::attention::{Attention, Lifetime, Point, Significance};
use foundation::lua::{
    api, push_str, raise_where, string_at, CFunction, GLOBALSINDEX, L, TFUNCTION, TNIL, TNUMBER,
    TSTRING, TTABLE,
};
use foundation::module;
use foundation::userdata::{self, Native};
use std::ffi::{c_int, CStr};

pub struct AttentionData {
    model: Attention,
}

impl Native for AttentionData {
    const NAME: &'static CStr = c"nextbot2.body.attention";
    const METHODS: &'static [(&'static CStr, CFunction)] = &[
        (c"Track", track),
        (c"Forget", forget),
        (c"Focus", focus),
        (c"AttendTo", attend_to),
        (c"Disregard", disregard),
        (c"IsAwareOf", is_aware_of),
        (c"AwareFor", aware_for),
        (c"LookRequest", look_request),
    ];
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

/// The point at `index` and the two after it, each a number.
unsafe fn point_at(l: L, index: c_int) -> Point {
    [
        number(l, index, "x"),
        number(l, index + 1, "y"),
        number(l, index + 2, "z"),
    ]
}

/// nextbot2.body.attention.New()
///
/// Makes an attention with nothing asked of it.
///
/// @return nextbot2.body.attention.Attention attention
unsafe extern "C-unwind" fn new(l: L) -> c_int {
    userdata::push(
        l,
        AttentionData {
            model: Attention::new(),
        },
    );
    1
}

/// attention:Track(now, key, x, y, z, priority, seconds)
///
/// Asks the head to look at a point for a time. A key asked again takes its new point,
/// priority and lifetime, loses its reason, and keeps how long it has waited; one whose
/// lifetime was over starts anew.
///
/// @param now number The time, in seconds.
/// @param key number What is looked at, a whole number from 0 (an entity's index).
/// @param x number The point's x.
/// @param y number The point's y.
/// @param z number The point's z.
/// @param priority number How pressing it is, a whole number; the higher takes the head.
/// @param seconds number How long the request holds, more than 0.
/// @return nil
unsafe extern "C-unwind" fn track(l: L) -> c_int {
    let now = number(l, 2, "now");
    let key = key_at(l, 3);
    let point = point_at(l, 4);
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

/// attention:Forget(key)
///
/// Drops a key's request at once, tracked or attended to.
///
/// @param key number What was looked at.
/// @return nil
unsafe extern "C-unwind" fn forget(l: L) -> c_int {
    let key = key_at(l, 2);
    userdata::check::<AttentionData>(l, 1).model.forget(key);
    0
}

/// attention:Focus(now)
///
/// What the head looks at now. It keeps its focus while that lives and nothing more
/// pressing is asked; else it takes the most pressing request, the longest waiting first.
///
/// @param now number The time, in seconds.
/// @return number? key What it looks at, or nothing with no request live.
/// @return number? x The point's x.
/// @return number? y The point's y.
/// @return number? z The point's z.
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

/// attention:AttendTo(now, key, x, y, z, significance, reason)
///
/// Makes the head aware of a thing until it is disregarded. It is a request with no
/// lifetime, as pressing as its significance; attending to a key again moves its point and
/// keeps how long the head has been aware of it.
///
/// @param now number The time, in seconds.
/// @param key number What is attended to, a whole number from 0 (an entity's index).
/// @param x number The point's x.
/// @param y number The point's y.
/// @param z number The point's z.
/// @param significance number One of `SIGNIFICANCE`.
/// @param reason? string Why, which `LookRequest` hands on byte for byte.
/// @return nil
unsafe extern "C-unwind" fn attend_to(l: L) -> c_int {
    let now = number(l, 2, "now");
    let key = key_at(l, 3);
    let point = point_at(l, 4);
    let level = number(l, 7, "a significance");
    let Some(significance) = Significance::new(level) else {
        raise_where(
            l,
            format!("attention: a significance is one of SIGNIFICANCE, not {level}"),
        );
    };
    let reason = match (api().type_of)(l, 8) {
        TSTRING => string_at(l, 8),
        kind if kind <= TNIL => None,
        _ => raise_where(l, "attention: a reason is a string".into()),
    };
    userdata::check::<AttentionData>(l, 1)
        .model
        .attend_to(now, key, point, significance, reason);
    0
}

/// attention:Disregard(key)
///
/// Lets go of a thing the head attended to, at once.
///
/// @param key number What was attended to.
/// @return nil
unsafe extern "C-unwind" fn disregard(l: L) -> c_int {
    let key = key_at(l, 2);
    userdata::check::<AttentionData>(l, 1).model.disregard(key);
    0
}

/// attention:IsAwareOf(now, key)
///
/// Whether the head is aware of a thing: it was attended to and not disregarded, or it is
/// tracked and its lifetime is not over.
///
/// @param now number The time, in seconds.
/// @param key number What is asked about.
/// @return boolean aware
unsafe extern "C-unwind" fn is_aware_of(l: L) -> c_int {
    let now = number(l, 2, "now");
    let key = key_at(l, 3);
    let aware = userdata::check::<AttentionData>(l, 1)
        .model
        .is_aware_of(now, key);
    (api().pushboolean)(l, c_int::from(aware));
    1
}

/// attention:AwareFor(now, key)
///
/// How long the head has been aware of a thing.
///
/// @param now number The time, in seconds.
/// @param key number What is asked about.
/// @return number? seconds Since it was first attended to or tracked, with no lapse since; nil when unaware.
unsafe extern "C-unwind" fn aware_for(l: L) -> c_int {
    let now = number(l, 2, "now");
    let key = key_at(l, 3);
    let api = api();
    match userdata::check::<AttentionData>(l, 1)
        .model
        .aware_for(now, key)
    {
        Some(seconds) => (api.pushnumber)(l, seconds),
        None => (api.pushnil)(l),
    }
    1
}

/// attention:LookRequest(now)
///
/// The focus as the head's arbiter takes it. Attention ranks as `Focus` does and hands
/// over a point with one of look's own priorities; it turns nothing itself.
///
/// @param now number The time, in seconds.
/// @return number? x The point's x, or nothing with no request live.
/// @return number? y The point's y.
/// @return number? z The point's z.
/// @return string? priority Look's priority: `BORING`, `INTERESTING`, `IMPORTANT` or `CRITICAL`.
/// @return string? reason Why it was attended to, or nil for a tracked request.
unsafe extern "C-unwind" fn look_request(l: L) -> c_int {
    let now = number(l, 2, "now");
    let model = &mut userdata::check::<AttentionData>(l, 1).model;
    let Some(request) = model.look_request(now) else {
        return 0;
    };
    let api = api();
    for coordinate in request.point {
        (api.pushnumber)(l, coordinate);
    }
    push_str(l, request.priority.name());
    match request.reason {
        Some(reason) => l.pushlstring(reason.as_ptr().cast(), reason.len()),
        None => (api.pushnil)(l),
    }
    5
}

/// Pushes `SIGNIFICANCE`, made by foundation's `core.enum` as the Lua twin's is (numbered
/// from BORING at 0), so both twins publish one kind of value. Foundation loads before
/// this binary on a server and in the tests; opened without it, this raises saying so.
unsafe fn push_significance(l: L) {
    let api = api();
    let base = (api.gettop)(l);
    (api.getfield)(l, GLOBALSINDEX, c"core".as_ptr());
    if (api.type_of)(l, -1) == TTABLE {
        (api.getfield)(l, -1, c"enum".as_ptr());
    }
    if (api.type_of)(l, -1) == TTABLE {
        (api.getfield)(l, -1, c"New".as_ptr());
    }
    if (api.type_of)(l, -1) != TFUNCTION {
        raise_where(
            l,
            "nextbot2.body.attention needs foundation's core.enum, loaded before it".into(),
        );
    }
    push_str(l, "AttentionSignificance");
    (api.pushnumber)(l, f64::from(Significance::Boring.level()));
    (api.createtable)(l, Significance::ALL.len() as c_int, 0);
    for (place, significance) in Significance::ALL.into_iter().enumerate() {
        push_str(l, significance.name());
        (api.rawseti)(l, -2, place as c_int + 1);
    }
    (api.call)(l, 3, 1);
    (api.replace)(l, base + 1);
    (api.settop)(l, base + 1);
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

/// Publishes the module at `nextbot2.body.attention` (the tables made when
/// absent), before NextSoldier's Lua loads: its sh_init.lua then keeps it in
/// place of the Lua twin.
///
/// # Safety
/// `l` is a live state, after `lua::open`.
pub unsafe fn provide(l: L) {
    let api = api();
    (api.pushvalue)(l, GLOBALSINDEX);
    subtable(l, c"nextbot2");
    subtable(l, c"body");
    module::push(l, &[(c"New", new)], None);
    push_significance(l);
    (api.setfield)(l, -2, c"SIGNIFICANCE".as_ptr());
    (api.setfield)(l, -2, c"attention".as_ptr());
    (api.settop)(l, -4);
}
