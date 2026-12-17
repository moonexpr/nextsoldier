//! An actor's components as the engine has them: what `actor.body`, `actor.vision` and
//! `actor.intention` reach (`actor_bind`). Each slot they call was read from the code of
//! GMod's win64 server.dll (`dt source/vtable-dis`), not from the SDK's headers,
//! whose overloads MSVC reorders, and again from its linux64 server.so, where GCC keeps them
//! as declared; `read` checks the running binary still has them, in either compiler's code,
//! and a binary that does not is refused at bind with the reason.

use crate::memory::image::Image;
use crate::memory::layout::*;
use crate::memory::x86;
use crate::nb_body::reach::calls_slot;

/// What the binding keeps of the components' classes.
#[derive(Debug, PartialEq)]
pub struct Components {
    /// CLuaNextBotVision's vtable, as an RVA: only a vision with it has a range to set.
    pub lua_vision: usize,
}

/// `cmp r14d, -2`: slot 51 is the overload taking a team.
const COMPARES_TEAM_ANY: [u8; 4] = [0x41, 0x83, 0xFE, 0xFE];
/// GetEntity's decoding of the handle: `and r32, 0x3fff` and `shr r32, 14`, whichever
/// registers the compiler took (MSVC ecx and edx, GCC edx and eax).
fn decodes_handle(code: &[u8]) -> bool {
    let mask = code.windows(6).any(|w| {
        w[0] == 0x81 && (0xE0..=0xE7).contains(&w[1]) && w[2..] == [0xFF, 0x3F, 0x00, 0x00]
    });
    let serial = code
        .windows(3)
        .any(|w| w[0] == 0xC1 && (0xE8..=0xEF).contains(&w[1]) && w[2] == HANDLE_INDEX_BITS as u8);
    mask && serial
}

/// How much of a function the checks read. MSVC's are short and one after another, read as
/// they always were; GCC's run longer (IsAbleToSee reaches IsInFieldOfView 617 bytes in, past
/// its profiler scope), so there a function is read up to the class's next one.
#[cfg(not(engine = "linux64"))]
const CODE_BYTES: usize = 400;
#[cfg(engine = "linux64")]
const CODE_BYTES: usize = 1024;

/// The bytes to read of the function at `slots[slot]`: `limit`, or on linux64 fewer, up to
/// the nearest function of the class's that starts after it.
fn window(slots: &[usize], slot: usize, limit: usize) -> usize {
    let start = slots[slot];
    let next = slots.iter().filter(|&&other| other > start).min();
    match next {
        Some(next) if cfg!(engine = "linux64") => limit.min(next - start),
        _ => limit,
    }
}

fn contains(code: &[u8], wanted: &[u8]) -> bool {
    code.windows(wanted.len()).any(|w| w == wanted)
}

/// The slots of a class's first vtable, as RVAs, held to their count.
fn slots_of(image: &Image, name: &str, count: usize) -> Result<Vec<usize>, String> {
    let tables = image
        .vtables(name)
        .map_err(|_| format!("{name} is not in server.dll"))?;
    let slots = image.slots(tables[0].0);
    if slots.len() != count {
        return Err(format!("{name} has {} slots, not {count}", slots.len()));
    }
    Ok(slots)
}

fn code(image: &Image, slots: &[usize], slot: usize) -> Vec<u8> {
    image
        .code(slots[slot], window(slots, slot, CODE_BYTES))
        .map(<[u8]>::to_vec)
        .unwrap_or_default()
}

/// What slot `slot` of `class` must do, or the refusal naming it.
fn holds(class: &str, slot: usize, ok: bool, what: &str) -> Result<(), String> {
    if ok {
        Ok(())
    } else {
        Err(format!("{class} slot {slot} no longer {what}"))
    }
}

