//! `action_layout` (`nextbot2_api`'s) held to the running server.dll: the slot each event hook is
//! answered in must be the one the engine's own responder calls. Here, in the engine's crate,
//! because reading the binary (`image`) is the engine's and not the interface's.

use crate::memory::image::{lea_targets, Image, ServerBinary};
use crate::memory::layout::{
    ACTION_CLASS, ACTION_SLOTS, ANSWER_UNDEFINED, IS_HINDRANCE, ON_LEAVE_GROUND, SHOULD_ATTACK,
    SHOULD_HURRY, SHOULD_PICK_UP, SHOULD_RETREAT,
};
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

/// IContextualQuery's queries an action of ours answers, at their slots, and whether each takes
/// an argument after `me` (the item, the known entity, the blocker), in the SDK's order:
/// `ShouldPickUp (me, item)`, `ShouldHurry (me)`, `ShouldRetreat (me)`, `ShouldAttack (me, them)`,
/// `IsHindrance (me, blocker)`.
const QUERIES: [(&str, usize, bool); 5] = [
    ("ShouldPickUp", SHOULD_PICK_UP, true),
    ("ShouldHurry", SHOULD_HURRY, false),
    ("ShouldRetreat", SHOULD_RETREAT, false),
    ("ShouldAttack", SHOULD_ATTACK, true),
    ("IsHindrance", IS_HINDRANCE, true),
];

/// Where a method's third and fourth arguments, counting `this`, are passed: MSVC's r8 and r9,
/// SysV's rdx and rcx.
#[cfg(not(engine = "linux64"))]
const ARGUMENTS: [u8; 2] = [8, 9];
#[cfg(engine = "linux64")]
const ARGUMENTS: [u8; 2] = [2, 1];

/// `cmp eax, ANSWER_UNDEFINED`: a walk of a query answering a QueryResultType, going on while
/// the answer is undefined (SelectTargetPoint's compares a Vector, SelectMoreDangerousThreat's a
/// pointer).
const COMPARES_UNDEFINED: [u8; 3] = [0x83, 0xF8, ANSWER_UNDEFINED as u8];

/// How far before its call a query's walk sets up the call's arguments: `mov rax, [rbx+8]`,
/// `lea this, [rbx+8]` and a `mov` for each argument.
const CALL_SETUP: usize = 16;

/// In the running build, each query's slot is the one Behavior<CLuaNextBot>'s own query of that
/// slot asks every action it walks, and it hands the action what the SDK's header says the query
/// takes: the SDK's Behavior::ShouldAttack (NextBotBehavior.h) walks from the innermost action
/// out, calling `action->ShouldAttack (me, them)` through the action's IContextualQuery vtable
/// at +8, so its code reaches `[vtable + slot * 8]` with the third argument register set before
/// the call, and no fourth; ShouldHurry's, taking `me` alone, sets neither. Each walk goes on
/// while its answer is ANSWER_UNDEFINED, as only a QueryResultType's does. No other query's walk
/// reaches that slot. On GCC the slot holds a thunk (`sub rdi, 8`) to the walk, which is read instead. A query
/// moved, or one taking an argument swapped with one that takes none, fails it; two queries
/// that take one pointer each and answer alike (ShouldPickUp, ShouldAttack, IsHindrance,
/// IsPositionAllowed) are told apart only by the header's order the table keeps.
#[test]
fn test_slot_each_query_is_the_one_behaviors_walk_asks_with_its_arguments_in_the_binary() {
    use crate::memory::layout::{BEHAVIOR_CLASS, QUERY_SLOTS};
    use crate::memory::x86;
    let Some(binary) = ServerBinary::find() else {
        return;
    };
    let image = binary.image();
    let query = image
        .vtables(BEHAVIOR_CLASS)
        .expect("Behavior<CLuaNextBot>")[1]
        .0;
    let slots = image.slots(query);
    assert_eq!(slots.len(), QUERY_SLOTS);
    let body = |rva: usize| {
        let head = image.code(rva, 16).expect("code at a query slot");
        x86::thunk_target(head, rva, 8).unwrap_or(rva)
    };
    // where each walk ends on GCC: the next of the slots or the walks they lead to
    let starts: Vec<usize> = slots.iter().flat_map(|&rva| [rva, body(rva)]).collect();
    let walk = |slot: usize| function(&image, body(slots[slot]), 0x200, &starts);
    for (name, slot, takes) in QUERIES {
        let code = walk(slot);
        let call = x86::call_through_vtable(slot);
        let at = code
            .windows(call.len())
            .position(|w| w == call.as_slice())
            .unwrap_or_else(|| {
                panic!("{name}: Behavior's slot {slot} asks no action's slot {slot}")
            });
        let setup = &code[at.saturating_sub(CALL_SETUP)..at];
        assert_eq!(
            x86::sets_register(setup, ARGUMENTS[0]),
            takes,
            "{name}: Behavior's slot {slot} hands the action {} argument after me",
            if takes { "no" } else { "an" }
        );
        assert!(
            !x86::sets_register(setup, ARGUMENTS[1]),
            "{name}: Behavior's slot {slot} hands the action two arguments after me"
        );
        assert!(
            code.windows(3).any(|w| w == COMPARES_UNDEFINED),
            "{name}: Behavior's slot {slot} walks no answer"
        );
        for (other, other_slot, _) in QUERIES.iter().filter(|(n, _, _)| *n != name) {
            assert!(
                !walk(*other_slot)
                    .windows(call.len())
                    .any(|w| w == call.as_slice()),
                "{name}'s slot {slot} is asked by {other}'s walk too"
            );
        }
    }
}
