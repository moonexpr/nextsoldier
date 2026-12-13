//! A bot player's `INextBotPlayerInput`: the buttons NextBotPlayer<CGMOD_Player> presses for
//! itself, a subobject of the player at `OFFSET` (docs/gmod-player-bot.md). Its slots are the
//! SDK's, but for `SpecialFire`, which GMod's has not; each button's press ORs the button's bit
//! into a word at the subobject's `+BUTTONS` and starts its timer, which the player's
//! `PhysicsSimulate` reads back each tick into the command it runs. `SetButtonScale` (slot 24)
//! scales the moves for 0.01 s, so a mover sets it every tick.
//!
//! The slots, their order and the bits are the same under both compilers; what differs is where
//! the subobject sits and how a slot's code reads (`shape`): MSVC's slot is the function, taking
//! the input; GCC's is a thunk to it (`sub rdi, OFFSET; jmp`), and the function takes the whole
//! player.
//!
//! Nothing here calls the engine: what the binary must hold for the binding to press each
//! button (`check`), read at bind; the binding's calls are `engine.Press<X>Button`,
//! `engine.Release<X>Button` and `engine.SetButtonScale` (`engine.rs`), refused where `check`
//! was.

use crate::memory::image::Image;
use crate::memory::layout::PLAYER_CLASS;
use crate::memory::x86;
use std::ffi::CString;

// Where the input sits in the player and what sits in it, the built engine's column of
// `layout.toml`'s [input] (build.rs).
include!(concat!(env!("OUT_DIR"), "/input.rs"));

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

/// How a slot's code reads under MSVC: the slot is the function, and its `this` the input.
#[cfg(not(engine = "linux64"))]
mod shape {
    use super::{contains, x86, BUTTONS, FORWARD_SCALE, RIGHT_SCALE};

    /// Where the buttons' word is from a function's `this`.
    pub(super) const HELD: usize = BUTTONS;
    /// Where a press sets its bit: after `push rbx; sub rsp, 0x30`.
    pub(super) const PRESS_AT: usize = 6;
    /// Where a release clears its bit: first.
    pub(super) const RELEASE_AT: usize = 0;
    /// How far into SetButtonScale its stores are looked for.
    const SCALE_SPAN: usize = 32;

    /// Where the function of the slot at `rva` is: the slot itself.
    pub(super) fn body(_: &impl Fn(usize, usize) -> Option<Vec<u8>>, rva: usize) -> Option<usize> {
        Some(rva)
    }

    /// Whether the function at `body` passes its call on to the input's own slot `slot`: a
    /// jump through the input's vtable.
    pub(super) fn passes_on(
        code: &impl Fn(usize, usize) -> Option<Vec<u8>>,
        body: usize,
        slot: usize,
        _to: usize,
        _player: &[usize],
    ) -> bool {
        let jump = x86::jump_through_vtable(slot);
        code(body, jump.len()).is_some_and(|code| code == jump)
    }

    /// Whether SetButtonScale at `body` keeps its `(this, forward, right)` arguments:
    /// `movss [rcx+0x74], xmm1` and `movss [rcx+0x78], xmm2`.
    pub(super) fn keeps_scales(
        code: &impl Fn(usize, usize) -> Option<Vec<u8>>,
        body: usize,
    ) -> bool {
        let stores = [
            x86::store_float(FORWARD_SCALE, x86::FIRST_FLOAT),
            x86::store_float(RIGHT_SCALE, x86::SECOND_FLOAT),
        ];
        let scale = code(body, SCALE_SPAN).unwrap_or_default();
        stores.iter().all(|store| contains(&scale, store))
    }
}

/// How a slot's code reads under GCC: the slot is a thunk to the function, and the function's
/// `this` the whole player.
#[cfg(engine = "linux64")]
mod shape {
    use super::{contains, x86, BUTTONS, FORWARD_SCALE, OFFSET, RIGHT_SCALE, SCALE_TIMER};

