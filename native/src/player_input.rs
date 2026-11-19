//! A bot player's `INextBotPlayerInput`: the buttons NextBotPlayer<CGMOD_Player> presses for
//! itself, a subobject of the player at `OFFSET` (docs/gmod-player-bot.md). Its slots are the
//! SDK's; each button's press ORs the button's bit into a word at the subobject's `+BUTTONS`
//! and starts its timer, which the player's `PhysicsSimulate` reads back each tick into the
//! command it runs.
//!
//! Nothing here calls the engine: what the binary must hold for the binding to press a button
//! (`check`), read at bind; the binding's calls are `engine.PressFireButton` and
//! `engine.ReleaseFireButton` (`engine.rs`), refused where `check` was.

use crate::image::Image;
use crate::layout::PLAYER_CLASS;

/// Where `INextBotPlayerInput` sits in a NextBot player.
pub const OFFSET: usize = 0x3348;
/// Its vtable's slots, the SDK's (slot 24 `SetButtonScale`).
pub const SLOTS: usize = 25;
/// Where the pressed buttons' word sits in it (the player's `+0x3350`).
pub const BUTTONS: usize = 8;
/// `IN_ATTACK`, the bit `PressFireButton` sets.
pub const IN_ATTACK: u32 = 1;
/// `PressFireButton(float duration)`.
pub const PRESS_FIRE: usize = 0;
/// `ReleaseFireButton()`.
pub const RELEASE_FIRE: usize = 1;

/// `or dword ptr [rcx+8], 1`: PressFireButton setting IN_ATTACK, after its prologue.
const PRESS_FIRE_SETS: (usize, [u8; 4]) = (6, [0x83, 0x49, 0x08, 0x01]);
/// `and dword ptr [rcx+8], 0xFFFFFFFE`: ReleaseFireButton clearing it, its first instruction.
const RELEASE_FIRE_CLEARS: (usize, [u8; 4]) = (0, [0x83, 0x61, 0x08, 0xFE]);

/// The rva of the input's vtable among a NextBot player's `tables` ((rva, offset) pairs, as
/// `Image::vtables` gives them), held to what the binding presses: at `OFFSET`, `SLOTS` long,
/// slot 0 setting IN_ATTACK in the word at `BUTTONS` and slot 1 clearing it. Or why not.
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
    let holds = |slot: usize, (at, bytes): (usize, [u8; 4])| {
        code(found[slot], at + bytes.len())
            .is_some_and(|code| code.get(at..at + bytes.len()) == Some(&bytes[..]))
    };
    if !holds(PRESS_FIRE, PRESS_FIRE_SETS) {
        return Err("PressFireButton no longer sets IN_ATTACK at +8".into());
    }
    if !holds(RELEASE_FIRE, RELEASE_FIRE_CLEARS) {
        return Err("ReleaseFireButton no longer clears IN_ATTACK at +8".into());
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
    const PRESS: usize = 0x100;
    const RELEASE: usize = 0x200;

    fn tables() -> Vec<(usize, usize)> {
        vec![(0x7000, 0), (0x7800, 0x32C0), (INPUT, OFFSET)]
    }

    fn slots(rva: usize) -> Vec<usize> {
        if rva != INPUT {
            return vec![];
        }
        let mut slots = vec![0x900; SLOTS];
        slots[PRESS_FIRE] = PRESS;
        slots[RELEASE_FIRE] = RELEASE;
        slots
    }

    /// The binary's own bytes for the two slots (server.dll, 2026.04.29).
    fn code(rva: usize, len: usize) -> Option<Vec<u8>> {
        let bytes: &[u8] = match rva {
            PRESS => &[
                0x40, 0x53, 0x48, 0x83, 0xEC, 0x30, 0x83, 0x49, 0x08, 0x01, 0x48, 0x8D,
            ],
            RELEASE => &[0x83, 0x61, 0x08, 0xFE, 0xC7, 0x41, 0x14, 0x00],
            _ => &[0xCC; 16],
        };
        bytes.get(..len).map(<[u8]>::to_vec)
    }

    #[test]
    fn test_check_finds_the_input_vtable_at_its_offset() {
        assert_eq!(check(&tables(), slots, code), Ok(INPUT));
    }

    #[test]
    fn test_check_refuses_a_player_without_one_or_with_other_slots() {
        let none = vec![(0x7000, 0)];
        assert!(check(&none, slots, code)
            .unwrap_err()
            .contains("no vtable at +0x3348"));
        let short = |_: usize| vec![PRESS, RELEASE];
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
        let unpressing =
            |rva: usize, len: usize| if rva == RELEASE { None } else { code(rva, len) };
        assert!(check(&tables(), slots, unpressing)
            .unwrap_err()
            .contains("ReleaseFireButton"));
    }

    #[test]
    fn test_read_holds_the_running_binary() {
        let Some(bytes) = crate::image::server_dll() else {
            return;
        };
        let image = Image::parse(&bytes, None).unwrap();
        let rva = read(&image).unwrap();
        assert_eq!(image.slots(rva).len(), SLOTS);
    }
}
