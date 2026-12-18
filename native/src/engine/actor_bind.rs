//! An actor's engine components as Lua objects, as GMod gives a NextBot `loco`:
//! `actor.body` (CLuaBody), `actor.vision` (CLuaVision) and `actor.intention`
//! (CLuaIntention), on a CLuaNextBot and on a NextSoldier bot player alike.
//! `engine.Components(actor)` attaches them; `player.CreateNextBot2` does it itself.
//!
//! Each object holds only its actor's index and address, checked against the entity list
//! on every call, and asks INextBot for the component each time: the engine owns and frees
//! components, and a known entity lives in a vector that moves, so Lua never holds either.
//! The vision is the engine's own IVision (seen, recognized, remembered, in C++, at the
//! bot's update rate); the body is the engine's IBody but for the head, which GMod leaves a
//! stub and `body::look` turns; the intention runs `engine.*` with the actor as itself.
//! The slots are `crate::memory::layout`'s, checked against the binary by `crate::memory::actor_layout::read`.

use crate::engine::{self, binding, entity_at, eye_position, intention_of, virtual_at};
use crate::memory::actor_layout::{field_of_view, handle_index};
use crate::memory::layout::*;
use foundation::lua::{raise_where, set_function, CFunction, GLOBALSINDEX, L, TNUMBER, TUSERDATA};
use foundation::userdata::{self, Native};
use std::ffi::{c_int, CStr};
use std::ptr::null_mut;

type Point = [f32; 3];

/// A CLuaNextBot or a NextSoldier bot player, by its index and its address when attached.
#[derive(Clone, Copy)]
struct Actor {
    entindex: usize,
    entity: usize,
}

/// Whether the Lua entity at `index` is a NextSoldier bot player rather than a CLuaNextBot; a
/// Lua error for anything else, as [`Actor::at`] raises.
pub(crate) unsafe fn is_bot_player(l: L, index: c_int) -> bool {
    Actor::at(l, index).offset() == Some(PLAYER_INEXTBOT_OFFSET)
}

/// What an actor's argument is aimed at: an entity's address, or a point.
enum Target {
    Entity(usize),
    Point(Point),
}

impl Actor {
    /// The actor that the Lua entity at `index` is, or a Lua error naming what it is not.
    unsafe fn at(l: L, index: c_int) -> Actor {
        let (entity, entindex) = entity_at(l, index);
        let actor = Actor { entindex, entity };
        if actor.offset().is_none() {
            raise_where(
                l,
                format!("entity {entindex} is not a CLuaNextBot or a NextBot player"),
            );
        }
        actor
    }

    /// Where its INextBot sits in it, by what it is; None for anything else.
    unsafe fn offset(self) -> Option<usize> {
        if self.entity == 0 {
            return None;
        }
        let b = binding();
        match *(self.entity as *const usize) {
            vtable if vtable == b.bot_vtable => Some(INEXTBOT_OFFSET),
            vtable if vtable == b.player_vtable => Some(PLAYER_INEXTBOT_OFFSET),
            _ => None,
        }
    }

    /// Its INextBot, while it is still the entity at its index; else a Lua error.
    unsafe fn nextbot(self, l: L) -> usize {
        if engine::entity_by_index(self.entindex) != self.entity {
            raise_where(l, format!("actor {} is gone", self.entindex));
        }
        match self.offset() {
            Some(offset) => self.entity + offset,
            None => raise_where(l, format!("actor {} is gone", self.entindex)),
        }
    }

    /// Its component, from INextBot's getter, which makes it the first time it is asked.
    unsafe fn component(self, l: L, getter: usize) -> usize {
        let nextbot = self.nextbot(l);
        let get: unsafe extern "C" fn(usize) -> usize =
            std::mem::transmute(virtual_at(nextbot, getter));
        get(nextbot)
    }
}

// Lua values ------------------------------------------------------------------------

unsafe fn push_entity(l: L, entindex: usize) {
    l.getfield(GLOBALSINDEX, c"Entity");
    l.pushnumber(entindex as f64);
    l.call(1, 1);
}

unsafe fn push_vector(l: L, at: Point) {
    l.getfield(GLOBALSINDEX, c"Vector");
    for value in at {
        l.pushnumber(value as f64);
    }
    l.call(3, 1);
}

unsafe fn coordinate(l: L, index: c_int, name: &CStr) -> f32 {
    l.getfield(index, name);
    if l.type_of(-1) != TNUMBER {
        raise_where(
            l,
            format!("argument {index} is neither an entity nor a Vector"),
        );
    }
    let value = l.tonumber(-1) as f32;
    l.settop(-2);
    value
}

/// The entity or Vector at `index`: an empty entity is refused, as the engine's methods
/// would dereference it.
unsafe fn target_at(l: L, index: c_int) -> Target {
    l.getfield(GLOBALSINDEX, c"isentity");
    l.pushvalue(index);
    l.call(1, 1);
    let is_entity = l.toboolean(-1) != 0;
    l.settop(-2);
    if !is_entity {
        if l.type_of(index) != TUSERDATA {
            raise_where(
                l,
                format!("argument {index} is neither an entity nor a Vector"),
            );
        }
        return Target::Point([
            coordinate(l, index, c"x"),
            coordinate(l, index, c"y"),
            coordinate(l, index, c"z"),
        ]);
    }
    // NULL's EntIndex is -1, which would read as the world's slot
    l.getfield(GLOBALSINDEX, c"IsValid");
    l.pushvalue(index);
    l.call(1, 1);
    let valid = l.toboolean(-1) != 0;
    l.settop(-2);
    let (entity, _) = entity_at(l, index);
    if !valid || entity == 0 {
        raise_where(l, format!("argument {index} is not a valid entity"));
    }
    Target::Entity(entity)
}

