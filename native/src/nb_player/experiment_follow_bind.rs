//! An experiment, not the product (`.workbench/experiments/bot-player-pathfollower`): the
//! engine's `PathFollower::Update` called on a bot player each tick of its Upkeep, its
//! `ILocomotion` answered in Rust (`experiment_follow`), what the follower asks turned into the
//! orders of the drive that makes its keys (`drive_bind`). No Lua runs in the tick but what the
//! follower's own events reach (`OnMoveToSuccess`, `OnMoveToFailure`, `OnStuck`).
//!
//!   engine.ExperimentFollowPath (ply, path, gait)   the bot follows the PathFollower `path`
//!       from now on, at `gait` ({ runSpeed, stepHeight, maxJumpHeight, deathDropHeight,
//!       interval }: its measures, and a tick's length; `groundNormal` true: its locomotion
//!       answers `GetGroundNormal` straight up, where the plain one answers no direction);
//!       `path` nil: it stops, its locomotion and body plain again
//!   engine.ExperimentFollowReport (ply)             { updates, counts = { slot = calls },
//!       feet = { x, y, z }, groundNormal = { x, y, z } }, or nil for a bot not following:
//!       how often the follower was run and each locomotion slot called since it began, and
//!       what the plain `ILocomotion` answers the two slots no actor may take
//!
//! Nothing else reaches this file: a bot never handed a path is driven as before. The path is
//! Lua's: it is kept from collection in `nextbot2.engine.ExperimentPaths` for as long as it is
//! followed. Refused on linux64, where the follower's slot is not read (`path_follow`).

use crate::engine::{binding, eye_position, on_ground, with_soldier};
use crate::memory::layout::{locomotion_slot, PLAYER_INEXTBOT_OFFSET};
use crate::nb_locomotion::path_compute_bind::path_at;
use crate::nb_player::actors::Kind;
use crate::nb_player::actors_bind::{
    adopt_player, experiment_override_slot, player_component, unadopt,
};
use crate::nb_player::component::Actor;
use crate::nb_player::drive::V3;
use crate::nb_player::drive_bind::{soldier_at, Driven};
use crate::nb_player::experiment_follow::{FollowLocomotion, Gait};
use crate::nb_player::posture::PlayerPosture;
use foundation::lua::{raise_where, GLOBALSINDEX, L, TNIL, TNUMBER, TTABLE};
use std::ffi::{c_int, CStr};
use std::rc::Rc;
use std::sync::OnceLock;

/// The offset of `PathFollower::Update` in a path's vtable, or why it was not read.
static UPDATE: OnceLock<Result<usize, String>> = OnceLock::new();

/// The binding's word on the follower's slot (`path_follow::read` over the running server).
pub(crate) fn set_update(offset: Result<usize, String>) {
    let _ = UPDATE.set(offset);
}

/// A bot player the engine's follower walks.
pub(crate) struct Follow {
    /// The PathFollower, Lua's, kept alive by `nextbot2.engine.ExperimentPaths`.
    path: usize,
    loco: Rc<FollowLocomotion>,
    /// How often the follower was run.
    updates: u64,
}

/// The table the followed paths are kept in, by the bot's entity index, on the stack.
unsafe fn push_kept_paths(l: L) {
    l.getfield(GLOBALSINDEX, c"nextbot2");
    l.getfield(-1, c"engine");
    l.getfield(-1, c"ExperimentPaths");
    if l.type_of(-1) != TTABLE {
        l.settop(-2);
        l.createtable(0, 0);
        l.pushvalue(-1);
        l.setfield(-3, c"ExperimentPaths");
    }
}

/// Keeps the value at `index` (a path, or nil to let one go) for the bot of `entindex`.
unsafe fn keep_path(l: L, entindex: usize, index: c_int) {
    let top = l.gettop();
    push_kept_paths(l);
    l.pushvalue(index);
    l.rawseti(-2, entindex as c_int);
    l.settop(top);
}

unsafe fn measure(l: L, table: c_int, name: &CStr) -> f64 {
    l.getfield(table, name);
    if l.type_of(-1) != TNUMBER {
        raise_where(
            l,
            format!(
                "ExperimentFollowPath: the gait's {} is not a number",
                name.to_string_lossy()
            ),
        );
    }
    let value = l.tonumber(-1);
    l.settop(-2);
    value
}