    /// Where the buttons' word is from a function's `this`.
    pub(super) const HELD: usize = OFFSET + BUTTONS;
    /// Where a press sets its bit: after `push rbp; mov rbp, rsp; push rbx; mov rbx, rdi;
    /// sub rsp, 0x18; movss [rbp-0x14], xmm0`.
    pub(super) const PRESS_AT: usize = 17;
    /// Where a release clears its bit: after `push rbp`.
    pub(super) const RELEASE_AT: usize = 1;
    /// A thunk's bytes: `sub rdi, imm32; jmp rel32`.
    const THUNK: usize = 12;
    /// GCC's framed tail call through a vtable (`x86::framed_jump_through_vtable`).
    const PASS_ON: usize = 17;
    /// How far into SetButtonScale its stores are looked for.
    const SCALE_SPAN: usize = 40;

    /// Where the function of the slot at `rva` is: what its thunk for `OFFSET` jumps to.
    pub(super) fn body(
        code: &impl Fn(usize, usize) -> Option<Vec<u8>>,
        rva: usize,
    ) -> Option<usize> {
        x86::thunk_target(&code(rva, THUNK)?, rva, OFFSET)
    }

    /// Whether the function at `body` passes its call on to the function at `to`: a jump
    /// through the player's own vtable (`player`, its slots), at a slot that is `to`.
    pub(super) fn passes_on(
        code: &impl Fn(usize, usize) -> Option<Vec<u8>>,
        body: usize,
        _slot: usize,
        to: usize,
        player: &[usize],
    ) -> bool {
        code(body, PASS_ON)
            .and_then(|code| x86::framed_jump_through_vtable(&code))
            .is_some_and(|slot| player.get(slot) == Some(&to))
    }

    /// Whether SetButtonScale at `body` keeps its `(this, forward, right)` arguments: `lea
    /// rdi, [rdi + OFFSET + SCALE_TIMER]`, then `movss [rdi+0xc], xmm0` and `movss [rdi+0x10],
    /// xmm1`, each scale from the timer.
    pub(super) fn keeps_scales(
        code: &impl Fn(usize, usize) -> Option<Vec<u8>>,
        body: usize,
    ) -> bool {
        let scale = code(body, SCALE_SPAN).unwrap_or_default();
        let timer = x86::advance_this(OFFSET + SCALE_TIMER);
        let stores = [
            x86::store_float(FORWARD_SCALE - SCALE_TIMER, x86::FIRST_FLOAT),
            x86::store_float(RIGHT_SCALE - SCALE_TIMER, x86::SECOND_FLOAT),
        ];
        let Some(at) = scale.windows(timer.len()).position(|w| w == timer) else {
            return false;
        };
        let after = &scale[at + timer.len()..];
        stores.iter().all(|store| contains(after, store))
    }
}

/// `or dword ptr [this+HELD], bit`: a press setting its button's bit.
fn or_bits(bit: u32) -> Vec<u8> {
    x86::or_dword(shape::HELD, bit)
}

/// `and dword ptr [this+HELD], !bit`: a release clearing its button's bit.
fn and_not_bits(bit: u32) -> Vec<u8> {
    x86::and_dword(shape::HELD, !bit)
}

fn contains(code: &[u8], part: &[u8]) -> bool {
    code.windows(part.len()).any(|w| w == part)
}

