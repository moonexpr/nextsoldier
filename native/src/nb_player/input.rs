//! A bot player's `INextBotPlayerInput`: the buttons NextBotPlayer<CGMOD_Player> presses for
//! itself, a subobject of the player at `OFFSET` on win64 and where its RTTI and thunks put it on
//! linux64 (`read_itanium`; docs/gmod-player-bot.md). Its slots are the
//! SDK's, but for `SpecialFire`, which GMod's has not; each button's press ORs the button's bit
//! into a word at the subobject's `+BUTTONS` and starts its timer, which the player's
//! `PhysicsSimulate` reads back each tick into the command it runs. `SetButtonScale` (slot 24)
//! scales the moves for 0.01 s, so a mover sets it every tick.
//!
//! On linux64 the input's slots are thunks (`sub rdi, offset; jmp`) to the player's own bodies,
//! which read the player's fields (`[rdi + offset + BUTTONS]`), and AltFire's pass on through
//! the player's primary vtable: `check_itanium` holds each, the offset read from the RTTI and
//! held to every thunk's.
//!
//! Nothing here calls the engine: what the binary must hold for the binding to press each
//! button (`check`, `check_itanium`), read at bind; the binding's calls are `engine.Press<X>Button`,
//! `engine.Release<X>Button` and `engine.SetButtonScale` (`engine.rs`), refused where `check`
//! was.

use crate::memory::abi::Abi;
use crate::memory::image::Image;
use crate::memory::rtti::{Class, Itanium, Msvc, Rtti};
use crate::memory::x86;
use std::ffi::CString;

/// Where `INextBotPlayerInput` sits in a NextBot player on win64.
pub const OFFSET: usize = 0x3348;

/// A bot player's input as the binding presses it: its vtable (an RVA as read, absolute once
/// bound) and where it sits in the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Input {
    /// `INextBotPlayerInput`'s vtable in a NextBot player.
    pub vtable: usize,
    /// Where the subobject sits in the player.
    pub offset: usize,
}

impl Input {
    /// The same, its vtable absolute in an image at `base`.
    pub fn moved(self, base: usize) -> Input {
        Input {
            vtable: base + self.vtable,
            ..self
        }
    }
}
/// Its vtable's slots, the SDK's but for `SpecialFire` (slot 24 `SetButtonScale`).
pub const SLOTS: usize = 25;
/// Where the pressed buttons' word sits in it (the player's `+0x3350`).
pub const BUTTONS: usize = 8;
/// `IN_ATTACK`, the bit `PressFireButton` sets.
pub const IN_ATTACK: u32 = 1;
/// `PressFireButton(float duration)`.
pub const PRESS_FIRE: usize = 0;
/// `ReleaseFireButton()`.
pub const RELEASE_FIRE: usize = 1;
/// `SetButtonScale(float forward, float right)`.
pub const SET_BUTTON_SCALE: usize = 24;

/// A button of the input: its name as the SDK's `Press<name>Button`, its press and release
/// slots and the bit of the command they set and clear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Button {
    /// The SDK's name, between `Press` and `Button`.
    pub name: &'static str,
    /// `Press<name>Button(float duration)`.
    pub press: usize,
    /// `Release<name>Button()`.
    pub release: usize,
    /// The `IN_` bit it presses.
    pub bit: u32,
}

// The input's buttons, read from GMod's server.dll (2026.04.29), each press slot followed by
// its release. Walk presses `IN_SPEED`.
const FIRE: Button = button("Fire", 0, 0x1);
/// AltFire's press and release, each a jump through the vtable to Melee's (`IN_ATTACK2`).
pub const ALT_FIRE: Button = button("AltFire", 2, 0x800);
const MELEE: Button = button("Melee", 4, 0x800);
const USE: Button = button("Use", 6, 0x20);
const RELOAD: Button = button("Reload", 8, 0x2000);
const FORWARD: Button = button("Forward", 10, 0x8);
const BACKWARD: Button = button("Backward", 12, 0x10);
const LEFT: Button = button("Left", 14, 0x200);
const RIGHT: Button = button("Right", 16, 0x400);
const JUMP: Button = button("Jump", 18, 0x2);
const CROUCH: Button = button("Crouch", 20, 0x4);
const WALK: Button = button("Walk", 22, 0x20000);