/// The gait the table at 3 gives, and a tick's length.
unsafe fn gait_at(l: L) -> (Gait, f64) {
    l.checktype(3, TTABLE);
    let gait = Gait::new(
        measure(l, 3, c"runSpeed") as f32,
        measure(l, 3, c"stepHeight") as f32,
        measure(l, 3, c"maxJumpHeight") as f32,
        measure(l, 3, c"deathDropHeight") as f32,
    );
    let interval = measure(l, 3, c"interval");
    match gait {
        Some(gait) if interval.is_finite() && interval > 0.0 => (gait, interval),
        _ => raise_where(
            l,
            "ExperimentFollowPath: the gait's measures must each be above 0".into(),
        ),
    }
}

/// Straight up: the ground under a player, as far as the follower needs it.
static UP: [f32; 3] = [0.0, 0.0, 1.0];

/// `ILocomotion::GetGroundNormal` for a followed bot: the plain one answers the zero vector,
/// which leaves `PathFollower::Avoid` no side to feel along.
unsafe extern "C" fn ground_normal(_this: usize) -> *const [f32; 3] {
    &UP
}

/// Lets the bot's follower, its drive and its components' actors go.
unsafe fn stop(l: L, entity: usize, intention: usize, entindex: usize) -> bool {
    let was = with_soldier(intention, |s| {
        let was = s.follow.take().is_some();
        if was {
            s.drive = None;
        }
        was
    })
    .unwrap_or(false);
    if was {
        let b = binding();
        // SAFETY: the player at `entity` is live (soldier_at), its components its own.
        unadopt(b, player_component(entity, Kind::Locomotion));
        unadopt(b, player_component(entity, Kind::Body));
        l.pushnil();
        keep_path(l, entindex, l.gettop());
        l.settop(-2);
    }
    was
}

/// engine.ExperimentFollowPath(ply, path, gait): see the module.
pub(crate) unsafe extern "C-unwind" fn follow_path(l: L) -> c_int {
    l.settop(3);
    let (entity, intention) = soldier_at(l);
    let entindex = crate::engine::entity_at(l, 1).1;
    if l.type_of(2) == TNIL {
        let was = stop(l, entity, intention, entindex);
        l.pushboolean(was as c_int);
        return 1;
    }
    match UPDATE.get() {
        Some(Ok(_)) => {}
        Some(Err(why)) => raise_where(
            l,
            format!("ExperimentFollowPath: PathFollower::Update is not read: {why}"),
        ),
        None => raise_where(l, "ExperimentFollowPath: the engine is not bound".into()),
    }
    // SAFETY: called from this Lua C function, on the game's thread.
    let path = match path_at(2) {
        Ok(path) if !path.is_null() => path as usize,
        Ok(_) => raise_where(
            l,
            "ExperimentFollowPath: argument 2 is not a PathFollower".into(),
        ),
        Err(why) => raise_where(l, format!("ExperimentFollowPath: {why}")),
    };
    if cfg!(engine = "linux64") {
        raise_where(l, "ExperimentFollowPath: not for linux64".into());
    }
    let (gait, interval) = gait_at(l);
    stop(l, entity, intention, entindex);
    let b = binding();
    let loco = Rc::new(FollowLocomotion::new(gait));
    // SAFETY: the player at `entity` is live (soldier_at); each component is its own, taken by
    // an actor let go with the entity, on unload, or by `stop`.
    let component = player_component(entity, Kind::Locomotion);
    if let Err(why) = adopt_player(
        b,
        entity,
        Kind::Locomotion,
        component,
        Actor::Locomotion(loco.clone()),
    ) {
        raise_where(l, format!("ExperimentFollowPath: its locomotion: {why}"))
    }
    let posture = Rc::new(PlayerPosture::new());
    let body = player_component(entity, Kind::Body);
    if let Err(why) = adopt_player(b, entity, Kind::Body, body, Actor::Body(posture.clone())) {
        unadopt(b, component);
        raise_where(l, format!("ExperimentFollowPath: its body: {why}"))
    }
    l.getfield(3, c"groundNormal");
    let upright = l.toboolean(-1) != 0;
    l.settop(-2);
    if upright {
        let Some(slot) = locomotion_slot("GetGroundNormal") else {
            raise_where(l, "ExperimentFollowPath: no slot GetGroundNormal".into());
        };
        // SAFETY: the component was adopted just above; the slot is ILocomotion's
        // `const Vector &GetGroundNormal() const`, which `ground_normal` is.
        experiment_override_slot(b, component, slot, ground_normal as *const () as usize);
    }
    keep_path(l, entindex, 2);
    with_soldier(intention, |s| {
        s.drive = Some(Driven::standing(gait.run_speed(), interval, posture));
        s.follow = Some(Follow {
            path,
            loco,
            updates: 0,
        });
    });
    0
}

