//! The tree beside a bot's main one, on both ABIs: a CLuaNextBot's legs (`main_nextbot`, its
//! intention's vtable swapped for a copy that runs them) and what a tree is made of (`Tree`, a
//! Behavior and the intention's shadow it updates through). A NextSoldier's group tree is the
//! bot player's, which only win64 binds yet: each function asks `parts` for a bot player's.

use super::*;
use crate::memory::hook::Swap;
use crate::nb_intention::main_nextbot::{self, Legs};

impl Binding {
    /// CLuaNextBotIntention's vtable, and a bot's with legs over it.
    pub(crate) fn npc_swap(&self) -> Swap {
        Swap {
            original: self.intention_vtable,
            ours: self.npc_intention.as_ptr() as usize,
        }
    }

    /// Whether `vtable` is a CLuaNextBotIntention's with legs (main_nextbot).
    pub(super) fn is_legged_intention(&self, vtable: usize) -> bool {
        vtable == self.npc_intention.as_ptr() as usize
    }
}

/// A tree beside its main one: a Behavior and the shadow it updates through.
pub(crate) struct Tree {
    pub(crate) behavior: *mut u64,
    pub(crate) shadow: *mut u64,
}

/// A new Behavior for the INextBot at `nextbot`, and the shadow of its intention: a
/// CLuaNextBotIntention's fields as its Update reads them (its interval, its bot, its query, its
/// Behavior), so the engine's own Update runs the tree.
pub(crate) unsafe fn new_tree(nextbot: usize) -> Tree {
    let b = binding();
    let behavior = Box::into_raw(vec![0u64; BEHAVIOR_WORDS].into_boxed_slice()).cast::<u64>();
    *behavior = b.behavior_vtables.0 as u64;
    *behavior.add(1) = b.behavior_vtables.1 as u64;
    let shadow = Box::into_raw(vec![0u64; SHADOW_WORDS].into_boxed_slice()).cast::<u64>();
    *shadow = b.intention_vtable as u64;
    *shadow.cast::<u8>().add(COMPONENT_BOT).cast::<usize>() = nextbot;
    *shadow.cast::<u8>().add(INTENTION_QUERY).cast::<usize>() = b.intention_query_vtable;
    *shadow
        .cast::<u8>()
        .add(INTENTION_BEHAVIOR)
        .cast::<*mut u64>() = behavior;
    Tree { behavior, shadow }
}

/// A tree let go: its Behavior destroyed in place by the engine's own destructor (which ends
/// its actions while it has an actor), then its memory and its shadow's, ours, freed.
pub(crate) unsafe fn release_tree(tree: Tree) {
    let table = *(tree.behavior as *const *const [usize; 2]);
    let own = Destructors::read(Abi::HOST, *table);
    abi::destroy(Abi::HOST, tree.behavior as usize, own, Teardown::InPlace);
    drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(
        tree.behavior,
        BEHAVIOR_WORDS,
    )));
    drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(
        tree.shadow,
        SHADOW_WORDS,
    )));
}

/// The intention of the CLuaNextBot at `entity`, or None when it is no CLuaNextBot (or has none).
unsafe fn bot_intention(b: &Binding, entity: usize) -> Option<usize> {
    if entity == 0 || *(entity as *const usize) != b.bot_vtable {
        return None;
    }
    Some(intention_of(entity + b.nextbot_offset)).filter(|&intention| intention != 0)
}

/// Whether the core holds legs an entity's removal must let go.
pub(super) fn holds_legs(b: &Binding) -> bool {
    !b.npc_legs.borrow().is_empty()
}

/// A CLuaNextBot's legs let go as it is removed, while it is whole, whatever its Lua did as it
/// went.
pub(super) unsafe fn entity_removed(b: &Binding, entity: usize) {
    if let Some(intention) = bot_intention(b, entity) {
        main_nextbot::detach(intention);
    }
}