/// Every button the binary's input presses itself: all but AltFire, which passes on to Melee.
pub const BUTTONS_PRESSED: [Button; 11] = [
    FIRE, MELEE, USE, RELOAD, FORWARD, BACKWARD, LEFT, RIGHT, JUMP, CROUCH, WALK,
];

/// Every button the binding publishes as `engine.Press<name>Button` and
/// `engine.Release<name>Button`, in slot order: the one list the engine's functions are made
/// from (`engine::BUTTON_FUNCTIONS`, sized by it).
pub const BOUND_BUTTONS: [Button; 12] = [
    FIRE, ALT_FIRE, MELEE, USE, RELOAD, FORWARD, BACKWARD, LEFT, RIGHT, JUMP, CROUCH, WALK,
];

const fn button(name: &'static str, press: usize, bit: u32) -> Button {
    Button {
        name,
        press,
        release: press + 1,
        bit,
    }
}

impl Button {
    /// The Lua name of its press, `Press<name>Button`.
    pub fn press_name(&self) -> CString {
        lua_name("Press", self.name)
    }

    /// The Lua name of its release, `Release<name>Button`.
    pub fn release_name(&self) -> CString {
        lua_name("Release", self.name)
    }
}

/// `<verb><name>Button`. The names are this file's constants, none with a zero byte, as
/// `test_bound_buttons_name_each_lua_function_by_its_slots` holds.
fn lua_name(verb: &str, name: &str) -> CString {
    CString::new(format!("{verb}{name}Button")).unwrap_or_default()
}

/// The button of this name.
pub fn button_named(name: &str) -> Option<Button> {
    BUTTONS_PRESSED.iter().find(|b| b.name == name).copied()
}

/// Where a press sets its bit: after `push rbx; sub rsp, 0x30`.
const PRESS_AT: usize = 6;

/// `or dword ptr [rcx+BUTTONS], bit`: a press setting its button's bit.
fn or_bits(bit: u32) -> Vec<u8> {
    x86::or_dword(Abi::Msvc, BUTTONS, bit)
}

/// `and dword ptr [rcx+BUTTONS], !bit`: a release clearing its button's bit.
fn and_not_bits(bit: u32) -> Vec<u8> {
    x86::and_dword(Abi::Msvc, BUTTONS, !bit)
}

/// Where SetButtonScale keeps its scales' timer: GCC's body addresses the scales from it.
const SCALE_TIMER: usize = 0x68;
/// Where SetButtonScale keeps its forward scale.
const FORWARD_SCALE: usize = 0x74;
/// Where SetButtonScale keeps its right scale.
const RIGHT_SCALE: usize = 0x78;

/// SetButtonScale keeping its `(this, forward, right)` arguments: `movss [rcx+0x74], xmm1` and
/// `movss [rcx+0x78], xmm2`.
const SCALE_STORES: [[u8; 5]; 2] = [
    x86::store_float(Abi::Msvc, FORWARD_SCALE, x86::XMM1),
    x86::store_float(Abi::Msvc, RIGHT_SCALE, x86::XMM2),
];

/// How far into SetButtonScale its stores are looked for.
const SCALE_SPAN: usize = 32;

fn contains(code: &[u8], part: &[u8]) -> bool {
    code.windows(part.len()).any(|w| w == part)
}

