//! The root a NextBot adopts in place of GMod's CLuaBehaviour (`engine.SetupNextBot2`): an Action of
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

use crate::memory::image::Image;
use crate::memory::layout::{
    ACTION_SLOTS, DESTRUCTOR, GET_NAME, INITIAL_CONTAINED, ON_COMMAND_STRING, ON_CONTACT, ON_END,
    ON_IGNITE, ON_INJURED, ON_KILLED, ON_LAND_ON_GROUND, ON_LEAVE_GROUND, ON_LOST_SIGHT,
    ON_NAV_AREA_CHANGED, ON_OTHER_KILLED, ON_RESUME, ON_SIGHT, ON_START, ON_STUCK, ON_SUSPEND,
    ON_UNSTUCK, UPDATE,
};
use nextbot2_api::memory::platform::DELETING_DESTRUCTOR;

/// CLuaBehaviour's handlers, which call the bot's `NEXTBOT` hooks: OnLeaveGround,
/// OnLandOnGround, OnContact, OnStuck, OnUnStuck, OnIgnite, OnInjured, OnKilled,
/// OnOtherKilled, OnSight (OnEntitySight), OnLostSight (OnEntitySightLost), OnNavAreaChanged.
pub const LUA_HANDLERS: [usize; 12] = [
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
    ON_NAV_AREA_CHANGED,
];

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

/// How far into a destructor of CLuaBehaviour's its pass to Action's is looked for: it sets
/// its two vtables first (0x1A bytes in GMod's linux64 build 27328237, 0x21 when it frees).
const DESTRUCTOR_SCAN: usize = 0x30;

/// Whether CLuaBehaviour destroys nothing of its own, by its slots (`root`) and Action's
/// (`action`) as read from `image`. MSVC gives a class with nothing to destroy its base's
/// destructor, so the slot is Action's own. Under Itanium every class has its own pair, which
/// set its vtables and pass on to the base's complete one: each must reach Action's.
pub fn destroys_as_action(image: &Image, action: &[usize], root: &[usize]) -> bool {
    let (Some(&base), Some(complete), Some(deleting)) = (
        action.get(DESTRUCTOR),
        root.get(DESTRUCTOR),
        root.get(DELETING_DESTRUCTOR),
    ) else {
        return false;
    };
    if DELETING_DESTRUCTOR == DESTRUCTOR {
        return *complete == base;
    }
    [complete, deleting]
        .iter()
        .all(|own| image.passes_on_to(**own, DESTRUCTOR_SCAN, base))
}

/// The longest function `folded` reads as one of Action's stubs (they are 0x26 bytes in
/// GMod's linux64 build 27328237: an EventDesiredResult of "continue" written and returned).
const STUB_SPAN: usize = 0x40;

/// The function at `rva` to its return, if it is short and position-independent: no call,
/// jump or RIP-relative load, whose bytes would mean something else at another address.
fn stub<'a>(image: &'a Image, rva: usize) -> Option<&'a [u8]> {
    let code = image.code(rva, STUB_SPAN)?;
    let body = &code[..=code.iter().position(|byte| *byte == 0xC3)?];
    let fixed = crate::memory::image::relative_targets(body, rva).is_empty()
        && crate::memory::image::lea_targets(body, rva).is_empty();
    fixed.then_some(body)
}

/// CLuaBehaviour's slots (`root`) with each that is byte for byte Action's own function
/// (`action`) given as Action's. CLuaBehaviour's source overrides every event to GMod's
/// `OnDrop`, most with the base's own body: MSVC's linker folds those into the base's, so
/// win64's vtable shows only the overrides that do something, and GCC's keeps a copy of each,
/// which this folds as that linker does.
pub fn folded(image: &Image, action: &[usize], root: &[usize]) -> Vec<usize> {
    root.iter()
        .zip(action)
        .map(
            |(own, base)| match (stub(image, *own), stub(image, *base)) {
                (Some(a), Some(b)) if a == b => *base,
                _ => *own,
            },
        )
        .collect()
}