/// Every CLuaNextBot's legs, its intention GMod's again, while the code they point at is here:
/// no OnEnd of theirs runs as they go.
pub(super) unsafe fn unbind(b: &Binding) {
    let legged: Vec<usize> = b.npc_legs.borrow().keys().copied().collect();
    for intention in legged {
        let behavior = b
            .npc_legs
            .borrow()
            .get(&intention)
            .map(|legs| legs.tree.behavior);
        if let Some(behavior) = behavior {
            mark_ended(root_of(behavior.cast()));
        }
        main_nextbot::detach(intention);
    }
}

/// engine.InsertGroup(bot, action[, me]): its legs, the tree beside its main one, as its next
/// update: the engine starts it, and runs it on the bot's own turn after its main tree, hearing
/// the engine's events after it (L4D2's survivors' legs). A CLuaNextBot's intention takes
/// main_nextbot's vtable for it; a NextSoldier's group tree is `parts`'. Refused on a bot that
/// has one.
pub(crate) unsafe extern "C-unwind" fn insert_group(l: L) -> c_int {
    let api = api();
    (api.settop)(l, 3);
    (api.checktype)(l, 2, TTABLE);
    let me = if (api.type_of)(l, 3) == foundation::lua::TNIL {
        1
    } else {
        3
    };
    let b = binding();
    let (entity, _) = entity_at(l, 1);
    let Some(intention) = bot_intention(b, entity) else {
        return parts::insert_soldier_group(l, entity, me);
    };
    behavior_of(l, 1);
    if b.npc_legs.borrow().contains_key(&intention) {
        foundation::lua::raise_where(l, "the bot already runs its legs".into());
    }
    let tree = new_tree(entity + b.nextbot_offset);
    let action = new_action(l, 2, me).cast::<Action>();
    *(tree.behavior.cast::<u8>().add(BEHAVIOR_ACTION) as *mut *mut Action) = action;
    if !b.npc_swap().install(intention) {
        release_tree(tree);
        foundation::lua::raise_where(
            l,
            "the bot's intention is not GMod's own: something else hooks it".into(),
        );
    }
    b.npc_legs.borrow_mut().insert(intention, Legs { tree });
    0
}

/// engine.EndGroup(bot): the tree beside a bot's main one ended, while the bot is whole, and
/// let go: a CLuaNextBot's legs, its intention GMod's again, or a NextSoldier's group tree, so
/// InsertGroup may give it another (a soldier's next life); nothing for a bot without one.
/// Never from inside that tree's own hooks: they run on the tree this deletes.
pub(crate) unsafe extern "C-unwind" fn end_group(l: L) -> c_int {
    let b = binding();
    let (entity, _) = entity_at(l, 1);
    match bot_intention(b, entity) {
        Some(intention) => {
            main_nextbot::detach(intention);
        }
        None => parts::end_soldier_group(b, entity),
    }
    0
}

/// engine.GroupPush(bot) -> x, y: which way its group pushes it, from 0 to 1 long; none on a
/// bot without a group's tree (a CLuaNextBot's legs push nothing).
pub(crate) unsafe extern "C-unwind" fn group_push(l: L) -> c_int {
    let api = api();
    let (entity, _) = entity_at(l, 1);
    let push = parts::soldier_push(binding(), entity).unwrap_or([0.0, 0.0]);
    (api.pushnumber)(l, push[0] as f64);
    (api.pushnumber)(l, push[1] as f64);
    2
}

/// engine.GroupStack(bot) -> the actions of the tree beside its main one; none on a bot
/// without one, so the debug layer may ask of any it shows.
pub(crate) unsafe extern "C-unwind" fn group_stack(l: L) -> c_int {
    let api = api();
    (api.settop)(l, 1);
    let b = binding();
    let (entity, _) = entity_at(l, 1);
    (api.createtable)(l, 0, 0);
    // its Behavior's address, copied out: pushing frames calls into Lua
    let behavior = match bot_intention(b, entity) {
        Some(intention) => b
            .npc_legs
            .borrow()
            .get(&intention)
            .map(|legs| legs.tree.behavior),
        None => parts::soldier_group(b, entity),
    };
    let Some(behavior) = behavior else {
        return 1;
    };
    let frames = (api.gettop)(l);
    let mut count = 0;
    push_frames(l, root_of(behavior.cast()), 1.0, frames, &mut count);
    1
}
