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

use crate::memory::abi::{itanium, msvc};
use crate::memory::image::Image;
use crate::memory::layout::{
    GET_NAME, INITIAL_CONTAINED, ON_COMMAND_STRING, ON_END, ON_RESUME, ON_START, ON_SUSPEND, UPDATE,
};
use crate::memory::rtti::Table;
use crate::memory::x86::{self, Flow};

/// The slots the root answers with the binding's own hooks, over CLuaBehaviour's: on top of its
/// destructor (or both, on Itanium), which the binding installs by its ABI.
pub const OURS: [usize; 8] = [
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
/// from win64's binary: as many, and differing exactly at the handlers and lifecycle read above.
/// MSVC folds identical bodies, so a slot is overridden when its address differs. A GMod update
/// that overrides any other slot, or gives CLuaBehaviour a destructor of its own (fields to
/// free), is refused by name, so the binding is not made over it.
pub fn check(action: &[usize], root: &[usize]) -> Result<(), String> {
    use msvc::{ACTION_SLOTS, DESTRUCTOR, LUA_HANDLERS, LUA_LIFECYCLE};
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
    let expected = [&LUA_HANDLERS[..], &LUA_LIFECYCLE[..]].concat();
    overrides(ACTION_SLOTS, &expected, &[], |slot| {
        root[slot] != action[slot]
    })
}

/// Each of the `count` slots but `skipped` (which `overridden` is not asked) overridden exactly
/// when it is among `expected`.
fn overrides(
    count: usize,
    expected: &[usize],
    skipped: &[usize],
    overridden: impl Fn(usize) -> bool,
) -> Result<(), String> {
    for slot in (0..count).filter(|slot| !skipped.contains(slot)) {
        let expected = expected.contains(&slot);
        let overridden = overridden(slot);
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

/// The longest body `check_itanium` compares.
const BODY_BYTES: usize = 512;

/// As `check`, for linux64's binary: GCC does not fold identical bodies (CLuaBehaviour holds
/// copies of Action's TryContinue at addresses of its own), so a slot is overridden when its
/// code differs from Action's (`x86::same_code`), read from `image`. Its destructors are its own
/// by construction (each re-sets its vptrs): the rule for them is that its complete destructor
/// only re-sets its two vptrs (`root_tables`, its address points) and tail-jumps to Action's.
pub fn check_itanium(
    image: &Image,
    action: &[usize],
    root: &[usize],
    root_tables: &[Table],
) -> Result<(), String> {
    use itanium::{
        ACTION_SLOTS, COMPLETE_DESTRUCTOR, DELETING_DESTRUCTOR, LUA_HANDLERS, LUA_LIFECYCLE,
    };
    if action.len() != ACTION_SLOTS || root.len() != ACTION_SLOTS {
        return Err(format!(
            "CLuaBehaviour has {} slots and Action<CLuaNextBot> {}, not {ACTION_SLOTS}",
            root.len(),
            action.len()
        ));
    }
    let complete = |slots: &[usize]| slots[COMPLETE_DESTRUCTOR];
    if !only_resets_vptrs(image, complete(root), complete(action), root_tables) {
        return Err(
            "CLuaBehaviour's destructor does more than re-set its vtables: it has fields".into(),
        );
    }
    let body = |rva: usize| image.code_upto(rva, BODY_BYTES).map(|code| (code, rva));
    let expected = [&LUA_HANDLERS[..], &LUA_LIFECYCLE[..]].concat();
    overrides(
        ACTION_SLOTS,
        &expected,
        &[COMPLETE_DESTRUCTOR, DELETING_DESTRUCTOR],
        |slot| {
            root[slot] != action[slot]
                && match (body(root[slot]), body(action[slot])) {
                    (Some(ours), Some(theirs)) => !x86::same_code(ours, theirs),
                    _ => true,
                }
        },
    )
}

/// Whether the complete destructor at `destructor` only stores its class's two vptrs (the
/// address points of `tables`) and tail-jumps to `base`'s complete destructor: GCC's frame
/// aside, `lea; mov [rdi]; lea; mov [rdi+8]; jmp`.
fn only_resets_vptrs(image: &Image, destructor: usize, base: usize, tables: &[Table]) -> bool {
    let Some(body) = image
        .code_upto(destructor, BODY_BYTES)
        .and_then(|code| x86::decode(code, destructor))
    else {
        return false;
    };
    let body: Vec<_> = body.into_iter().filter(|i| !i.is_frame()).collect();
    let [first, store_first, second, store_second, jump] = body.as_slice() else {
        return false;
    };
    let mut loaded = [first.target, second.target];
    loaded.sort();
    let mut wanted: Vec<Option<usize>> = tables.iter().map(|t| Some(t.rva)).collect();
    wanted.sort();
    // mov [rdi], r64 and mov [rdi+8], r64, from whichever register the lea loaded
    let stores = |i: &x86::Instruction, rest: &[u8]| {
        i.masked.len() == 3 + rest.len()
            && i.masked[0] & 0xF8 == 0x48
            && i.masked[1] == 0x89
            && i.masked[2] & 0xC7 == if rest.is_empty() { 0x07 } else { 0x47 }
            && i.masked[3..] == *rest
    };
    loaded[..] == wanted[..]
        && stores(store_first, &[])
        && stores(store_second, &[0x08])
        && jump.flow == Flow::Jump
        && jump.target == Some(base)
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
    use crate::memory::abi::msvc::{
        ACTION_SLOTS, DESTRUCTOR, INTENTION_RESET, LUA_HANDLERS, LUA_LIFECYCLE, ON_END,
    };
    use crate::memory::image::Segment;
    use crate::memory::layout::{ACTION_CLASS, INTENTION_CLASS, RESET_SCAN, ROOT_CLASS};
    use crate::memory::pe;
    use crate::memory::rtti::{Msvc, Rtti};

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

    /// `OURS` is the host's slots: held to the host's handlers.
    #[test]
    fn test_compose_keeps_the_handlers_and_takes_ours() {
        use crate::memory::abi::host;
        let root: Vec<usize> = (0..host::ACTION_SLOTS).map(|i| 0x1000 + i).collect();
        let ours: Vec<(usize, usize)> = OURS.iter().map(|&slot| (slot, 0x7000 + slot)).collect();
        let composed = compose(&root, &ours);
        for slot in OURS {
            assert_eq!(composed[slot], 0x7000 + slot, "ours at {slot}");
        }
        for slot in host::LUA_HANDLERS {
            assert_eq!(
                composed[slot], root[slot],
                "CLuaBehaviour's handler at {slot}"
            );
        }
    }

    #[test]
    fn test_ours_never_takes_a_handler() {
        for slot in OURS {
            assert!(
                !crate::memory::abi::host::LUA_HANDLERS.contains(&slot),
                "slot {slot}"
            );
        }
    }

    /// The running build, when this machine has it: CLuaBehaviour is as read, and the
    /// intention's Reset is what builds one (what unloading leans on).
    #[test]
    fn test_check_holds_against_the_servers_binary() {
        let Some(bytes) = crate::memory::image::server_dll() else {
            return;
        };
        let image = pe::parse(&bytes, None).unwrap();
        let action = Msvc.vtables(&image, ACTION_CLASS).unwrap();
        let root = Msvc.vtables(&image, ROOT_CLASS).unwrap();
        assert_eq!(
            check(&image.slots(action[0].rva), &image.slots(root[0].rva)),
            Ok(())
        );
        let intention = Msvc.vtables(&image, INTENTION_CLASS).unwrap();
        // main_nextbot copies all of it for a bot's legs
        assert_eq!(
            image.slots(intention[0].rva).len(),
            crate::memory::abi::msvc::INTENTION_SLOTS
        );
        let reset = image.slots(intention[0].rva)[INTENTION_RESET];
        assert!(image.loads_address(reset, RESET_SCAN, root[0].rva));
    }

    /// The events the binding answers are named by the SDK's order; the twelve CLuaBehaviour
    /// overrides are the GMod hooks' events at those very slots, which pins the order.
    #[test]
    fn test_the_event_slots_are_the_handlers_gmod_overrides() {
        use crate::memory::abi::msvc::*;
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
        use crate::memory::abi::msvc::{locomotion_slot, LOCOMOTION_SLOTS};
        use crate::memory::layout::LOCOMOTION_CLASS;
        let Some(bytes) = crate::memory::image::server_dll() else {
            return;
        };
        let image = pe::parse(&bytes, None).unwrap();
        let slots = image.slots(Msvc.vtables(&image, LOCOMOTION_CLASS).unwrap()[0].rva);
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
        let image = pe::parse(&bytes, None).unwrap();
        let mut handles = Vec::new();
        for class in [
            crate::memory::rtti::Class::BaseEntity,
            crate::memory::layout::BOT_CLASS,
            crate::memory::layout::PLAYER_CLASS,
        ] {
            let tables = Msvc.vtables(&image, class).unwrap();
            let slot = image.slots(tables[0].rva)[crate::memory::abi::msvc::ENTITY_REF_EHANDLE];
            let code = image.code(slot, 8).unwrap();
            assert_eq!(
                &code[..3],
                &[0x48, 0x8d, 0x81],
                "{class:?}: lea rax, [rcx+disp32]"
            );
            assert_eq!(code[7], 0xc3, "{class:?}: ret");
            handles.push(slot);
        }
        assert!(
            handles.windows(2).all(|pair| pair[0] == pair[1]),
            "one function for all"
        );
    }

    // Itanium -----------------------------------------------------------------------------

    /// TryContinue's body as GCC writes it (x86.rs holds its decoding).
    const TRY_CONTINUE: [u8; 38] = [
        0x55, 0x48, 0x89, 0xF8, 0x48, 0xC7, 0x47, 0x08, 0x00, 0x00, 0x00, 0x00, 0x48, 0x89, 0xE5,
        0x48, 0xC7, 0x47, 0x10, 0x00, 0x00, 0x00, 0x00, 0xC7, 0x47, 0x18, 0x01, 0x00, 0x00, 0x00,
        0xC7, 0x07, 0x00, 0x00, 0x00, 0x00, 0x5D, 0xC3,
    ];
    const CODE: usize = 0x1000;
    /// Each body's place: 0x40 apart.
    const STRIDE: usize = 0x40;
    /// CLuaBehaviour's two address points.
    const ROOT_TABLES: [Table; 2] = [
        Table {
            rva: 0x9000,
            offset: 0,
        },
        Table {
            rva: 0x9300,
            offset: 8,
        },
    ];

    /// `mov eax, n; ret`: a body of its own.
    fn own(n: u32) -> Vec<u8> {
        [&[0xB8][..], &n.to_le_bytes(), &[0xC3]].concat()
    }

    /// The code part, and the slots of Action<CLuaNextBot> and CLuaBehaviour as GCC lays them out:
    /// Action's D1 and D0 its own, CLuaBehaviour's D1 re-setting its vptrs then jumping to
    /// Action's, its overrides bodies of their own, and every other slot a copy of TryContinue
    /// at an address of its own.
    fn gcc() -> (Vec<u8>, Vec<usize>, Vec<usize>) {
        use crate::memory::abi::itanium::{ACTION_SLOTS, LUA_HANDLERS, LUA_LIFECYCLE};
        let bodies = 2 * ACTION_SLOTS + 2;
        let mut code = vec![0xCC; bodies * STRIDE];
        let mut put = |n: usize, body: &[u8]| {
            code[n * STRIDE..n * STRIDE + body.len()].copy_from_slice(body);
            CODE + n * STRIDE
        };
        let action: Vec<usize> = (0..ACTION_SLOTS)
            .map(|slot| match slot {
                0 | 1 => put(slot, &own(slot as u32)),
                _ => put(slot, &TRY_CONTINUE),
            })
            .collect();
        let mut root = Vec::new();
        for slot in 0..ACTION_SLOTS {
            let at = ACTION_SLOTS + slot;
            let body = if slot == 0 {
                let here = CODE + at * STRIDE;
                let lea = |end: usize, to: usize| {
                    [
                        &[0x48, 0x8D, 0x05][..],
                        &((to as i64 - end as i64) as i32).to_le_bytes(),
                    ]
                    .concat()
                };
                let jump = (action[0] as i64 - (here + 31) as i64) as i32;
                [
                    lea(here + 7, ROOT_TABLES[0].rva),
                    vec![0x55, 0x48, 0x89, 0x07],
                    lea(here + 18, ROOT_TABLES[1].rva),
                    vec![0x48, 0x89, 0xE5, 0x48, 0x89, 0x47, 0x08, 0x5D, 0xE9],
                    jump.to_le_bytes().to_vec(),
                ]
                .concat()
            } else if slot == 1 || LUA_HANDLERS.contains(&slot) || LUA_LIFECYCLE.contains(&slot) {
                own(0x100 + slot as u32)
            } else {
                TRY_CONTINUE.to_vec()
            };
            root.push(put(at, &body));
        }
        (code, action, root)
    }

    fn image(code: &[u8]) -> Image<'_> {
        Image::new(
            0,
            vec![(
                Segment {
                    rva: CODE,
                    size: code.len(),
                    executable: true,
                    writable: false,
                },
                code,
            )],
        )
    }

    #[test]
    fn test_check_itanium_accepts_clua_behaviour_as_gcc_builds_it() {
        let (code, action, root) = gcc();
        assert_eq!(
            check_itanium(&image(&code), &action, &root, &ROOT_TABLES),
            Ok(())
        );
    }

    #[test]
    fn test_check_itanium_refuses_a_copy_that_is_an_override() {
        let (mut code, action, root) = gcc();
        let slot = crate::memory::abi::itanium::ON_END;
        code[root[slot] - CODE + 26] = 0x02; // TryContinue's result made another
        let why = check_itanium(&image(&code), &action, &root, &ROOT_TABLES).err();
        assert_eq!(
            why,
            Some(format!(
                "CLuaBehaviour overrides slot {slot}, which it was read to leave"
            ))
        );
    }

    #[test]
    fn test_check_itanium_refuses_a_handler_no_longer_overridden() {
        let (code, action, mut root) = gcc();
        root[64] = action[64];
        let why = check_itanium(&image(&code), &action, &root, &ROOT_TABLES).err();
        assert_eq!(
            why.as_deref(),
            Some("CLuaBehaviour no longer overrides slot 64, which it was read to override")
        );
    }

    #[test]
    fn test_check_itanium_refuses_a_destructor_doing_more() {
        let (code, action, root) = gcc();
        let other_tables = [ROOT_TABLES[0], ROOT_TABLES[0]];
        assert!(check_itanium(&image(&code), &action, &root, &other_tables)
            .is_err_and(|why| why.contains("fields")));
        let mut cut = code.clone();
        cut[root[0] - CODE + 26] = 0xC3; // it returns where it jumped to Action's
        assert!(check_itanium(&image(&cut), &action, &root, &ROOT_TABLES).is_err());
    }
}
