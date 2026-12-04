//! A CLuaNextBot's intention with legs: L4D2's SurvivorIntention on GMod's own. The SDK's
//! IIntention is "a container for one or more concurrent Behaviors", the primary its
//! FirstContainedResponder and the rest after it; GMod's CLuaNextBotIntention answers one,
//! as the stock macro does. Its legs (engine.InsertGroup) give it a copy of that intention's
//! vtable whose NextContainedResponder answers the legs tree after the main one, so the
//! engine's events reach the main tree then the legs and its queries ask the main tree first,
//! and whose Update runs GMod's own (the main tree) and then the legs, on the bot's own
//! schedule: nothing in Lua updates them. The copy is shared; each bot's legs are found by
//! its intention's address. A bot player's are main_nextbotplayer's.
//!
//! Both ABIs: the copy is the primary table alone (on Itanium its IContextualQuery table at +0x20
//! stays GMod's, whose answers reach NextContainedResponder through the primary vptr), with
//! MSVC's one destructor slot or Itanium's two (D1, D0) the legs'.

use crate::engine::{binding, release_tree, Tree};
use crate::memory::abi::{self, itanium, msvc, Abi, Destructors, Teardown};
use crate::memory::hook::guard;
use crate::memory::layout::{BEHAVIOR_ME, COMPONENT_INTERVAL, INTENTION_BEHAVIOR};
use std::ptr::null_mut;

/// A CLuaNextBot's legs: the tree beside its main one.
pub(crate) struct Legs {
    pub(crate) tree: Tree,
}

/// CLuaNextBotIntention's slots (absolute), laid out by `abi`, with the legs' answers over them.
pub(crate) fn install(abi: Abi, intention: &mut [usize]) {
    let (next_contained, update) = match abi {
        Abi::Msvc => {
            abi::install_msvc_destructor(intention, legs_destructor as *const () as usize);
            (msvc::NEXT_CONTAINED, msvc::INTENTION_UPDATE)
        }
        Abi::Itanium => {
            abi::install_itanium_primary_destructors(
                intention,
                Destructors {
                    in_place: legs_complete_destructor as *const () as usize,
                    and_free: legs_deleting_destructor as *const () as usize,
                },
            );
            (itanium::NEXT_CONTAINED, itanium::INTENTION_UPDATE)
        }
    };
    intention[next_contained] = legs_next_contained as *const () as usize;
    intention[update] = legs_update as *const () as usize;
}

/// The main tree, GMod's own Behavior, which FIRST_CONTAINED answers.
unsafe fn main_behavior(this: usize) -> *mut u64 {
    *((this + INTENTION_BEHAVIOR) as *const *mut u64)
}

unsafe extern "C" fn legs_next_contained(this: usize, current: *mut u64) -> *mut u64 {
    guard(
        "legs NextContainedResponder",
        || match binding().npc_legs.borrow().get(&this) {
            Some(legs) if current == main_behavior(this) => legs.tree.behavior,
            _ => null_mut(),
        },
        null_mut,
    )
}

/// GMod's Update (the main tree), then the legs' at the same interval. A Lua hook that lets
/// the legs go (engine.EndGroup) from inside the main tree's update is seen here: they are
/// looked up after it.
unsafe extern "C" fn legs_update(this: usize) {
    guard("legs Update", || update(this), || ())
}

unsafe fn update(this: usize) {
    let run: unsafe extern "C" fn(*mut u64) = std::mem::transmute(binding().intention_update);
    run(this as *mut u64);
    // copied out: the legs' own update runs Lua
    let Some(shadow) = binding()
        .npc_legs
        .borrow()
        .get(&this)
        .map(|legs| legs.tree.shadow)
    else {
        return;
    };
    let interval = *((this + COMPONENT_INTERVAL) as *const f32);
    *(shadow.cast::<u8>().add(COMPONENT_INTERVAL).cast::<f32>()) = interval;
    run(shadow);
}

/// MSVC's scalar deleting destructor: `flags` say whether to free.
unsafe extern "C" fn legs_destructor(this: usize, flags: u32) -> usize {
    legs_teardown(this, Teardown::from_flags(flags))
}

/// Itanium's complete destructor (D1): in place.
unsafe extern "C" fn legs_complete_destructor(this: usize) {
    legs_teardown(this, Teardown::InPlace);
}

/// Itanium's deleting destructor (D0): destroyed, then freed by the engine's own D0.
unsafe extern "C" fn legs_deleting_destructor(this: usize) {
    legs_teardown(this, Teardown::AndFree);
}

/// The bot is going without EntityRemoved having let its legs go: they go first, with no
/// OnEnd on a half-destroyed bot (their Behavior's actor cleared), then GMod's own destructor,
/// as `how` asks.
unsafe fn legs_teardown(this: usize, how: Teardown) -> usize {
    let b = binding();
    guard(
        "legs destructor",
        || {
            let legs = b.npc_legs.borrow_mut().remove(&this);
            if let Some(legs) = legs {
                *(legs
                    .tree
                    .behavior
                    .cast::<u8>()
                    .add(BEHAVIOR_ME)
                    .cast::<usize>()) = 0;
                release_tree(legs.tree);
            }
        },
        || (),
    );
    b.npc_swap().restore(this);
    abi::destroy(Abi::HOST, this, b.intention_destructor, how)
}

/// Lets a bot's legs go while it is whole (their OnEnd run), its intention GMod's again:
/// whether it had any.
pub(crate) unsafe fn detach(intention: usize) -> bool {
    let b = binding();
    let legs = b.npc_legs.borrow_mut().remove(&intention);
    let Some(legs) = legs else {
        return false;
    };
    b.npc_swap().restore(intention);
    release_tree(legs.tree);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::abi::{itanium, msvc};

    /// The slots `install` writes in a table of `count` zeroes, for `abi`.
    fn hooked(abi: Abi, count: usize) -> Vec<usize> {
        let mut table = vec![0usize; count];
        install(abi, &mut table);
        let written = table.iter().enumerate().filter(|(_, slot)| **slot != 0);
        written.map(|(at, _)| at).collect()
    }

    /// Itanium's intention is destroyed by either of two slots (D1 in place, D0 freeing): both are
    /// the legs', so neither path leaves a tree pointing at a gone bot; MSVC's one slot takes a
    /// flag. Each ABI's NextContainedResponder and Update, and nothing else.
    #[test]
    fn test_install_hooks_each_abis_destructors_and_the_legs_slots() {
        assert_eq!(
            hooked(Abi::Itanium, itanium::INTENTION_SLOTS),
            [
                itanium::COMPLETE_DESTRUCTOR,
                itanium::DELETING_DESTRUCTOR,
                itanium::NEXT_CONTAINED,
                itanium::INTENTION_UPDATE
            ]
        );
        assert_eq!(
            hooked(Abi::Msvc, msvc::INTENTION_SLOTS),
            [
                msvc::DESTRUCTOR,
                msvc::NEXT_CONTAINED,
                msvc::INTENTION_UPDATE
            ]
        );
        let mut table = vec![0usize; itanium::INTENTION_SLOTS];
        install(Abi::Itanium, &mut table);
        assert_ne!(
            table[itanium::COMPLETE_DESTRUCTOR],
            table[itanium::DELETING_DESTRUCTOR],
            "D1 and D0 are told apart"
        );
    }
}
