//! `action_layout` (`nextbot2_api`'s) held to the running server.dll: the slot each event hook is
//! answered in must be the one the engine's own responder calls. Here, in the engine's crate,
//! because reading the binary (`image`) is the engine's and not the interface's.

use crate::memory::image::{lea_targets, Image, ServerBinary};
use crate::memory::layout::{ACTION_CLASS, ACTION_SLOTS, ON_LEAVE_GROUND};
use crate::nb_intention::act::Hook;
use nextbot2_api::memory::action_layout::{slot, Slot, HOOKS, RESPONDER_TO_ACTION};

/// The engine's name for an event hook, as the SDK's PROCESS_EVENT stringizes it.
fn event_name(hook: Hook) -> String {
    format!("{hook:?}")
}

/// The code of the function at `rva`, or `max` bytes of it. MSVC pads between functions
/// with int3 (0xCC), so it runs to the first of those. GCC pads with nops, which it also aligns
/// branch targets with, and its functions need not end in a return, so there it runs to the
/// next of `starts`: the class's other virtuals, which the compiler lays out together.
fn function<'a>(image: &'a Image, rva: usize, max: usize, starts: &[usize]) -> &'a [u8] {
    let code = image.code(rva, max).expect("code at a vtable slot");
    let end = if cfg!(engine = "linux64") {
        starts
            .iter()
            .filter(|start| **start > rva)
            .map(|start| start - rva)
            .min()
            .unwrap_or(max)
    } else {
        code.windows(2)
            .position(|w| w == [0xCC, 0xCC])
            .unwrap_or(max)
    };
    &code[..end.min(max)]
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
    let Some(binary) = ServerBinary::find() else {
        return;
    };
    let image = binary.image();
    let action = image.vtables(ACTION_CLASS).expect("Action<CLuaNextBot>")[0].0;
    let slots = image.slots(action);
    assert_eq!(slots.len(), ACTION_SLOTS);
    let events = events();
    let code_of = |at: usize| {
        let rva = slots[at - RESPONDER_TO_ACTION];
        (rva, function(&image, rva, 0x800, &slots))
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
