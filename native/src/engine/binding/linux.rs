//! linux64's parts beside the core: its reach (`nb_body::reach_itanium`), which the core's entity
//! reads, a soldier's head and its drive stand on; the components' classes (slice 4 of
//! `docs/nextbot2-linux-plan.md`); `engine.TraceLine`, bound where util.TraceLine's clip to the
//! players is found; the path cost's direct reads of the areas and the path compute's parts
//! (slice 6). A part that does not read is published refused as `<Part>Refused`, saying why, its
//! functions left unset, so Lua's `if engine.X then` falls back as it does where a GMod update
//! broke a part.

use super::*;
use crate::memory::image::Image;

/// The running server's image: server.so's `PT_LOAD` segments as the loader mapped them.
pub(super) unsafe fn server_image() -> Result<Image<'static>, String> {
    let module = crate::sys::linux::loaded(c"server.so").map_err(|e| e.to_string())?;
    Ok(crate::memory::elf::from_segments(module.base, module.parts))
}

/// linux64's reach, its addresses absolute in the running server: the entity's fields from the
/// datamaps, held to the Lua methods' calls, and the setter of a player's eyes SetEyeAngles
/// reaches (`reach_itanium`); or why not (`ReachRefused`).
pub(super) fn read(image: &Image) -> Result<crate::nb_body::reach::Reach<usize>, String> {
    let base = image.base as usize;
    crate::nb_body::reach_itanium::read(image).map(|reach| crate::nb_body::reach::Reach {
        set_eye_angles: base + reach.set_eye_angles,
        ..reach.moved(base)
    })
}

/// The components' classes, held to their code (`actor_layout::read_itanium`): CLuaNextBotVision's
/// vtable, absolute; or why not, which refuses engine.Components (`componentsRefused`).
pub(super) fn components(image: &Image) -> Result<usize, String> {
    crate::memory::actor_layout::read_itanium(image).map(|c| image.base as usize + c.lua_vision)
}

/// The path cost's direct reads of the engine's areas, held to GMod's NavArea Lua methods
/// (`area_layout::read_itanium`); or why not (`path_cost.DirectRefused`).
pub(super) fn areas(image: &Image) -> Result<crate::memory::area_layout::AreaLayout, String> {
    crate::memory::area_layout::read_itanium(image)
}

/// GMod's Path:Compute and the parts of the SDK's Path::Compute GCC inlined into it
/// (`path_compute_itanium::read`); or why not (`ComputePathRefused`).
pub(super) fn compute(
    image: &Image,
) -> Result<crate::nb_locomotion::path_compute_itanium::ComputeItanium, String> {
    crate::nb_locomotion::path_compute_itanium::read(image)
}

/// Sets the path cost's direct reads (`areas`) and the path compute's parts (`compute`),
/// absolute in the running server.
pub(super) unsafe fn read_paths(image: &Image) {
    let base = image.base as usize;
    crate::nb_locomotion::path_cost_bind::set_direct(base, areas(image));
    crate::nb_locomotion::path_compute_bind::set_layout(base, compute(image));
}

/// How many fields `publish` sets: `TraceLine` or its refusal, the reach's refusal, and
/// `ComputePath` or its refusal.
pub(super) const PUBLISHED: usize = 3;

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

/// `engine.TraceLine` or why not, on the engine table at the top of the stack; the reach's
/// refusal, where it did not read; and `ComputePath` or why not (`path_compute_bind::provide`).
pub(super) unsafe fn publish(l: L) {
    match trace_line_part(&crate::engine::binding().util_line) {
        TraceLinePart::Bound(function) => set_function(l, c"TraceLine", function),
        TraceLinePart::Refused(key, why) => {
            push_str(l, &why);
            (api().setfield)(l, -2, key.as_ptr());
        }
    }
    if let Err(why) = &crate::engine::binding().reach {
        push_str(l, why);
        (api().setfield)(l, -2, c"ReachRefused".as_ptr());
    }
    crate::nb_locomotion::path_compute_bind::provide(l);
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

    /// Path:Compute's parts are read from the server (`path_compute_itanium::read`), so
    /// ComputePath binds; a file without the methods' tables refuses them.
    #[test]
    fn test_compute_is_read_from_the_servers_lua_methods() -> Result<(), Box<dyn std::error::Error>>
    {
        let Some(file) = crate::memory::image::server_so() else {
            return Ok(());
        };
        let image = crate::memory::elf::parse_file_initialized(&file)?;
        assert_eq!(compute(&image)?.build_path, 0x10D_B1B0);
        let plain = crate::memory::elf::parse_file(&file)?;
        assert!(compute(&plain).is_err());
        Ok(())
    }

    /// The path cost's areas are read from the server, its getter and fields as the Lua methods
    /// have them (`area_layout::read_itanium`); a file without the methods' tables refuses them.
    #[test]
    fn test_areas_are_read_from_the_servers_lua_methods() -> Result<(), Box<dyn std::error::Error>>
    {
        let Some(file) = crate::memory::image::server_so() else {
            return Ok(());
        };
        let image = crate::memory::elf::parse_file_initialized(&file)?;
        assert_eq!(areas(&image)?.get_area, 0xC5_6110);
        let plain = crate::memory::elf::parse_file(&file)?;
        assert!(areas(&plain).is_err());
        Ok(())
    }
}