/// The rva of the input's vtable among a NextBot player's `tables` ((rva, offset) pairs, as
/// `Image::vtables` gives them), held to what the binding presses: at `OFFSET`, `SLOTS` long,
/// each button's press setting its bit in the word at `BUTTONS` and its release clearing it,
/// AltFire's passing on to Melee's, and SetButtonScale keeping its two scales. Or why not.
pub fn check(
    tables: &[(usize, usize)],
    slots: impl Fn(usize) -> Vec<usize>,
    code: impl Fn(usize, usize) -> Option<Vec<u8>>,
) -> Result<usize, String> {
    let table_at = |offset: usize| {
        tables
            .iter()
            .find(|table| table.1 == offset)
            .map(|table| table.0)
            .ok_or_else(|| format!("NextBotPlayer has no vtable at +{offset:#x}"))
    };
    let rva = table_at(OFFSET)?;
    let player = slots(table_at(0)?);
    let found = slots(rva);
    if found.len() != SLOTS {
        return Err(format!(
            "INextBotPlayerInput has {} slots, not {SLOTS}",
            found.len()
        ));
    }
    let body = |slot: usize| shape::body(&code, found[slot]);
    let holds = |slot: usize, at: usize, bytes: &[u8]| {
        body(slot)
            .and_then(|body| code(body, at + bytes.len()))
            .is_some_and(|code| code.get(at..at + bytes.len()) == Some(bytes))
    };
    for b in BUTTONS_PRESSED {
        if !holds(b.press, shape::PRESS_AT, &or_bits(b.bit)) {
            return Err(format!(
                "Press{}Button no longer sets {:#x} at +{BUTTONS}",
                b.name, b.bit
            ));
        }
        if !holds(b.release, shape::RELEASE_AT, &and_not_bits(b.bit)) {
            return Err(format!(
                "Release{}Button no longer clears {:#x} at +{BUTTONS}",
                b.name, b.bit
            ));
        }
    }
    let passes_on = |from: usize, to: usize| {
        matches!((body(from), body(to)), (Some(from), Some(target))
            if shape::passes_on(&code, from, to, target, &player))
    };
    if !passes_on(ALT_FIRE.press, MELEE.press) || !passes_on(ALT_FIRE.release, MELEE.release) {
        return Err("AltFire's slots no longer pass on to Melee's".into());
    }
    if !body(SET_BUTTON_SCALE).is_some_and(|body| shape::keeps_scales(&code, body)) {
        return Err(format!(
            "SetButtonScale no longer keeps its scales at +{FORWARD_SCALE:#x} and +{RIGHT_SCALE:#x}"
        ));
    }
    Ok(rva)
}

