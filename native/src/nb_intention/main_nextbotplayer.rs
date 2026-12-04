//! A NextSoldier's main behaviour: the IIntention a bot player is given in place of its
//! default one, as a CLuaNextBot's runs its CLuaBehaviour. It owns the soldier's Behavior,
//! the main tree, and runs the tree beside it (NextLegs,
//! `main_nextlegs`) after it on each update; its Upkeep turns the head
//! (`crate::nb_body`). `player.CreateNextBot2` installs it.
//!
//! Both ABIs: the copy is the plain IIntention's primary table, with MSVC's one destructor slot or
//! Itanium's two (D1, D0) the soldier's; Itanium's 8 primary entries for IContextualQuery's
//! answers, and the query table at +0x20, stay GMod's, whose answers walk the contained
//! responders through the primary vptr, so they reach the soldier's trees.

use crate::engine::{
    binding, entity_at, eye_angles, eye_position, intention_of, is_alive, new_tree, release_tree,
    teammates, with_soldier, Tree,
};
use crate::memory::abi::{self, itanium, msvc, Abi, Destructors, Teardown};
use crate::memory::hook::guard;
use crate::memory::layout::*;
use crate::nb_body::look::{Look, View};
use crate::nb_locomotion::group as locomotion;
use crate::nb_vision::closest as vision;
use foundation::lua::{api, GLOBALSINDEX, L};
use std::ffi::c_int;
use std::ptr::null_mut;

/// What it answers of the player's IIntention, over the base's own table laid out by `abi`.
pub(crate) fn install(abi: Abi, intention: &mut [usize]) {
    let (first, next, update, upkeep) = match abi {
        Abi::Msvc => {
            abi::install_msvc_destructor(intention, soldier_destructor as *const () as usize);
            (
                msvc::FIRST_CONTAINED,
                msvc::NEXT_CONTAINED,
                msvc::INTENTION_UPDATE,
                msvc::INTENTION_UPKEEP,
            )
        }
        Abi::Itanium => {
            abi::install_itanium_primary_destructors(
                intention,
                Destructors {
                    in_place: soldier_complete_destructor as *const () as usize,
                    and_free: soldier_deleting_destructor as *const () as usize,
                },
            );
            (
                itanium::FIRST_CONTAINED,
                itanium::NEXT_CONTAINED,
                itanium::INTENTION_UPDATE,
                itanium::INTENTION_UPKEEP,
            )
        }
    };
    intention[first] = soldier_first_contained as *const () as usize;
    intention[next] = soldier_next_contained as *const () as usize;
    intention[update] = soldier_update as *const () as usize;
    intention[upkeep] = soldier_upkeep as *const () as usize;
}

/// What a player bot has that a plain NextBotPlayer has not: a Behavior, and the
/// shadow of its intention that CLuaNextBotIntention::Update runs it through.
pub(crate) struct Soldier {
    pub(crate) behavior: *mut u64,
    pub(crate) shadow: *mut u64,
    pub(crate) entity: usize,
    pub(crate) head: Option<Head>,
    pub(crate) group: Option<Tree>,
    /// Its main tree runs when engine.Update says, not on the engine's own turn.
    pub(crate) paced: bool,
    /// Which way its group pushes it, from its last update.
    pub(crate) push: [f32; 2],
    /// Its keys, made each tick in its Upkeep from its mode's standing orders (`engine.Drive`),
    /// or none: its keys are its mode's own.
    pub(crate) drive: Option<crate::nb_player::drive_bind::Driven>,
}

/// A soldier's head, once its config is given, on a clock of its own ticks: a player's
/// Upkeep runs only while it lives, and every time in the model is relative.
pub(crate) struct Head {
    pub(crate) look: Look,
    pub(crate) now: f32,
    pub(crate) interval: f32,
}

unsafe extern "C" fn soldier_first_contained(this: usize) -> *mut u64 {
    guard(
        "NextSoldier FirstContainedResponder",
        || with_soldier(this, |s| s.behavior).unwrap_or(null_mut()),
        null_mut,
    )
}

unsafe extern "C" fn soldier_update(this: usize) {
    guard("NextSoldier Update", || update(this), || ())
}