unsafe fn entity_arg(l: L, index: c_int) -> usize {
    match target_at(l, index) {
        Target::Entity(entity) => entity,
        Target::Point(_) => raise_where(l, format!("argument {index} is not an entity")),
    }
}

unsafe fn point_arg(l: L, index: c_int) -> Point {
    match target_at(l, index) {
        Target::Point(at) => at,
        Target::Entity(_) => raise_where(l, format!("argument {index} is not a Vector")),
    }
}

/// An optional argument: its default when nil or absent.
unsafe fn number_or(l: L, index: c_int, default: f64) -> f64 {
    if l.type_of(index) <= 0 {
        default
    } else {
        l.checknumber(index)
    }
}

unsafe fn bool_or(l: L, index: c_int, default: bool) -> bool {
    if l.type_of(index) <= 0 {
        default
    } else {
        l.toboolean(index) != 0
    }
}

// Calls into the engine, by slot and signature ---------------------------------------

macro_rules! call {
    ($this:expr, $slot:expr, fn($($arg:ty),*) -> $ret:ty $(, $value:expr)*) => {{
        let this: usize = $this;
        let f: unsafe extern "C" fn(usize $(, $arg)*) -> $ret =
            std::mem::transmute(virtual_at(this, $slot));
        f(this $(, $value)*)
    }};
}

/// A `const Vector &` the engine returned, copied out.
unsafe fn vector_at(at: *const Point) -> Point {
    *at
}

// CLuaVision --------------------------------------------------------------------------

/// `actor.vision`: the engine's IVision of the actor.
pub(crate) struct CLuaVision(Actor);

unsafe fn vision_at(l: L) -> (Actor, usize) {
    let actor = userdata::get::<CLuaVision>(l, 1).0;
    (actor, actor.component(l, GET_VISION))
}

/// The entity a CKnownEntity is of, pushed, or nil when it is gone: the engine's GetEntity
/// checks its serial, and its handle gives the index.
unsafe fn push_known_entity(l: L, known: usize) -> bool {
    if known == 0 || call!(known, KNOWN_ENTITY, fn() -> usize) == 0 {
        l.pushnil();
        return false;
    }
    match handle_index(*((known + KNOWN_HANDLE) as *const u32)) {
        Some(index) => push_entity(l, index),
        None => l.pushnil(),
    }
    true
}

/// What a CKnownEntity the engine hands an action is, as two Lua values: the entity it is of
/// (nil when it is gone, as `push_known_entity`) and where it was last known, a Vector, read from
/// the field GetLastKnownPosition returns; nil and nil for none. The fields are the ones
/// `memory::actor_layout::read` holds to the binary as it binds; the pointer never reaches Lua.
pub(crate) unsafe fn push_known(l: L, known: usize) -> c_int {
    if known == 0 {
        l.pushnil();
        l.pushnil();
        return 2;
    }
    push_known_entity(l, known);
    // SAFETY: `known` is a live CKnownEntity the engine handed us; its last known position is
    // a Vector at KNOWN_LAST_POSITION, as `actor_layout::read` held GetLastKnownPosition to.
    push_vector(l, *((known + KNOWN_LAST_POSITION) as *const Point));
    2
}

/// engine.ProbeQuery(bot, name, subject)
///
/// Present only in a binary built with its `probe` feature. Asks the actor's own intention the
/// query `name` about `subject` through its IContextualQuery slot, as the engine's code would,
/// so the intention walks its Behaviors and each its actions from the innermost out:
/// `"ShouldPickUp"` with the entity, `"ShouldAttack"` with what the actor's vision knows of it. For
/// checking live that each query reaches its slot. Never in a shipped build.
///
/// @param bot NextBot A CLuaNextBot or a NextSoldier bot player.
/// @param name string `"ShouldPickUp"` or `"ShouldAttack"`; any other is refused.
/// @param subject Entity The item, or the entity the actor's vision must already know (`vision:AddKnownEntity`); one it does not know is refused.
/// @return number answer The intention's answer: 0 no, 1 yes, 2 no opinion.
#[cfg(feature = "probe")]
pub(crate) unsafe extern "C-unwind" fn probe_query(l: L) -> c_int {
    let actor = Actor::at(l, 1);
    let subject = entity_arg(l, 3);
    let (slot, argument) = match foundation::lua::string_at(l, 2) {
        Some(b"ShouldPickUp") => (SHOULD_PICK_UP, subject),
        Some(b"ShouldAttack") => {
            let vision = actor.component(l, GET_VISION);
            let known = call!(vision, VISION_GET_KNOWN, fn(usize) -> usize, subject);
            if known == 0 {
                raise_where(l, "the bot's vision does not know argument 3".into());
            }
            (SHOULD_ATTACK, known)
        }
        _ => raise_where(l, "ProbeQuery asks ShouldPickUp or ShouldAttack".into()),
    };
    let nextbot = actor.nextbot(l);
    let query = actor.component(l, GET_INTENTION) + INTENTION_QUERY;
    // SAFETY: `query` is the bot's live IIntention's IContextualQuery subobject (INTENTION_QUERY,
    // held at bind), whose slot `slot` takes `(this, me, pointer)` and answers a QueryResultType
    // (memory::action_layout_binary holds the slots to the binary); `argument` is an entity or a
    // known entity the engine holds, and `nextbot` the bot's INextBot.
    let ask: unsafe extern "C" fn(usize, usize, usize) -> i32 =
        std::mem::transmute(virtual_at(query, slot));
    l.pushnumber(f64::from(ask(query, nextbot, argument)));
    1
}

