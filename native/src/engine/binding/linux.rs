//! What linux64's binding does not bind yet, beside the core: each part win64 binds
//! (`win64`) published refused as `<Part>Refused`, saying which slice of
//! `docs/nextbot2-linux-plan.md` binds it, its functions left unset, so Lua's `if engine.X then`
//! falls back as it does where a GMod update broke a part. And linux64's reach
//! (`nb_body::reach_itanium`), which the core's entity reads stand on.

use super::*;
use crate::memory::image::Image;

/// The running server's image: server.so's `PT_LOAD` segments as the loader mapped them.
pub(super) unsafe fn server_image() -> Result<Image<'static>, String> {
    let module = crate::sys::linux::loaded(c"server.so").map_err(|e| e.to_string())?;
    Ok(crate::memory::elf::from_segments(module.base, module.parts))
}

/// The plan this binding is built to.
const PLAN: &str = "addons/nextsoldier/docs/nextbot2-linux-plan.md";

/// What only win64's reach reads, CBasePlayer::SetEyeAngles, linux64 does not yet (bot players,
/// slice 5).
pub(super) type ReachHead = ();

/// linux64's reach, its addresses absolute in the running server: the entity's fields from the
/// datamaps, held to the Lua methods' calls (`reach_itanium`); or why not (`ReachRefused`).
pub(super) fn read(image: &Image) -> Result<crate::nb_body::reach::Reach<ReachHead>, String> {
    crate::nb_body::reach_itanium::read(image).map(|reach| reach.moved(image.base as usize))
}

/// Each part not bound on Linux yet: the key it is refused under, what it leaves unset, and the
/// slice of the plan that binds it.
pub(super) const REFUSED: [(&CStr, &str, u8); 4] = [
    (
        c"componentsRefused",
        "the components (Components, NextBotVision, NextBotBody, SightKeep, SightLeave, \
         SetCullByPVS, TraceLine, InPVS)",
        4,
    ),
    (
        c"ActorRefused",
        "a bot player's actors (Actor, Unactor, Actors)",
        5,
    ),
    (
        c"PlayerRefused",
        "bot players (player.CreateNextBot2, Pace, Update, Look, LookWatch, LookClock, \
         LookLines, the Press and Release buttons, SetButtonScale)",
        5,
    ),
    (
        c"ComputePathRefused",
        "the engine's own path compute (ComputePath)",
        6,
    ),
];

/// Why a part is refused, as Lua reads it.
pub(super) fn refusal(what: &str, slice: u8) -> String {
    format!("{what}: not bound on Linux yet (slice {slice} of {PLAN})")
}

/// The path cost's direct reads of the engine's areas: slice 6, so refused
/// (`path_cost.DirectRefused`).
pub(super) unsafe fn refuse_direct() {
    crate::nb_locomotion::path_cost_bind::set_direct(
        0,
        Err(refusal("the engine's areas read directly", 6)),
    );
}

/// How many functions `publish` sets: none, only refusals (and the reach's, if refused).
pub(super) const PUBLISHED: usize = REFUSED.len() + 1;

/// Every part not bound yet, refused on the engine table at the top of the stack; and the reach,
/// where it did not read.
pub(super) unsafe fn publish(l: L) {
    for (key, what, slice) in REFUSED {
        push_str(l, &refusal(what, slice));
        (api().setfield)(l, -2, key.as_ptr());
    }
    if let Err(why) = &crate::engine::binding().reach {
        push_str(l, why);
        (api().setfield)(l, -2, c"ReachRefused".as_ptr());
    }
}

/// No part holds anything an entity's removal must let go.
pub(super) fn holds_any(_: &Binding) -> bool {
    false
}

/// Nothing to let go.
pub(super) unsafe fn entity_removed(_: &Binding, _: usize) {}

/// No NextSoldier is made on Linux yet (`PlayerRefused`).
pub(super) fn soldier_behavior(_: &Binding, _: usize) -> Option<*mut u64> {
    None
}

/// engine.InsertGroup on anything but a CLuaNextBot: a NextSoldier's group tree is a bot
/// player's (`PlayerRefused`), so refused, naming the slice that binds it.
pub(super) unsafe fn insert_soldier_group(l: L, _entity: usize, _me: c_int) -> c_int {
    let (_, entindex) = entity_at(l, 1);
    foundation::lua::raise_where(
        l,
        format!(
            "entity {entindex} is not a CLuaNextBot: {}",
            refusal("a NextSoldier's group tree", 5)
        ),
    )
}

/// No NextSoldier's group tree to end (`PlayerRefused`).
pub(super) unsafe fn end_soldier_group(_: &Binding, _: usize) {}

/// No NextSoldier's group pushes it (`PlayerRefused`).
pub(super) unsafe fn soldier_push(_: &Binding, _: usize) -> Option<[f32; 2]> {
    None
}

/// No NextSoldier's group tree (`PlayerRefused`).
pub(super) unsafe fn soldier_group(_: &Binding, _: usize) -> Option<*mut u64> {
    None
}

/// Nothing to put back.
pub(super) unsafe fn unbind(_: &Binding) {}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each refusal names its part's functions and the slice that binds them.
    #[test]
    fn test_refused_names_each_part_and_its_slice() {
        let keys: Vec<&str> = REFUSED
            .iter()
            .map(|(key, _, _)| key.to_str().unwrap_or_default())
            .collect();
        assert_eq!(
            keys,
            [
                "componentsRefused",
                "ActorRefused",
                "PlayerRefused",
                "ComputePathRefused"
            ]
        );
        let why = refusal("bot players (player.CreateNextBot2)", 5);
        assert!(
            why.contains("CreateNextBot2") && why.contains("slice 5"),
            "{why}"
        );
        assert!(why.contains("nextbot2-linux-plan.md"), "{why}");
    }
}