/// `check` over the binary.
pub fn read(image: &Image) -> Result<usize, String> {
    let tables = image.vtables(PLAYER_CLASS).map_err(|e| format!("{e:?}"))?;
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
    const PLAYER: usize = 0x7000;
    /// Where the fixture's player has PressMeleeButton in its own vtable, ReleaseMeleeButton
    /// after it (server.so's 588 and 589).
    const PLAYER_MELEE: usize = 588;

    fn tables() -> Vec<(usize, usize)> {
        vec![(PLAYER, 0), (0x7800, 0x32C0), (INPUT, OFFSET)]
    }

    /// Each slot's code at its own rva: 0x100 apart.
    fn at(slot: usize) -> usize {
        0x100 * (slot + 1)
    }

    /// Where a slot's function is: the slot itself under MSVC, past its thunk under GCC.
    fn body_at(slot: usize) -> usize {
        if cfg!(engine = "linux64") {
            at(slot) + 0x40
        } else {
            at(slot)
        }
    }

    fn slots(rva: usize) -> Vec<usize> {
        match rva {
            INPUT => (0..SLOTS).map(at).collect(),
            PLAYER => {
                let mut player = vec![0x50; PLAYER_MELEE + 2];
                player[PLAYER_MELEE] = body_at(MELEE.press);
                player[PLAYER_MELEE + 1] = body_at(MELEE.release);
                player
            }
            _ => vec![],
        }
    }

    /// A slot's function as MSVC's binary has it: a press's prologue then its OR, a release's
    /// AND first, AltFire's jumps, and SetButtonScale's prologue then its stores.
    #[cfg(not(engine = "linux64"))]
    fn function(slot: usize) -> Vec<u8> {
        const PROLOGUE: [u8; 6] = [0x40, 0x53, 0x48, 0x83, 0xEC, 0x30];
        if let Some(b) = BUTTONS_PRESSED.iter().find(|b| b.press == slot) {
            return [&PROLOGUE[..], &or_bits(b.bit), &[0x48, 0x8D]].concat();
        }
        if let Some(b) = BUTTONS_PRESSED.iter().find(|b| b.release == slot) {
            return [and_not_bits(b.bit), vec![0xC7, 0x41]].concat();
        }
        match slot {
            2 => x86::jump_through_vtable(4).to_vec(),
            3 => x86::jump_through_vtable(5).to_vec(),
            SET_BUTTON_SCALE => [
                &[0x40, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x8D, 0x59, 0x68][..],
                &x86::store_float(FORWARD_SCALE, x86::FIRST_FLOAT),
                &x86::store_float(RIGHT_SCALE, x86::SECOND_FLOAT),
            ]
            .concat(),
            _ => vec![0xCC; 16],
        }
    }

    /// A slot's function as GCC's binary has it: a press's prologue then its OR, a release's
    /// AND after `push rbp`, AltFire's framed jumps through the player's vtable, and
    /// SetButtonScale moving on to its timer then its stores.
    #[cfg(engine = "linux64")]
    fn function(slot: usize) -> Vec<u8> {
        const PROLOGUE: [u8; 17] = [
            0x55, 0x48, 0x89, 0xE5, 0x53, 0x48, 0x89, 0xFB, 0x48, 0x83, 0xEC, 0x18, 0xF3, 0x0F,
            0x11, 0x45, 0xEC,
        ];
        let pass_on = |to: usize| {
            let mut code = vec![
                0x48, 0x8B, 0x07, 0x55, 0x48, 0x89, 0xE5, 0x5D, 0x48, 0x8B, 0x80,
            ];
            code.extend((to as u32 * 8).to_le_bytes());
            code.extend([0xFF, 0xE0]);
            code
        };
        if let Some(b) = BUTTONS_PRESSED.iter().find(|b| b.press == slot) {
            return [&PROLOGUE[..], &or_bits(b.bit), &[0x48, 0x8D]].concat();
        }
        if let Some(b) = BUTTONS_PRESSED.iter().find(|b| b.release == slot) {
            return [vec![0x55], and_not_bits(b.bit), vec![0x48, 0x89, 0xE5]].concat();
        }
        match slot {
            2 => pass_on(PLAYER_MELEE),
            3 => pass_on(PLAYER_MELEE + 1),
            SET_BUTTON_SCALE => [
                &[0x55, 0x48, 0x89, 0xE5, 0x53, 0x48, 0x89, 0xFB][..],
                &x86::advance_this(OFFSET + SCALE_TIMER),
                &[0x48, 0x83, 0xEC, 0x08],
                &x86::store_float(RIGHT_SCALE - SCALE_TIMER, x86::SECOND_FLOAT),
                &x86::store_float(FORWARD_SCALE - SCALE_TIMER, x86::FIRST_FLOAT),
            ]
            .concat(),
            _ => vec![0xCC; 16],
        }
    }

    /// GCC's thunk at `rva` to the function 0x40 past it, taking `offset` off `this`.
    #[cfg(engine = "linux64")]
    fn thunk(offset: usize) -> Vec<u8> {
        let mut code = vec![0x48, 0x81, 0xEF];
        code.extend((offset as u32).to_le_bytes());
        code.push(0xE9);
        code.extend((0x40u32 - 12).to_le_bytes());
        code
    }

    fn padded(mut bytes: Vec<u8>, len: usize) -> Option<Vec<u8>> {
        bytes.resize(bytes.len().max(len), 0xCC);
        Some(bytes[..len].to_vec())
    }

    #[cfg(not(engine = "linux64"))]
    fn code(rva: usize, len: usize) -> Option<Vec<u8>> {
        padded(function((rva / 0x100).checked_sub(1)?), len)
    }

    #[cfg(engine = "linux64")]
    fn code(rva: usize, len: usize) -> Option<Vec<u8>> {
        let slot = (rva / 0x100).checked_sub(1)?;
        match rva % 0x100 {
            0 => padded(thunk(OFFSET), len),
            0x40 => padded(function(slot), len),
            _ => None,
        }
    }

    #[test]
    fn test_check_finds_the_input_vtable_at_its_offset() {
        assert_eq!(check(&tables(), slots, code), Ok(INPUT));
    }

    #[test]
    #[cfg(not(engine = "linux64"))]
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
    #[cfg(engine = "linux64")]
    fn test_or_bits_and_and_not_bits_as_gcc_encodes_them() {
        assert_eq!(
            or_bits(0x1),
            [0x83, 0x8F, 0xA8, 0x33, 0x00, 0x00, 0x01],
            "server.so's PressFireButton: or dword ptr [rdi + 0x33a8], 1"
        );
        assert_eq!(
            and_not_bits(0x1),
            [0x83, 0xA7, 0xA8, 0x33, 0x00, 0x00, 0xFE],
            "its ReleaseFireButton"
        );
        assert_eq!(
            or_bits(0x800),
            [0x81, 0x8F, 0xA8, 0x33, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00],
            "its PressMeleeButton"
        );
        assert_eq!(
            and_not_bits(0x20000),
            [0x81, 0xA7, 0xA8, 0x33, 0x00, 0x00, 0xFF, 0xFF, 0xFD, 0xFF],
            "its ReleaseWalkButton"
        );
    }

    /// A thunk taking another offset off `this` is another base's: no slot of it is read as
    /// the input's.
    #[test]
    #[cfg(engine = "linux64")]
    fn test_check_refuses_a_thunk_for_another_offset() {
        let other = |rva: usize, len: usize| {
            if rva == at(PRESS_FIRE) {
                padded(thunk(OFFSET - 8), len)
            } else {
                code(rva, len)
            }
        };
        assert!(check(&tables(), slots, other)
            .unwrap_err()
            .contains("PressFireButton"));
    }

    /// AltFire jumping through the player's vtable at a slot that is not Melee's passes on to
    /// something else.
    #[test]
    #[cfg(engine = "linux64")]
    fn test_check_refuses_alt_fire_passing_on_to_another_slot() {
        let moved = |rva: usize| {
            let mut found = slots(rva);
            if rva == PLAYER {
                found.swap(PLAYER_MELEE, PLAYER_MELEE + 1);
            }
            found
        };
        assert!(check(&tables(), moved, code)
            .unwrap_err()
            .contains("AltFire"));
    }

    #[test]
    fn test_check_refuses_a_player_without_one_or_with_other_slots() {
        let none = vec![(0x7000, 0)];
        assert!(check(&none, slots, code)
            .unwrap_err()
            .contains(&format!("no vtable at +{OFFSET:#x}")));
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
            if rva == body_at(jump.press) {
                let mut bytes = function(jump.press);
                // its immediate: the bit it sets
                bytes[shape::PRESS_AT + or_bits(jump.bit).len() - 1] = 0x40;
                padded(bytes, len)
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
        let Some(binary) = crate::memory::image::ServerBinary::find() else {
            return;
        };
        let image = binary.image();
        let rva = read(&image).unwrap();
        assert_eq!(image.slots(rva).len(), SLOTS);
    }

    #[test]
    fn test_layout_is_the_built_engines() {
        let offset = if cfg!(engine = "linux64") {
            0x33A0
        } else {
            0x3348
        };
        assert_eq!(
            (
                OFFSET,
                SLOTS,
                BUTTONS,
                SCALE_TIMER,
                FORWARD_SCALE,
                RIGHT_SCALE
            ),
            (offset, 25, 8, 0x68, 0x74, 0x78)
        );
    }
}
