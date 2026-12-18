//! `engine.SetupVision`, `engine.SetupBody` and `engine.SetupFlight`: a CLuaNextBot's
//! `IVision`, `IBody` and `ILocomotion` answering from `CLuaNextBotVision`, `CLuaNextBotBody` and
//! `CLuaNextBotFlight` (`nb_vision`, `nb_body`, `nb_locomotion`), taken in the engine's own
//! components' place through a copy of their vtables (`override_bind::adopt`).
//!
//! The components are plain Rust over `World`, `Anatomy` and `Style`. What each asks of the
//! engine is answered here by a Lua table the class gives (`LuaWorld`, `LuaBody`): a line traced, a PVS tested and an entity's centre are asked of
//! GMod's own Lua functions, since the addresses of the engine's trace and PVS code are not
//! read from `server.dll` as its vtables are. What the engine already hands the binding (an
//! entity's index, its eyes) is not asked of Lua.
//!
//! The Lua tables are kept in the registry (`override_bind::keep`) for as long as the component
//! lives, and let go with it. An entity the engine removes is forgotten by every vision at
//! once (`entity_removed`), so none holds an address past its entity.

use crate::debug::nextbot_debug::Debugger;
use crate::engine::component_world::Urgency;
use crate::engine::world::EngineWorld;
use crate::engine::{binding, entity_at, index_of_entity, push_entity, push_vector, Binding};
use crate::memory::layout::{GET_BODY, GET_VISION, INEXTBOT_OFFSET};
use crate::nb_body::nextbot_body::{
    Anatomy, Animation, CLuaNextBotBody, Climb, Frame, JumpPhase, Style, CROUCH_HEIGHT,
};
use crate::nb_locomotion::nextbot_flight::CLuaNextBotFlight;
use crate::nb_player::component::{Body, Entity, Implementation, Vector, Vision};
use crate::nb_player::component_slots::Kind;
use crate::nb_player::override_bind::{ask, keep, number, truthy, unkeep};
use crate::nb_vision::known::{Estimate, Event, Track};
use crate::nb_vision::nextbot_vision::{
    phase_of, CLuaNextBotVision, FocusChange, HeardDraws, Settings,
};
use crate::nb_vision::relations::{Faction, Factions, Relation};
use crate::nb_vision::sight_host::{self, HostTable, HostValue};
use foundation::lua::{
    raise_where, CFunction, GLOBALSINDEX, L, TBOOLEAN, TNIL, TNUMBER, TSTRING, TTABLE, TUSERDATA,
};
use foundation::userdata::{self, Native};
use std::ffi::{c_int, CStr, CString};
use std::ptr::null_mut;
use std::rc::Rc;

/// A CLuaNextBot's vision and body in Rust, as far as it has them.
#[derive(Default)]
pub(crate) struct Parts {
    vision: Option<Rc<CLuaNextBotVision>>,
    body: Option<Rc<CLuaNextBotBody>>,
}

/// The vision `engine.SetupVision` made for the entity at `entity`, while it lives.
pub(crate) fn vision_of(b: &Binding, entity: usize) -> Option<Rc<CLuaNextBotVision>> {
    b.npc_parts
        .borrow()
        .get(&entity)
        .and_then(|p| p.vision.clone())
}

/// A Lua table kept in the registry, let go with this.
struct Kept(u32);

impl Drop for Kept {
    fn drop(&mut self) {
        // SAFETY: Lua's one thread; `unkeep` does nothing once the binding has gone
        unsafe { unkeep(self.0) }
    }
}

// Reading what Lua answers ------------------------------------------------------------

/// The Vector at the top of the stack, or none for a value that is not one.
unsafe fn vector_top(l: L) -> Option<Vector> {
    if l.type_of(-1) != TUSERDATA {
        return None;
    }
    let mut axes = [0.0f32; 3];
    for (axis, name) in axes.iter_mut().zip([c"x", c"y", c"z"]) {
        l.getfield(-1, name);
        if l.type_of(-1) != TNUMBER {
            l.settop(-2);
            return None;
        }
        *axis = l.tonumber(-1) as f32;
        l.settop(-2);
    }
    Some(Vector(axes))
}

/// A global function called with the value at `index` (absolute): its answer's truth.
unsafe fn global_says(l: L, name: &CStr, index: c_int) -> bool {
    l.getfield(GLOBALSINDEX, name);
    l.pushvalue(index);
    l.call(1, 1);
    let says = l.toboolean(-1) != 0;
    l.settop(-2);
    says
}

/// The valid entity at `index` (absolute), or none for anything else: a NULL, a Vector, nil.
unsafe fn entity_here(l: L, index: c_int) -> Option<Entity> {
    if !global_says(l, c"isentity", index) || !global_says(l, c"IsValid", index) {
        return None;
    }
    Entity::from_raw(entity_at(l, index).0)
}

/// The number in the field `name` of the table at `index` (absolute).
unsafe fn field_number(l: L, index: c_int, name: &CStr) -> Option<f64> {
    l.getfield(index, name);
    let found = (l.type_of(-1) == TNUMBER).then(|| l.tonumber(-1));
    l.settop(-2);
    found
}

/// The animation a Lua table `{ act, rate }` says; the rate, none for the sequence's own.
unsafe fn animation_top(l: L) -> Option<Animation> {
    if l.type_of(-1) != TTABLE {
        return None;
    }
    let top = l.gettop();
    let act = field_number(l, top, c"act")? as i32;
    Some((act, field_number(l, top, c"rate").map(|rate| rate as f32)))
}

/// Game time.
pub(crate) unsafe fn cur_time() -> f64 {
    let l = binding().lua;
    l.getfield(GLOBALSINDEX, c"CurTime");
    l.call(0, 1);
    let now = l.tonumber(-1);
    l.settop(-2);
    now
}

// What a class makes of others --------------------------------------------------------

// A body, as a Lua table answers for it ----------------------------------------------

struct LuaBody {
    host: Kept,
    /// Whose body it is, for `nb_debug`.
    me: Entity,
    debug: crate::engine::nextbot_debug_bind::EngineDebugger,
}

impl LuaBody {
    fn says(&self, name: &str, args: impl FnOnce(L) -> c_int) -> Option<bool> {
        // SAFETY: asked on Lua's thread, while the binding is open
        unsafe { ask(self.host.0, name, args, truthy) }
    }

