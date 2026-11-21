//! Where each `Hook` an act may answer sits in Action<CLuaNextBot>'s vtables: the primary
//! one (Action's own and INextBotEventResponder's) or IContextualQuery's, at `layout`'s
//! slots. Data only, so it is held by tests on every platform; `act_bind` installs by it.

use crate::behavior::act::Hook;
use crate::layout::*;

/// A slot of one of an Action's two vtables.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slot {
    /// The primary vtable, at +0.
    Primary(usize),
    /// IContextualQuery's, at the layout's `query` offset.
    Query(usize),
}

/// How far Action's own event slots sit past INextBotEventResponder's: the responder's events
/// start at 3 (after its destructor and two contained-responder accessors), Action's at
/// `ON_LEAVE_GROUND` (51), both in the SDK's order, so an event's Action slot is its responder
/// slot plus this. `RESPONDER_COMMAND_STRING` (34) and `ON_COMMAND_STRING` (82) hold it.
pub const RESPONDER_TO_ACTION: usize = ON_LEAVE_GROUND - 3;

/// Every hook, in `Hook`'s order.
pub const HOOKS: [Hook; 27] = [
    Hook::InitialContained,
    Hook::OnStart,
    Hook::Update,
    Hook::OnEnd,
    Hook::OnSuspend,
    Hook::OnResume,
    Hook::OnLeaveGround,
    Hook::OnLandOnGround,
    Hook::OnContact,
    Hook::OnMoveToSuccess,
    Hook::OnMoveToFailure,
    Hook::OnStuck,
    Hook::OnUnStuck,
    Hook::OnIgnite,
    Hook::OnInjured,
    Hook::OnKilled,
    Hook::OnOtherKilled,
    Hook::OnSight,
    Hook::OnLostSight,
    Hook::OnSound,
    Hook::OnWeaponFired,
    Hook::OnNavAreaChanged,
    Hook::OnPickUp,
    Hook::OnDrop,
    Hook::OnCommandString,
    Hook::ShouldHurry,
    Hook::ShouldRetreat,
];