/// vision:GetPrimaryKnownThreat([onlyVisible])
///
/// Gives the entity the actor's engine vision most fears. Its enemies are the engine's, by team.
///
/// @param onlyVisible boolean True to ask only of those in sight; false where none is given.
/// @return Entity|nil threat The entity, or nil for none.
unsafe extern "C-unwind" fn vision_primary_threat(l: L) -> c_int {
    let (_, vision) = vision_at(l);
    let visible = bool_or(l, 2, false);
    push_known_entity(
        l,
        call!(vision, VISION_PRIMARY_THREAT, fn(bool) -> usize, visible),
    );
    1
}

/// vision:GetClosestKnown([team])
///
/// Gives the nearest entity the actor's engine vision knows of a team.
///
/// @param team number The team; any team where none is given.
/// @return Entity|nil known The entity, or nil for none.
unsafe extern "C-unwind" fn vision_closest_known(l: L) -> c_int {
    let (_, vision) = vision_at(l);
    let team = number_or(l, 2, TEAM_ANY as f64) as i32;
    push_known_entity(
        l,
        call!(vision, VISION_CLOSEST_KNOWN, fn(i32) -> usize, team),
    );
    1
}

/// vision:GetKnownCount([team[, onlyVisible[, rangeLimit]]])
///
/// Counts the entities the actor's engine vision knows of.
///
/// @param team number The team counted; any team where none is given.
/// @param onlyVisible boolean True to count only those in sight; false where none is given.
/// @param rangeLimit number How far it counts; any distance where none is given.
/// @return number count How many it knows of.
unsafe extern "C-unwind" fn vision_known_count(l: L) -> c_int {
    let (_, vision) = vision_at(l);
    let team = number_or(l, 2, TEAM_ANY as f64) as i32;
    let visible = bool_or(l, 3, false);
    let range = number_or(l, 4, -1.0) as f32;
    let count = call!(
        vision,
        VISION_KNOWN_COUNT,
        fn(i32, bool, f32) -> i32,
        team,
        visible,
        range
    );
    l.pushnumber(count as f64);
    1
}

/// vision:GetKnown(entity)
///
/// Gives what the actor's engine vision knows of an entity.
///
/// @param entity Entity The entity asked about.
/// @return table|nil known `entity`; `pos`, where it was last known; the booleans `posSeen`, `visible` (in view now), `visibleRecently` and `everVisible`; and the seconds `sinceSeen`, `sinceKnown`, `sinceBecameKnown` and `sinceBecameVisible`. Nil for an entity it does not know.
unsafe extern "C-unwind" fn vision_get_known(l: L) -> c_int {
    let (_, vision) = vision_at(l);
    let subject = entity_arg(l, 2);
    let known = call!(vision, VISION_GET_KNOWN, fn(usize) -> usize, subject);
    if known == 0 {
        l.pushnil();
        return 1;
    }
    l.createtable(0, 10);
    let table = l.gettop();
    if push_known_entity(l, known) {
        l.setfield(table, c"entity");
    } else {
        l.settop(table);
    }
    push_vector(
        l,
        vector_at(call!(known, KNOWN_POSITION, fn() -> *const Point)),
    );
    l.setfield(table, c"pos");
    let flags: [(&CStr, usize); 4] = [
        (c"posSeen", KNOWN_POSITION_SEEN),
        (c"visible", KNOWN_VISIBLE_NOW),
        (c"visibleRecently", KNOWN_VISIBLE_RECENTLY),
        (c"everVisible", KNOWN_EVER_VISIBLE),
    ];
    for (name, slot) in flags {
        l.pushboolean(call!(known, slot, fn() -> bool) as c_int);
        l.setfield(table, name);
    }
    let times: [(&CStr, usize); 4] = [
        (c"sinceSeen", KNOWN_SINCE_SEEN),
        (c"sinceKnown", KNOWN_SINCE_KNOWN),
        (c"sinceBecameKnown", KNOWN_SINCE_BECAME_KNOWN),
        (c"sinceBecameVisible", KNOWN_SINCE_BECAME_VISIBLE),
    ];
    for (name, slot) in times {
        l.pushnumber(call!(known, slot, fn() -> f32) as f64);
        l.setfield(table, name);
    }
    1
}

/// IForEachKnownEntity, which ForEachKnownEntity calls for each it has recognized.
#[repr(C)]
struct Collect {
    vtable: *const usize,
    found: Vec<usize>,
}

unsafe extern "C" fn collect_inspect(this: *mut Collect, known: usize) -> bool {
    crate::memory::hook::guard(
        "IForEachKnownEntity Inspect",
        || {
            if call!(known, KNOWN_ENTITY, fn() -> usize) != 0 {
                if let Some(index) = handle_index(*((known + KNOWN_HANDLE) as *const u32)) {
                    (*this).found.push(index);
                }
            }
            true
        },
        || false,
    )
}

static COLLECT_VTABLE: [unsafe extern "C" fn(*mut Collect, usize) -> bool; 1] = [collect_inspect];

/// vision:GetKnownEntities()
///
/// Lists the entities the actor's engine vision has recognized.
///
/// @return table entities The entities, as a list.
unsafe extern "C-unwind" fn vision_known_entities(l: L) -> c_int {
    let (_, vision) = vision_at(l);
    let mut collect = Collect {
        vtable: COLLECT_VTABLE.as_ptr().cast(),
        found: Vec::new(),
    };
    call!(
        vision,
        VISION_FOR_EACH_KNOWN,
        fn(*mut Collect) -> bool,
        &mut collect
    );
    l.createtable(collect.found.len() as c_int, 0);
    for (place, index) in collect.found.iter().enumerate() {
        push_entity(l, *index);
        l.rawseti(-2, place as c_int + 1);
    }
    1
}

