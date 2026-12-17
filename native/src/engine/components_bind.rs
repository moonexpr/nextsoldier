//! `NextBot2Components001` over the binding (`nextbot2_api`'s `engine::components`): the table a
//! binary finds in the registry on a server NextBot2 binds (`publish`, as the engine binds), its
//! `install`, which makes a component another binary wrote in Rust the actor of a bot player's
//! locomotion, body or vision through the same slots `engine.Actor` takes for a Lua table
//! (`actors_bind::adopt_player_owned`), and its `release_components`, which lets every component
//! of one binary go as it closes. What `install` is handed is checked first
//! (`components::accept`): an unknown kind or a null table is refused naming it, before any
//! player is read.

use crate::engine::components::{accept, Accepted};
use crate::engine::{binding_open, entity_at};
use crate::nb_player::actors_bind::{
    adopt_player_owned, player_component, push_names, release_owned,
};
use foundation::lua::{api, push_str, L};
use nextbot2_api::engine::components::{
    Component, Components, Release, INSTALLED, KEY, REFUSED, VERSION,
};
use nextbot2_api::engine::interface::REGISTRY;
use std::ffi::{c_char, c_int};

static INTERFACE: Components = Components {
    version: VERSION,
    size: std::mem::size_of::<Components>() as u32,
    install,
    release_components,
};

/// `Components::install`.
unsafe extern "C-unwind" fn install(
    l: L,
    player: c_int,
    kind: *const c_char,
    component: *const Component,
) -> c_int {
    let api = api();
    let player = if player < 0 && player > REGISTRY {
        (api.gettop)(l) + player + 1
    } else {
        player
    };
    let Accepted { kind, actor, owner } = match accept(kind, component) {
        Ok(accepted) => accepted,
        Err(refusal) => {
            push_str(l, &refusal.reason);
            return refusal.code;
        }
    };
    let Some(b) = binding_open() else {
        push_str(
            l,
            "NextBot2's engine is not bound: no component can be installed",
        );
        return REFUSED;
    };
    let (entity, entindex) = entity_at(l, player);
    if entity == 0 || *(entity as *const usize) != b.player_vtable {
        push_str(
            l,
            &format!("entity {entindex} is not a bot player (NextBotPlayer)"),
        );
        return REFUSED;
    }
    let component = player_component(entity, kind);
    match adopt_player_owned(b, entity, kind, component, actor, Some(owner)) {
        Ok(names) => {
            push_names(l, &names);
            INSTALLED
        }
        Err(why) => {
            push_str(l, &why);
            REFUSED
        }
    }
}

/// `Components::release_components`.
unsafe extern "C-unwind" fn release_components(release: Release) {
    if let Some(b) = binding_open() {
        release_owned(b, release as usize);
    }
}

/// Puts the registration in the registry under `KEY`, for the binaries that install
/// components: once the engine has bound.
///
/// # Safety
/// `l` is a live state, after `lua::open`.
pub(crate) unsafe fn publish(l: L) {
    // a userdata holding the pointer: foundation's Lua API has no lua_pushlightuserdata
    let block = (api().newuserdata)(l, std::mem::size_of::<*const Components>())
        .cast::<*const Components>();
    block.write(&INTERFACE);
    (api().setfield)(l, REGISTRY, KEY.as_ptr());
}

/// NextBot2 closing: the registration taken out of the registry. The components still
/// installed are released as the binding lets its actors go (`actors_bind::close`).
///
/// # Safety
/// `l` is the live state GMod closes the module with, after `lua::open`.
pub(crate) unsafe fn close(l: L) {
    (api().pushnil)(l);
    (api().setfield)(l, REGISTRY, KEY.as_ptr());
}