    fn tell(&self, name: &str, args: impl FnOnce(L) -> c_int) {
        // SAFETY: as `says`
        unsafe { ask(self.host.0, name, args, |_| Some(())) };
    }

    fn animation(&self, name: &str) -> Option<Animation> {
        // SAFETY: as `says`
        unsafe { ask(self.host.0, name, |_| 0, |l| animation_top(l)) }
    }
}

impl Anatomy for LuaBody {
    fn now(&self) -> f64 {
        // SAFETY: as `says`
        unsafe { cur_time() }
    }

    fn on_ground(&self) -> bool {
        self.says("OnGround", |_| 0).unwrap_or(true)
    }

    fn moving(&self) -> bool {
        self.says("Moving", |_| 0).unwrap_or(false)
    }

    fn start_activity(&self, activity: i32) {
        self.tell("StartActivity", |l| unsafe {
            l.pushnumber(activity as f64);
            1
        });
    }

    fn set_playback_rate(&self, rate: f32) {
        self.tell("SetPlaybackRate", |l| unsafe {
            l.pushnumber(rate as f64);
            1
        });
    }

    fn frame_advance(&self) {
        self.tell("FrameAdvance", |_| 0);
    }

    fn body_move_xy(&self) {
        self.tell("BodyMoveXY", |_| 0);
    }

    fn set_collision_bounds(&self, mins: Vector, maxs: Vector) {
        self.tell("SetCollisionBounds", |l| unsafe {
            push_vector(l, &mins.0);
            push_vector(l, &maxs.0);
            2
        });
    }

    fn key_of(&self, entity: Entity) -> u32 {
        // SAFETY: Lua's one thread, while the binding is open
        unsafe { index_of_entity(entity.raw()) }.unwrap_or(0) as u32
    }

    fn debugger(&self) -> Option<(&dyn Debugger, Entity)> {
        Some((&self.debug, self.me))
    }

    fn eyes(&self) -> Option<Vector> {
        // SAFETY: as `key_of`; the body is its entity's while it lives
        Some(Vector(unsafe {
            crate::engine::eye_position(self.me.raw())
        }))
    }
}

impl Style for LuaBody {
    fn climb(&self) -> Option<Climb> {
        // SAFETY: as `says`
        unsafe {
            ask(
                self.host.0,
                "Climb",
                |_| 0,
                |l| {
                    if l.type_of(-1) != TTABLE {
                        return None;
                    }
                    let top = l.gettop();
                    l.getfield(top, c"jumps");
                    let jumps = l.toboolean(-1) != 0;
                    l.settop(top);
                    Some(Climb {
                        animation: field_number(l, top, c"act").map(|act| {
                            (act as i32, field_number(l, top, c"rate").map(|r| r as f32))
                        }),
                        jumps,
                        began: field_number(l, top, c"began").unwrap_or(0.0),
                    })
                },
            )
        }
    }

    fn dying(&self) -> bool {
        self.says("Dying", |_| 0).unwrap_or(false)
    }

    fn refresh(&self) {
        self.tell("Refresh", |_| 0);
    }

    fn aim(&self, now: f64) {
        self.tell("Aim", |l| unsafe {
            l.pushnumber(now);
            1
        });
    }

    fn plays_jump(&self) -> bool {
        self.says("PlaysJump", |_| 0).unwrap_or(true)
    }

    fn jump_act(&self, phase: JumpPhase) -> Option<i32> {
        // SAFETY: as `says`
        unsafe {
            ask(
                self.host.0,
                "JumpAct",
                |l| {
                    l.pushnumber(match phase {
                        JumpPhase::Start => 0.0,
                        JumpPhase::Float => 1.0,
                    });
                    1
                },
                number,
            )
        }
        .map(|n| n as i32)
    }

    fn class_animation(&self) -> Option<Animation> {
        self.animation("ClassAnimation")
    }

    fn default_animation(&self) -> Animation {
        self.animation("DefaultAnimation").unwrap_or((0, None))
    }
}

// What Lua calls -------------------------------------------------------------------------

/// The CLuaNextBot at 1, its address and index; a Lua error for anything else.
unsafe fn bot_at(l: L) -> (usize, usize) {
    let b = binding();
    let (entity, entindex) = entity_at(l, 1);
    if entity == 0 || *(entity as *const usize) != b.bot_vtable {
        raise_where(l, format!("entity {entindex} is not a CLuaNextBot"));
    }
    (entity, entindex)
}

/// The component the INextBot of the actor at `entity` hands out at `accessor`.
unsafe fn component_of(entity: usize, accessor: usize) -> usize {
    let nextbot = entity + INEXTBOT_OFFSET;
    let get: unsafe extern "C" fn(usize) -> usize =
        std::mem::transmute(*(*(nextbot as *const *const usize)).add(accessor));
    get(nextbot)
}

/// The table at `index` of `host`'s field `name`, kept with the actor at 1; a Lua error naming
/// what is missing.
unsafe fn kept_field(l: L, host: c_int, name: &CStr) -> Kept {
    l.getfield(host, name);
    if l.type_of(-1) != TTABLE {
        raise_where(
            l,
            format!("the host has no {} table", name.to_string_lossy()),
        );
    }
    let id = keep(l, l.gettop(), 1);
    l.settop(-2);
    Kept(id)
}

unsafe fn taken(l: L, why: Result<Vec<&'static str>, String>) {
    if let Err(why) = why {
        raise_where(l, why);
    }
}

/// A `Track` from `host.track = { alpha, beta, gamma }`.
unsafe fn track_of(l: L, host: c_int) -> Track {
    l.getfield(host, c"track");
    if l.type_of(-1) != TTABLE {
        raise_where(l, "the host has no track table".into());
    }
    let table = l.gettop();
    let gain = |name: &CStr| field_number(l, table, name);
    let (Some(alpha), Some(beta), Some(gamma)) = (gain(c"alpha"), gain(c"beta"), gain(c"gamma"))
    else {
        raise_where(l, "track needs alpha, beta and gamma".into())
    };
    l.settop(-2);
    Track { alpha, beta, gamma }
}

/// A host table on Lua's stack, read for [`sight_host::parse`].
struct LuaHost {
    l: L,
    /// Its absolute index.
    at: c_int,
}

