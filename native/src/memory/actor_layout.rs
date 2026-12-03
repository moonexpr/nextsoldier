//! An actor's components as the engine has them: what `actor.body`, `actor.vision` and
//! `actor.intention` reach (`actor_bind`). Each slot they call was read from the code of
//! GMod's win64 server.dll (`dt source/vtable-dis`), not from the SDK's headers,
//! whose overloads MSVC reorders; `read` checks the running binary still has them, and a
//! binary that does not is refused at bind with the reason. A reader of MSVC's code: its slots
//! are win64's (`abi::msvc`), whatever the host.

use crate::memory::abi::msvc::{
    BODY_HEAD_STEADY, BODY_SLOTS, KNOWN_ENTITY, KNOWN_POSITION, KNOWN_SLOTS, LUA_VISION_SLOTS,
    VISION_ABLE_TO_SEE, VISION_ABLE_TO_SEE_POINT, VISION_CLOSEST_KNOWN, VISION_IN_FOV,
    VISION_IN_FOV_POINT, VISION_LOOKING_AT, VISION_LOOKING_AT_POINT, VISION_MAX_RANGE,
    VISION_SET_MAX_RANGE, VISION_SLOTS,
};
use crate::memory::abi::Abi;
use crate::memory::image::Image;
use crate::memory::layout::{
    BODY_CLASS, DISREGARD_FOV, HANDLE_INDEX_BITS, KNOWN_CLASS, KNOWN_LAST_POSITION, LUA_BODY_CLASS,
    LUA_VISION_CLASS, USE_FOV, VISION_CLASS, VISION_RANGE,
};
use crate::memory::rtti::{Class, Msvc, Rtti};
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
/// `and ecx, 0x3fff`, `shr edx, 14`: GetEntity's decoding of the handle.
const HANDLE_MASK: [u8; 6] = [0x81, 0xE1, 0xFF, 0x3F, 0x00, 0x00];
const HANDLE_SERIAL: [u8; 3] = [0xC1, 0xEA, HANDLE_INDEX_BITS as u8];
/// `lea rax, [rcx + 0xc]; ret`: the last known position, a field.
const RETURNS_POSITION: [u8; 5] = x86::returns_address_of(Abi::Msvc, KNOWN_LAST_POSITION);
/// `movss xmm0, [rcx + 0x260]; ret` and `movss [rcx + 0x260], xmm1; ret`.
const GETS_RANGE: [u8; 9] = x86::returns_float_at(Abi::Msvc, VISION_RANGE);
const SETS_RANGE: [u8; 9] = x86::stores_float_at(Abi::Msvc, VISION_RANGE, x86::XMM1);
/// `mov al, 1; ret`: IBody's head is always steady, as it never turns.
const ALWAYS_YES: [u8; 3] = [0xB0, 0x01, 0xC3];
const CODE_BYTES: usize = 400;

fn contains(code: &[u8], wanted: &[u8]) -> bool {
    code.windows(wanted.len()).any(|w| w == wanted)
}

/// The slots of a class's first vtable, as RVAs, held to their count.
fn slots_of(image: &Image, class: Class, count: usize) -> Result<Vec<usize>, String> {
    let name = Msvc.name(class);
    let tables = Msvc
        .vtables(image, class)
        .map_err(|_| format!("{name} is not in server.dll"))?;
    let slots = image.slots(tables[0].rva);
    if slots.len() != count {
        return Err(format!("{name} has {} slots, not {count}", slots.len()));
    }
    Ok(slots)
}

fn code(image: &Image, slots: &[usize], slot: usize) -> Vec<u8> {
    image
        .code(slots[slot], CODE_BYTES)
        .map(<[u8]>::to_vec)
        .unwrap_or_default()
}

/// What slot `slot` of `class` must do, or the refusal naming it.
fn holds(class: Class, slot: usize, ok: bool, what: &str) -> Result<(), String> {
    if ok {
        Ok(())
    } else {
        Err(format!("{} slot {slot} no longer {what}", Msvc.name(class)))
    }
}

pub fn read(image: &Image) -> Result<Components, String> {
    let vision = slots_of(image, VISION_CLASS, VISION_SLOTS)?;
    let lua_vision = slots_of(image, LUA_VISION_CLASS, LUA_VISION_SLOTS)?;
    let body = slots_of(image, BODY_CLASS, BODY_SLOTS)?;
    slots_of(image, LUA_BODY_CLASS, BODY_SLOTS)?;
    let known = slots_of(image, KNOWN_CLASS, KNOWN_SLOTS)?;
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
    let entity = code(image, &known, KNOWN_ENTITY);
    holds(
        KNOWN_CLASS,
        KNOWN_ENTITY,
        contains(&entity, &HANDLE_MASK) && contains(&entity, &HANDLE_SERIAL),
        "decodes a 14-bit index",
    )?;
    holds(
        KNOWN_CLASS,
        KNOWN_POSITION,
        image.code(known[KNOWN_POSITION], RETURNS_POSITION.len()) == Some(&RETURNS_POSITION[..]),
        "returns its position",
    )?;
    let range = |slot, wanted: &[u8]| image.code(lua_vision[slot], wanted.len()) == Some(wanted);
    holds(
        LUA_VISION_CLASS,
        VISION_MAX_RANGE,
        range(VISION_MAX_RANGE, &GETS_RANGE),
        "reads its range",
    )?;
    holds(
        LUA_VISION_CLASS,
        VISION_SET_MAX_RANGE,
        range(VISION_SET_MAX_RANGE, &SETS_RANGE),
        "sets its range",
    )?;
    holds(
        BODY_CLASS,
        BODY_HEAD_STEADY,
        image.code(body[BODY_HEAD_STEADY], ALWAYS_YES.len()) == Some(&ALWAYS_YES[..]),
        "is a stub: the head is ours",
    )?;
    let lua_vision = Msvc
        .vtables(image, LUA_VISION_CLASS)
        .map_err(|e| format!("{e:?}"))?[0]
        .rva;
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
    use crate::memory::abi::msvc::VISION_CLOSEST_KNOWN_FILTER;
    use foundation::lua::{TBOOLEAN, TNIL, TSTRING};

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
    fn test_read_refuses_an_image_without_the_classes_by_name() {
        let image = Image::new(0x1_8000_0000, vec![]);
        let why = read(&image).unwrap_err();
        assert!(why.contains("IVision"), "{why}");
    }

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
        let image = crate::memory::pe::parse(&bytes, None).unwrap();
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