/// vision:AddKnownEntity(entity)
///
/// Has the actor's engine vision know of an entity now, unseen. It changes the engine's known set.
///
/// @param entity Entity The entity.
/// @return nil
unsafe extern "C-unwind" fn vision_add_known(l: L) -> c_int {
    let (_, vision) = vision_at(l);
    let subject = entity_arg(l, 2);
    call!(vision, VISION_ADD_KNOWN, fn(usize) -> (), subject);
    0
}

/// vision:ForgetEntity(entity)
///
/// Takes an entity out of what the actor's engine vision knows. It changes the engine's known set.
///
/// @param entity Entity The entity.
/// @return nil
unsafe extern "C-unwind" fn vision_forget(l: L) -> c_int {
    let (_, vision) = vision_at(l);
    let subject = entity_arg(l, 2);
    call!(vision, VISION_FORGET, fn(usize) -> (), subject);
    0
}

/// vision:ForgetAllKnownEntities()
///
/// Empties what the actor's engine vision knows.
///
/// @return nil
unsafe extern "C-unwind" fn vision_forget_all(l: L) -> c_int {
    let (_, vision) = vision_at(l);
    call!(vision, VISION_FORGET_ALL, fn() -> ());
    0
}

/// vision:IsAbleToSee(subject[, checkFOV])
///
/// Says whether the actor's engine vision can see an entity or a point: within its range, in its
/// field of view, not hidden by fog and in clear sight.
///
/// @param subject Entity|Vector What is asked about.
/// @param checkFOV boolean False to leave its field of view unchecked; true where none is given.
/// @return boolean sees True where it can see it.
unsafe extern "C-unwind" fn vision_able_to_see(l: L) -> c_int {
    let (_, vision) = vision_at(l);
    let fov = field_of_view(bool_or(l, 3, true));
    let able = match target_at(l, 2) {
        Target::Entity(subject) => call!(
            vision,
            VISION_ABLE_TO_SEE,
            fn(usize, i32, *mut Point) -> bool,
            subject,
            fov,
            null_mut()
        ),
        Target::Point(at) => call!(
            vision,
            VISION_ABLE_TO_SEE_POINT,
            fn(*const Point, i32) -> bool,
            &at,
            fov
        ),
    };
    l.pushboolean(able as c_int);
    1
}

/// vision:IsInFieldOfView(subject)
///
/// Says whether an entity or a point is within the actor's engine vision's field of view. Its sight is
/// not checked.
///
/// @param subject Entity|Vector What is asked about.
/// @return boolean within True where it is within its field of view.
unsafe extern "C-unwind" fn vision_in_fov(l: L) -> c_int {
    let (_, vision) = vision_at(l);
    let within = match target_at(l, 2) {
        Target::Entity(subject) => call!(vision, VISION_IN_FOV, fn(usize) -> bool, subject),
        Target::Point(at) => call!(vision, VISION_IN_FOV_POINT, fn(*const Point) -> bool, &at),
    };
    l.pushboolean(within as c_int);
    1
}

/// vision:IsLineOfSightClear(point)
///
/// Says whether nothing blocks the actor's sight of a point.
///
/// @param point Vector The point.
/// @return boolean clear True where nothing blocks it.
unsafe extern "C-unwind" fn vision_clear_to_point(l: L) -> c_int {
    let (_, vision) = vision_at(l);
    let at = point_arg(l, 2);
    let clear = call!(vision, VISION_CLEAR_TO_POINT, fn(*const Point) -> bool, &at);
    l.pushboolean(clear as c_int);
    1
}

/// vision:IsLineOfSightClearToEntity(entity)
///
/// Says whether nothing blocks the actor's sight of an entity.
///
/// @param entity Entity The entity.
/// @return boolean clear True where nothing blocks it.
unsafe extern "C-unwind" fn vision_clear_to(l: L) -> c_int {
    let (_, vision) = vision_at(l);
    let subject = entity_arg(l, 2);
    let clear = call!(
        vision,
        VISION_CLEAR_TO,
        fn(usize, *mut Point) -> bool,
        subject,
        null_mut()
    );
    l.pushboolean(clear as c_int);
    1
}

/// vision:IsLookingAt(subject[, cosTolerance])
///
/// Says whether the actor's view points at an entity or a point, within a tolerance.
///
/// @param subject Entity|Vector What is asked about.
/// @param cosTolerance number The cosine of the widest angle that counts; 0.95 where none is given.
/// @return boolean looking True where it looks at it.
unsafe extern "C-unwind" fn vision_looking_at(l: L) -> c_int {
    let (_, vision) = vision_at(l);
    let tolerance = number_or(l, 3, 0.95) as f32;
    let looking = match target_at(l, 2) {
        Target::Entity(subject) => {
            call!(
                vision,
                VISION_LOOKING_AT,
                fn(usize, f32) -> bool,
                subject,
                tolerance
            )
        }
        Target::Point(at) => call!(
            vision,
            VISION_LOOKING_AT_POINT,
            fn(*const Point, f32) -> bool,
            &at,
            tolerance
        ),
    };
    l.pushboolean(looking as c_int);
    1
}

macro_rules! vision_number {
    ($name:ident, $slot:expr, $doc:literal) => {
        #[doc = $doc]
        unsafe extern "C-unwind" fn $name(l: L) -> c_int {
            let (_, vision) = vision_at(l);
            l.pushnumber(call!(vision, $slot, fn() -> f32) as f64);
            1
        }
    };
}

