//! The root a NextBot adopts in place of GMod's CLuaBehaviour (`engine.Adopt`): an Action of
//! ours at the top of the bot's Behavior, whose lifecycle is a Lua table's (its start,
//! update, end, suspend and resume, what it contains, the events Lua sends) and whose
//! handlers for the events GMod raises as `NEXTBOT` hooks stay CLuaBehaviour's own, so
//! `ENT:OnInjured`, `ENT:OnKilled` and the rest fire as on any GMod NextBot. What it drops is
//! CLuaBehaviour's `BehaveStart` and `BehaveUpdate`: the coroutine's way in.
//!
//! This is sound only while CLuaBehaviour is what it was read as in GMod's x64 server.dll
//! (build 25375525): an Action with no fields of its own (`CLuaNextBotIntention::Reset`
//! allocates it 0x68 bytes, `sizeof(Action)`), so its handlers read nothing past the Action
//! of ours they are called on, and with Action's own destructor. `check` holds a running
//! binary to that, slot by slot, before the binding is made.

use crate::layout::{
    ACTION_SLOTS, DESTRUCTOR, GET_NAME, INITIAL_CONTAINED, ON_COMMAND_STRING, ON_END, ON_RESUME,
    ON_START, ON_SUSPEND, UPDATE,
};

/// CLuaBehaviour's handlers, which call the bot's `NEXTBOT` hooks: OnLeaveGround,
/// OnLandOnGround, OnContact, OnStuck, OnUnStuck, OnIgnite, OnInjured, OnKilled,
/// OnOtherKilled, OnSight (OnEntitySight), OnLostSight (OnEntitySightLost), OnNavAreaChanged.
pub const LUA_HANDLERS: [usize; 12] = [51, 52, 53, 56, 57, 62, 63, 64, 65, 66, 67, 71];

/// The rest of what CLuaBehaviour overrides: its name, and its OnStart and Update, which call
/// `BehaveStart` and `BehaveUpdate`. The root answers these itself.
pub const LUA_LIFECYCLE: [usize; 3] = [GET_NAME, ON_START, UPDATE];

/// The slots the root answers with the binding's own hooks, over CLuaBehaviour's.
pub const OURS: [usize; 9] = [
    DESTRUCTOR,
    GET_NAME,
    ON_START,
    UPDATE,
    ON_END,
    ON_SUSPEND,
    ON_RESUME,
    INITIAL_CONTAINED,
    ON_COMMAND_STRING,
];

/// Holds CLuaBehaviour's slots (`root`) to Action<CLuaNextBot>'s (`action`), both as read
/// from the binary: as many, and differing exactly at the handlers and lifecycle read above.
/// A GMod update that overrides any other slot, or gives CLuaBehaviour a destructor of its
/// own (fields to free), is refused by name, so the binding is not made over it.
pub fn check(action: &[usize], root: &[usize]) -> Result<(), String> {
    if action.len() != ACTION_SLOTS || root.len() != ACTION_SLOTS {
        return Err(format!(
            "CLuaBehaviour has {} slots and Action<CLuaNextBot> {}, not {ACTION_SLOTS}",
            root.len(),
            action.len()
        ));
    }
    if root[DESTRUCTOR] != action[DESTRUCTOR] {
        return Err("CLuaBehaviour has a destructor of its own: it has fields".into());
    }
    for slot in 0..ACTION_SLOTS {
        let expected = LUA_HANDLERS.contains(&slot) || LUA_LIFECYCLE.contains(&slot);
        let overridden = root[slot] != action[slot];
        if overridden != expected {
            return Err(format!(
                "CLuaBehaviour {} slot {slot}, which it was read {}",
                if overridden {
                    "overrides"
                } else {
                    "no longer overrides"
                },
                if expected { "to override" } else { "to leave" }
            ));
        }
    }
    Ok(())
}