/// The rva of the input's vtable among a NextBot player's `tables` ((rva, offset) pairs, as
/// `Rtti::vtables` gives them), held to what the binding presses: at `OFFSET`, `SLOTS` long,
/// each button's press setting its bit in the word at `BUTTONS` and its release clearing it,
/// AltFire's passing on to Melee's, and SetButtonScale keeping its two scales. Or why not.
pub fn check(
    tables: &[(usize, usize)],
    slots: impl Fn(usize) -> Vec<usize>,
    code: impl Fn(usize, usize) -> Option<Vec<u8>>,
) -> Result<Input, String> {
    let (rva, _) = tables
        .iter()
        .find(|table| table.1 == OFFSET)
        .copied()
        .ok_or_else(|| format!("NextBotPlayer has no vtable at +{OFFSET:#x}"))?;
    let found = slots(rva);
    if found.len() != SLOTS {
        return Err(format!(
            "INextBotPlayerInput has {} slots, not {SLOTS}",
            found.len()
        ));
    }
    let holds = |slot: usize, at: usize, bytes: &[u8]| {
        code(found[slot], at + bytes.len())
            .is_some_and(|code| code.get(at..at + bytes.len()) == Some(bytes))
    };
    for b in BUTTONS_PRESSED {
        if !holds(b.press, PRESS_AT, &or_bits(b.bit)) {
            return Err(format!(
                "Press{}Button no longer sets {:#x} at +{BUTTONS}",
                b.name, b.bit
            ));
        }
        if !holds(b.release, 0, &and_not_bits(b.bit)) {
            return Err(format!(
                "Release{}Button no longer clears {:#x} at +{BUTTONS}",
                b.name, b.bit
            ));
        }
    }
    if !holds(
        ALT_FIRE.press,
        0,
        &x86::jump_through_vtable(Abi::Msvc, MELEE.press),
    ) || !holds(
        ALT_FIRE.release,
        0,
        &x86::jump_through_vtable(Abi::Msvc, MELEE.release),
    ) {
        return Err("AltFire's slots no longer pass on to Melee's".into());
    }
    let scale = code(found[SET_BUTTON_SCALE], SCALE_SPAN).unwrap_or_default();
    if !SCALE_STORES.iter().all(|store| contains(&scale, store)) {
        return Err("SetButtonScale no longer keeps its scales at +0x74 and +0x78".into());
    }
    Ok(Input {
        vtable: rva,
        offset: OFFSET,
    })
}

/// `check` over the binary.
pub fn read(image: &Image) -> Result<Input, String> {
    let tables: Vec<(usize, usize)> = Msvc
        .vtables(image, Class::NextBotPlayer)
        .map_err(|e| e.to_string())?
        .iter()
        .map(|table| (table.rva, table.offset))
        .collect();
    check(
        &tables,
        |rva| image.slots(rva),
        |rva, len| image.code(rva, len).map(<[u8]>::to_vec),
    )
}

/// How much of a body or a thunk is read.
const BODY_SPAN: usize = 0x60;

/// The body a thunk at `rva` (`code`) jumps to and how far it moves `this`; None for any other
/// code.
fn thunk(code: &[u8], rva: usize) -> Option<(usize, usize)> {
    let adjustment = x86::thunk_adjustment(code, rva)?;
    let target = x86::decode(code, rva)?.last()?.target?;
    Some((adjustment, target))
}

/// The primary slot a body passes its call on to, as GCC builds it: `mov rax, [rdi]`, `mov rax,
/// [rax+slot*8]`, `jmp rax`, its frame between; None for any other body.
fn passes_on_to(code: &[u8]) -> Option<usize> {
    let body: Vec<Vec<u8>> = x86::decode(code, 0)?
        .into_iter()
        .filter(|i| !i.is_frame())
        .map(|i| i.masked)
        .collect();
    let [load, slot, jump] = body.as_slice() else {
        return None;
    };
    if load.as_slice() != [0x48, 0x8B, 0x07] || jump.as_slice() != [0xFF, 0xE0] {
        return None;
    }
    let disp = match slot.as_slice() {
        [0x48, 0x8B, 0x80, a, b, c, d] => u32::from_le_bytes([*a, *b, *c, *d]) as usize,
        [0x48, 0x8B, 0x40, d] => *d as usize,
        _ => return None,
    };
    (disp % 8 == 0).then_some(disp / 8)
}