vision_number!(
    vision_fov,
    VISION_FOV,
    "vision:GetFieldOfView() -> number: Gives the field of view of the bot's engine vision, in degrees across."
);
vision_number!(
    vision_default_fov,
    VISION_DEFAULT_FOV,
    "vision:GetDefaultFieldOfView() -> number: Gives the field of view the bot's engine vision has by default, in degrees across."
);
vision_number!(
    vision_max_range,
    VISION_MAX_RANGE,
    "vision:GetMaxVisionRange() -> number: Gives how far the bot's engine vision sees, in units."
);
vision_number!(
    vision_min_recognize,
    VISION_MIN_RECOGNIZE,
    "vision:GetMinRecognizeTime() -> number: Gives how long the bot's engine vision must see an entity before it is recognized, in seconds."
);

/// vision:SetFieldOfView(degrees)
///
/// Sets the actor's engine vision's field of view.
///
/// @param degrees number The field of view, in degrees across.
/// @return nil
unsafe extern "C-unwind" fn vision_set_fov(l: L) -> c_int {
    let (_, vision) = vision_at(l);
    let degrees = l.checknumber(2) as f32;
    call!(vision, VISION_SET_FOV, fn(f32) -> (), degrees);
    0
}

/// vision:SetMaxVisionRange(units)
///
/// Sets how far a CLuaNextBot's engine vision sees. A bot player's vision has no range of its own to
/// set, so it is refused with a Lua error, as is a vision the binary made.
///
/// @param units number The range, in units.
/// @return nil
unsafe extern "C-unwind" fn vision_set_max_range(l: L) -> c_int {
    let (actor, vision) = vision_at(l);
    let range = l.checknumber(2) as f32;
    if Ok(*(vision as *const usize)) != binding().components {
        raise_where(
            l,
            format!("actor {}'s vision has no range to set", actor.entindex),
        );
    }
    call!(vision, VISION_SET_MAX_RANGE, fn(f32) -> (), range);
    0
}

/// vision:GetTimeSinceVisible([team])
///
/// Gives the time since the actor's engine vision last saw one of a team.
///
/// @param team number The team; any team where none is given.
/// @return number seconds The seconds since.
unsafe extern "C-unwind" fn vision_since_visible(l: L) -> c_int {
    let (_, vision) = vision_at(l);
    let team = number_or(l, 2, TEAM_ANY as f64) as i32;
    l.pushnumber(call!(vision, VISION_TIME_SINCE_VISIBLE, fn(i32) -> f32, team) as f64);
    1
}

unsafe extern "C-unwind" fn vision_tostring(l: L) -> c_int {
    let actor = userdata::get::<CLuaVision>(l, 1).0;
    foundation::lua::push_str(l, &format!("CLuaVision [{}]", actor.entindex));
    1
}

impl Native for CLuaVision {
    const NAME: &'static CStr = c"CLuaVision";
    const METHODS: &'static [(&'static CStr, CFunction)] = &[
        (c"__tostring", vision_tostring),
        (c"GetPrimaryKnownThreat", vision_primary_threat),
        (c"GetClosestKnown", vision_closest_known),
        (c"GetKnownCount", vision_known_count),
        (c"GetKnown", vision_get_known),
        (c"GetKnownEntities", vision_known_entities),
        (c"AddKnownEntity", vision_add_known),
        (c"ForgetEntity", vision_forget),
        (c"ForgetAllKnownEntities", vision_forget_all),
        (c"IsAbleToSee", vision_able_to_see),
        (c"IsInFieldOfView", vision_in_fov),
        (c"IsLineOfSightClear", vision_clear_to_point),
        (c"IsLineOfSightClearToEntity", vision_clear_to),
        (c"IsLookingAt", vision_looking_at),
        (c"GetFieldOfView", vision_fov),
        (c"GetDefaultFieldOfView", vision_default_fov),
        (c"SetFieldOfView", vision_set_fov),
        (c"GetMaxVisionRange", vision_max_range),
        (c"SetMaxVisionRange", vision_set_max_range),
        (c"GetMinRecognizeTime", vision_min_recognize),
        (c"GetTimeSinceVisible", vision_since_visible),
    ];
}

// CLuaBody ----------------------------------------------------------------------------

/// `actor.body`: the engine's IBody of the actor, and its head, which is ours.
pub(crate) struct CLuaBody(Actor);

unsafe fn body_at(l: L) -> (Actor, usize) {
    let actor = userdata::get::<CLuaBody>(l, 1).0;
    (actor, actor.component(l, GET_BODY))
}

/// `f` on the head a NextSoldier is given by engine.SetupLook; None for any other actor, or one
/// with no head. `f` must not call into Lua or the engine.
unsafe fn with_head_of<R>(
    l: L,
    actor: Actor,
    f: impl FnOnce(&mut crate::nb_intention::main_nextbotplayer::Head) -> R,
) -> Option<R> {
    let nextbot = actor.nextbot(l);
    if actor.offset() != Some(PLAYER_INEXTBOT_OFFSET) {
        return None;
    }
    crate::engine::with_soldier(intention_of(nextbot), |soldier| {
        soldier.head.as_mut().map(f)
    })
    .flatten()
}