/// The root's vtable: CLuaBehaviour's slots (`root`), each in `ours` (slot, address) replaced.
pub fn compose(root: &[usize], ours: &[(usize, usize)]) -> Box<[usize]> {
    let mut slots: Box<[usize]> = root.into();
    for &(slot, address) in ours {
        slots[slot] = address;
    }
    slots
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::Image;
    use crate::layout::{ACTION_CLASS, INTENTION_CLASS, INTENTION_RESET, RESET_SCAN, ROOT_CLASS};

    /// Action's slots, and CLuaBehaviour's as read: the same but at the slots it overrides.
    fn read() -> (Vec<usize>, Vec<usize>) {
        let action: Vec<usize> = (0..ACTION_SLOTS).map(|i| 0x1000 + i).collect();
        let mut root = action.clone();
        for slot in LUA_HANDLERS.iter().chain(LUA_LIFECYCLE.iter()) {
            root[*slot] = 0x9000 + slot;
        }
        (action, root)
    }

    #[test]
    fn test_check_accepts_clua_behaviour_as_read() {
        let (action, root) = read();
        assert_eq!(check(&action, &root), Ok(()));
    }

    #[test]
    fn test_check_refuses_a_slot_overridden_since() {
        let (action, mut root) = read();
        root[ON_END] = 0xDEAD;
        let why = check(&action, &root).unwrap_err();
        assert!(why.contains(&format!("overrides slot {ON_END}")), "{why}");
    }

    #[test]
    fn test_check_refuses_a_handler_no_longer_overridden() {
        let (action, mut root) = read();
        root[63] = action[63];
        let why = check(&action, &root).unwrap_err();
        assert!(why.contains("no longer overrides slot 63"), "{why}");
    }

    #[test]
    fn test_check_refuses_a_destructor_of_its_own() {
        let (action, mut root) = read();
        root[DESTRUCTOR] = 0xBEEF;
        assert!(check(&action, &root).unwrap_err().contains("fields"));
    }

    #[test]
    fn test_check_refuses_another_count() {
        let (action, root) = read();
        assert!(check(&action, &root[..ACTION_SLOTS - 1]).is_err());
    }

    #[test]
    fn test_compose_keeps_the_handlers_and_takes_ours() {
        let (_, root) = read();
        let ours: Vec<(usize, usize)> = OURS.iter().map(|&slot| (slot, 0x7000 + slot)).collect();
        let composed = compose(&root, &ours);
        for slot in OURS {
            assert_eq!(composed[slot], 0x7000 + slot, "ours at {slot}");
        }
        for slot in LUA_HANDLERS {
            assert_eq!(
                composed[slot], root[slot],
                "CLuaBehaviour's handler at {slot}"
            );
        }
    }

    #[test]
    fn test_ours_never_takes_a_handler() {
        for slot in OURS {
            assert!(!LUA_HANDLERS.contains(&slot), "slot {slot}");
        }
    }

    /// The running build, when this machine has it: CLuaBehaviour is as read, and the
    /// intention's Reset is what builds one (what unloading leans on).
    #[test]
    fn test_check_holds_against_the_servers_binary() {
        let Some(bytes) = crate::image::server_dll() else {
            return;
        };
        let image = Image::parse(&bytes, None).unwrap();
        let action = image.vtables(ACTION_CLASS).unwrap();
        let root = image.vtables(ROOT_CLASS).unwrap();
        assert_eq!(
            check(&image.slots(action[0].0), &image.slots(root[0].0)),
            Ok(())
        );
        let intention = image.vtables(INTENTION_CLASS).unwrap();
        // main_nextbot copies all of it for a bot's legs
        assert_eq!(
            image.slots(intention[0].0).len(),
            crate::layout::INTENTION_SLOTS
        );
        let reset = image.slots(intention[0].0)[INTENTION_RESET];
        assert!(image.loads_address(reset, RESET_SCAN, root[0].0));
    }
}