/// linux64's input among a NextBot player's `tables` ((rva, offset) pairs, as `Rtti::vtables`
/// gives them; `primary` the player's own slots), held to what the binding presses: the one
/// table of `SLOTS` slots past the first whose every slot is a thunk moving `this` back by that
/// table's offset, each to a body on the player; each button's press setting its bit in the
/// player's word at `offset + BUTTONS` and its release clearing it; AltFire's passing on through
/// the primary vtable to Melee's bodies; SetButtonScale keeping its two scales past its timer.
/// Or why not.
pub fn check_itanium(
    tables: &[(usize, usize)],
    primary: &[usize],
    slots: impl Fn(usize) -> Vec<usize>,
    code: impl Fn(usize, usize) -> Option<Vec<u8>>,
) -> Result<Input, String> {
    let read = |rva: usize| code(rva, BODY_SPAN);
    let bodies_of = |rva: usize, offset: usize| -> Option<Vec<usize>> {
        let found = slots(rva);
        if found.len() != SLOTS {
            return None;
        }
        found
            .iter()
            .map(|&slot| {
                thunk(&read(slot)?, slot)
                    .filter(|(moved, _)| *moved == offset)
                    .map(|(_, body)| body)
            })
            .collect()
    };
    let mut inputs = tables
        .iter()
        .filter(|(_, offset)| *offset != 0)
        .filter_map(|&(rva, offset)| Some((rva, offset, bodies_of(rva, offset)?)));
    let (rva, offset, bodies) = match (inputs.next(), inputs.next()) {
        (Some(input), None) => input,
        _ => {
            return Err(format!(
                "NextBotPlayer has not one INextBotPlayerInput of {SLOTS} thunks to its offset"
            ))
        }
    };
    let field = offset + BUTTONS;
    let holds =
        |slot: usize, part: &[u8]| read(bodies[slot]).is_some_and(|body| contains(&body, part));
    for b in BUTTONS_PRESSED {
        if !holds(b.press, &x86::or_dword(Abi::Itanium, field, b.bit)) {
            return Err(format!(
                "Press{}Button no longer sets {:#x} at +{field:#x}",
                b.name, b.bit
            ));
        }
        if !holds(b.release, &x86::and_dword(Abi::Itanium, field, !b.bit)) {
            return Err(format!(
                "Release{}Button no longer clears {:#x} at +{field:#x}",
                b.name, b.bit
            ));
        }
    }
    let reaches = |alt: usize, melee: usize| {
        read(bodies[alt])
            .and_then(|body| passes_on_to(&body))
            .and_then(|slot| primary.get(slot))
            == Some(&bodies[melee])
    };
    if !reaches(ALT_FIRE.press, MELEE.press) || !reaches(ALT_FIRE.release, MELEE.release) {
        return Err("AltFire's slots no longer pass on to Melee's".into());
    }
    let timer = offset + SCALE_TIMER;
    let stores = [
        x86::lea_this(Abi::Itanium, timer).to_vec(),
        x86::store_float(Abi::Itanium, FORWARD_SCALE - SCALE_TIMER, x86::XMM0).to_vec(),
        x86::store_float(Abi::Itanium, RIGHT_SCALE - SCALE_TIMER, x86::XMM1).to_vec(),
    ];
    if !stores.iter().all(|part| holds(SET_BUTTON_SCALE, part)) {
        return Err(format!(
            "SetButtonScale no longer keeps its scales at +{:#x} and +{:#x}",
            offset + FORWARD_SCALE,
            offset + RIGHT_SCALE
        ));
    }
    Ok(Input {
        vtable: rva,
        offset,
    })
}