/// body:AimHeadTowards(subject, reason)
///
/// Asks a bot player's head to look at an entity or a point. `reason` names one of its head's
/// `Asked` sources (`engine.SetupLook`), which carries the priority and how long the request holds,
/// as IBody's own arguments do. An entity is looked at where its eyes are now.
///
/// @param subject Entity|Vector What it looks at.
/// @param reason string The name of one of its head's `Asked` sources; a name its head has no such source of is refused with a Lua error.
/// @return boolean taken Whether the head took it.
unsafe extern "C-unwind" fn body_aim_head(l: L) -> c_int {
    let (actor, _) = body_at(l);
    let (target, subject) = match target_at(l, 2) {
        Target::Entity(subject) => (eye_position(subject), Some(subject)),
        Target::Point(at) => (at, None),
    };
    let reason = foundation::lua::string_at(l, 3)
        .map(|text| String::from_utf8_lossy(text).into_owned())
        .unwrap_or_default();
    // Some(None): a head with no such source; raised once nothing is held
    let aimed = with_head_of(l, actor, |head| {
        head.look.asked(&reason).map(|source| {
            let asked = head.look.source(source);
            let (priority, seconds) = (asked.priority, asked.seconds());
            (
                head.look.aim_why(head.now, source, target),
                priority,
                seconds,
            )
        })
    });
    let taken = match aimed {
        Some(Some((aimed, priority, seconds))) => {
            debug_aim(actor, subject, target, aimed, priority, seconds, &reason);
            aimed.taken()
        }
        Some(None) => raise_where(l, format!("its head has no Asked source {reason:?}")),
        None => raise_where(
            l,
            format!(
                "actor {}'s head has no config: engine.SetupLook",
                actor.entindex
            ),
        ),
    };
    l.pushboolean(taken as c_int);
    1
}

/// What PlayerBody::AimHeadTowards writes of the request under `nb_debug LOOK_AT`, once the
/// head is let go of: of `subject` where it was an entity's, else of the point.
///
/// # Safety
/// On Lua's one thread with the binding open; `actor` and `subject` are live entities, and
/// nothing of the soldiers is borrowed.
unsafe fn debug_aim(
    actor: Actor,
    subject: Option<usize>,
    target: [f32; 3],
    aimed: crate::nb_body::look::Aimed,
    priority: crate::nb_body::look::Priority,
    seconds: f32,
    reason: &str,
) {
    use crate::debug::nextbot_debug::{self, Debugger, Request, NEXTBOT_LOOK_AT};
    use crate::nb_player::component::{Entity, Vector};
    let debug = crate::engine::nextbot_debug_bind::debugger();
    let Some(me) = Entity::from_raw(actor.entity) else {
        return;
    };
    if !debug.is_debugging(me, NEXTBOT_LOOK_AT) {
        return;
    }
    let classname = subject
        .and_then(Entity::from_raw)
        .map(|subject| debug.classname(subject));
    let request = match &classname {
        Some(classname) => Request::Subject(classname, Vector(target)),
        None => Request::Point(Vector(target)),
    };
    let now = crate::engine::nextbot_bind::cur_time();
    nextbot_debug::aim_head(&debug, now, me, request, aimed, priority, seconds, reason);
}

/// body:IsHeadSteady()
///
/// Says whether the actor's head turns slower than its steady rate. For an actor whose head is not the
/// binary's, it is what its body's own `IsHeadSteady` answers: the engine's `IBody`, which turns no
/// head and so is always true, or the Lua table's method where `engine.OverrideComponent` took an actor
/// player's body over.
///
/// @return boolean steady True while its head is steady.
unsafe extern "C-unwind" fn body_head_steady(l: L) -> c_int {
    let (actor, body) = body_at(l);
    let steady = match with_head_of(l, actor, |head| head.look.is_steady()) {
        Some(steady) => steady,
        None => call!(body, BODY_HEAD_STEADY, fn() -> bool),
    };
    l.pushboolean(steady as c_int);
    1
}

/// body:IsHeadAimingOnTarget()
///
/// Says whether the actor's head has a target and has come to rest on it.
///
/// @return boolean resting True while it rests on its target.
unsafe extern "C-unwind" fn body_head_on_target(l: L) -> c_int {
    let (actor, body) = body_at(l);
    let on = match with_head_of(l, actor, |head| {
        head.look.target().is_some() && head.look.is_steady()
    }) {
        Some(on) => on,
        None => call!(body, BODY_HEAD_ON_TARGET, fn() -> bool),
    };
    l.pushboolean(on as c_int);
    1
}

/// body:StartActivity(act[, flags])
///
/// Starts an activity on the actor's engine body.
///
/// @param act number The activity, an `ACT_*` value.
/// @param flags number The body's activity flags; 0 where none is given.
/// @return boolean taken Whether it took the activity.
unsafe extern "C-unwind" fn body_start_activity(l: L) -> c_int {
    let (_, body) = body_at(l);
    let activity = l.checknumber(2) as i32;
    let flags = number_or(l, 3, 0.0) as u32;
    let started = call!(
        body,
        BODY_START_ACTIVITY,
        fn(i32, u32) -> bool,
        activity,
        flags
    );
    l.pushboolean(started as c_int);
    1
}

/// body:IsActivity(act)
///
/// Says whether the actor's engine body plays an activity.
///
/// @param act number The activity, an `ACT_*` value.
/// @return boolean plays True while it plays it.
unsafe extern "C-unwind" fn body_is_activity(l: L) -> c_int {
    let (_, body) = body_at(l);
    let activity = l.checknumber(2) as i32;
    l.pushboolean(call!(body, BODY_IS_ACTIVITY, fn(i32) -> bool, activity) as c_int);
    1
}

macro_rules! body_value {
    ($name:ident, $slot:expr, $ret:ty, $push:ident, $doc:literal) => {
        #[doc = $doc]
        unsafe extern "C-unwind" fn $name(l: L) -> c_int {
            let (_, body) = body_at(l);
            let value = call!(body, $slot, fn() -> $ret);
            $push(l, value);
            1
        }
    };
}

unsafe fn push_float(l: L, value: f32) {
    l.pushnumber(value as f64);
}

unsafe fn push_int(l: L, value: i32) {
    l.pushnumber(value as f64);
}