impl HostTable for LuaHost {
    fn keys(&self) -> Vec<String> {
        let (l, mut keys) = (self.l, Vec::new());
        // SAFETY: Lua's one thread, a table at `at`; lua_next leaves the stack as it found it
        unsafe {
            l.pushnil();
            while l.next(self.at) != 0 {
                keys.push(if l.type_of(-2) == TSTRING {
                    CStr::from_ptr(l.tolstring(-2, null_mut()))
                        .to_string_lossy()
                        .into_owned()
                } else {
                    "[a key that is not a string]".into()
                });
                l.settop(-2);
            }
        }
        keys
    }

    fn value(&self, key: &str) -> HostValue {
        let Ok(name) = CString::new(key) else {
            return HostValue::Nil;
        };
        let l = self.l;
        // SAFETY: as `keys`; the field read is popped
        unsafe {
            l.getfield(self.at, &name);
            let value = match l.type_of(-1) {
                TNIL => HostValue::Nil,
                TNUMBER => HostValue::Number(l.tonumber(-1)),
                TSTRING => HostValue::Text(
                    CStr::from_ptr(l.tolstring(-1, null_mut()))
                        .to_string_lossy()
                        .into_owned(),
                ),
                TBOOLEAN => HostValue::Bool(l.toboolean(-1) != 0),
                TTABLE => HostValue::Table,
                _ => HostValue::Other,
            };
            l.settop(-2);
            value
        }
    }
}

/// engine.SetCullByPVS(cull)
///
/// Says whether every actor's looks may skip tracing what their PVS leaves out, from now on. It is a
/// server-wide setting, which the convar `nextbot2_vision_pvs` sets, and true until it is set; a
/// class's own `cullByPVS` may still say no for its actors.
///
/// @param cull boolean True to let the looks skip it.
/// @return nil
pub(crate) unsafe extern "C-unwind" fn set_cull_by_pvs(l: L) -> c_int {
    l.checktype(1, TBOOLEAN);
    binding().cull_by_pvs.set(l.toboolean(1) != 0);
    0
}

/// engine.SetupVision(bot, host)
///
/// Makes an actor's vision and gives its handle. A CLuaNextBot's `IVision` becomes the binary's
/// `CLuaNextBotVision`. A bot player made by `player.CreateNextBot2` is given the same sight, which
/// its mode reads and drives, and its `IVision` is left as it is. The bodies it looks at are the
/// engine's roster (`engine.AddVisibleBody`). The class says the rest through the handle (its
/// relations, `Pin`, `SetUrgency`) and hears what changed through `Events`; the vision never calls
/// into Lua. `nextbot2.vision.Vision` calls it.
///
/// @param bot Entity A NextBot or a bot player made by `player.CreateNextBot2`.
/// @param host table What the class says of its sight: `cullByPVS`, whether its looks may cull by the PVS where `engine.SetCullByPVS` lets them; `track`, `{ alpha, beta, gamma }`; and, in place of the base's, `reaction`, `memory`, `range`, `fieldOfView`, `noticeNear`, `hostility` ("relations" or "teams"), `defaultDisposition` and `allyDisposition`. An unknown key, or a value its sight cannot have, is refused with a Lua error naming it.
/// @return userdata vision The vision's handle, a `CLuaNextBotVision`.
pub(crate) unsafe extern "C-unwind" fn vision(l: L) -> c_int {
    l.settop(2);
    l.checktype(2, TTABLE);
    let b = binding();
    let player = crate::engine::actor_bind::is_bot_player(l, 1);
    let (entity, entindex) = entity_at(l, 1);
    let own = (!player).then(|| component_of(entity, GET_VISION));
    let Some(me) = Entity::from_raw(entity) else {
        raise_where(l, format!("entity {entindex} is gone"))
    };
    l.getfield(2, c"cullByPVS");
    let culls = l.toboolean(-1) != 0;
    l.settop(2);
    let track = track_of(l, 2);
    l.settop(2);
    let overrides = match sight_host::parse(&LuaHost { l, at: 2 }) {
        Ok(overrides) => overrides,
        Err(why) => raise_where(l, why.to_string()),
    };
    if let Err(why) = &b.world {
        raise_where(
            l,
            format!("the engine's trace and PVS are not bound: {why}"),
        );
    }
    // an NPC's vision is its IVision, which tells its INextBot what it sees, as the stock's does
    let world = if own.is_some() {
        EngineWorld::telling()
    } else {
        EngineWorld::new()
    };
    let vision = Rc::new(CLuaNextBotVision::new(
        me,
        Rc::new(world),
        Rc::clone(&b.factions),
        Settings::new(phase_of(entindex), culls, track).with(overrides),
    ));
    if let Some(own) = own {
        taken(
            l,
            crate::nb_player::override_bind::adopt(
                b,
                entity,
                Kind::Vision,
                own,
                Implementation::Vision(vision.clone()),
            ),
        );
    }
    let mut parts = b.npc_parts.borrow_mut();
    let part = parts.entry(entity).or_default();
    // its body's attention (made before it) its own, so the head has one
    if let Some(body) = &part.body {
        vision.share_attention(body.attention());
    }
    part.vision = Some(vision.clone());
    drop(parts);
    userdata::push(l, NextBotVision(vision));
    1
}

/// engine.AddVisibleBody(entity, eyes, center, team)
///
/// Keeps an entity as a body every actor's vision may look at, or brings it up to date.
///
/// @param entity Entity The body; one that is gone is refused with a Lua error.
/// @param eyes Vector Its true eyes, from its engine eye position.
/// @param center Vector Its centre.
/// @param team number Its team.
/// @return nil
pub(crate) unsafe extern "C-unwind" fn sight_keep(l: L) -> c_int {
    let (entity, entindex) = crate::engine::entity_at(l, 1);
    let Some(who) = Entity::from_raw(entity) else {
        raise_where(
            l,
            format!("engine.AddVisibleBody: entity {entindex} is gone"),
        )
    };
    l.pushvalue(2);
    let Some(eyes) = vector_top(l) else {
        raise_where(
            l,
            "engine.AddVisibleBody: argument 2 is not a Vector".into(),
        )
    };
    l.pushvalue(3);
    let Some(center) = vector_top(l) else {
        raise_where(
            l,
            "engine.AddVisibleBody: argument 3 is not a Vector".into(),
        )
    };
    let team = l.checknumber(4) as i32;
    binding()
        .sight
        .borrow_mut()
        .keep(who, eyes.0, center.0, team);
    0
}

