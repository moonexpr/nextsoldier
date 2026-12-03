//! A bot player's `INextBotPlayerInput`: the buttons NextBotPlayer<CGMOD_Player> presses for
//! itself, a subobject of the player at `OFFSET` (docs/gmod-player-bot.md). Its slots are the
//! SDK's, but for `SpecialFire`, which GMod's has not; each button's press ORs the button's bit
//! into a word at the subobject's `+BUTTONS` and starts its timer, which the player's
//! `PhysicsSimulate` reads back each tick into the command it runs. `SetButtonScale` (slot 24)
//! scales the moves for 0.01 s, so a mover sets it every tick.
//!
//! Nothing here calls the engine: what the binary must hold for the binding to press each
//! button (`check`), read at bind; the binding's calls are `engine.Press<X>Button`,
//! `engine.Release<X>Button` and `engine.SetButtonScale` (`engine.rs`), refused where `check`
//! was.

use crate::memory::abi::Abi;
use crate::memory::image::Image;
use crate::memory::rtti::{Class, Msvc, Rtti};
use crate::memory::x86;
use std::ffi::CString;

/// Where `INextBotPlayerInput` sits in a NextBot player.
pub const OFFSET: usize = 0x3348;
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
) -> Result<usize, String> {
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
    Ok(rva)
}

/// `check` over the binary.
pub fn read(image: &Image) -> Result<usize, String> {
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
        assert_eq!(check(&tables(), slots, code), Ok(INPUT));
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
        let rva = read(&image).unwrap();
        assert_eq!(image.slots(rva).len(), SLOTS);
    }
}