/// CKnownEntity's layout as its GetEntity (slot KNOWN_ENTITY, whose code is `entity`) reads it:
/// its handle, a dword at KNOWN_HANDLE, decoded to a 14-bit index and the serial above it. With
/// GetLastKnownPosition's `lea` of KNOWN_LAST_POSITION, held in `read`, this is what the binding
/// reads of a known entity without calling the engine: the handle, then the position after it.
fn known_entity(entity: &[u8]) -> Result<(), String> {
    holds(
        KNOWN_CLASS,
        KNOWN_ENTITY,
        x86::loads_dword(entity, KNOWN_HANDLE),
        "reads its handle at KNOWN_HANDLE",
    )?;
    holds(
        KNOWN_CLASS,
        KNOWN_ENTITY,
        decodes_handle(entity),
        "decodes a 14-bit index",
    )
}

pub fn read(image: &Image) -> Result<Components, String> {
    let vision = slots_of(image, VISION_CLASS, VISION_SLOTS)?;
    let lua_vision = slots_of(image, LUA_VISION_CLASS, LUA_VISION_SLOTS)?;
    let body = slots_of(image, BODY_CLASS, BODY_SLOTS)?;
    slots_of(image, LUA_BODY_CLASS, BODY_SLOTS)?;
    let known = slots_of(image, KNOWN_CLASS, KNOWN_SLOTS)?;
    let only = |function: usize, instruction: &[u8]| image.is_only(function, &[instruction]);
    let v = |slot| code(image, &vision, slot);
    let pairs = [
        (VISION_ABLE_TO_SEE, VISION_IN_FOV, "sees an entity"),
        (
            VISION_ABLE_TO_SEE_POINT,
            VISION_IN_FOV_POINT,
            "sees a point",
        ),
        (VISION_IN_FOV, VISION_IN_FOV_POINT, "has an entity in view"),
        (
            VISION_LOOKING_AT,
            VISION_LOOKING_AT_POINT,
            "looks at an entity",
        ),
    ];
    for (slot, calls, what) in pairs {
        holds(VISION_CLASS, slot, calls_slot(&v(slot), calls), what)?;
    }
    holds(
        VISION_CLASS,
        VISION_CLOSEST_KNOWN,
        contains(&v(VISION_CLOSEST_KNOWN), &COMPARES_TEAM_ANY),
        "takes a team",
    )?;
    known_entity(&code(image, &known, KNOWN_ENTITY))?;
    holds(
        KNOWN_CLASS,
        KNOWN_POSITION,
        // `lea rax, [this + 0xc]; ret`: the last known position, a field
        only(known[KNOWN_POSITION], &x86::address_of(KNOWN_LAST_POSITION)),
        "returns its position",
    )?;
    // `movss xmm0, [this + 0x260]; ret` and `movss [this + 0x260], range; ret`
    let range = |slot: usize, wanted: &[u8]| only(lua_vision[slot], wanted);
    holds(
        LUA_VISION_CLASS,
        VISION_MAX_RANGE,
        range(VISION_MAX_RANGE, &x86::load_float(VISION_RANGE)),
        "reads its range",
    )?;
    holds(
        LUA_VISION_CLASS,
        VISION_SET_MAX_RANGE,
        range(
            VISION_SET_MAX_RANGE,
            &x86::store_float(VISION_RANGE, x86::FIRST_FLOAT),
        ),
        "sets its range",
    )?;
    holds(
        BODY_CLASS,
        BODY_HEAD_STEADY,
        // answering true and nothing else: IBody's head is always steady, as it never turns
        only(body[BODY_HEAD_STEADY], x86::TRUE),
        "is a stub: the head is ours",
    )?;
    let lua_vision = image
        .vtables(LUA_VISION_CLASS)
        .map_err(|e| format!("{e:?}"))?[0]
        .0;
    Ok(Components { lua_vision })
}

/// The entity index a CKnownEntity's handle holds, or None for an empty handle. Whether the
/// entity is still the one known, its serial says: the engine's GetEntity checks it.
pub fn handle_index(handle: u32) -> Option<usize> {
    (handle != u32::MAX).then_some((handle & ((1 << HANDLE_INDEX_BITS) - 1)) as usize)
}

/// IVision's FieldOfViewCheckType from Lua's `checkFOV`, true unless false.
pub fn field_of_view(check: bool) -> i32 {
    if check {
        USE_FOV
    } else {
        DISREGARD_FOV
    }
}