/// engine.RemoveVisibleBody(entity)
///
/// Takes an entity out of the bodies every actor's vision may look at.
///
/// @param entity Entity The body.
/// @return nil
pub(crate) unsafe extern "C-unwind" fn sight_leave(l: L) -> c_int {
    let (entity, _) = crate::engine::entity_at(l, 1);
    if let Some(who) = Entity::from_raw(entity) {
        binding().sight.borrow_mut().leave(who);
    }
    0
}

/// engine.SetupBody(bot, host)
///
/// Makes a NextBot's body and gives its handle: the NPC's `IBody` becomes the binary's
/// `CLuaNextBotBody`.
///
/// @param bot NextBot A CLuaNextBot.
/// @param host table What the body is made of: `mins` and `maxs` (Vectors), its hull; `solidMask`, a contents mask; `crouchHeight`, as high as a crouching player's where none is given; and `body`, a table whose methods the body calls with the table and the NPC, then the call's own arguments (`OnGround`, `Moving`, `Activity`, `StartActivity`, `SetPlaybackRate`, `FrameAdvance`, `BodyMoveXY`, `SetCollisionBounds`, `Climb`, `Dying`, `Refresh`, `Aim`, `PlaysJump`, `JumpAct`, `ClassAnimation` and `DefaultAnimation`). A hull without `mins`, `maxs` or `solidMask` is refused with a Lua error.
/// @return userdata body The body's handle, a `CLuaNextBotBody`.
pub(crate) unsafe extern "C-unwind" fn body(l: L) -> c_int {
    l.settop(2);
    l.checktype(2, TTABLE);
    let b = binding();
    let (entity, entindex) = bot_at(l);
    let own = component_of(entity, GET_BODY);
    l.getfield(2, c"mins");
    let mins = vector_top(l);
    l.getfield(2, c"maxs");
    let maxs = vector_top(l);
    let mask = field_number(l, 2, c"solidMask");
    let crouch = field_number(l, 2, c"crouchHeight").map_or(CROUCH_HEIGHT, |height| height as f32);
    let (Some(mins), Some(maxs), Some(mask)) = (mins, maxs, mask) else {
        raise_where(
            l,
            "the host needs mins, maxs (Vectors) and solidMask".into(),
        )
    };
    l.settop(2);
    let frame = match Frame::new(mins, maxs, crouch, mask as i32) {
        Ok(frame) => frame,
        Err(refused) => raise_where(l, format!("entity {entindex}'s hull: {refused:?}")),
    };
    let Some(me) = Entity::from_raw(entity) else {
        raise_where(l, format!("entity {entindex} is gone"))
    };
    let host = Rc::new(LuaBody {
        host: kept_field(l, 2, c"body"),
        me,
        debug: crate::engine::nextbot_debug_bind::debugger(),
    });
    let body = Rc::new(CLuaNextBotBody::new(host.clone(), host, frame));
    taken(
        l,
        crate::nb_player::override_bind::adopt(
            b,
            entity,
            Kind::Body,
            own,
            Implementation::Body(body.clone()),
        ),
    );
    b.npc_parts.borrow_mut().entry(entity).or_default().body = Some(body.clone());
    userdata::push(l, NextBotBody(body));
    1
}

/// engine.SetupFlight(bot, config)
///
/// Replaces a NextBot's ground locomotion with a physics flyer's, `CLuaNextBotFlight`, and gives its
/// handle. The flyer leaves the NPC's body to its physics object, as `nextbot_cscanner`'s is, and
/// keeps what the engine asks to steer it; the handle flies the body by it.
/// `nextbot2.locomotion.flight` calls it.
///
/// @param bot NextBot A CLuaNextBot whose locomotion the binary has read.
/// @param config table The flyer's measures: `speed`, `hover`, `gravity`, `yaw` and `now` (numbers), `at`, `mins` and `maxs` (Vectors), `turn`, `{ calm, inspecting, alarmed }`, `draws`, a list of four numbers from 0 to 1, and `force`, the most it pushes, where one is given. A config that lacks one is refused with a Lua error.
/// @return userdata flight The flyer's handle, a `CLuaNextBotFlight`.
pub(crate) unsafe extern "C-unwind" fn adopt_flight(l: L) -> c_int {
    l.settop(2);
    let b = binding();
    let (entity, _) = bot_at(l);
    let own = component_of(entity, Kind::Locomotion.accessor());
    let flight = Rc::new(CLuaNextBotFlight::default());
    let handle = crate::engine::flight_bind::new_flight(l, 2, entity, flight.clone());
    taken(
        l,
        crate::nb_player::override_bind::adopt(
            b,
            entity,
            Kind::Locomotion,
            own,
            Implementation::Locomotion(flight),
        ),
    );
    userdata::push(l, handle);
    1
}

// Diagnostics -------------------------------------------------------------------------

/// The Vector at `index` (absolute) as three numbers, or a Lua error naming the argument.
unsafe fn vector_arg(l: L, index: c_int) -> [f32; 3] {
    l.pushvalue(index);
    match vector_top(l) {
        Some(v) => v.0,
        None => raise_where(l, format!("argument {index} is not a Vector")),
    }
}

unsafe fn world_engine(l: L) -> crate::engine::world::Engine {
    match &binding().world {
        Ok(engine) => *engine,
        Err(why) => raise_where(
            l,
            format!("the engine's trace and PVS are not bound: {why}"),
        ),
    }
}

/// engine.TraceLine(from, to[, ignore[, mask]])
///
/// Traces a line with the engine's own trace, for what stops a bullet, as an actor's sight traces it.
/// The smoke run holds `util.TraceLine` to it.
///
/// @param from Vector Where the line starts.
/// @param to Vector Where it ends.
/// @param ignore Entity An entity left out of the way.
/// @param mask number The contents mask; `MASK_SHOT` where none is given.
/// @return number fraction How far along the line it went, from 0 to 1.
/// @return Entity entity What it hit.
/// @return boolean startSolid Whether it started in something solid.
/// @return Vector endPos Where it stopped.
/// @return number contents The contents it hit.
pub(crate) unsafe extern "C-unwind" fn trace_line(l: L) -> c_int {
    let engine = world_engine(l);
    let (from, to) = (vector_arg(l, 1), vector_arg(l, 2));
    let ignore = if l.type_of(3) > 0 {
        entity_here(l, 3).map_or(0, Entity::raw)
    } else {
        0
    };
    let mask = if l.type_of(4) == TNUMBER {
        l.tonumber(4) as u32
    } else {
        crate::engine::trace::MASK_SHOT
    };
    let trace = engine.trace_line_masked(from, to, ignore, mask);
    l.pushnumber(trace.fraction() as f64);
    push_entity(l, trace.entity());
    l.pushboolean(trace.start_solid() as c_int);
    push_vector(l, &trace.end_position());
    l.pushnumber(trace.contents() as f64);
    5
}