/// Holds CLuaBehaviour's slots (`root`, `folded`) to Action<CLuaNextBot>'s (`action`), both
/// as read from the binary: as many, and differing exactly at the handlers and lifecycle read above.
/// A GMod update that overrides any other slot, or gives CLuaBehaviour something of its own
/// to destroy (`destroys_as_action` is false: fields to free), is refused by name, so the
/// binding is not made over it.
pub fn check(action: &[usize], root: &[usize], destroys_as_action: bool) -> Result<(), String> {
    if action.len() != ACTION_SLOTS || root.len() != ACTION_SLOTS {
        return Err(format!(
            "CLuaBehaviour has {} slots and Action<CLuaNextBot> {}, not {ACTION_SLOTS}",
            root.len(),
            action.len()
        ));
    }
    if !destroys_as_action {
        return Err("CLuaBehaviour has a destructor of its own: it has fields".into());
    }
    for slot in DELETING_DESTRUCTOR + 1..ACTION_SLOTS {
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
        assert_eq!(check(&action, &root, true), Ok(()));
    }

    #[test]
    fn test_check_refuses_a_slot_overridden_since() {
        let (action, mut root) = read();
        root[ON_END] = 0xDEAD;
        let why = check(&action, &root, true).unwrap_err();
        assert!(why.contains(&format!("overrides slot {ON_END}")), "{why}");
    }

    #[test]
    fn test_check_refuses_a_handler_no_longer_overridden() {
        let (action, mut root) = read();
        root[ON_INJURED] = action[ON_INJURED];
        let why = check(&action, &root, true).unwrap_err();
        assert!(
            why.contains(&format!("no longer overrides slot {ON_INJURED}")),
            "{why}"
        );
    }

    #[test]
    fn test_check_refuses_a_destructor_of_its_own() {
        let (action, root) = read();
        assert!(check(&action, &root, false).unwrap_err().contains("fields"));
    }

    #[test]
    fn test_check_refuses_another_count() {
        let (action, root) = read();
        assert!(check(&action, &root[..ACTION_SLOTS - 1], true).is_err());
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
        let Some(binary) = crate::memory::image::ServerBinary::find() else {
            return;
        };
        let image = binary.image();
        let action = image.vtables(ACTION_CLASS).unwrap();
        let root = image.vtables(ROOT_CLASS).unwrap();
        let (action_slots, root_slots) = (image.slots(action[0].0), image.slots(root[0].0));
        let plain = destroys_as_action(&image, &action_slots, &root_slots);
        let root_slots = folded(&image, &action_slots, &root_slots);
        assert_eq!(check(&action_slots, &root_slots, plain), Ok(()));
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

    /// The same of GMod's linux64 server.so, in GCC's code: each stub keeps its frame pointer
    /// around the one instruction it is.
    #[test]
    #[cfg(engine = "linux64")]
    fn test_ilocomotion_is_laid_out_as_named_in_gccs_code() {
        use crate::memory::layout::{
            locomotion_slot, LOCOMOTION_CLASS, LOCOMOTION_FIRST, LOCOMOTION_SLOTS,
        };
        use crate::memory::x86;
        let Some(binary) = crate::memory::image::ServerBinary::find() else {
            return;
        };
        let image = binary.image();
        let slots = image.slots(image.vtables(LOCOMOTION_CLASS).unwrap()[0].0);
        assert_eq!(slots.len(), LOCOMOTION_SLOTS);
        let only = |name: &str, instructions: &[&[u8]]| {
            image.is_only(slots[locomotion_slot(name).unwrap()], instructions)
        };
        for name in ["JumpAcrossGap", "Jump", "SetDesiredLean"] {
            assert!(only(name, &[]), "{name} is empty");
        }
        // `return false` (xor eax, eax) / `return true`
        assert!(only("IsAbleToAutoCenterOnLadder", &[&[0x31, 0xC0]]));
        assert!(only("ShouldCollideWith", &[x86::TRUE]));
        assert!(only("GModExtra", &[x86::TRUE]));
        // the speeds and heights a plain ILocomotion has: 0.0 (xorps xmm0, xmm0)
        for name in [
            "GetStepHeight",
            "GetMaxJumpHeight",
            "GetDeathDropHeight",
            "GetRunSpeed",
            "GetWalkSpeed",
        ] {
            assert!(only(name, &[&[0x0F, 0x57, 0xC0]]), "{name}");
        }
        // a constant: movss xmm0, [rip + x], after the frame's push
        for name in ["GetSpeedLimit", "GetTraversableSlopeLimit"] {
            let code = image
                .code(slots[locomotion_slot(name).unwrap()], 5)
                .unwrap();
            assert_eq!(code, [0x55, 0xF3, 0x0F, 0x10, 0x05], "{name}");
        }
        // IsStuck reads its flag: movzx eax, byte [rdi + disp8]
        let stuck = image
            .code(slots[locomotion_slot("IsStuck").unwrap()], 7)
            .unwrap();
        assert_eq!(&stuck[4..7], &[0x0F, 0xB6, 0x47]);
        // the two past GMod's extra are functions, not stubs
        for name in ["AdjustPosture", "StuckMonitor"] {
            assert!(!only(name, &[]) && !only(name, &[x86::TRUE]), "{name}");
        }
        assert_eq!(locomotion_slot("Approach"), Some(LOCOMOTION_FIRST));
        assert_eq!(locomotion_slot("StuckMonitor"), Some(LOCOMOTION_SLOTS - 1));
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
            crate::memory::layout::BASE_ENTITY_CLASS,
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