unsafe fn push_vector_ref(l: L, at: *const Point) {
    push_vector(l, vector_at(at));
}

body_value!(
    body_activity,
    BODY_ACTIVITY,
    i32,
    push_int,
    "body:GetActivity() -> number: Gives the activity the bot's engine body plays, an `ACT_*` value."
);
body_value!(
    body_solid_mask,
    BODY_SOLID_MASK,
    i32,
    push_int,
    "body:GetSolidMask() -> number: Gives what the bot's engine body is stopped by, a `MASK_*` contents mask."
);
body_value!(
    body_collision_group,
    BODY_COLLISION_GROUP,
    i32,
    push_int,
    "body:GetCollisionGroup() -> number: Gives the bot's collision group, a `COLLISION_GROUP_*` value."
);
body_value!(
    body_hull_width,
    BODY_HULL_WIDTH,
    f32,
    push_float,
    "body:GetHullWidth() -> number: Gives the width of the bot's hull, in units."
);
body_value!(
    body_hull_height,
    BODY_HULL_HEIGHT,
    f32,
    push_float,
    "body:GetHullHeight() -> number: Gives the height of the bot's hull as it stands or crouches now, in units."
);
body_value!(
    body_stand_height,
    BODY_STAND_HEIGHT,
    f32,
    push_float,
    "body:GetStandHullHeight() -> number: Gives the height of the bot's hull standing, in units."
);
body_value!(
    body_crouch_height,
    BODY_CROUCH_HEIGHT,
    f32,
    push_float,
    "body:GetCrouchHullHeight() -> number: Gives the height of the bot's hull crouching, in units."
);
body_value!(
    body_hull_mins,
    BODY_HULL_MINS,
    *const Point,
    push_vector_ref,
    "body:GetHullMins() -> Vector: Gives the lower corner of the bot's hull."
);
body_value!(
    body_hull_maxs,
    BODY_HULL_MAXS,
    *const Point,
    push_vector_ref,
    "body:GetHullMaxs() -> Vector: Gives the upper corner of the bot's hull."
);
body_value!(
    body_eye_position,
    BODY_EYE_POSITION,
    *const Point,
    push_vector_ref,
    "body:GetEyePosition() -> Vector: Gives where the bot's eyes are."
);
body_value!(
    body_view_vector,
    BODY_VIEW_VECTOR,
    *const Point,
    push_vector_ref,
    "body:GetViewVector() -> Vector: Gives which way the bot looks."
);

unsafe extern "C-unwind" fn body_tostring(l: L) -> c_int {
    let actor = userdata::get::<CLuaBody>(l, 1).0;
    foundation::lua::push_str(l, &format!("CLuaBody [{}]", actor.entindex));
    1
}

impl Native for CLuaBody {
    const NAME: &'static CStr = c"CLuaBody";
    const METHODS: &'static [(&'static CStr, CFunction)] = &[
        (c"__tostring", body_tostring),
        (c"AimHeadTowards", body_aim_head),
        (c"IsHeadSteady", body_head_steady),
        (c"IsHeadAimingOnTarget", body_head_on_target),
        (c"StartActivity", body_start_activity),
        (c"IsActivity", body_is_activity),
        (c"GetActivity", body_activity),
        (c"GetSolidMask", body_solid_mask),
        (c"GetCollisionGroup", body_collision_group),
        (c"GetHullWidth", body_hull_width),
        (c"GetHullHeight", body_hull_height),
        (c"GetStandHullHeight", body_stand_height),
        (c"GetCrouchHullHeight", body_crouch_height),
        (c"GetHullMins", body_hull_mins),
        (c"GetHullMaxs", body_hull_maxs),
        (c"GetEyePosition", body_eye_position),
        (c"GetViewVector", body_view_vector),
    ];
}

// CLuaIntention -----------------------------------------------------------------------

/// `actor.intention`: its behaviour trees in the engine's statechart, through `engine.*`
/// with the actor as itself: `actor.intention:Insert(action)` is `engine.Insert(actor,
/// action)`.
pub(crate) struct CLuaIntention(Actor);