/// engine.InPVS(from, to)
///
/// Says whether one point is in the PVS of the point another stands in.
///
/// @param from Vector The point whose PVS is read.
/// @param to Vector The point asked about.
/// @return boolean seen True where `to` is in the PVS of `from`.
pub(crate) unsafe extern "C-unwind" fn in_pvs(l: L) -> c_int {
    let engine = world_engine(l);
    let (from, to) = (vector_arg(l, 1), vector_arg(l, 2));
    let seen = engine
        .pvs_of(engine.cluster_of(from))
        .is_some_and(|pvs| pvs.sees(engine.cluster_of(to)));
    l.pushboolean(seen as c_int);
    1
}

// The handles --------------------------------------------------------------------------

/// An actor's vision, as Lua holds it.
pub(crate) struct NextBotVision(Rc<CLuaNextBotVision>);

/// The vision at 1, cloned out so a method re-entered by Lua's own callbacks is not refused.
unsafe fn vision_at(l: L) -> Rc<CLuaNextBotVision> {
    Rc::clone(&userdata::get::<NextBotVision>(l, 1).0)
}

/// An entity argument at `index`: a valid one, or a Lua error.
unsafe fn entity_arg(l: L, index: c_int) -> Entity {
    match entity_here(l, index) {
        Some(entity) => entity,
        None => raise_where(l, format!("argument {index} is not a valid entity")),
    }
}

/// vision:Look()
///
/// Takes one look at the actor's own pace: nothing before its time, else it finds the hostiles in
/// sight, brings what it knows up to date and tells its class how urgent things are. The base calls
/// it each think.
///
/// @return nil
unsafe extern "C-unwind" fn vision_look(l: L) -> c_int {
    vision_at(l).look();
    0
}

/// vision:Events()
///
/// Gives what happened since it was last asked, in order: each look it took (`OnLooked`, with its
/// `interval` and `quickness`, under `pacing = "set"`), what it learned of enemies (`OnSight`,
/// `OnLostSight`, `OnContact` and `OnContactLost`, each with its `entity`), then where its head
/// looks, where that changed (`OnFocus`, `OnFocusLost`).
///
/// @return table events The events, a list of tables, each named by its `kind`.
unsafe extern "C-unwind" fn vision_events(l: L) -> c_int {
    let vision = vision_at(l);
    let looks = vision.take_looks();
    let events = vision.take_events();
    let focus = vision.take_focus_change();
    l.createtable(
        (looks.len() + events.len()) as c_int + c_int::from(focus.is_some()),
        0,
    );
    for (at, look) in looks.iter().enumerate() {
        l.createtable(0, 3);
        foundation::lua::push_str(l, "OnLooked");
        l.setfield(-2, c"kind");
        l.pushnumber(look.interval);
        l.setfield(-2, c"interval");
        l.pushnumber(look.quickness);
        l.setfield(-2, c"quickness");
        l.rawseti(-2, at as c_int + 1);
    }
    let first = looks.len();
    let count = first + events.len();
    for (at, event) in events.into_iter().enumerate() {
        let (kind, who) = match event {
            Event::Sight(who) => ("OnSight", who),
            Event::LostSight(who) => ("OnLostSight", who),
            Event::Contact(who) => ("OnContact", who),
            Event::ContactLost(who) => ("OnContactLost", who),
        };
        l.createtable(0, 2);
        foundation::lua::push_str(l, kind);
        l.setfield(-2, c"kind");
        push_entity(l, who.raw());
        l.setfield(-2, c"entity");
        l.rawseti(-2, (first + at) as c_int + 1);
    }
    // where its head looks, when that changed: last, after what it saw
    match focus {
        Some(FocusChange::On {
            key,
            point,
            priority,
        }) => {
            l.createtable(0, 4);
            foundation::lua::push_str(l, "OnFocus");
            l.setfield(-2, c"kind");
            l.pushnumber(f64::from(key));
            l.setfield(-2, c"key");
            push_vector(l, &[point[0] as f32, point[1] as f32, point[2] as f32]);
            l.setfield(-2, c"point");
            l.pushnumber(f64::from(priority));
            l.setfield(-2, c"priority");
            l.rawseti(-2, count as c_int + 1);
        }
        Some(FocusChange::Lost) => {
            l.createtable(0, 1);
            foundation::lua::push_str(l, "OnFocusLost");
            l.setfield(-2, c"kind");
            l.rawseti(-2, count as c_int + 1);
        }
        None => {}
    }
    1
}

/// vision:Attend(key, point, priority, seconds)
///
/// Asks the actor's head to look at a point, kept under a key, until a request of a higher priority
/// takes the head or the time runs out.
///
/// @param key number An entity's index, or 0 for a place.
/// @param point Vector The point.
/// @param priority number A whole number; the higher wins.
/// @param seconds number How long the request holds, more than none.
/// @return nil
unsafe extern "C-unwind" fn vision_attend(l: L) -> c_int {
    let key = l.checknumber(2);
    if key.fract() != 0.0 || key < 0.0 || key > f64::from(u32::MAX) {
        raise_where(
            l,
            format!("vision:Attend: a key is a whole number from 0, not {key}"),
        );
    }
    l.pushvalue(3);
    let Some(at) = vector_top(l) else {
        raise_where(l, "vision:Attend: argument 3 is not a Vector".into())
    };
    let priority = l.checknumber(4);
    if priority.fract() != 0.0 {
        raise_where(
            l,
            format!("vision:Attend: a priority is a whole number, not {priority}"),
        );
    }
    let point = [f64::from(at.0[0]), f64::from(at.0[1]), f64::from(at.0[2])];
    vision_at(l).attend(key as u32, point, priority as i32, l.checknumber(5));
    0
}

/// vision:Unattend(key)
///
/// Lets go of what is kept under a key.
///
/// @param key number The key `Attend` was given.
/// @return nil
unsafe extern "C-unwind" fn vision_unattend(l: L) -> c_int {
    vision_at(l).unattend(l.checknumber(2) as u32);
    0
}

