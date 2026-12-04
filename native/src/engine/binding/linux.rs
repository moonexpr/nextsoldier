//! linux64's parts beside the core: its reach (`nb_body::reach_itanium`), which the core's entity
//! reads stand on; a CLuaNextBot's components and the engine's world (slice 4 of
//! `docs/nextbot2-linux-plan.md`: `engine.Components`, `NextBotVision`, `NextBotBody`, the sight's
//! roster, `TraceLine`, `InPVS`); and each part win64 binds (`win64`) that Linux does not yet,
//! published refused as `<Part>Refused`, saying which slice binds it, its functions left unset, so
//! Lua's `if engine.X then` falls back as it does where a GMod update broke a part.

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

/// The components' classes, held to their code (`actor_layout::read_itanium`): CLuaNextBotVision's
/// vtable, absolute; or why not, which refuses engine.Components (`componentsRefused`).
pub(super) fn components(image: &Image) -> Result<usize, String> {
    crate::memory::actor_layout::read_itanium(image).map(|c| image.base as usize + c.lua_vision)
}

/// Each part not bound on Linux yet: the key it is refused under, what it leaves unset, and the
/// slice of the plan that binds it.
pub(super) const REFUSED: [(&CStr, &str, u8); 3] = [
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

/// What Linux binds beside the core's `FUNCTIONS`: a CLuaNextBot's components in Rust and the
/// engine's world (`Components` is published apart, by `actor_bind::provide`).
const FUNCTIONS: &[(&CStr, CFunction)] = &[
    (c"NextBotVision", crate::engine::nextbot_bind::vision),
    (c"NextBotBody", crate::engine::nextbot_bind::body),
    (
        c"SetCullByPVS",
        crate::engine::nextbot_bind::set_cull_by_pvs,
    ),
    (c"SightKeep", crate::engine::nextbot_bind::sight_keep),
    (c"SightLeave", crate::engine::nextbot_bind::sight_leave),
    (c"InPVS", crate::engine::nextbot_bind::in_pvs),
];

/// How many fields `publish` sets: its functions, `Components`, the refusals, `TraceLine` or its
/// refusal, and the reach's.
pub(super) const PUBLISHED: usize = FUNCTIONS.len() + REFUSED.len() + 3;

/// The key `engine.TraceLine`'s refusal is published under.
const TRACE_LINE_REFUSED: &CStr = c"TraceLineRefused";

/// What `engine.TraceLine` is on Linux: bound where util.TraceLine's clip to the players was
/// found (`world::util_line`), else refused, the reason under its key; the world's sight and
/// PVS bind either way.
pub(super) enum TraceLinePart {
    /// Published as `TraceLine`.
    Bound(CFunction),
    /// Published as the key, holding the reason.
    Refused(&'static CStr, String),
}

/// `engine.TraceLine`'s part, from what `world::util_line` found.
pub(super) fn trace_line_part(
    util: &Result<crate::engine::world::UtilLine, String>,
) -> TraceLinePart {
    match util {
        Ok(_) => TraceLinePart::Bound(crate::engine::nextbot_bind::trace_line),
        Err(why) => TraceLinePart::Refused(TRACE_LINE_REFUSED, format!("engine.TraceLine: {why}")),
    }
}

/// The components and the world's functions on the engine table at the top of the stack, then
/// every part not bound yet refused; and the reach, where it did not read.
pub(super) unsafe fn publish(l: L) {
    crate::nb_player::actors_bind::open(l);
    for (name, function) in FUNCTIONS {
        set_function(l, name, *function);
    }
    crate::engine::actor_bind::provide(l);
    match trace_line_part(&crate::engine::binding().util_line) {
        TraceLinePart::Bound(function) => set_function(l, c"TraceLine", function),
        TraceLinePart::Refused(key, why) => {
            push_str(l, &why);
            (api().setfield)(l, -2, key.as_ptr());
        }
    }
    for (key, what, slice) in REFUSED {
        push_str(l, &refusal(what, slice));
        (api().setfield)(l, -2, key.as_ptr());
    }
    if let Err(why) = &crate::engine::binding().reach {
        push_str(l, why);
        (api().setfield)(l, -2, c"ReachRefused".as_ptr());
    }
}

/// Whether the parts hold anything an entity's removal must let go: a CLuaNextBot's components.
pub(super) fn holds_any(b: &Binding) -> bool {
    !(b.actors.borrow().is_empty() && b.npc_parts.borrow().is_empty())
}

/// What the parts hold of the entity at `entity`, let go as it is removed, while it is whole:
/// every vision forgets it, and its components are their own again before ~INextBot deletes them.
pub(super) unsafe fn entity_removed(b: &Binding, entity: usize) {
    crate::engine::nextbot_bind::entity_removed(b, entity);
    crate::nb_player::actors_bind::entity_removed(b, entity);
}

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

/// Every component its own again and every vision let go, while their code is loaded.
pub(super) unsafe fn unbind(b: &Binding) {
    crate::engine::nextbot_bind::close(b);
    crate::nb_player::actors_bind::close(b);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A server.so whose util.TraceLine is not found: `engine.TraceLine` alone refused, under
    /// `TraceLineRefused`, saying why (the world's sight and PVS do not read it).
    #[test]
    fn test_trace_line_part_refused_with_the_reason_when_the_clip_is_not_found() {
        let found = crate::engine::world::util_line(&Image::new(0, Vec::new()));
        let why = match &found {
            Ok(_) => panic!("an image without util.TraceLine has no clip"),
            Err(why) => why.clone(),
        };
        assert!(why.contains("TraceLine"), "{why}");
        match trace_line_part(&found) {
            TraceLinePart::Refused(key, reason) => {
                assert_eq!(key, c"TraceLineRefused");
                assert!(reason.contains(&why), "{reason}");
            }
            TraceLinePart::Bound(_) => panic!("bound without util.TraceLine's clip"),
        }
    }

    /// Where the clip was found, `engine.TraceLine` is bound.
    #[test]
    fn test_trace_line_part_bound_where_the_clip_is_found() -> Result<(), String> {
        let Some(file) = crate::memory::image::server_so() else {
            return Ok(());
        };
        let image = crate::memory::elf::parse_file(&file).map_err(|e| format!("{e:?}"))?;
        let found = crate::engine::world::util_line(&image);
        assert!(found.is_ok(), "{found:?}");
        assert!(matches!(trace_line_part(&found), TraceLinePart::Bound(_)));
        Ok(())
    }

    /// Each refusal names its part's functions and the slice that binds them.
    #[test]
    fn test_refused_names_each_part_and_its_slice() {
        let keys: Vec<&str> = REFUSED
            .iter()
            .map(|(key, _, _)| key.to_str().unwrap_or_default())
            .collect();
        assert_eq!(
            keys,
            ["ActorRefused", "PlayerRefused", "ComputePathRefused"]
        );
        let why = refusal("bot players (player.CreateNextBot2)", 5);
        assert!(
            why.contains("CreateNextBot2") && why.contains("slice 5"),
            "{why}"
        );
        assert!(why.contains("nextbot2-linux-plan.md"), "{why}");
    }
}