unsafe fn push_point(l: L, name: &CStr, point: [f32; 3]) {
    l.createtable(0, 3);
    for (axis, value) in [c"x", c"y", c"z"].into_iter().zip(point) {
        l.pushnumber(value as f64);
        l.setfield(-2, axis);
    }
    l.setfield(-2, name);
}

/// What the bot's locomotion answers the slot named `name`, one returning a `const Vector &`.
///
/// # Safety
/// `component` is a live bot player's `ILocomotion`, `name` a slot of that shape.
unsafe fn vector_slot(component: usize, name: &str) -> Option<[f32; 3]> {
    let slot = locomotion_slot(name)?;
    // SAFETY: the slot is the component's own code or the plain ILocomotion's (no actor may
    // take it), which answers a reference to a Vector that outlives the call.
    let get: unsafe extern "C" fn(usize) -> *const [f32; 3] =
        std::mem::transmute(*(*(component as *const *const usize)).add(slot));
    let at = get(component);
    (!at.is_null()).then(|| *at)
}

/// engine.ExperimentFollowReport(ply): see the module.
pub(crate) unsafe extern "C-unwind" fn report(l: L) -> c_int {
    l.settop(1);
    let (entity, intention) = soldier_at(l);
    let Some((updates, counts)) = with_soldier(intention, |s| {
        s.follow
            .as_ref()
            .map(|follow| (follow.updates, follow.loco.counts()))
    })
    .flatten() else {
        l.pushnil();
        return 1;
    };
    l.createtable(0, 4);
    l.pushnumber(updates as f64);
    l.setfield(-2, c"updates");
    l.createtable(0, counts.len() as c_int);
    for (name, count) in counts {
        foundation::lua::push_str(l, name);
        l.pushnumber(count as f64);
        (foundation::lua::api().rawset)(l, -3);
    }
    l.setfield(-2, c"counts");
    let component = player_component(entity, Kind::Locomotion);
    if !cfg!(engine = "linux64") {
        for (field, slot) in [(c"feet", "GetFeet"), (c"groundNormal", "GetGroundNormal")] {
            if let Some(point) = vector_slot(component, slot) {
                push_point(l, field, point);
            }
        }
    }
    1
}

fn v3(p: [f32; 3]) -> V3 {
    [p[0] as f64, p[1] as f64, p[2] as f64]
}

/// A followed bot's tick, before its drive's: the engine's follower run on it, and what it
/// asked of its locomotion made its drive's orders. One not followed is left as it is.
///
/// # Safety
/// `intention` is a live soldier's, `entity` its player, alive, on the game's thread.
pub(crate) unsafe fn upkeep(intention: usize, entity: usize) {
    let Some((path, loco)) = with_soldier(intention, |s| {
        s.follow.as_mut().map(|follow| {
            follow.updates += 1;
            (follow.path, follow.loco.clone())
        })
    })
    .flatten() else {
        return;
    };
    let Some(Ok(offset)) = UPDATE.get() else {
        return;
    };
    loco.set_on_ground(on_ground(entity));
    loco.take_asked();
    // SAFETY: `path` is the PathFollower Lua handed over, kept from collection while it is
    // followed (`keep_path`); its vtable's slot at `offset` is PathFollower::Update, as GMod's
    // own Path:Update calls it (`path_follow`), with the player's INextBot, which that method
    // passes it for a player too. Nothing of the soldiers is borrowed across the call: the
    // follower calls back into the bot's components and its behaviour's events.
    let update: unsafe extern "C" fn(usize, usize) =
        std::mem::transmute(*(*(path as *const *const u8)).add(*offset).cast::<usize>());
    update(path, entity + PLAYER_INEXTBOT_OFFSET);
    let asked = loco.take_asked();
    // it faces a point at the height of its eyes, as PlayerLocomotion::FaceTowards does
    let eye_height = eye_position(entity)[2] as f64;
    let look = asked.face.map(|face| {
        let at = v3(face.0);
        [at[0], at[1], eye_height]
    });
    with_soldier(intention, |s| {
        if let Some(driven) = s.drive.as_mut() {
            driven.direct(asked.goal.map(|goal| v3(goal.0)), look, asked.jump);
        }
    });
}
