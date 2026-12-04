//! An actor's components as the engine has them: what `actor.body`, `actor.vision` and
//! `actor.intention` reach (`actor_bind`). Each slot they call was read from the code of
//! GMod's win64 server.dll (`dt source/vtable-dis`), not from the SDK's headers,
//! whose overloads MSVC reorders; `read` checks the running binary still has them, and a
//! binary that does not is refused at bind with the reason. `read` reads MSVC's code, its slots
//! win64's (`abi::msvc`), whatever the host; `read_itanium` GCC's, its slots linux64's
//! (`abi::itanium`, linux64.json's), held by what each body does.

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
    LUA_VISION_CLASS, TEAM_ANY, USE_FOV, VISION_CLASS, VISION_RANGE,
};
use crate::memory::rtti::{Class, Itanium, Msvc, Rtti};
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

// Itanium ------------------------------------------------------------------------------------
//
// linux64's server.so, built by GCC: the slots are `abi::itanium`'s (linux64.json's), the bodies
// GCC's, framed and calling through a slot it loaded first (`mov r13, [rax + slot * 8]` ... `call
// r13`), so each is held by what it does rather than by MSVC's byte patterns.

/// The most a body is read for: a body ends where the next function its class's table holds
/// begins, or here.
const ITANIUM_BODY_MOST: usize = 2000;

/// The slots of a class's first vtable by Itanium's type information, held to their count.
fn itanium_slots(image: &Image, class: Class, count: usize) -> Result<Vec<usize>, String> {
    let name = Itanium.name(class);
    let tables = Itanium
        .vtables(image, class)
        .map_err(|_| format!("{name} is not in server.so"))?;
    let slots = image.slots(tables[0].rva);
    if slots.len() != count {
        return Err(format!("{name} has {} slots, not {count}", slots.len()));
    }
    Ok(slots)
}

/// The code of the function at `rva`, up to the next function `table` holds (GCC lays a class's
/// functions out together), or `ITANIUM_BODY_MOST` bytes.
fn bounded(image: &Image, table: &[usize], rva: usize) -> Vec<u8> {
    let end = table
        .iter()
        .copied()
        .filter(|&other| other > rva)
        .min()
        .map_or(ITANIUM_BODY_MOST, |next| {
            (next - rva).min(ITANIUM_BODY_MOST)
        });
    image
        .code_upto(rva, end)
        .map(<[u8]>::to_vec)
        .unwrap_or_default()
}

/// Whether `code` calls through slot `slot` of a vtable or loads it to call: `call qword ptr
/// [reg + slot * 8]`, or `mov r64, [reg + slot * 8]` (REX.W, mod 10, no SIB).
fn uses_slot(code: &[u8], slot: usize) -> bool {
    let displacement = ((slot * 8) as u32).to_le_bytes();
    let call = |w: &[u8]| w[0] == 0xFF && (0x90..=0x97).contains(&w[1]) && w[2..6] == displacement;
    let load = |w: &[u8]| {
        matches!(w[0], 0x48 | 0x4C)
            && w[1] == 0x8B
            && w[2] & 0xC0 == 0x80
            && w[2] & 0x07 != 0x04
            && w[3..7] == displacement
    };
    code.windows(6).any(call) || code.windows(7).any(load)
}

/// `cmp r32, -2` (`83 /7 ib`, a register operand): TEAM_ANY compared with a team.
fn compares_team_any(code: &[u8]) -> bool {
    code.windows(3)
        .any(|w| w[0] == 0x83 && w[1] & 0xF8 == 0xF8 && w[2] as i8 == TEAM_ANY as i8)
}

/// `and r32, 0x3fff` and `shr r32, 14`: GetEntity's decoding of the handle, in any registers.
fn decodes_handle(code: &[u8]) -> bool {
    let mask = ((1u32 << HANDLE_INDEX_BITS) - 1).to_le_bytes();
    let and = |w: &[u8]| w[0] == 0x81 && w[1] & 0xF8 == 0xE0 && w[2..6] == mask;
    let shr = |w: &[u8]| w[0] == 0xC1 && w[1] & 0xF8 == 0xE8 && w[2] == HANDLE_INDEX_BITS as u8;
    code.windows(6).any(and) && code.windows(3).any(shr)
}

/// What slot `slot` of `class` must do on Itanium, or the refusal naming it.
fn holds_itanium(class: Class, slot: usize, ok: bool, what: &str) -> Result<(), String> {
    if ok {
        Ok(())
    } else {
        Err(format!(
            "{} slot {slot} no longer {what}",
            Itanium.name(class)
        ))
    }
}

/// `body` is `instructions` and a `ret`, around GCC's frame.
fn returns_after(code: &[u8], instructions: &[&[u8]]) -> bool {
    let mut expected = instructions.to_vec();
    expected.push(&[0xC3]);
    x86::matches(code, &expected)
}