/// vision:Focus()
///
/// Gives what the actor's head looks at, or nil where it looks at nothing.
///
/// @return number|nil key The key it is kept under.
/// @return Vector point The point.
/// @return number priority Its priority.
unsafe extern "C-unwind" fn vision_focus(l: L) -> c_int {
    match vision_at(l).focus() {
        Some((key, point, priority)) => {
            l.pushnumber(f64::from(key));
            push_vector(l, &[point[0] as f32, point[1] as f32, point[2] as f32]);
            l.pushnumber(f64::from(priority));
            3
        }
        None => {
            l.pushnil();
            1
        }
    }
}

/// vision:Enemy()
///
/// Gives the enemy the vision settled on, as of its last look.
///
/// @return Entity enemy The enemy, or NULL for none.
unsafe extern "C-unwind" fn vision_enemy(l: L) -> c_int {
    push_entity(l, vision_at(l).enemy().map_or(0, Entity::raw));
    1
}

/// vision:Visible(entity)
///
/// Says whether an entity is in sight as of the last look.
///
/// @param entity Entity The entity; nil, or an entity that is not valid, is not in sight.
/// @return boolean visible True where it is in sight.
unsafe extern "C-unwind" fn vision_visible(l: L) -> c_int {
    let visible = entity_here(l, 2).is_some_and(|who| vision_at(l).visible(who));
    l.pushboolean(visible as c_int);
    1
}

/// vision:Recognized(entity, now)
///
/// Says whether an entity has been in sight for the vision's reaction time, or was.
///
/// @param entity Entity The entity.
/// @param now number The game's time.
/// @return boolean recognized True where it is recognized.
unsafe extern "C-unwind" fn vision_recognized(l: L) -> c_int {
    let now = l.checknumber(3);
    let recognized = entity_here(l, 2).is_some_and(|who| vision_at(l).recognized(who, now));
    l.pushboolean(recognized as c_int);
    1
}

/// vision:Reset()
///
/// Forgets what the vision knows, as a life begins again.
///
/// @return nil
unsafe extern "C-unwind" fn vision_reset(l: L) -> c_int {
    vision_at(l).reset();
    0
}

/// vision:Forget(entity)
///
/// Has the vision forget an entity, so that its contact is picked again.
///
/// @param entity Entity The entity.
/// @return nil
unsafe extern "C-unwind" fn vision_forget(l: L) -> c_int {
    if let Some(who) = entity_here(l, 2) {
        vision_at(l).forget(who);
    }
    0
}

/// A point or velocity as a plain table `{ x, y, z }`.
unsafe fn push_plain(l: L, v: [f64; 3]) {
    l.createtable(0, 3);
    for (name, axis) in [c"x", c"y", c"z"].into_iter().zip(v) {
        l.pushnumber(axis);
        l.setfield(-2, name);
    }
}

/// vision:Estimate(entity, at)
///
/// Gives where the vision believes an entity is at a time, and how fast it goes. An entity it does
/// not know gives nil.
///
/// @param entity Entity The entity.
/// @param at number The time, in the game's seconds.
/// @return table|nil position Where it believes it is, `{ x, y, z }`.
/// @return table velocity How fast it goes, `{ x, y, z }`.
unsafe extern "C-unwind" fn vision_estimate(l: L) -> c_int {
    let at = l.checknumber(3);
    let known = entity_here(l, 2).and_then(|who| vision_at(l).estimate(who, at));
    match known {
        Some(Estimate { position, velocity }) => {
            push_plain(l, position);
            push_plain(l, velocity);
            2
        }
        None => {
            l.pushnil();
            1
        }
    }
}

/// vision:GetEnemyLastKnownPos(entity)
///
/// Gives where the vision last saw an entity, its centre, as GMod's `NPC:GetEnemyLastKnownPos`
/// does.
///
/// @param entity Entity The entity.
/// @return table|nil position The point, `{ x, y, z }`, or nil for an entity it does not know.
unsafe extern "C-unwind" fn vision_enemy_last_known_pos(l: L) -> c_int {
    match entity_here(l, 2).and_then(|who| vision_at(l).enemy_last_known_pos(who)) {
        Some(at) => push_plain(l, at),
        None => l.pushnil(),
    }
    1
}

/// vision:Hurt(attacker)
///
/// Tells the vision the actor was hurt by an attacker, which it notices at its next look, wherever the
/// attacker stands.
///
/// @param attacker Entity The attacker; one that is not valid is refused with a Lua error.
/// @return nil
unsafe extern "C-unwind" fn vision_hurt(l: L) -> c_int {
    vision_at(l).hurt(entity_arg(l, 2));
    0
}

/// vision:Hear(ent, pos[, chanceDraw[, delayDraw]])
///
/// Tells the vision of a noise an entity made. The host's draws decide whether the noise is heard
/// at its range and how long the reaction takes; left out, it is heard for sure and recognized
/// after the least reaction.
///
/// @param ent Entity What made the noise.
/// @param pos Vector Where it was made.
/// @param chanceDraw number A draw from 0 up to 1 for whether it is heard.
/// @param delayDraw number A draw from 0 up to 1 for how long the reaction takes.
/// @return nil
unsafe extern "C-unwind" fn vision_hear(l: L) -> c_int {
    let who = entity_arg(l, 2);
    let draws = HeardDraws {
        chance: if l.gettop() >= 4 { l.tonumber(4) } else { 0.0 },
        delay: if l.gettop() >= 5 { l.tonumber(5) } else { 0.0 },
    };
    l.pushvalue(3);
    let Some(at) = vector_top(l) else {
        raise_where(l, "argument 3 is not a Vector".into())
    };
    vision_at(l).hear(who, at, draws);
    0
}

/// The faction named at `index`: a string that is not empty, else a Lua error.
unsafe fn faction_arg(l: L, index: c_int) -> Faction {
    let name = (l.type_of(index) == TSTRING).then(|| {
        CStr::from_ptr(l.tolstring(index, null_mut()))
            .to_string_lossy()
            .into_owned()
    });
    match name.as_deref().and_then(Faction::new) {
        Some(faction) => faction,
        None => raise_where(l, format!("argument {index} is not a faction's name")),
    }
}