/// `check_itanium` over the binary.
pub fn read_itanium(image: &Image) -> Result<Input, String> {
    let tables: Vec<(usize, usize)> = Itanium
        .vtables(image, Class::NextBotPlayer)
        .map_err(|e| e.to_string())?
        .iter()
        .map(|table| (table.rva, table.offset))
        .collect();
    let primary = tables.first().map(|t| image.slots(t.0)).unwrap_or_default();
    check_itanium(
        &tables,
        &primary,
        |rva| image.slots(rva),
        |rva, len| image.code(rva, len).map(<[u8]>::to_vec),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const INPUT: usize = 0x8000;

    fn tables() -> Vec<(usize, usize)> {
        vec![(0x7000, 0), (0x7800, 0x32C0), (INPUT, OFFSET)]
    }

    /// Each slot's code at its own rva: 0x100 apart.
    fn at(slot: usize) -> usize {
        0x100 * (slot + 1)
    }

    fn slots(rva: usize) -> Vec<usize> {
        if rva != INPUT {
            return vec![];
        }
        (0..SLOTS).map(at).collect()
    }

    /// A slot's code as the binary's: a press's prologue then its OR, a release's AND first,
    /// AltFire's jumps, and SetButtonScale's prologue then its stores.
    fn binary(slot: usize) -> Vec<u8> {
        const PROLOGUE: [u8; 6] = [0x40, 0x53, 0x48, 0x83, 0xEC, 0x30];
        if let Some(b) = BUTTONS_PRESSED.iter().find(|b| b.press == slot) {
            return [&PROLOGUE[..], &or_bits(b.bit), &[0x48, 0x8D]].concat();
        }
        if let Some(b) = BUTTONS_PRESSED.iter().find(|b| b.release == slot) {
            return [and_not_bits(b.bit), vec![0xC7, 0x41]].concat();
        }
        match slot {
            2 => x86::jump_through_vtable(Abi::Msvc, 4).to_vec(),
            3 => x86::jump_through_vtable(Abi::Msvc, 5).to_vec(),
            SET_BUTTON_SCALE => [
                &[0x40, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x8D, 0x59, 0x68][..],
                &SCALE_STORES[0],
                &SCALE_STORES[1],
            ]
            .concat(),
            _ => vec![0xCC; 16],
        }
    }

    fn code(rva: usize, len: usize) -> Option<Vec<u8>> {
        let slot = (rva / 0x100).checked_sub(1)?;
        let mut bytes = binary(slot);
        bytes.resize(bytes.len().max(len), 0xCC);
        Some(bytes[..len].to_vec())
    }

    #[test]
    fn test_check_finds_the_input_vtable_at_its_offset() {
        assert_eq!(
            check(&tables(), slots, code),
            Ok(Input {
                vtable: INPUT,
                offset: OFFSET
            })
        );
    }

    #[test]
    fn test_or_bits_and_and_not_bits_as_msvc_encodes_them() {
        assert_eq!(
            or_bits(0x1),
            [0x83, 0x49, 0x08, 0x01],
            "the binary's PressFireButton"
        );
        assert_eq!(
            and_not_bits(0x1),
            [0x83, 0x61, 0x08, 0xFE],
            "its ReleaseFireButton"
        );
        assert_eq!(or_bits(0x800), [0x81, 0x49, 0x08, 0x00, 0x08, 0x00, 0x00]);
        assert_eq!(
            and_not_bits(0x800),
            [0x81, 0x61, 0x08, 0xFF, 0xF7, 0xFF, 0xFF]
        );
        assert_eq!(and_not_bits(0x20), [0x83, 0x61, 0x08, 0xDF]);
    }

    #[test]
    fn test_check_refuses_a_player_without_one_or_with_other_slots() {
        let none = vec![(0x7000, 0)];
        assert!(check(&none, slots, code)
            .unwrap_err()
            .contains("no vtable at +0x3348"));
        let short = |_: usize| vec![at(0), at(1)];
        assert!(check(&tables(), short, code)
            .unwrap_err()
            .contains("2 slots, not 25"));
    }

    #[test]
    fn test_check_refuses_slots_that_no_longer_press_and_release_fire() {
        let swapped = |rva: usize| {
            let mut s = slots(rva);
            s.swap(PRESS_FIRE, RELEASE_FIRE);
            s
        };
        assert!(check(&tables(), swapped, code)
            .unwrap_err()
            .contains("PressFireButton"));
        let unpressing = |rva: usize, len: usize| {
            if rva == at(RELEASE_FIRE) {
                None
            } else {
                code(rva, len)
            }
        };
        assert!(check(&tables(), slots, unpressing)
            .unwrap_err()
            .contains("ReleaseFireButton"));
    }

    #[test]
    fn test_check_refuses_a_button_whose_bit_moved() {
        let jump = button_named("Jump").expect("jump");
        let moved = |rva: usize, len: usize| {
            if rva == at(jump.press) {
                let mut bytes = binary(jump.press);
                bytes[PRESS_AT + 3] = 0x40;
                bytes.resize(bytes.len().max(len), 0xCC);
                Some(bytes[..len].to_vec())
            } else {
                code(rva, len)
            }
        };
        assert!(check(&tables(), slots, moved)
            .unwrap_err()
            .contains("PressJumpButton"));
    }

    #[test]
    fn test_check_refuses_alt_fire_not_passing_on_and_a_scale_not_kept() {
        let alt = |rva: usize, len: usize| {
            if rva == at(ALT_FIRE.press) {
                Some(vec![0xCC; len])
            } else {
                code(rva, len)
            }
        };
        assert!(check(&tables(), slots, alt)
            .unwrap_err()
            .contains("AltFire"));
        let unscaled = |rva: usize, len: usize| {
            if rva == at(SET_BUTTON_SCALE) {
                Some(vec![0xCC; len])
            } else {
                code(rva, len)
            }
        };
        assert!(check(&tables(), slots, unscaled)
            .unwrap_err()
            .contains("SetButtonScale"));
    }

    #[test]
    fn test_bound_buttons_name_each_lua_function_by_its_slots() {
        let text = |name: CString| name.into_string().unwrap_or_default();
        let named: Vec<(String, usize, String, usize)> = BOUND_BUTTONS
            .iter()
            .map(|b| {
                (
                    text(b.press_name()),
                    b.press,
                    text(b.release_name()),
                    b.release,
                )
            })
            .collect();
        assert_eq!(named.len(), 12);
        assert_eq!(
            named[0],
            ("PressFireButton".into(), 0, "ReleaseFireButton".into(), 1)
        );
        assert_eq!(
            named[1],
            (
                "PressAltFireButton".into(),
                2,
                "ReleaseAltFireButton".into(),
                3
            )
        );
        assert_eq!(
            named[11],
            ("PressWalkButton".into(), 22, "ReleaseWalkButton".into(), 23)
        );
        let pressed: Vec<usize> = BOUND_BUTTONS.iter().map(|b| b.press).collect();
        assert_eq!(
            pressed,
            (0..SET_BUTTON_SCALE).step_by(2).collect::<Vec<_>>()
        );
    }

    #[test]
    fn test_button_named_finds_each_by_the_sdks_name() {
        assert_eq!(button_named("Walk").map(|b| b.bit), Some(0x20000));
        assert_eq!(
            button_named("Crouch").map(|b| (b.press, b.release)),
            Some((20, 21))
        );
        assert_eq!(button_named("SpecialFire"), None, "GMod's input has none");
    }

    #[test]
    fn test_read_holds_the_running_binary() {
        let Some(bytes) = crate::memory::image::server_dll() else {
            return;
        };
        let image = crate::memory::pe::parse(&bytes, None).unwrap();
        let input = read(&image).unwrap();
        assert_eq!(image.slots(input.vtable).len(), SLOTS);
    }

    // GCC's, as GMod's server.so lays it out ----------------------------------------------

    /// The Itanium fixture: the input at `LINUX` in the player, each slot a thunk (`sub rdi,
    /// LINUX; jmp body`) to the player's own body, which reads the player's fields.
    const LINUX: usize = 0x33A0;
    /// Where AltFire's bodies find Melee's in the player's primary vtable.
    const MELEE_PRIMARY: usize = 588;

    fn thunk_at(slot: usize) -> usize {
        0x1_0000 + 0x40 * slot
    }

    fn body_at(slot: usize) -> usize {
        0x2_0000 + 0x100 * slot
    }

    fn itanium_tables() -> Vec<(usize, usize)> {
        vec![(0x7000, 0), (0x7800, 0x3318), (INPUT, LINUX)]
    }

    fn itanium_slots(rva: usize) -> Vec<usize> {
        if rva != INPUT {
            return vec![];
        }
        (0..SLOTS).map(thunk_at).collect()
    }

    fn primary() -> Vec<usize> {
        let mut table = vec![0xDEAD; 613];
        table[MELEE_PRIMARY] = body_at(MELEE.press);
        table[MELEE_PRIMARY + 1] = body_at(MELEE.release);
        table
    }

    /// A body as GCC built it: a press's frame, its OR on the player's word, a release's AND
    /// first; AltFire's loads through the primary vtable; SetButtonScale's lea then stores.
    fn itanium_body(slot: usize) -> Vec<u8> {
        const FRAME: [u8; 9] = [0x55, 0x48, 0x89, 0xE5, 0x53, 0x48, 0x89, 0xFB, 0x90];
        let field = LINUX + BUTTONS;
        if let Some(b) = BUTTONS_PRESSED.iter().find(|b| b.press == slot) {
            return [
                &FRAME[..],
                &x86::or_dword(Abi::Itanium, field, b.bit),
                &[0xC3],
            ]
            .concat();
        }
        if let Some(b) = BUTTONS_PRESSED.iter().find(|b| b.release == slot) {
            return [
                &[0x55][..],
                &x86::and_dword(Abi::Itanium, field, !b.bit),
                &[0x5D, 0xC3],
            ]
            .concat();
        }
        let through = |primary: usize| {
            let disp = ((primary * 8) as u32).to_le_bytes();
            [
                &[
                    0x48, 0x8B, 0x07, 0x55, 0x48, 0x89, 0xE5, 0x5D, 0x48, 0x8B, 0x80,
                ][..],
                &disp,
                &[0xFF, 0xE0],
            ]
            .concat()
        };
        match slot {
            2 => through(MELEE_PRIMARY),
            3 => through(MELEE_PRIMARY + 1),
            SET_BUTTON_SCALE => [
                &FRAME[..],
                &x86::lea_this(Abi::Itanium, LINUX + SCALE_TIMER),
                &[
                    0xF3, 0x0F, 0x11, 0x4F, 0x10, 0xF3, 0x0F, 0x11, 0x47, 0x0C, 0xC3,
                ],
            ]
            .concat(),
            _ => vec![0xCC; 16],
        }
    }

    fn itanium_code(rva: usize, len: usize) -> Option<Vec<u8>> {
        let mut bytes = if rva >= 0x2_0000 {
            itanium_body((rva - 0x2_0000) / 0x100)
        } else {
            let slot = (rva.checked_sub(0x1_0000)?) / 0x40;
            let jump = body_at(slot) as i64 - (rva as i64 + 12);
            [
                &[0x48, 0x81, 0xEF][..],
                &(LINUX as u32).to_le_bytes(),
                &[0xE9],
                &(jump as i32).to_le_bytes(),
            ]
            .concat()
        };
        bytes.resize(bytes.len().max(len), 0xCC);
        Some(bytes[..len].to_vec())
    }

    #[test]
    fn test_check_itanium_finds_the_input_by_its_thunks() {
        assert_eq!(
            check_itanium(&itanium_tables(), &primary(), itanium_slots, itanium_code),
            Ok(Input {
                vtable: INPUT,
                offset: LINUX
            })
        );
    }

    #[test]
    fn test_check_itanium_refuses_thunks_disagreeing_with_their_table() {
        let moved = vec![(0x7000, 0), (INPUT, LINUX + 8)];
        let why = check_itanium(&moved, &primary(), itanium_slots, itanium_code).unwrap_err();
        assert!(why.contains("INextBotPlayerInput"), "{why}");
    }

    #[test]
    fn test_check_itanium_refuses_a_button_whose_bit_moved() {
        let jump = button_named("Jump").expect("jump");
        let moved = |rva: usize, len: usize| {
            if rva == body_at(jump.press) {
                let field = LINUX + BUTTONS;
                let mut bytes = x86::or_dword(Abi::Itanium, field, 0x40);
                bytes.resize(len, 0xC3);
                Some(bytes)
            } else {
                itanium_code(rva, len)
            }
        };
        let why = check_itanium(&itanium_tables(), &primary(), itanium_slots, moved).unwrap_err();
        assert!(why.contains("PressJumpButton"), "{why}");
    }

    #[test]
    fn test_check_itanium_refuses_alt_fire_not_reaching_melee() {
        let mut elsewhere = primary();
        elsewhere[MELEE_PRIMARY] = body_at(USE.press);
        let why =
            check_itanium(&itanium_tables(), &elsewhere, itanium_slots, itanium_code).unwrap_err();
        assert!(why.contains("AltFire"), "{why}");
    }

    #[test]
    fn test_check_itanium_refuses_a_scale_not_kept() {
        let unscaled = |rva: usize, len: usize| {
            if rva == body_at(SET_BUTTON_SCALE) {
                Some(vec![0xC3; len])
            } else {
                itanium_code(rva, len)
            }
        };
        let why =
            check_itanium(&itanium_tables(), &primary(), itanium_slots, unscaled).unwrap_err();
        assert!(why.contains("SetButtonScale"), "{why}");
    }

    /// GMod's linux64 server.so, when NEXTSOLDIER_SERVER_SO names it: the input at +0x33a0 (win64's
    /// +0x3348), its 25 slots each a thunk to the player's own body.
    #[test]
    fn test_read_itanium_holds_the_servers_binary() -> Result<(), Box<dyn std::error::Error>> {
        let Some(file) = crate::memory::image::server_so() else {
            return Ok(());
        };
        let image = crate::memory::elf::parse_file(&file)?;
        let input = read_itanium(&image)?;
        assert_eq!(input.offset, 0x33A0);
        assert_eq!(image.slots(input.vtable).len(), SLOTS);
        Ok(())
    }
}
