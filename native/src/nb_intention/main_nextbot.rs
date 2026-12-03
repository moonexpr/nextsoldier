//! A CLuaNextBot's intention with legs: L4D2's SurvivorIntention on GMod's own. The SDK's
//! IIntention is "a container for one or more concurrent Behaviors", the primary its
//! FirstContainedResponder and the rest after it; GMod's CLuaNextBotIntention answers one,
//! as the stock macro does. Its legs (engine.InsertGroup) give it a copy of that intention's
//! vtable whose NextContainedResponder answers the legs tree after the main one, so the
//! engine's events reach the main tree then the legs and its queries ask the main tree first,
//! and whose Update runs GMod's own (the main tree) and then the legs, on the bot's own
//! schedule: nothing in Lua updates them. The copy is shared; each bot's legs are found by
//! its intention's address. A bot player's are main_nextbotplayer's.

use crate::engine::{binding, release_tree, Tree};
use crate::memory::abi::{self, Abi, Teardown};
use crate::memory::hook::guard;
use crate::memory::layout::*;
use std::ptr::null_mut;

/// A CLuaNextBot's legs: the tree beside its main one.
pub(crate) struct Legs {
    pub(crate) tree: Tree,
}

/// CLuaNextBotIntention's slots (absolute), with the legs' answers over them.
pub(crate) fn install(intention: &mut [usize]) {
    abi::install_msvc_destructor(intention, legs_destructor as *const () as usize);
    intention[NEXT_CONTAINED] = legs_next_contained as *const () as usize;
    intention[INTENTION_UPDATE] = legs_update as *const () as usize;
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

/// The bot is going without EntityRemoved having let its legs go: they go first, with no
/// OnEnd on a half-destroyed bot (their Behavior's actor cleared), then GMod's own.
unsafe extern "C" fn legs_destructor(this: usize, flags: u32) -> usize {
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
    abi::destroy(
        Abi::HOST,
        this,
        b.intention_destructor,
        Teardown::from_flags(flags),
    )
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