/// The relation at `index` (a disposition, D_HT, D_FR, D_LI or D_NU) and after it (a whole
/// priority, 0 when none): none for a nil disposition, which clears it; else a Lua error.
unsafe fn relation_args(l: L, index: c_int) -> Option<Relation> {
    if l.type_of(index) == TNIL {
        return None;
    }
    let disposition = (l.type_of(index) == TNUMBER)
        .then(|| l.tonumber(index))
        .and_then(sight_host::disposition);
    let Some(disposition) = disposition else {
        raise_where(
            l,
            format!("argument {index} is not a disposition (D_HT, D_FR, D_LI or D_NU)"),
        )
    };
    let priority = match l.type_of(index + 1) {
        TNIL => 0,
        TNUMBER if l.tonumber(index + 1).fract() == 0.0 => l.tonumber(index + 1) as i32,
        _ => raise_where(l, format!("argument {} is not a whole priority", index + 1)),
    };
    Some(Relation {
        disposition,
        priority,
    })
}

/// vision:SetRelation(ent, disposition[, priority])
///
/// Sets the actor's relation toward an entity, or clears it.
///
/// @param ent Entity The entity.
/// @param disposition number `D_HT`, `D_FR`, `D_LI` or `D_NU`, or nil to clear it.
/// @param priority number A whole number; 0 where none is given.
/// @return nil
unsafe extern "C-unwind" fn vision_set_relation(l: L) -> c_int {
    let who = entity_arg(l, 2);
    let relation = relation_args(l, 3);
    vision_at(l).relate(who, relation);
    0
}

/// vision:SetFactionRelation(faction, disposition[, priority])
///
/// Sets the actor's relation toward everyone in a faction, or clears it.
///
/// @param faction string The faction's name.
/// @param disposition number `D_HT`, `D_FR`, `D_LI` or `D_NU`, or nil to clear it.
/// @param priority number A whole number; 0 where none is given.
/// @return nil
unsafe extern "C-unwind" fn vision_set_faction_relation(l: L) -> c_int {
    let faction = faction_arg(l, 2);
    let relation = relation_args(l, 3);
    vision_at(l).relate_faction(faction, relation);
    0
}

/// vision:Join(faction)
///
/// Puts the actor in a faction too, as every vision reads it.
///
/// @param faction string The faction's name.
/// @return nil
unsafe extern "C-unwind" fn vision_join(l: L) -> c_int {
    let faction = faction_arg(l, 2);
    vision_at(l).join(faction);
    0
}

/// vision:Leave(faction)
///
/// Takes the actor out of a faction.
///
/// @param faction string The faction's name.
/// @return nil
unsafe extern "C-unwind" fn vision_leave(l: L) -> c_int {
    let faction = faction_arg(l, 2);
    vision_at(l).leave(&faction);
    0
}

/// Pushes `factions`' names as a Lua array.
unsafe fn push_factions(l: L, factions: &[Faction]) {
    l.createtable(factions.len() as c_int, 0);
    for (i, faction) in factions.iter().enumerate() {
        foundation::lua::push_str(l, faction.name());
        l.rawseti(-2, i as c_int + 1);
    }
}

/// vision:Factions()
///
/// Lists the factions the actor is in.
///
/// @return table factions Their names, as a list.
unsafe extern "C-unwind" fn vision_factions(l: L) -> c_int {
    push_factions(l, &vision_at(l).factions());
    1
}

/// vision:Disposition(ent)
///
/// Gives how the actor's relations regard an entity.
///
/// @param ent Entity The entity.
/// @return number disposition `D_HT`, `D_FR`, `D_LI` or `D_NU`.
/// @return number priority Its priority.
unsafe extern "C-unwind" fn vision_disposition(l: L) -> c_int {
    let who = entity_arg(l, 2);
    let relation = vision_at(l).disposition(who);
    l.pushnumber(relation.disposition.to_engine() as f64);
    l.pushnumber(relation.priority as f64);
    2
}

/// vision:SetUrgency(urgency)
///
/// Sets the actor's urgency from now on, under `pacing = "set"`.
///
/// @param urgency table `hurry`, `stress` and `adherence`, each a finite number, held from 0 to 1 where it is read, and `exhausted`, a boolean, false where none is given. A field given wrongly is refused with a Lua error naming it.
/// @return nil
unsafe extern "C-unwind" fn vision_set_urgency(l: L) -> c_int {
    l.checktype(2, TTABLE);
    let factor = |name: &CStr| {
        let n = field_number(l, 2, name).filter(|n| n.is_finite());
        n.unwrap_or_else(|| {
            raise_where(
                l,
                format!("urgency.{} is not a finite number", name.to_string_lossy()),
            )
        })
    };
    let (hurry, stress, adherence) = (factor(c"hurry"), factor(c"stress"), factor(c"adherence"));
    l.getfield(2, c"exhausted");
    let exhausted = match l.type_of(-1) {
        TNIL => false,
        TBOOLEAN => l.toboolean(-1) != 0,
        _ => raise_where(l, "urgency.exhausted is not a boolean".into()),
    };
    l.settop(-2);
    let Some(urgency) = Urgency::new(hurry, stress, adherence, exhausted) else {
        raise_where(l, "urgency is not finite numbers".into())
    };
    vision_at(l).set_urgency(urgency);
    0
}

/// vision:Pin(ent)
///
/// Pins the threat the actor's orders keep to, first of any when it ranks threats (host
/// `threats = "ranked"`). It is let go when the entity is removed.
///
/// @param ent Entity The threat, or nil for none.
/// @return nil
unsafe extern "C-unwind" fn vision_pin(l: L) -> c_int {
    let threat = match l.type_of(2) {
        TNIL => None,
        _ => Some(entity_arg(l, 2)),
    };
    vision_at(l).pin(threat);
    0
}

/// engine.SetFactions(ent, factions)
///
/// Sets the factions an entity is in, and no other, as every vision reads them. Its mode says so for
/// anything that is not an actor with a vision, whose factions are its own `Join` and `Leave`. They
/// are forgotten when the entity is removed.
///
/// @param ent Entity The entity.
/// @param factions table A list of factions' names, or nil for none.
/// @return nil
pub(crate) unsafe extern "C-unwind" fn set_factions(l: L) -> c_int {
    let who = entity_arg(l, 1);
    let mut factions = std::collections::BTreeSet::new();
    match l.type_of(2) {
        TNIL => {}
        TTABLE => {
            for i in 1..=l.objlen(2) as c_int {
                l.rawgeti(2, i);
                let top = l.gettop();
                factions.insert(faction_arg(l, top));
                l.settop(-2);
            }
        }
        _ => raise_where(l, "argument 2 is not a list of factions' names".into()),
    }
    binding().factions.borrow_mut().set(who, factions);
    0
}

