//! `NextBot2Components001` over the binding (`nextbot2_api`'s `engine::components`): the table a
//! binary finds in the registry on a server NextBot2 binds (`publish`, as the engine binds), its
//! `install`, which makes a component another binary wrote in Rust the implementation of a bot
//! player's locomotion, body or vision through the same slots `engine.OverrideComponent` takes for
//! a Lua table (`override_bind::adopt_player`, its owner the component's destructor), and its
//! `release_components`, which lets every component of one binary go as it closes
//! (`override_bind::owned_by`). What `install` is handed is checked first (`components::accept`):
//! an unknown kind or a null table is refused naming it, before any player is read.
//!
//! With the `probe` feature, `engine.ProbeComponent`, `engine.ProbeComponentTally` and
//! `engine.ProbeComponentsRelease`: this binary as a consumer of its own registration, installing
//! a `ComponentProbe` through the table in the registry as another binary would, for a live run
//! to check the interface end to end.

use crate::engine::components::{accept, Accepted};
use crate::engine::push_names;
use crate::engine::{binding_open, entity_at};
use crate::nb_player::override_bind::{adopt_player, owned_by, player_component, unadopt};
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
    let Accepted {
        kind,
        implementation,
        owner,
    } = match accept(kind, component) {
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
    match adopt_player(b, entity, kind, component, implementation, Some(owner)) {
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
        for component in owned_by(b, release as usize) {
            unadopt(b, component);
        }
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
/// installed are released as the binding lets its implementations go (`override_bind::close`).
///
/// # Safety
/// `l` is the live state GMod closes the module with, after `lua::open`.
pub(crate) unsafe fn close(l: L) {
    (api().pushnil)(l);
    (api().setfield)(l, REGISTRY, KEY.as_ptr());
}

#[cfg(feature = "probe")]
pub(crate) use probe::{probe_component, probe_component_tally, probe_components_release};

#[cfg(feature = "probe")]
mod probe {
    use crate::debug::component_probe::{ComponentProbe, Tally};
    use crate::nb_player::component_slots::{Kind, KINDS};
    use foundation::lua::{api, push_str, raise_where, string_at, L};
    use nextbot2_api::engine::components::{self, INSTALLED};
    use std::ffi::{c_int, CString};
    use std::rc::Rc;

    thread_local! {
        /// What every probe installed on this server has heard.
        static TALLY: Rc<Tally> = Rc::default();
    }

    /// engine.ProbeComponent(ply, kind[, null])
    ///
    /// Installs a test component written in Rust as a bot player's component of a kind, through
    /// `NextBot2Components001`, found in the registry as another binary finds it. It answers only
    /// `Update`. It is present only in a binary built with its `probe` feature, never in a shipped
    /// build.
    ///
    /// @param ply Player A bot player.
    /// @param kind string "locomotion", "body" or "vision".
    /// @param null boolean True to install a null table in its place.
    /// @return table names The names it took. What `install` refused it with is raised as a Lua error.
    pub(crate) unsafe extern "C-unwind" fn probe_component(l: L) -> c_int {
        let table = match components::find(l) {
            Ok(table) => table,
            Err(why) => raise_where(l, why),
        };
        let name = string_at(l, 2).unwrap_or_default();
        let Ok(kind) = CString::new(name) else {
            raise_where(l, "a kind with a zero byte in it".into())
        };
        let null = (api().toboolean)(l, 3) != 0;
        let code = if null {
            (table.install)(l, 1, kind.as_ptr(), std::ptr::null())
        } else {
            // an unknown kind's probe is refused, and released, before it answers anything
            let counted = Kind::parse(name).unwrap_or(Kind::Locomotion);
            let probe = ComponentProbe::new(counted, TALLY.with(Rc::clone));
            components::install(l, table, 1, &kind, probe)
        };
        if code != INSTALLED {
            let why = String::from_utf8_lossy(string_at(l, -1).unwrap_or_default()).into_owned();
            raise_where(l, why)
        }
        1
    }

    /// engine.ProbeComponentTally()
    ///
    /// Counts what the test components of `engine.ProbeComponent` heard. It is present only in a binary
    /// built with its `probe` feature.
    ///
    /// @return table tally `{ locomotion, body, vision, released }`: each kind's `Update` calls the test components answered, and how many of them were released.
    pub(crate) unsafe extern "C-unwind" fn probe_component_tally(l: L) -> c_int {
        let api = api();
        let tally = TALLY.with(Rc::clone);
        (api.createtable)(l, 0, 4);
        for kind in KINDS {
            push_str(l, kind.name());
            (api.pushnumber)(l, tally.updates(kind) as f64);
            (api.rawset)(l, -3);
        }
        push_str(l, "released");
        (api.pushnumber)(l, tally.released() as f64);
        (api.rawset)(l, -3);
        1
    }

    /// engine.ProbeComponentsRelease()
    ///
    /// Lets every test component of `engine.ProbeComponent` go through `release_components`, as a binary
    /// does when it closes. It is present only in a binary built with its `probe` feature.
    ///
    /// @return nil
    pub(crate) unsafe extern "C-unwind" fn probe_components_release(l: L) -> c_int {
        match components::find(l) {
            Ok(table) => components::release_all::<ComponentProbe>(table),
            Err(why) => raise_where(l, why),
        }
        0
    }
}