unsafe fn update(this: usize) {
    let Some((entity, grouped)) = with_soldier(this, |s| (s.entity, s.group.is_some())) else {
        return;
    };
    // the dead are not updated (sigsegv-mvm's AI:Prevent_Postmortem_Updates: CTFBot's actions
    // ran on after death); the mode ends its trees at death and inserts afresh at spawn
    if !is_alive(entity) {
        return;
    }
    // a soldier is made only by player.CreateNextBot2, which is published only with reach read
    let Ok(reach) = &binding().reach else {
        return;
    };
    // its separation on its turn of SEPARATION_PHASES ticks, held between
    let turn = locomotion::phased(
        binding().roster.borrow().tick(),
        entity >> 4,
        locomotion::SEPARATION_PHASES,
    );
    if grouped && turn {
        // read with nothing held: teammates reads the roster
        let push = locomotion::separation(
            eye_position(entity),
            &teammates(reach, entity),
            (entity >> 4) as u32,
        );
        with_soldier(this, |s| s.push = push);
    }
    // copied out: its trees run Lua, which may let it go (EntityRemoved) or ask of it
    let Some((main, group)) = with_soldier(this, |s| {
        (
            (!s.paced).then_some(s.shadow),
            s.group.as_ref().map(|tree| tree.shadow),
        )
    }) else {
        return;
    };
    // what INextBot::Update computed for the component, for the shadow it runs on
    let interval = *((this + COMPONENT_INTERVAL) as *const f32);
    let run: unsafe extern "C" fn(*mut u64) = std::mem::transmute(binding().intention_update);
    if let Some(tree) = main {
        *(tree.cast::<u8>().add(COMPONENT_INTERVAL).cast::<f32>()) = interval;
        run(tree);
    }
    // its group only if its main tree's Lua has not let it go
    if let Some(tree) = group {
        if with_soldier(this, |s| s.group.as_ref().map(|t| t.shadow)) == Some(Some(tree)) {
            *(tree.cast::<u8>().add(COMPONENT_INTERVAL).cast::<f32>()) = interval;
            run(tree);
        }
    }
}

/// After its main tree, its group's: so an event reaches both.
unsafe extern "C" fn soldier_next_contained(this: usize, current: *mut u64) -> *mut u64 {
    guard(
        "NextSoldier NextContainedResponder",
        || {
            with_soldier(this, |soldier| match soldier.group.as_ref() {
                Some(tree) if current == soldier.behavior => tree.behavior,
                _ => null_mut(),
            })
            .unwrap_or(null_mut())
        },
        null_mut,
    )
}

/// INextBot::Upkeep's call on a soldier: its head, with no Lua in between.
unsafe extern "C" fn soldier_upkeep(this: usize) {
    guard("NextSoldier Upkeep", || upkeep(this), || ())
}

unsafe fn upkeep(this: usize) {
    // every bot's upkeep runs once a tick: what tells the roster a new one has begun
    binding().roster.borrow_mut().upkeep(this);
    // a soldier is made only by player.CreateNextBot2, which is published only with reach read
    let Ok(reach) = &binding().reach else {
        return;
    };
    let Some((entity, headed, driven)) =
        with_soldier(this, |s| (s.entity, s.head.is_some(), s.drive.is_some()))
    else {
        return;
    };
    if !is_alive(entity) {
        return;
    }
    // a driven soldier's eyes are its drive's
    if driven {
        crate::nb_player::drive_bind::upkeep(reach, this, entity);
        return;
    }
    if !headed {
        return;
    }
    let eye = eye_position(entity);
    let was = eye_angles(entity);
    // its friends read before its head is held: teammates reads the roster, not the soldiers
    let near = with_soldier(this, |s| {
        s.head.as_mut().and_then(|head| {
            head.now += head.interval;
            head.look.friend_range(head.now)
        })
    })
    .flatten();
    let friend =
        near.and_then(|range| vision::closest_known(eye, &teammates(reach, entity), range));
    let turned = with_soldier(this, |s| {
        s.head.as_mut().map(|head| {
            head.look.upkeep(
                head.now,
                head.interval,
                View {
                    eye,
                    head: was,
                    friend,
                },
            )
        })
    })
    .flatten();
    if let Some(turned) = turned.filter(|turned| *turned != was) {
        let set: unsafe extern "C" fn(usize, *const [f32; 3]) =
            std::mem::transmute(reach.set_eye_angles);
        set(entity, &[turned.pitch, turned.yaw, 0.0]);
    }
}

/// The engine's own ~Behavior ends and deletes the actions; then what we allocated.
pub(crate) unsafe fn release_soldier(soldier: Soldier) {
    if let Some(tree) = soldier.group {
        release_tree(tree);
    }
    release_tree(Tree {
        behavior: soldier.behavior,
        shadow: soldier.shadow,
    });
}

/// MSVC's scalar deleting destructor: `flags` say whether to free.
unsafe extern "C" fn soldier_destructor(this: usize, flags: u32) -> usize {
    soldier_teardown(this, Teardown::from_flags(flags))
}

/// Itanium's complete destructor (D1): in place.
unsafe extern "C" fn soldier_complete_destructor(this: usize) {
    soldier_teardown(this, Teardown::InPlace);
}

