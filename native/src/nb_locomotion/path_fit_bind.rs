//! `spec.fit` of `engine.ComputePath`: a bot player's path, once the engine has computed it and
//! before anything follows it, laid where its body fits (`path_fit`). The points are the
//! engine's own, in the path's memory (`path_segments`, held to the layout before anything is
//! written); the world is the engine's traces (`engine::world`), with the hull and the mask of
//! the measures `spec.fit` gives (`engine.SetBodyMeasures`'s). No Lua is called.
//!
//! What a sweep passes is what moves: whoever walks about (a player or an NPC, by its flags), and
//! what the engine's own plain `ILocomotion` says a bot gets through in the end
//! (`IsEntityTraversable`: a door, a brush that is not always solid). A trace that stops at one
//! is made again past it, so a shut door hides no jamb.
//!
//! Where the running server's paths do not lie as the layout has them (`path_follow::layout_held`),
//! a path is left as the engine laid it, and `engine.ComputePath`'s second answer says why.

use crate::engine::trace::{Ray, Trace};
use crate::engine::{binding, eye_position};
use crate::memory::layout::{locomotion_slot, ENTITY_FLAGS};
use crate::nb_locomotion::path_fit::{self, Ground, P3};
use crate::nb_locomotion::path_segments;
use crate::nb_player::component_slots::Kind;
use crate::nb_player::measures::Measures;
use crate::nb_player::override_bind::player_component;
use std::sync::OnceLock;

/// `FL_CLIENT | FL_NPC` of an entity's `m_fFlags`: a player or an NPC, which walks about.
const FL_WALKS_ABOUT: u32 = (1 << 8) | (1 << 14);
/// `ILocomotion::TraverseWhenType`'s `EVENTUALLY`.
const EVENTUALLY: i32 = 1;
/// How many things in a sweep's way are passed before it is called blocked.
const PASSED_MOST: usize = 8;
/// A hull over a drop is started this far above its top, and its fall ends within this of the
/// landing's height.
const DROP_LIFT: f32 = 1.0;
const LANDING_SLACK: f32 = 24.0;
/// Half the width of what a floor is looked for with: a point of a path may lie in a jamb, where
/// the body's own hull starts in the wall.
const FLOOR_PROBE: f32 = 8.0;

/// Whether the running server's paths lie as the layout has them, or why not.
static LAYOUT: OnceLock<Result<(), String>> = OnceLock::new();

/// The binding's word on a path's layout (`path_follow::layout_held` over the running server).
pub(crate) fn set_layout(held: Result<(), String>) {
    let _ = LAYOUT.set(held);
}

/// Why paths are not fitted on this server, if they are not.
fn refused() -> Option<String> {
    match LAYOUT.get() {
        Some(Ok(())) => None,
        Some(Err(why)) => Some(format!("a path's layout is not as read: {why}")),
        None => Some("the engine is not bound".to_owned()),
    }
}

/// A bot player's body in the engine's world: what `path_fit` asks of it.
struct Body {
    entity: usize,
    component: usize,
    /// The plain `ILocomotion`'s own `IsEntityTraversable`.
    traversable: unsafe extern "C" fn(usize, usize, i32) -> bool,
    measures: Measures,
}

impl Body {
    /// Whether `entity`, hit by a sweep, is something the body gets past.
    ///
    /// # Safety
    /// `entity` is a live entity a trace just hit, on the game's thread.
    unsafe fn passes(&self, entity: usize) -> bool {
        // SAFETY: a trace's `m_pEnt` is a CBaseEntity (a static prop's is the world), whose
        // m_fFlags is at ENTITY_FLAGS; the plain ILocomotion's IsEntityTraversable reads the
        // entity's class and, for a brush, its solidity, and calls no Lua.
        *((entity + ENTITY_FLAGS) as *const u32) & FL_WALKS_ABOUT != 0
            || (self.traversable)(self.component, entity, EVENTUALLY)
    }

    /// The hull from `mins` to `maxs` swept from `from` to `to`, past whatever the body passes.
    fn sweep(&self, from: P3, to: P3, mins: P3, maxs: P3) -> Option<Trace> {
        // SAFETY: on the game's thread, inside engine.ComputePath, the engine's interfaces live.
        unsafe {
            let engine = binding().world.as_ref().ok()?;
            let mut pass = vec![self.entity];
            loop {
                let ray = Ray::hull(from, to, mins, maxs);
                let trace = engine.trace_ray_passing(ray, &pass, self.measures.solid_mask());
                let hit = trace.entity();
                let stopped = trace.fraction() < 1.0 || trace.start_solid();
                if !stopped || hit == 0 || pass.len() > PASSED_MOST || !self.passes(hit) {
                    return Some(trace);
                }
                pass.push(hit);
            }
        }
    }