/// vision:Stress(now)
///
/// Gives how stressed the actor is now: an enemy fought in sight, being hurt lately and a hostile
/// heard lately each add to it.
///
/// @param now number The game's time.
/// @return number stress From 0 to 1.
unsafe extern "C-unwind" fn vision_stress(l: L) -> c_int {
    l.pushnumber(vision_at(l).stress(l.checknumber(2)));
    1
}

impl Native for NextBotVision {
    const NAME: &'static CStr = c"CLuaNextBotVision";
    const METHODS: &'static [(&'static CStr, CFunction)] = &[
        (c"Look", vision_look),
        (c"Events", vision_events),
        (c"Enemy", vision_enemy),
        (c"Visible", vision_visible),
        (c"Recognized", vision_recognized),
        (c"Reset", vision_reset),
        (c"Forget", vision_forget),
        (c"Estimate", vision_estimate),
        (c"GetEnemyLastKnownPos", vision_enemy_last_known_pos),
        (c"Hurt", vision_hurt),
        (c"Hear", vision_hear),
        (c"Stress", vision_stress),
        (c"Attend", vision_attend),
        (c"Unattend", vision_unattend),
        (c"Focus", vision_focus),
        (c"SetRelation", vision_set_relation),
        (c"SetFactionRelation", vision_set_faction_relation),
        (c"Join", vision_join),
        (c"Leave", vision_leave),
        (c"Factions", vision_factions),
        (c"Disposition", vision_disposition),
        (c"Pin", vision_pin),
        (c"SetUrgency", vision_set_urgency),
    ];
}

/// An actor's body, as Lua holds it.
pub(crate) struct NextBotBody(Rc<CLuaNextBotBody>);

unsafe fn body_at(l: L) -> Rc<CLuaNextBotBody> {
    Rc::clone(&userdata::get::<NextBotBody>(l, 1).0)
}

/// body:Reset()
///
/// Begins a life again: the body stands, and its head looks at nothing.
///
/// @return nil
unsafe extern "C-unwind" fn body_reset(l: L) -> c_int {
    body_at(l).reset();
    0
}

/// body:Tick()
///
/// Runs a tick of the body, once a game tick however often it is called: it plays a climb's
/// animation, its jump in the air, its class's, else its own, and while it moves its feet keep to
/// its speed. A death sequence plays out alone.
///
/// @return nil
unsafe extern "C-unwind" fn body_tick(l: L) -> c_int {
    body_at(l).tick();
    0
}

/// body:IsCrouching()
///
/// Says whether the body crouches.
///
/// @return boolean crouching True while it crouches.
unsafe extern "C-unwind" fn body_is_crouching(l: L) -> c_int {
    l.pushboolean(body_at(l).is_crouching() as c_int);
    1
}

/// body:SetCrouching(crouching)
///
/// Has the body crouch or stand.
///
/// @param crouching boolean True to crouch.
/// @return nil
unsafe extern "C-unwind" fn body_set_crouching(l: L) -> c_int {
    body_at(l).set_crouching(l.toboolean(2) != 0);
    0
}

/// body:Attend(key, point, priority, seconds)
///
/// Asks the body's head to look at a point, kept under a key, as `vision:Attend` does.
///
/// @param key number An entity's index, or 0 for a place.
/// @param point Vector The point; any other value is refused with a Lua error.
/// @param priority number A whole number; the higher wins.
/// @param seconds number How long the request holds.
/// @return nil
unsafe extern "C-unwind" fn body_attend(l: L) -> c_int {
    let key = l.checknumber(2) as u32;
    l.pushvalue(3);
    let Some(at) = vector_top(l) else {
        raise_where(l, "argument 3 is not a Vector".into())
    };
    let point = [at.0[0] as f64, at.0[1] as f64, at.0[2] as f64];
    body_at(l).attend(key, point, l.checknumber(4) as i32, l.checknumber(5));
    0
}

/// body:Focus()
///
/// Gives what the body's head looks at, or nil where it looks at nothing.
///
/// @return number|nil key The key it is kept under.
/// @return Vector point The point.
unsafe extern "C-unwind" fn body_focus(l: L) -> c_int {
    match body_at(l).focus() {
        Some((key, point)) => {
            l.pushnumber(key as f64);
            push_vector(l, &[point[0] as f32, point[1] as f32, point[2] as f32]);
            2
        }
        None => {
            l.pushnil();
            1
        }
    }
}

/// body:Forget(key)
///
/// Lets go of what the head keeps under a key.
///
/// @param key number The key `Attend` was given.
/// @return nil
unsafe extern "C-unwind" fn body_forget(l: L) -> c_int {
    body_at(l).forget(l.checknumber(2) as u32);
    0
}

impl Native for NextBotBody {
    const NAME: &'static CStr = c"CLuaNextBotBody";
    const METHODS: &'static [(&'static CStr, CFunction)] = &[
        (c"Tick", body_tick),
        (c"Reset", body_reset),
        (c"IsCrouching", body_is_crouching),
        (c"SetCrouching", body_set_crouching),
        (c"Attend", body_attend),
        (c"Focus", body_focus),
        (c"Forget", body_forget),
    ];
}

// Lifetime -----------------------------------------------------------------------------

/// The entity at `entity` is removed: it is forgotten by every vision, so none holds its
/// address past it, and its own components are let go.
pub(crate) unsafe fn entity_removed(b: &Binding, entity: usize) {
    let Some(gone) = Entity::from_raw(entity) else {
        return;
    };
    b.factions.borrow_mut().remove(gone);
    let visions: Vec<Rc<CLuaNextBotVision>> = {
        let mut parts = b.npc_parts.borrow_mut();
        parts.remove(&entity);
        parts.values().filter_map(|p| p.vision.clone()).collect()
    };
    for vision in visions {
        vision.forget(gone);
    }
}

/// The code the components point at is about to unload: they are let go.
pub(crate) unsafe fn close(b: &Binding) {
    b.npc_parts.borrow_mut().clear();
    *b.factions.borrow_mut() = Factions::default();
}
