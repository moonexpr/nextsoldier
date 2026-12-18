//! A NextSoldier's main behaviour: the IIntention a bot player is given in place of its
//! default one, as a CLuaNextBot's runs its CLuaBehaviour. It owns the soldier's Behavior,
//! the main tree, and runs the tree beside it (NextLegs,
//! `main_nextlegs`) after it on each update; its Upkeep turns the head
//! (`crate::nb_body`). `player.CreateNextBot2` installs it.

use crate::debug::nextbot_debug::{self, Debugger, NEXTBOT_LOOK_AT};
use crate::engine::{
    binding, entity_at, eye_angles, eye_position, intention_of, is_alive, new_tree, release_tree,
    teammates, with_soldier, Tree,
};
use crate::memory::hook::guard;
use crate::memory::layout::*;
use crate::nb_body::look::{self, Angles, Look, Point, View};
use crate::nb_locomotion::group as locomotion;
use crate::nb_player::component::{Entity, Vector};
use crate::nb_vision::closest as vision;
use foundation::lua::{api, GLOBALSINDEX, L};
use std::ffi::c_int;
use std::ptr::null_mut;

/// What it answers of the player's IIntention, over the base's own table.
pub(crate) fn install(intention: &mut [usize]) {
    nextbot2_api::install_destructor!(intention, soldier_destructor, usize);
    intention[FIRST_CONTAINED] = soldier_first_contained as *const () as usize;
    intention[NEXT_CONTAINED] = soldier_next_contained as *const () as usize;
    intention[INTENTION_UPDATE] = soldier_update as *const () as usize;
    intention[INTENTION_UPKEEP] = soldier_upkeep as *const () as usize;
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
    /// Its keys, made each tick in its Upkeep from its mode's standing VInput commands
    /// (`engine.DispatchVInputs`), or none: its keys are its mode's own.
    pub(crate) vinputs: Option<crate::nb_player::vinputs_bind::Dispatching>,
    /// Whether its VInputs stopped being dispatched by a ladder (held on it, or moved onto it or
    /// off it), so that it jumps off it until free (`vinputs_bind::let_go`).
    pub(crate) letting_go: bool,
    /// What its locomotion and body answer of its legs and hull (`engine.SetBodyMeasures`).
    pub(crate) measures: crate::nb_player::measures::Measures,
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
            &teammates(entity),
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
    let set_eye_angles = binding().set_eye_angles;
    let Some((entity, headed, dispatched, letting_go)) = with_soldier(this, |s| {
        (
            s.entity,
            s.head.is_some(),
            s.vinputs.is_some(),
            s.letting_go,
        )
    }) else {
        return;
    };
    if !is_alive(entity) {
        return;
    }
    // a soldier's eyes are its VInputs' while they are dispatched
    if dispatched {
        crate::nb_player::vinputs_bind::upkeep(this, entity);
        return;
    }
    if letting_go {
        crate::nb_player::vinputs_bind::let_go(this, entity);
    }
    if !headed {
        return;
    }
    let eye = eye_position(entity);
    let was = eye_angles(entity);
    // nb_debug LOOK_AT, asked once a tick as PlayerBody::Upkeep asks it
    let debugger = crate::engine::nextbot_debug_bind::debugger();
    let me = Entity::from_raw(entity);
    let debugging = me.is_some_and(|me| debugger.is_debugging(me, NEXTBOT_LOOK_AT));
    // its friends read before its head is held: teammates reads the roster, not the soldiers
    let near = with_soldier(this, |s| {
        s.head.as_mut().and_then(|head| {
            head.now += head.interval;
            head.look.friend_range(head.now)
        })
    })
    .flatten();
    let friend = near.and_then(|range| vision::closest_known(eye, &teammates(entity), range));
    let turned = with_soldier(this, |s| {
        s.head.as_mut().map(|head| {
            head.look.debug(debugging);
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
    if let (true, Some(me)) = (debugging, me) {
        debug_head(this, me, &debugger, eye, was);
    }
    if let Some(turned) = turned.filter(|turned| *turned != was) {
        let set: unsafe extern "C" fn(usize, *const [f32; 3]) = std::mem::transmute(set_eye_angles);
        set(entity, &[turned.pitch, turned.yaw, 0.0]);
    }
}

/// What PlayerBody writes of its head under `nb_debug LOOK_AT` in a tick: each request its own
/// sources made and what became of it, then the head drawn. Its head read first and let go of,
/// so nothing of the soldiers is held while the engine is asked.
///
/// # Safety
/// In its upkeep, on Lua's one thread with the binding open; `me` is the live bot player whose
/// intention `this` is.
unsafe fn debug_head(this: usize, me: Entity, debug: &dyn Debugger, eye: Point, was: Angles) {
    let Some((decisions, head, interval)) = with_soldier(this, |s| {
        s.head.as_mut().map(|head| {
            let now = head.now;
            let decisions: Vec<_> = head
                .look
                .take_decisions()
                .into_iter()
                .map(|decision| (decision, head.look.source(decision.source).clone()))
                .collect();
            let look = &head.look;
            let shown = nextbot_debug::Head {
                eye: Vector(eye),
                forward: Some(Vector(look::forward(was))),
                steady_for: look.steady_for(now),
                target: look.target().filter(|_| look.holds(now)).map(Vector),
                subject: false,
                sighted_in: look.sighted_in(),
                newly_sighted_in: look.newly_sighted_in(),
                steady: look.is_steady(),
            };
            (decisions, shown, head.interval)
        })
    })
    .flatten() else {
        return;
    };
    let now = crate::engine::nextbot_bind::cur_time();
    for (decision, source) in decisions {
        nextbot_debug::aim_head(
            debug,
            now,
            me,
            nextbot_debug::Request::Point(Vector(decision.target)),
            decision.aimed,
            source.priority,
            source.seconds(),
            &source.reason,
        );
    }
    nextbot_debug::head_upkeep(debug, now, me, interval, &head);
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

/// The player is being destroyed without EntityRemoved having told us: inside
/// ~INextBot, GetEntity is pure, and InvokeOnEnd reaches it logging. With no actor
/// set, ~Behavior deletes the actions without ending them.
unsafe fn soldier_destructor(this: usize, flags: u32) -> usize {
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
    original.run(this, flags);
    this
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
    let nextbot = entity + PLAYER_INEXTBOT_OFFSET;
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
            vinputs: None,
            letting_go: false,
            measures: crate::nb_player::measures::Measures::PLAYER,
        },
    );
    b.player_swap().install(intention);
    (api.settop)(l, player);
    if b.components.is_ok() {
        crate::engine::actor_bind::attach(l, player, true);
    }
    1
}