macro_rules! forward {
    ($(#[$doc:meta])* $name:ident, $to:path) => {
        $(#[$doc])*
        unsafe extern "C-unwind" fn $name(l: L) -> c_int {
            let actor = userdata::get::<CLuaIntention>(l, 1).0;
            actor.nextbot(l);
            push_entity(l, actor.entindex);
            l.replace(1);
            $to(l)
        }
    };
}

forward!(
    /// intention:Insert(action[, me])
    ///
    /// Calls `engine.Insert` on the actor this intention belongs to.
    ///
    /// @param action table The action, a table of hooks, or a native kind's config.
    /// @param me any What its hooks are given first; the actor where none is given.
    /// @return nil
    intention_insert,
    engine::insert
);
forward!(
    /// intention:Event(name, ...)
    ///
    /// Calls `engine.Event` on the actor this intention belongs to.
    ///
    /// @param name string The event's name, which is the hook's.
    /// @param ... any The arguments the hook is called with after `me`.
    /// @return nil
    intention_event,
    engine::event
);
forward!(
    /// intention:Query(name, ...)
    ///
    /// Calls `engine.Query` on the actor this intention belongs to.
    ///
    /// @param name string The query's name, which is the hook's.
    /// @param ... any The arguments the hook is called with after `me`.
    /// @return any answer The first answer, or nothing where no action gave one.
    intention_query,
    engine::query
);
forward!(
    /// intention:End()
    ///
    /// Calls `engine.End` on the actor this intention belongs to.
    ///
    /// @return nil
    intention_end,
    engine::end
);
forward!(
    /// intention:Stack()
    ///
    /// Calls `engine.Stack` on the actor this intention belongs to.
    ///
    /// @return table frames The frames, outermost first.
    intention_stack,
    engine::stack
);
forward!(
    /// intention:Command(text)
    ///
    /// Calls `engine.Command` on the actor this intention belongs to.
    ///
    /// @param text string The command.
    /// @return nil
    intention_command,
    engine::command
);
forward!(
    /// intention:ShouldHurry()
    ///
    /// Calls `engine.ShouldHurry` on the actor this intention belongs to.
    ///
    /// @return number answer The answer: 0 no, 1 yes, 2 no opinion.
    intention_should_hurry,
    engine::query_hurry
);
forward!(
    /// intention:SetManualUpdate()
    ///
    /// Calls `engine.SetManualUpdate` on the actor this intention belongs to.
    ///
    /// @return nil
    intention_pace,
    engine::pace
);
forward!(
    /// intention:Update(interval)
    ///
    /// Calls `engine.Update` on the actor this intention belongs to.
    ///
    /// @param interval number The seconds since its tree last ran.
    /// @return nil
    intention_update,
    engine::update_now
);
forward!(
    /// intention:InsertGroup(action[, me])
    ///
    /// Calls `engine.InsertGroup` on the actor this intention belongs to.
    ///
    /// @param action table The legs' root action, a table of hooks, or a native kind's config.
    /// @param me any What its hooks are given first; the actor where none is given.
    /// @return nil
    intention_insert_group,
    engine::insert_group
);
forward!(
    /// intention:EndGroup()
    ///
    /// Calls `engine.EndGroup` on the actor this intention belongs to.
    ///
    /// @return nil
    intention_end_group,
    engine::end_group
);
forward!(
    /// intention:GroupStack()
    ///
    /// Calls `engine.GroupStack` on the actor this intention belongs to.
    ///
    /// @return table frames The frames of its legs, outermost first.
    intention_group_stack,
    engine::group_stack
);
forward!(
    /// intention:GroupPush()
    ///
    /// Calls `engine.GroupPush` on the actor this intention belongs to.
    ///
    /// @return number x The push along x.
    /// @return number y The push along y.
    intention_group_push,
    engine::group_push
);

unsafe extern "C-unwind" fn intention_tostring(l: L) -> c_int {
    let actor = userdata::get::<CLuaIntention>(l, 1).0;
    foundation::lua::push_str(l, &format!("CLuaIntention [{}]", actor.entindex));
    1
}

impl Native for CLuaIntention {
    const NAME: &'static CStr = c"CLuaIntention";
    const METHODS: &'static [(&'static CStr, CFunction)] = &[
        (c"__tostring", intention_tostring),
        (c"Insert", intention_insert),
        (c"Event", intention_event),
        (c"Query", intention_query),
        (c"End", intention_end),
        (c"Stack", intention_stack),
        (c"Command", intention_command),
        (c"ShouldHurry", intention_should_hurry),
        (c"SetManualUpdate", intention_pace),
        (c"Update", intention_update),
        (c"InsertGroup", intention_insert_group),
        (c"EndGroup", intention_end_group),
        (c"GroupStack", intention_group_stack),
        (c"GroupPush", intention_group_push),
    ];
}

// Attaching ---------------------------------------------------------------------------

/// Sets `body`, `vision` and `intention` on the actor at `index`. Where it `sees`, its vision
/// is made now, if it was not, so the engine updates it from now on; where not, it is left
/// unmade (GMod's CLuaNextBot makes it on first use), and the engine never updates it unless
/// something asks it of `actor.vision`.
pub(crate) unsafe fn attach(l: L, index: c_int, sees: bool) {
    if let Err(why) = &binding().components {
        raise_where(l, format!("the components are not bound: {why}"));
    }
    let actor = Actor::at(l, index);
    if sees {
        actor.component(l, GET_VISION);
    }
    userdata::push(l, CLuaBody(actor));
    l.setfield(index, c"body");
    userdata::push(l, CLuaVision(actor));
    l.setfield(index, c"vision");
    userdata::push(l, CLuaIntention(actor));
    l.setfield(index, c"intention");
}

/// engine.Components(bot[, sees])
///
/// Sets an actor's `body`, `vision` and `intention`, the handles of its engine components, on its
/// table: a CLuaNextBot's, or a bot player's, though `player.CreateNextBot2` sets a bot player's
/// itself.
///
/// @param bot Entity A NextBot or a bot player made by `player.CreateNextBot2`.
/// @param sees boolean False to leave its vision unmade, as `base_nextbot2` passes it: its own vision
/// (CLuaNextBotVision) takes the place of the engine's IVision. Where none is given, or nil, it is made.
/// @return Entity bot The actor.
unsafe extern "C-unwind" fn components(l: L) -> c_int {
    let given = l.gettop() >= 2;
    let kind = given.then(|| l.type_of(2));
    let sees = match crate::memory::actor_layout::sees_from(kind, given && l.toboolean(2) != 0) {
        Ok(sees) => sees,
        Err(why) => raise_where(l, format!("engine.Components: {why}")),
    };
    l.settop(1);
    attach(l, 1, sees);
    1
}

/// What this adds to `nextbot2.engine`, the table on the stack's top: `Components` where
/// the components bound, else `ComponentsRefused`, saying why, as `refused` does for the whole.
pub(crate) unsafe fn provide(l: L) {
    match &binding().components {
        Ok(_) => set_function(l, c"Components", components),
        // Why there is no `engine.Components`: the engine's components were not found as the
        // binary reads them. Where it is set, no bot's `body`, `vision` or `intention` is made.
        Err(why) => {
            foundation::lua::push_str(l, why);
            l.setfield(-2, c"ComponentsRefused");
        }
    }
}