/// linux64's components, from server.so's code: each slot `actor_bind` calls where linux64.json
/// names it, held by what its body does; refused at bind, saying which, when one is not.
pub fn read_itanium(image: &Image) -> Result<Components, String> {
    use crate::memory::abi::itanium as it;
    let vision = itanium_slots(image, VISION_CLASS, it::VISION_SLOTS)?;
    let lua_vision = itanium_slots(image, LUA_VISION_CLASS, it::LUA_VISION_SLOTS)?;
    let body = itanium_slots(image, BODY_CLASS, it::BODY_SLOTS)?;
    itanium_slots(image, LUA_BODY_CLASS, it::BODY_SLOTS)?;
    let known = itanium_slots(image, KNOWN_CLASS, it::KNOWN_SLOTS)?;
    let v = |slot: usize| bounded(image, &vision, vision[slot]);
    let pairs = [
        (it::VISION_ABLE_TO_SEE, it::VISION_IN_FOV, "sees an entity"),
        (
            it::VISION_ABLE_TO_SEE_POINT,
            it::VISION_IN_FOV_POINT,
            "sees a point",
        ),
        (
            it::VISION_IN_FOV,
            it::VISION_IN_FOV_POINT,
            "has an entity in view",
        ),
        (
            it::VISION_LOOKING_AT,
            it::VISION_LOOKING_AT_POINT,
            "looks at an entity",
        ),
    ];
    for (slot, uses, what) in pairs {
        holds_itanium(VISION_CLASS, slot, uses_slot(&v(slot), uses), what)?;
    }
    holds_itanium(
        VISION_CLASS,
        it::VISION_CLOSEST_KNOWN,
        compares_team_any(&v(it::VISION_CLOSEST_KNOWN)),
        "takes a team",
    )?;
    holds_itanium(
        KNOWN_CLASS,
        it::KNOWN_ENTITY,
        decodes_handle(&bounded(image, &known, known[it::KNOWN_ENTITY])),
        "decodes a 14-bit index",
    )?;
    let code = |table: &[usize], slot: usize| bounded(image, table, table[slot]);
    let position = x86::returns_address_of(Abi::Itanium, KNOWN_LAST_POSITION);
    holds_itanium(
        KNOWN_CLASS,
        it::KNOWN_POSITION,
        returns_after(&code(&known, it::KNOWN_POSITION), &[&position[..4]]),
        "returns its position",
    )?;
    // the setter's float is its first argument after `this`, the first float: xmm0 on System V
    let gets = x86::returns_float_at(Abi::Itanium, VISION_RANGE);
    let sets = x86::stores_float_at(
        Abi::Itanium,
        VISION_RANGE,
        x86::float_argument(Abi::Itanium, 1, 0),
    );
    holds_itanium(
        LUA_VISION_CLASS,
        it::VISION_MAX_RANGE,
        returns_after(&code(&lua_vision, it::VISION_MAX_RANGE), &[&gets[..8]]),
        "reads its range",
    )?;
    holds_itanium(
        LUA_VISION_CLASS,
        it::VISION_SET_MAX_RANGE,
        returns_after(&code(&lua_vision, it::VISION_SET_MAX_RANGE), &[&sets[..8]]),
        "sets its range",
    )?;
    holds_itanium(
        BODY_CLASS,
        it::BODY_HEAD_STEADY,
        returns_after(&code(&body, it::BODY_HEAD_STEADY), &[&MOV_EAX_1]),
        "is a stub: the head is ours",
    )?;
    let lua_vision = Itanium
        .vtables(image, LUA_VISION_CLASS)
        .map_err(|e| e.to_string())?[0]
        .rva;
    Ok(Components { lua_vision })
}

/// `mov eax, 1`: GCC's `return true`.
const MOV_EAX_1: [u8; 5] = [0xB8, 0x01, 0x00, 0x00, 0x00];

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
    fn test_read_itanium_refuses_an_image_without_the_classes_by_name() {
        let image = Image::new(0x1_0000, vec![]);
        let why = read_itanium(&image).err().unwrap_or_default();
        assert_eq!(why, "7IVision is not in server.so");
    }

    /// A body uses a slot when it calls through it or loads it to call later (GCC's way).
    #[test]
    fn test_uses_slot_takes_a_call_or_a_load_through_a_vtable() {
        // mov r13, [rax + 0x208]
        assert!(uses_slot(&[0x4C, 0x8B, 0xA8, 0x08, 0x02, 0x00, 0x00], 65));
        // call qword ptr [rax + 0x210]
        assert!(uses_slot(&[0xFF, 0x90, 0x10, 0x02, 0x00, 0x00], 66));
        assert!(!uses_slot(&[0xFF, 0x90, 0x10, 0x02, 0x00, 0x00], 65));
        // lea rax, [rax + 0x208]: no load of a slot
        assert!(!uses_slot(&[0x48, 0x8D, 0x80, 0x08, 0x02, 0x00, 0x00], 65));
    }

    /// GMod's linux64 server.so, when NEXTSOLDIER_SERVER_SO names it: every slot `actor_bind`
    /// calls on Itanium where linux64.json names it, held by its code, and the overloads told
    /// apart (each point overload uses none of its entity overload's slots).
    #[test]
    fn test_read_itanium_server_so_has_the_components() -> Result<(), Box<dyn std::error::Error>> {
        use crate::memory::abi::itanium as it;
        let Some(file) = crate::memory::image::server_so() else {
            return Ok(());
        };
        let image = crate::memory::elf::parse_file(&file)?;
        let lua_vision = Itanium.vtables(&image, LUA_VISION_CLASS)?[0].rva;
        assert_eq!(read_itanium(&image), Ok(Components { lua_vision }));
        assert_eq!(lua_vision, 0x188_1DD0, "the build these were read from");
        let vision = Itanium.vtables(&image, VISION_CLASS)?[0].rva;
        let vision = image.slots(vision);
        let body = |slot: usize| bounded(&image, &vision, vision[slot]);
        assert!(!uses_slot(
            &body(it::VISION_ABLE_TO_SEE_POINT),
            it::VISION_IN_FOV
        ));
        assert!(!uses_slot(
            &body(it::VISION_LOOKING_AT_POINT),
            it::VISION_LOOKING_AT
        ));
        assert!(!compares_team_any(&body(it::VISION_CLOSEST_KNOWN_FILTER)));
        Ok(())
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