    fn half(&self) -> f32 {
        self.measures.hull_width() / 2.0
    }
}

impl Ground for Body {
    /// Lifted a step and as tall as it crouches, as the engine's own
    /// `IsPotentiallyTraversable` sweeps, but as wide as the body is.
    fn clear(&self, from: P3, to: P3) -> bool {
        let half = self.half();
        let mins = [-half, -half, self.measures.step_height()];
        let maxs = [half, half, self.measures.crouch_height()];
        self.sweep(from, to, mins, maxs)
            .is_some_and(|trace| trace.fraction() >= 1.0 && !trace.start_solid())
    }

    fn stands(&self, at: P3) -> bool {
        let (half, step) = (self.half(), self.measures.step_height());
        let above = [at[0], at[1], at[2] + step];
        let below = [at[0], at[1], at[2] - step];
        self.sweep(above, below, [-half, -half, 0.0], [half, half, 1.0])
            .is_some_and(|trace| trace.fraction() < 1.0 && !trace.start_solid())
    }

    fn falls(&self, top: P3, landing: f32) -> bool {
        let half = self.half();
        let above = [top[0], top[1], top[2] + DROP_LIFT];
        let below = [top[0], top[1], landing - LANDING_SLACK];
        let maxs = [half, half, self.measures.crouch_height()];
        self.sweep(above, below, [-half, -half, 0.0], maxs)
            .is_some_and(|trace| {
                !trace.start_solid() && trace.end_position()[2] <= landing + LANDING_SLACK
            })
    }

    /// A probe narrower than its feet let down from just above `at`: where it comes to rest.
    fn floor_below(&self, at: P3, depth: f32) -> Option<f32> {
        let half = FLOOR_PROBE;
        let above = [at[0], at[1], at[2] + DROP_LIFT];
        let below = [at[0], at[1], at[2] - depth];
        self.sweep(above, below, [-half, -half, 0.0], [half, half, 1.0])
            .filter(|trace| trace.fraction() < 1.0 && !trace.start_solid())
            .map(|trace| trace.end_position()[2])
    }
}

/// The path at `path`, computed for the bot player at `entity`, laid where a body of `measures`
/// fits: how many of its points moved, or why it was left as the engine laid it.
///
/// # Safety
/// `path` is a live PathFollower just computed, not yet followed; `entity` a live NextBot
/// player; on the game's thread, the engine's world open.
pub(crate) unsafe fn fit(
    path: *mut u8,
    entity: usize,
    measures: Measures,
) -> Result<usize, String> {
    if let Some(why) = refused() {
        return Err(why);
    }
    let b = binding();
    let traversable = locomotion_slot("IsEntityTraversable")
        .and_then(|slot| b.overridden.borrow().class_slot(Kind::Locomotion, slot))
        .ok_or("the plain ILocomotion's IsEntityTraversable is not read")?;
    let body = Body {
        entity,
        component: player_component(entity, Kind::Locomotion),
        // SAFETY: the slot is the engine's own code for
        // `bool ILocomotion::IsEntityTraversable(CBaseEntity *, TraverseWhenType) const`.
        traversable: std::mem::transmute::<usize, unsafe extern "C" fn(usize, usize, i32) -> bool>(
            traversable,
        ),
        measures,
    };
    // SAFETY: a PathFollower holds its segments' bytes from FIRST and their count at COUNT
    // (layout.toml's [path]); the slice is the path's own memory, read and written only here
    // while the path is neither computing nor followed, and `read` refuses bytes that are not
    // segments before anything is written.
    let count = path
        .add(path_segments::COUNT)
        .cast::<i32>()
        .read_unaligned();
    let memory =
        std::slice::from_raw_parts_mut(path.add(path_segments::FIRST), path_segments::BYTES);
    let segments = path_segments::read(memory, count)?;
    let stands = eye_position(entity);
    let first = segments[0].pos;
    if (first[0] - stands[0]).hypot(first[1] - stands[1]) > START_REACH {
        return Err(format!(
            "the path begins at {first:?}, not where its bot stands"
        ));
    }
    let laid = path_fit::lay(&path_segments::waypoints(&segments), &body);
    Ok(path_segments::write(memory, &segments, &laid))
}

/// How far from its bot a path may begin: the nearest point of the area it stands by.
const START_REACH: f32 = 512.0;