/// Itanium's deleting destructor (D0): destroyed, then freed by the engine's own D0.
unsafe extern "C" fn soldier_deleting_destructor(this: usize) {
    soldier_teardown(this, Teardown::AndFree);
}

/// The player is being destroyed without EntityRemoved having told us: inside
/// ~INextBot, GetEntity is pure, and InvokeOnEnd reaches it logging. With no actor
/// set, ~Behavior deletes the actions without ending them. Then the plain IIntention's own
/// destructor, as `how` asks.
unsafe fn soldier_teardown(this: usize, how: Teardown) -> usize {
    let b = binding();
    let original = b.base_intention_destructor;
    // ours is let go whatever happens in it; the player's own destructor runs after regardless
    guard(
        "NextSoldier destructor",
        || {
            let soldier = b.soldiers.borrow_mut().remove(&this);
            if let Some(soldier) = soldier {
                for behavior in std::iter::once(soldier.behavior)
                    .chain(soldier.group.as_ref().map(|tree| tree.behavior))
                {
                    *(behavior.cast::<u8>().add(BEHAVIOR_ME).cast::<usize>()) = 0;
                }
                release_soldier(soldier);
            }
        },
        || (),
    );
    b.player_swap().restore(this);
    abi::destroy(Abi::HOST, this, original, how)
}

/// player.CreateNextBot2(botName) -> a bot player whose intention runs the
/// engine's statechart, as a NextBot's does; nil when GMod made no player. Its
/// behaviours go on with nextsoldier.engine.Insert.
pub(crate) unsafe extern "C-unwind" fn create_next_bot2(l: L) -> c_int {
    let api = api();
    (api.settop)(l, 1);
    (api.getfield)(l, GLOBALSINDEX, c"player".as_ptr());
    (api.getfield)(l, -1, c"CreateNextBot".as_ptr());
    (api.pushvalue)(l, 1);
    (api.call)(l, 1, 1);
    let player = (api.gettop)(l);
    if (api.type_of)(l, player) != foundation::lua::TUSERDATA {
        (api.pushnil)(l);
        return 1;
    }
    let b = binding();
    let (entity, entindex) = entity_at(l, player);
    if entity == 0 || *(entity as *const usize) != b.player_vtable {
        foundation::lua::raise_where(
            l,
            format!("player.CreateNextBot gave entity {entindex}, not a NextBotPlayer"),
        );
    }
    let nextbot = entity + b.player_nextbot_offset;
    let intention = intention_of(nextbot);
    if intention == 0 || *(intention as *const usize) != b.player_swap().original {
        foundation::lua::raise_where(
            l,
            format!("player {entindex}'s intention is not a plain IIntention"),
        );
    }
    let Tree { behavior, shadow } = new_tree(nextbot);
    b.soldiers.borrow_mut().insert(
        intention,
        Soldier {
            behavior,
            shadow,
            entity,
            head: None,
            group: None,
            paced: false,
            push: [0.0, 0.0],
            drive: None,
        },
    );
    b.player_swap().install(intention);
    (api.settop)(l, player);
    if b.components.is_ok() {
        crate::engine::actor_bind::attach(l, player, true);
    }
    1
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

    /// A soldier's intention is the plain IIntention's slots with its own: both of Itanium's
    /// destructors (D1 in place, D0 freeing) or MSVC's one, its contained responders, Update and
    /// Upkeep; IIntention's 8 primary query entries (Itanium's 47..55) stay GMod's.
    #[test]
    fn test_install_hooks_each_abis_destructors_and_the_soldiers_slots() {
        assert_eq!(
            hooked(Abi::Itanium, itanium::INTENTION_SLOTS),
            [
                itanium::COMPLETE_DESTRUCTOR,
                itanium::DELETING_DESTRUCTOR,
                itanium::FIRST_CONTAINED,
                itanium::NEXT_CONTAINED,
                itanium::INTENTION_UPDATE,
                itanium::INTENTION_UPKEEP
            ]
        );
        assert_eq!(
            hooked(Abi::Msvc, msvc::INTENTION_SLOTS),
            [
                msvc::DESTRUCTOR,
                msvc::FIRST_CONTAINED,
                msvc::NEXT_CONTAINED,
                msvc::INTENTION_UPDATE,
                msvc::INTENTION_UPKEEP
            ]
        );
        let mut table = vec![0usize; itanium::INTENTION_SLOTS];
        install(Abi::Itanium, &mut table);
        assert_ne!(
            table[itanium::COMPLETE_DESTRUCTOR],
            table[itanium::DELETING_DESTRUCTOR],
            "D1 and D0 are told apart"
        );
        let answers = itanium::INTENTION_PRIMARY_ANSWERS.unwrap_or(0..0);
        assert!(answers.clone().all(|slot| table[slot] == 0), "{answers:?}");
    }
}