/// Whether `engine.Components` makes the actor's IVision, from its second argument's Lua type
/// (`None` where it was not given) and truthiness: none or nil, it does, as it did before it
/// took one; a boolean, as it says (false for a bot cut blind, whose IVision the engine would
/// otherwise update for nothing); anything else is refused, since a string's truth says nothing.
pub fn sees_from(kind: Option<std::ffi::c_int>, truthy: bool) -> Result<bool, String> {
    match kind {
        None | Some(foundation::lua::TNIL) => Ok(true),
        Some(foundation::lua::TBOOLEAN) => Ok(truthy),
        Some(other) => Err(format!(
            "sees is a Lua value of type {other}, not a boolean"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use foundation::lua::{TBOOLEAN, TNIL, TSTRING};

    #[test]
    fn test_decodes_handle_whichever_registers_hold_it() {
        // MSVC: and ecx, 0x3fff; shr edx, 14
        let msvc = [0x81, 0xE1, 0xFF, 0x3F, 0x00, 0x00, 0xC1, 0xEA, 0x0E];
        // GCC: shr eax, 14; and edx, 0x3fff
        let gcc = [0xC1, 0xE8, 0x0E, 0x81, 0xE2, 0xFF, 0x3F, 0x00, 0x00];
        assert!(decodes_handle(&msvc) && decodes_handle(&gcc));
        let mut wider = gcc;
        wider[2] = 0x0F;
        assert!(!decodes_handle(&wider), "a 15-bit index");
        assert!(!decodes_handle(&gcc[..3]), "no mask");
    }

    /// CKnownEntity::GetEntity as each compiler wrote it in GMod's server: its handle read at
    /// +8, its 14-bit index and its serial decoded.
    #[cfg(not(engine = "linux64"))]
    const GET_ENTITY: &[u8] = &[
        0x8B, 0x51, 0x08, 0x83, 0xFA, 0xFF, 0x74, 0x22, 0x48, 0x8B, 0x05, 0x11, 0x8D, 0xBE, 0x00,
        0x8B, 0xCA, 0x81, 0xE1, 0xFF, 0x3F, 0x00, 0x00, 0xC1, 0xEA, 0x0E, 0x48, 0xC1, 0xE1, 0x05,
        0x39, 0x54, 0x01, 0x10, 0x75, 0x06, 0x48, 0x8B, 0x44, 0x01, 0x08, 0xC3,
    ];
    #[cfg(engine = "linux64")]
    const GET_ENTITY: &[u8] = &[
        0x48, 0x8B, 0x05, 0x31, 0x64, 0xDE, 0x00, 0x55, 0x48, 0x89, 0xE5, 0x48, 0x8B, 0x08, 0x8B,
        0x47, 0x08, 0x83, 0xF8, 0xFF, 0x74, 0x2A, 0x89, 0xC2, 0xC1, 0xE8, 0x0E, 0x81, 0xE2, 0xFF,
        0x3F, 0x00, 0x00, 0x48, 0xC1, 0xE2, 0x05, 0x48, 0x01, 0xCA, 0x89, 0xC1, 0x31, 0xC0, 0x39,
        0x4A, 0x10, 0x75, 0x04, 0x48, 0x8B, 0x42, 0x08, 0x5D, 0xC3,
    ];

    #[test]
    fn test_known_entity_holds_getentitys_handle_and_its_decoding() {
        assert_eq!(known_entity(GET_ENTITY), Ok(()));
    }

    #[test]
    fn test_known_entity_refuses_a_handle_moved() {
        let mut moved = GET_ENTITY.to_vec();
        let at = moved
            .windows(2)
            .position(|w| w == [0x8B, if cfg!(engine = "linux64") { 0x47 } else { 0x51 }])
            .unwrap();
        moved[at + 2] = 0x10;
        let why = known_entity(&moved).unwrap_err();
        assert!(why.contains("handle"), "{why}");
    }

    #[test]
    fn test_known_entity_refuses_another_decoding() {
        let mut wider = GET_ENTITY.to_vec();
        let at = wider
            .windows(3)
            .position(|w| w[0] == 0xC1 && w[2] == 0x0E)
            .unwrap();
        wider[at + 2] = 0x0F;
        let why = known_entity(&wider).unwrap_err();
        assert!(why.contains("14-bit"), "{why}");
    }

    #[test]
    fn test_window_stops_at_the_classes_next_function_on_linux64_alone() {
        let slots = [0x3000, 0x1000, 0x1100, 0x1000];
        let bounded = cfg!(engine = "linux64");
        assert_eq!(window(&slots, 1, 400), if bounded { 0x100 } else { 400 });
        assert_eq!(
            window(&slots, 2, 400),
            400,
            "the next is farther than the limit"
        );
        assert_eq!(window(&slots, 0, 400), 400, "the class's last");
    }

    #[test]
    fn test_sees_from_absent_sees() {
        assert_eq!(sees_from(None, false), Ok(true));
    }

    #[test]
    fn test_sees_from_nil_sees() {
        assert_eq!(sees_from(Some(TNIL), false), Ok(true));
    }

    #[test]
    fn test_sees_from_boolean_is_itself() {
        assert_eq!(sees_from(Some(TBOOLEAN), true), Ok(true));
        assert_eq!(sees_from(Some(TBOOLEAN), false), Ok(false));
    }

    #[test]
    fn test_sees_from_other_refused() {
        // a truthy string is no answer: "false" would read as true
        assert!(sees_from(Some(TSTRING), true).is_err());
    }

    #[test]
    fn test_handle_index_takes_the_low_14_bits() {
        assert_eq!(handle_index(0x0000_0005), Some(5));
        assert_eq!(handle_index((7 << 14) | 0x3FFF), Some(0x3FFF));
    }

    #[test]
    fn test_handle_index_none_for_an_empty_handle() {
        assert_eq!(handle_index(u32::MAX), None);
    }

    #[test]
    fn test_field_of_view_checks_unless_told_not_to() {
        assert_eq!(field_of_view(true), USE_FOV);
        assert_eq!(field_of_view(false), DISREGARD_FOV);
    }

    #[test]
    fn test_read_the_servers_binary_has_the_components_as_read() {
        let Some(binary) = crate::memory::image::ServerBinary::find() else {
            return;
        };
        let image = binary.image();
        let components = read(&image).unwrap();
        let tables = image.vtables(LUA_VISION_CLASS).unwrap();
        assert_eq!(components.lua_vision, tables[0].0);
    }

    #[test]
    fn test_read_refuses_an_image_without_the_classes_by_name() {
        let image = Image::new(0x1_8000_0000, crate::memory::image::Abi::Msvc, vec![]);
        let why = read(&image).unwrap_err();
        assert!(why.contains("IVision"), "{why}");
    }

    /// win64's addresses, of its server.dll.
    #[cfg(not(engine = "linux64"))]
    #[test]
    fn test_read_the_servers_binary_has_the_components() {
        let Ok(home) = std::env::var("HOME") else {
            return;
        };
        let path = format!(
            "{home}/Library/Application Support/CrossOver/Bottles/GModServer/drive_c/Steam/steamapps/common/GarrysModServer/garrysmod/bin/win64/server.dll"
        );
        let Ok(bytes) = std::fs::read(path) else {
            return;
        };
        let image = Image::parse(&bytes, None).unwrap();
        assert_eq!(
            read(&image),
            Ok(Components {
                lua_vision: 0x8C_B5B0
            }),
            "the build these were read from"
        );
        // the SDK header's order, which MSVC reversed, is what the checks tell apart
        let vision = slots_of(&image, VISION_CLASS, VISION_SLOTS).unwrap();
        let v = |slot| code(&image, &vision, slot);
        assert!(!calls_slot(&v(VISION_ABLE_TO_SEE_POINT), VISION_IN_FOV));
        assert!(!calls_slot(&v(VISION_LOOKING_AT_POINT), VISION_LOOKING_AT));
        assert!(!contains(
            &v(VISION_CLOSEST_KNOWN_FILTER),
            &COMPARES_TEAM_ANY
        ));
    }
}