/// The slot `hook` answers.
pub fn slot(hook: Hook) -> Slot {
    use Slot::{Primary, Query};
    match hook {
        Hook::InitialContained => Primary(INITIAL_CONTAINED),
        Hook::OnStart => Primary(ON_START),
        Hook::Update => Primary(UPDATE),
        Hook::OnEnd => Primary(ON_END),
        Hook::OnSuspend => Primary(ON_SUSPEND),
        Hook::OnResume => Primary(ON_RESUME),
        Hook::OnLeaveGround => Primary(ON_LEAVE_GROUND),
        Hook::OnLandOnGround => Primary(ON_LAND_ON_GROUND),
        Hook::OnContact => Primary(ON_CONTACT),
        Hook::OnMoveToSuccess => Primary(ON_MOVE_TO_SUCCESS),
        Hook::OnMoveToFailure => Primary(ON_MOVE_TO_FAILURE),
        Hook::OnStuck => Primary(ON_STUCK),
        Hook::OnUnStuck => Primary(ON_UNSTUCK),
        Hook::OnIgnite => Primary(ON_IGNITE),
        Hook::OnInjured => Primary(ON_INJURED),
        Hook::OnKilled => Primary(ON_KILLED),
        Hook::OnOtherKilled => Primary(ON_OTHER_KILLED),
        Hook::OnSight => Primary(ON_SIGHT),
        Hook::OnLostSight => Primary(ON_LOST_SIGHT),
        Hook::OnSound => Primary(ON_SOUND),
        Hook::OnWeaponFired => Primary(ON_WEAPON_FIRED),
        Hook::OnNavAreaChanged => Primary(ON_NAV_AREA_CHANGED),
        Hook::OnPickUp => Primary(ON_PICK_UP),
        Hook::OnDrop => Primary(ON_DROP),
        Hook::OnCommandString => Primary(ON_COMMAND_STRING),
        Hook::ShouldHurry => Query(SHOULD_HURRY),
        Hook::ShouldRetreat => Query(SHOULD_RETREAT),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::{lea_targets, server_dll, Image};
    use std::collections::HashSet;

    /// The engine's name for an event hook, as the SDK's PROCESS_EVENT stringizes it.
    fn event_name(hook: Hook) -> String {
        format!("{hook:?}")
    }

    /// The code of the function at `rva`, to the first run of int3 padding after it (MSVC pads
    /// between functions with 0xCC), or `max` bytes.
    fn function<'a>(image: &'a Image, rva: usize, max: usize) -> &'a [u8] {
        let code = image.code(rva, max).expect("code at a vtable slot");
        let end = code
            .windows(2)
            .position(|w| w == [0xCC, 0xCC])
            .unwrap_or(max);
        &code[..end]
    }

    /// Whether `code` reads or calls through `[reg + disp32]` at `disp`: `call qword ptr` (FF /2)
    /// or `mov r64,` (8B) with a ModRM of mod 10, as a virtual call through a vtable does, with or
    /// without Control Flow Guard's load before the call. A scan, not a disassembly.
    fn reaches_slot(code: &[u8], disp: usize) -> bool {
        let want = (disp as u32).to_le_bytes();
        (2..code.len().saturating_sub(4)).any(|at| {
            code[at..at + 4] == want
                && code[at - 1] & 0xC0 == 0x80
                && code[at - 1] & 0x07 != 0x04
                && matches!(code[at - 2], 0xFF | 0x8B)
        })
    }

    #[test]
    fn test_slot_each_hook_has_its_own() {
        let slots: HashSet<Slot> = HOOKS.iter().map(|h| slot(*h)).collect();
        assert_eq!(slots.len(), HOOKS.len());
        let hooks: HashSet<Hook> = HOOKS.into_iter().collect();
        assert_eq!(hooks.len(), HOOKS.len(), "each hook once");
    }

    #[test]
    fn test_slot_each_lies_within_its_vtable_past_the_destructor() {
        for hook in HOOKS {
            match slot(hook) {
                Slot::Primary(at) => assert!(
                    (GET_NAME + 1..ACTION_SLOTS).contains(&at),
                    "{hook:?} at {at}: Action's own or an event's, not a responder's query"
                ),
                Slot::Query(at) => assert!((1..QUERY_SLOTS).contains(&at), "{hook:?} at {at}"),
            }
        }
    }

    #[test]
    fn test_slot_responders_keep_the_sdks_order() {
        let order = [
            Hook::OnLeaveGround,
            Hook::OnLandOnGround,
            Hook::OnContact,
            Hook::OnMoveToSuccess,
            Hook::OnMoveToFailure,
            Hook::OnStuck,
            Hook::OnUnStuck,
            Hook::OnIgnite,
            Hook::OnInjured,
            Hook::OnKilled,
            Hook::OnOtherKilled,
            Hook::OnSight,
            Hook::OnLostSight,
            Hook::OnSound,
            Hook::OnWeaponFired,
            Hook::OnNavAreaChanged,
            Hook::OnPickUp,
            Hook::OnDrop,
            Hook::OnCommandString,
        ];
        let at: Vec<usize> = order
            .iter()
            .map(|h| match slot(*h) {
                Slot::Primary(at) => at,
                Slot::Query(_) => panic!("{h:?} is an event"),
            })
            .collect();
        assert!(at.windows(2).all(|w| w[0] < w[1]), "{at:?}");
        assert!(at[0] > INITIAL_CONTAINED, "the events follow Action's own");
    }

    #[test]
    fn test_responder_to_action_holds_for_command_string() {
        assert_eq!(
            RESPONDER_COMMAND_STRING + RESPONDER_TO_ACTION,
            ON_COMMAND_STRING
        );
    }

    /// The event hooks and their Action slots.
    fn events() -> Vec<(Hook, usize)> {
        HOOKS
            .iter()
            .filter_map(|hook| match slot(*hook) {
                Slot::Primary(at) if at >= ON_LEAVE_GROUND => Some((*hook, at)),
                _ => None,
            })
            .collect()
    }

    /// In the running build, each event's Action slot is the one its responder method calls, and
    /// only that event's: the SDK's PROCESS_EVENT in Action<CLuaNextBot>'s responder slot names
    /// the event (`StorePendingEventResult(_result, "OnSound")`) and calls
    /// `_action->METHOD(m_actor, ...)` through the vtable, so its code loads the event's name and
    /// reaches `[vtable + slot * 8]`, and no other event's responder reaches that slot. An
    /// off-by-one in `layout` fails it. The twelve CLuaBehaviour overrides root.rs holds are its
    /// control; OnSound and OnWeaponFired, which no Lua hook takes, have no other check.
    #[test]
    fn test_slot_each_event_is_the_one_its_responder_calls_in_the_binary() {
        let Some(bytes) = server_dll() else {
            return;
        };
        let image = Image::parse(&bytes, None).expect("server.dll parses");
        let action = image.vtables(ACTION_CLASS).expect("Action<CLuaNextBot>")[0].0;
        let slots = image.slots(action);
        assert_eq!(slots.len(), ACTION_SLOTS);
        let events = events();
        let code_of = |at: usize| {
            let rva = slots[at - RESPONDER_TO_ACTION];
            (rva, function(&image, rva, 0x800))
        };
        for (hook, at) in &events {
            let (rva, code) = code_of(*at);
            let names = image.strings(&event_name(*hook));
            assert!(
                lea_targets(code, rva).iter().any(|t| names.contains(t)),
                "{hook:?}: responder slot {} does not name it",
                at - RESPONDER_TO_ACTION
            );
            assert!(
                reaches_slot(code, at * 8),
                "{hook:?}: responder slot {} does not call Action slot {at}",
                at - RESPONDER_TO_ACTION
            );
            for (other, other_at) in events.iter().filter(|(h, _)| h != hook) {
                assert!(
                    !reaches_slot(code_of(*other_at).1, at * 8),
                    "{hook:?}'s Action slot {at} is reached by {other:?}'s responder too"
                );
            }
        }
    }
}
