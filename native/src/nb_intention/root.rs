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

use crate::memory::layout::{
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
    use crate::memory::image::Image;
    use crate::memory::layout::{
        ACTION_CLASS, INTENTION_CLASS, INTENTION_RESET, RESET_SCAN, ROOT_CLASS,
    };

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
        let Some(bytes) = crate::memory::image::server_dll() else {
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
            crate::memory::layout::INTENTION_SLOTS
        );
        let reset = image.slots(intention[0].0)[INTENTION_RESET];
        assert!(image.loads_address(reset, RESET_SCAN, root[0].0));
    }

    /// The events the binding answers are named by the SDK's order; the twelve CLuaBehaviour
    /// overrides are the GMod hooks' events at those very slots, which pins the order.
    #[test]
    fn test_the_event_slots_are_the_handlers_gmod_overrides() {
        use crate::memory::layout::*;
        assert_eq!(
            LUA_HANDLERS,
            [
                ON_LEAVE_GROUND,
                ON_LAND_ON_GROUND,
                ON_CONTACT,
                ON_STUCK,
                ON_UNSTUCK,
                ON_IGNITE,
                ON_INJURED,
                ON_KILLED,
                ON_OTHER_KILLED,
                ON_SIGHT,
                ON_LOST_SIGHT,
                ON_NAV_AREA_CHANGED
            ]
        );
        for slot in [
            ON_MOVE_TO_SUCCESS,
            ON_MOVE_TO_FAILURE,
            ON_SOUND,
            ON_WEAPON_FIRED,
            ON_PICK_UP,
            ON_DROP,
        ] {
            assert!(
                slot > INITIAL_CONTAINED && slot < ON_COMMAND_STRING,
                "slot {slot}"
            );
        }
    }

    /// ILocomotion's slots as LOCOMOTION_METHODS names them: its count, and each slot whose code
    /// is recognisable: an empty body, a constant, a field read.
    #[test]
    fn test_ilocomotion_is_laid_out_as_named() {
        use crate::memory::layout::{locomotion_slot, LOCOMOTION_CLASS, LOCOMOTION_SLOTS};
        let Some(bytes) = crate::memory::image::server_dll() else {
            return;
        };
        let image = Image::parse(&bytes, None).unwrap();
        let slots = image.slots(image.vtables(LOCOMOTION_CLASS).unwrap()[0].0);
        assert_eq!(slots.len(), LOCOMOTION_SLOTS);
        let code = |name: &str| {
            image
                .code(slots[locomotion_slot(name).unwrap()], 9)
                .unwrap()
        };
        // `{ }`, returning nothing: ret 0
        for name in ["JumpAcrossGap", "Jump", "SetDesiredLean"] {
            assert_eq!(&code(name)[..3], &[0xc2, 0x00, 0x00], "{name}");
        }
        // `return false` / `return true`
        assert_eq!(
            &code("IsAbleToAutoCenterOnLadder")[..3],
            &[0x32, 0xc0, 0xc3]
        );
        assert_eq!(&code("ShouldCollideWith")[..3], &[0xb0, 0x01, 0xc3]);
        assert_eq!(&code("GModExtra")[..3], &[0xb0, 0x01, 0xc3]);
        // the speeds and heights a plain ILocomotion has: 0.0 (xorps xmm0, xmm0; ret)
        for name in [
            "GetStepHeight",
            "GetMaxJumpHeight",
            "GetDeathDropHeight",
            "GetRunSpeed",
            "GetWalkSpeed",
        ] {
            assert_eq!(&code(name)[..4], &[0x0f, 0x57, 0xc0, 0xc3], "{name}");
        }
        // a constant: GetSpeedLimit's 1000, GetTraversableSlopeLimit's (movss xmm0, [rip+x]; ret)
        for name in ["GetSpeedLimit", "GetTraversableSlopeLimit"] {
            assert_eq!(&code(name)[..4], &[0xf3, 0x0f, 0x10, 0x05], "{name}");
            assert_eq!(code(name)[8], 0xc3, "{name}");
        }
        // IsStuck reads its flag: movzx eax, byte [rcx+disp8]; ret
        assert_eq!(&code("IsStuck")[..3], &[0x0f, 0xb6, 0x41]);
        assert_eq!(locomotion_slot("Approach"), Some(46));
        assert_eq!(locomotion_slot("StuckMonitor"), Some(LOCOMOTION_SLOTS - 1));
        assert_eq!(locomotion_slot("NoSuchMethod"), None);
    }

    /// An entity's handle is its primary vtable's third slot, `lea rax, [rcx+disp32]; ret`, on
    /// CBaseEntity and the classes the binding meets.
    #[test]
    fn test_every_entity_class_answers_its_handle_at_the_same_slot() {
        let Some(bytes) = crate::memory::image::server_dll() else {
            return;
        };
        let image = Image::parse(&bytes, None).unwrap();
        let mut handles = Vec::new();
        for class in [
            ".?AVCBaseEntity@@",
            crate::memory::layout::BOT_CLASS,
            crate::memory::layout::PLAYER_CLASS,
        ] {
            let tables = image.vtables(class).unwrap();
            let slot = image.slots(tables[0].0)[crate::memory::layout::ENTITY_REF_EHANDLE];
            let code = image.code(slot, 8).unwrap();
            assert_eq!(
                &code[..3],
                &[0x48, 0x8d, 0x81],
                "{class}: lea rax, [rcx+disp32]"
            );
            assert_eq!(code[7], 0xc3, "{class}: ret");
            handles.push(slot);
        }
        assert!(
            handles.windows(2).all(|pair| pair[0] == pair[1]),
            "one function for all"
        );
    }
}
