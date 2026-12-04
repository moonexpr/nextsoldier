//! What only win64's binding binds yet: bot players (NextSoldiers, their head, their buttons,
//! their group's tree), the components in Rust, the engine's world, a path's native cost and
//! compute, each read from server.dll beside the core (`read`) and published with it (`publish`).
//! Linux publishes each refused instead (`linux`); a slice of `docs/nextbot2-linux-plan.md` that
//! binds one there moves it from here to the core.

use super::*;
use crate::memory::hook::Swap;
use crate::memory::image::Image;
use crate::nb_body::look::{Angles, Kind as SourceKind, Look, Point, Priority, Source, Tuning};
use crate::nb_body::reach::Reach;
use crate::nb_intention::main_nextbotplayer::{
    self, create_next_bot2, release_soldier, Head, Soldier,
};

/// The running server's image: server.dll as mapped, its sections where its headers say.
pub(super) unsafe fn server_image() -> Result<Image<'static>, String> {
    let module = crate::sys::windows::loaded(c"server.dll").map_err(|e| e.to_string())?;
    crate::memory::pe::parse(module.bytes, Some(module.base)).map_err(|e| format!("{e:?}"))
}

/// What `read` finds for the parts beside the core, absolute.
pub(super) struct Parts {
    pub(super) components: Result<usize, String>,
    pub(super) player_input: Result<usize, String>,
    pub(super) base_intention_destructor: Destructors,
    pub(super) player_intention: Box<[usize]>,
    pub(super) reach: Result<Reach, String>,
    pub(super) actors: crate::nb_player::actors_bind::Actors,
}

/// Reads the parts from the running binary, beside what `server` checked: the intentions a bot
/// player's and a legged bot's vtables are made of, and each part that refuses alone.
pub(super) unsafe fn read(image: &Image, server: &Server) -> Result<Parts, String> {
    let base = image.base as usize;
    let absolute_slots =
        |slots: &[usize]| -> Box<[usize]> { slots.iter().map(|rva| base + rva).collect() };
    let mut player_intention = absolute_slots(&server.base_intention_slots);
    let base_intention_destructor =
        Destructors::host(&player_intention).ok_or("IIntention has no destructor")?;
    main_nextbotplayer::install(&mut player_intention);
    let reach = crate::nb_body::reach::read(image).map(|reach| Reach {
        set_eye_angles: base + reach.set_eye_angles,
        alive_is_field: reach.alive_is_field,
        player_vtables: reach
            .player_vtables
            .iter()
            .map(|table| base + table)
            .collect(),
        calc_abs_velocity: base + reach.calc_abs_velocity,
    });
    let components = crate::memory::actor_layout::read(image).map(|c| base + c.lua_vision);
    let actors = crate::nb_player::actors_bind::read(image, base as u64);
    let player_input = crate::nb_player::input::read(image).map(|rva| base + rva);
    // a path's native cost reads the engine's areas directly where their layout is as read
    crate::nb_locomotion::path_cost_bind::set_direct(base, crate::memory::area_layout::read(image));
    crate::nb_locomotion::path_compute_bind::set_layout(
        base,
        crate::nb_locomotion::path_compute::read(image),
    );
    Ok(Parts {
        components,
        player_input,
        base_intention_destructor,
        player_intention,
        reach,
        actors,
    })
}

/// How many functions `publish` sets, for the engine table's size.
pub(super) const PUBLISHED: usize = FUNCTIONS.len() + 2 * BUTTON_FUNCTIONS.len();

/// The parts' functions on the engine table at the top of the stack: each unset, with
/// `<Part>Refused` saying why, where its part did not read.
pub(super) unsafe fn publish(l: L) {
    let api = api();
    crate::nb_player::actors_bind::open(l);
    crate::nb_player::actors_bind::publish_refusal(l, &crate::engine::binding().actors.borrow());
    for (name, function) in FUNCTIONS {
        set_function(l, name, *function);
    }
    let reached = crate::engine::binding().reach.as_ref().err().cloned();
    match &reached {
        None => {
            for (name, function) in REACH_FUNCTIONS {
                set_function(l, name, *function);
            }
        }
        Some(why) => {
            push_str(l, why);
            (api.setfield)(l, -2, c"ReachRefused".as_ptr());
        }
    }
    let bound = crate::nb_player::input::BOUND_BUTTONS
        .iter()
        .zip(BUTTON_FUNCTIONS);
    for (button, (press, release)) in bound {
        set_function(l, &button.press_name(), press);
        set_function(l, &button.release_name(), release);
    }
    crate::engine::actor_bind::provide(l);
    crate::nb_locomotion::path_compute_bind::provide(l);
    if reached.is_none() {
        (api.getfield)(l, GLOBALSINDEX, c"player".as_ptr());
        set_function(l, c"CreateNextBot2", create_next_bot2);
        (api.settop)(l, -2);
    }
}

/// Whether the parts hold anything an entity's removal must let go.
pub(super) fn holds_any(b: &Binding) -> bool {
    !(b.soldiers.borrow().is_empty()
        && b.actors.borrow().is_empty()
        && b.npc_parts.borrow().is_empty()
        && b.factions.borrow().is_empty())
}

/// What the parts hold of the entity at `entity`, let go as it is removed, while it is whole: a
/// NextSoldier's actions end, its components are its own again.
pub(super) unsafe fn entity_removed(b: &Binding, entity: usize) {
    crate::engine::nextbot_bind::entity_removed(b, entity);
    // its components are their own again before ~INextBot deletes them
    crate::nb_player::actors_bind::entity_removed(b, entity);
    if entity == 0 || *(entity as *const usize) != b.player_vtable {
        return;
    }
    let intention = intention_of(entity + PLAYER_INEXTBOT_OFFSET);
    let soldier = b.soldiers.borrow_mut().remove(&intention);
    if let Some(soldier) = soldier {
        b.player_swap().restore(intention);
        release_soldier(soldier);
    }
}

/// The Behavior of the NextSoldier whose intention is at `intention`, if it is one.
pub(super) fn soldier_behavior(b: &Binding, intention: usize) -> Option<*mut u64> {
    b.soldiers
        .borrow()
        .get(&intention)
        .map(|soldier| soldier.behavior)
}

/// Every part's swaps put back and trees let go, while their code is loaded.
pub(super) unsafe fn unbind(b: &Binding) {
    crate::engine::nextbot_bind::close(b);
    crate::nb_player::actors_bind::close(b);
    let intentions: Vec<usize> = b.soldiers.borrow().keys().copied().collect();
    for intention in intentions {
        let soldier = b.soldiers.borrow_mut().remove(&intention);
        if let Some(soldier) = soldier {
            release_soldier(soldier);
        }
        b.player_swap().restore(intention);
    }
}

/// What only win64 binds yet, beside the core's `FUNCTIONS`.
const FUNCTIONS: &[(&CStr, CFunction)] = &[
    (c"Pace", pace),
    (c"Update", update_now),
    (c"Look", look_config),
    (c"LookWatch", look_watch),
    (c"LookClock", look_clock),
    (c"LookLines", look_lines),
    (c"Actor", crate::nb_player::actors_bind::actor),
    (c"Unactor", crate::nb_player::actors_bind::unactor),
    (c"NextBotVision", crate::engine::nextbot_bind::vision),
    (c"NextBotBody", crate::engine::nextbot_bind::body),
    (c"SetFactions", crate::engine::nextbot_bind::set_factions),
    (
        c"SetCullByPVS",
        crate::engine::nextbot_bind::set_cull_by_pvs,
    ),
    (c"SightKeep", crate::engine::nextbot_bind::sight_keep),
    (c"SightLeave", crate::engine::nextbot_bind::sight_leave),
    (c"TraceLine", crate::engine::nextbot_bind::trace_line),
    (c"InPVS", crate::engine::nextbot_bind::in_pvs),
    (c"Actors", crate::nb_player::actors_bind::actors),
    (c"SetButtonScale", set_button_scale),
];

// A NextSoldier: a player bot's intention, with a Behavior ----------------------------

impl Binding {
    /// A bot player's plain IIntention vtable, and a NextSoldier's over it.
    pub(crate) fn player_swap(&self) -> Swap {
        Swap {
            original: self.base_intention_vtable,
            ours: self.player_intention.as_ptr() as usize,
        }
    }
}

/// The NextSoldier whose intention is at `intention`, changed by `f` while nothing else
/// holds the soldiers; None when it is no soldier. `f` must not call into Lua or the engine.
pub(crate) unsafe fn with_soldier<R>(
    intention: usize,
    f: impl FnOnce(&mut Soldier) -> R,
) -> Option<R> {
    binding().soldiers.borrow_mut().get_mut(&intention).map(f)
}

pub(crate) unsafe fn eye_position(entity: usize) -> Point {
    let get: unsafe extern "C" fn(usize, *mut Point) -> *mut Point =
        std::mem::transmute(virtual_at(entity, EYE_POSITION));
    let mut at = [0.0; 3];
    get(entity, &mut at);
    at
}

/// m_fFlags' FL_NOTARGET (GMod's, `1 << 16`): nothing may target it.
const FL_NOTARGET: u32 = 1 << 16;

/// What the engine says of a body this tick, for every bot's sight: its eye position and eye
/// angles; none while it may not be looked at (dead, or not to be targeted), and none where the
/// entity's fields and eyes were not held to the binary (`reach` refused).
pub(crate) unsafe fn read_body(entity: usize) -> Option<crate::nb_vision::bodies::Reading> {
    binding().reach.as_ref().ok()?;
    if !is_alive(entity) || *((entity + ENTITY_FLAGS) as *const u32) & FL_NOTARGET != 0 {
        return None;
    }
    let angles = eye_angles(entity);
    Some(crate::nb_vision::bodies::Reading {
        eye: eye_position(entity),
        pitch: angles.pitch,
        yaw: angles.yaw,
    })
}

/// Whether the entity stands on something: m_fFlags' FL_ONGROUND, as IsOnGround reads it.
pub(crate) unsafe fn on_ground(entity: usize) -> bool {
    *((entity + ENTITY_FLAGS) as *const u8) & FL_ONGROUND != 0
}

/// The entity's velocity in the world, as GetVelocity reads it: m_vecAbsVelocity, brought up to
/// date first when m_iEFlags says it is dirty.
pub(crate) unsafe fn abs_velocity(reach: &Reach, entity: usize) -> Point {
    if *((entity + ENTITY_EFLAGS) as *const u32) & EFL_DIRTY_ABSVELOCITY != 0 {
        let calc: unsafe extern "C" fn(usize) = std::mem::transmute(reach.calc_abs_velocity);
        calc(entity);
    }
    *((entity + ENTITY_ABS_VELOCITY) as *const Point)
}

pub(crate) unsafe fn eye_angles(entity: usize) -> Angles {
    let get: unsafe extern "C" fn(usize) -> *const [f32; 3] =
        std::mem::transmute(virtual_at(entity, EYE_ANGLES));
    let angles = *get(entity);
    Angles {
        pitch: angles[0],
        yaw: angles[1],
    }
}

/// Whether the entity lives: m_lifeState read as a field where IsAlive was checked to be that
/// read at bind (reach.rs), else the virtual (PERFORMANCE §2.2 #8).
pub(crate) unsafe fn is_alive(entity: usize) -> bool {
    if binding().reach.as_ref().is_ok_and(|r| r.alive_is_field) {
        return *((entity + ENTITY_LIFE_STATE) as *const u8) == 0;
    }
    let get: unsafe extern "C" fn(usize) -> bool =
        std::mem::transmute(virtual_at(entity, IS_ALIVE));
    get(entity)
}

/// Whether the entity is a player: its vtable one of GMod's player classes' where they checked
/// out at bind, else the virtual.
unsafe fn is_player(entity: usize) -> bool {
    if let Ok(reach) = &binding().reach {
        if !reach.player_vtables.is_empty() {
            return reach.player_vtables.contains(&*(entity as *const usize));
        }
    }
    let get: unsafe extern "C" fn(usize) -> bool =
        std::mem::transmute(virtual_at(entity, IS_PLAYER));
    get(entity)
}

unsafe fn team_of(entity: usize) -> i32 {
    *((entity + ENTITY_TEAM) as *const i32)
}

/// Where the eyes of the other live players of `me`'s team are: from this tick's roster, read
/// the first time a tick asks (`roster.rs`), one walk of the player slots for every soldier.
pub(crate) unsafe fn teammates(me: usize) -> Vec<Point> {
    let b = binding();
    if b.roster.borrow().stale() {
        let list = b.entity_list + ENTITY_LIST_ENTRIES;
        let members = (1..=MAX_PLAYERS)
            .map(|index| *((list + index * ENTITY_INFO_SIZE) as *const usize))
            .filter(|&other| other != 0 && is_player(other) && is_alive(other))
            .map(|other| crate::utils::roster::Member {
                entity: other,
                team: team_of(other),
                eye: eye_position(other),
            })
            .collect::<Vec<_>>();
        b.roster.borrow_mut().fill(members);
    }
    let team = team_of(me);
    b.roster.borrow().teammates(me, team)
}

// A bot player's buttons --------------------------------------------------------------

/// The INextBotPlayerInput of the bot player at 1: a NextBot player whose subobject at
/// `player_input::OFFSET` has the vtable read at bind; else a Lua error saying which is not so.
unsafe fn player_input_at(l: L) -> *mut u8 {
    let b = binding();
    let vtable = match &b.player_input {
        Ok(vtable) => *vtable,
        Err(why) => {
            foundation::lua::raise_where(l, format!("a bot player's buttons are not bound: {why}"))
        }
    };
    let (entity, entindex) = entity_at(l, 1);
    if entity == 0 || *(entity as *const usize) != b.player_vtable {
        foundation::lua::raise_where(l, format!("entity {entindex} is not a NextBot player"));
    }
    let input = (entity + crate::nb_player::input::OFFSET) as *mut u8;
    if *(input as *const usize) != vtable {
        foundation::lua::raise_where(
            l,
            format!("player {entindex}'s INextBotPlayerInput is not the binary's"),
        );
    }
    input
}

/// The input's slot `slot`, through its own vtable.
unsafe fn input_slot(input: *mut u8, slot: usize) -> usize {
    *(*(input as *const *const usize)).add(slot)
}

/// Pushes the buttons the input holds pressed, its word at `player_input::BUTTONS`.
unsafe fn push_buttons(l: L, input: *mut u8) -> c_int {
    let word = *(input.add(crate::nb_player::input::BUTTONS) as *const u32);
    (api().pushnumber)(l, word as f64);
    1
}

/// Presses the input's button whose press is `slot`, held `seconds` (argument 2; -1, the SDK's
/// default, when none: one tick), and pushes the buttons it holds after.
unsafe fn press_button(l: L, slot: usize) -> c_int {
    let api = api();
    let seconds = if (api.type_of)(l, 2) == foundation::lua::TNIL {
        -1.0
    } else {
        (api.tonumber)(l, 2) as f32
    };
    let input = player_input_at(l);
    let press: unsafe extern "C" fn(*mut u8, f32) = std::mem::transmute(input_slot(input, slot));
    press(input, seconds);
    push_buttons(l, input)
}

/// Releases the input's button whose release is `slot`: its bit cleared, its timer stopped;
/// pushes the buttons it holds after.
unsafe fn release_button(l: L, slot: usize) -> c_int {
    let input = player_input_at(l);
    let release: unsafe extern "C" fn(*mut u8) = std::mem::transmute(input_slot(input, slot));
    release(input);
    push_buttons(l, input)
}

/// engine.Press<X>Button(ply[, seconds]) and engine.Release<X>Button(ply) -> the buttons it
/// holds after: the bot player's own INextBotPlayerInput slots (`player_input::BUTTONS_PRESSED`,
/// and AltFire's), held `seconds` (-1, the SDK's default: until its next command). Its
/// PhysicsSimulate presses the button's bit into the command it runs while held.
unsafe extern "C-unwind" fn press_bound<const I: usize>(l: L) -> c_int {
    press_button(l, crate::nb_player::input::BOUND_BUTTONS[I].press)
}

unsafe extern "C-unwind" fn release_bound<const I: usize>(l: L) -> c_int {
    release_button(l, crate::nb_player::input::BOUND_BUTTONS[I].release)
}

/// `[(press, release), ...]` for each index into `BOUND_BUTTONS`: a Lua function can carry no
/// slot of its own, so each is its own instance of `press_bound`/`release_bound`.
macro_rules! button_functions {
    ($($i:literal),* $(,)?) => {
        [$((press_bound::<$i> as CFunction, release_bound::<$i> as CFunction)),*]
    };
}

/// Each bound button's press and release, by its place in `BOUND_BUTTONS`. The array's length is
/// the list's, so a button added there does not compile until its index is added here.
const BUTTON_FUNCTIONS: [(CFunction, CFunction); crate::nb_player::input::BOUND_BUTTONS.len()] =
    button_functions![0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];

/// engine.SetButtonScale(ply, forward, right): how far its move buttons push it, each -1 to 1,
/// for the next 0.01 s (slot 24): a mover sets it every tick.
pub(crate) unsafe extern "C-unwind" fn set_button_scale(l: L) -> c_int {
    let api = api();
    let forward = (api.checknumber)(l, 2) as f32;
    let right = (api.checknumber)(l, 3) as f32;
    let input = player_input_at(l);
    let scale: unsafe extern "C" fn(*mut u8, f32, f32) =
        std::mem::transmute(input_slot(input, crate::nb_player::input::SET_BUTTON_SCALE));
    scale(input, forward, right);
    0
}

/// engine.Pace(soldier): its main tree runs when engine.Update says, as its mode allows, and
/// not on the engine's own turn. Its group's tree stays on the engine's.
pub(crate) unsafe extern "C-unwind" fn pace(l: L) -> c_int {
    let intention = soldier_at(l, 1);
    with_soldier(intention, |soldier| soldier.paced = true);
    0
}

/// engine.Update(soldier, interval): its main tree, now, as the engine's own update would.
pub(crate) unsafe extern "C-unwind" fn update_now(l: L) -> c_int {
    let interval = (api().tonumber)(l, 2) as f32;
    let intention = soldier_at(l, 1);
    let Some(shadow) = with_soldier(intention, |soldier| soldier.shadow) else {
        return 0;
    };
    *(shadow.cast::<u8>().add(COMPONENT_INTERVAL).cast::<f32>()) = interval;
    let run: unsafe extern "C" fn(*mut u64) = std::mem::transmute(binding().intention_update);
    run(shadow);
    0
}

/// engine.InsertGroup on a bot player: a NextSoldier's group tree, beside its main one, run
/// with it (main_nextbotplayer). Refused on one that runs one, and on any other entity.
pub(super) unsafe fn insert_soldier_group(l: L, entity: usize, me: c_int) -> c_int {
    let intention = soldier_at(l, 1);
    if with_soldier(intention, |soldier| soldier.group.is_some()) == Some(true) {
        foundation::lua::raise_where(l, "the soldier already runs a group's tree".into());
    }
    let tree = new_tree(entity + PLAYER_INEXTBOT_OFFSET);
    let action = new_action(l, 2, me).cast::<Action>();
    *(tree.behavior.cast::<u8>().add(BEHAVIOR_ACTION) as *mut *mut Action) = action;
    with_soldier(intention, |soldier| soldier.group = Some(tree));
    0
}

/// engine.EndGroup on a bot player: a NextSoldier's group tree ended and let go.
pub(super) unsafe fn end_soldier_group(b: &Binding, entity: usize) {
    if entity == 0 || *(entity as *const usize) != b.player_vtable {
        return;
    }
    let intention = intention_of(entity + PLAYER_INEXTBOT_OFFSET);
    // taken out first: its actions' OnEnd may ask of the soldier
    if let Some(tree) = with_soldier(intention, |s| s.group.take()).flatten() {
        release_tree(tree);
    }
}

/// Which way a NextSoldier's group pushes it; None for any other entity.
pub(super) unsafe fn soldier_push(b: &Binding, entity: usize) -> Option<[f32; 2]> {
    if entity == 0 || *(entity as *const usize) != b.player_vtable {
        return None;
    }
    with_soldier(intention_of(entity + PLAYER_INEXTBOT_OFFSET), |soldier| {
        soldier.push
    })
}

/// A NextSoldier's group tree's Behavior; None for any other entity or a soldier without one.
pub(super) unsafe fn soldier_group(b: &Binding, entity: usize) -> Option<*mut u64> {
    if entity == 0 || *(entity as *const usize) != b.player_vtable {
        return None;
    }
    let intention = intention_of(entity + PLAYER_INEXTBOT_OFFSET);
    with_soldier(intention, |s| s.group.as_ref().map(|tree| tree.behavior)).flatten()
}

/// The intention of the soldier the player at `index` is (what `with_soldier` takes), or a
/// Lua error.
unsafe fn soldier_at(l: L, index: c_int) -> usize {
    let (entity, entindex) = entity_at(l, index);
    let intention = if entity != 0 && *(entity as *const usize) == binding().player_vtable {
        intention_of(entity + PLAYER_INEXTBOT_OFFSET)
    } else {
        0
    };
    if !binding().soldiers.borrow().contains_key(&intention) {
        foundation::lua::raise_where(l, format!("entity {entindex} is no NextSoldier"));
    }
    intention
}

unsafe fn text_field(l: L, table: c_int, name: &CStr) -> String {
    let api = api();
    (api.getfield)(l, table, name.as_ptr());
    let Some(text) = foundation::lua::string_at(l, -1) else {
        foundation::lua::raise_where(l, format!("Look needs {} a string", name.to_string_lossy()));
    };
    let text = String::from_utf8_lossy(text).into_owned();
    (api.settop)(l, -2);
    text
}

/// One of a config's sources, the table on the stack's top. Anything else is refused,
/// so what the model holds is valid.
unsafe fn read_source(l: L) -> Source {
    let table = (api().gettop)(l);
    let priority = text_field(l, table, c"priority");
    let Some(priority) = Priority::parse(&priority) else {
        foundation::lua::raise_where(l, format!("Look has no priority {priority}"));
    };
    let kind = text_field(l, table, c"kind");
    let kind = match kind.as_str() {
        "BodyFacing" => SourceKind::BodyFacing,
        "Friend" => SourceKind::Friend {
            range: number_field(l, table, c"range"),
            every: number_field(l, table, c"every"),
        },
        "Asked" => SourceKind::Asked,
        other => foundation::lua::raise_where(l, format!("Look has no source kind {other}")),
    };
    Source {
        reason: text_field(l, table, c"reason"),
        priority,
        seconds: number_field(l, table, c"seconds"),
        kind,
    }
}

/// engine.Look(soldier, { settle, steady_rate, turn_rate, interval, sources = { { kind,
/// priority, reason, seconds[, range, every] }, ... } }): from now its head is Rust's.
/// Lua configures it here, once, and is asked nothing after.
unsafe extern "C-unwind" fn look_config(l: L) -> c_int {
    let api = api();
    (api.settop)(l, 2);
    (api.checktype)(l, 2, TTABLE);
    let tuning = Tuning {
        settle: number_field(l, 2, c"settle"),
        steady_rate: number_field(l, 2, c"steady_rate"),
        turn_rate: number_field(l, 2, c"turn_rate"),
    };
    let interval = number_field(l, 2, c"interval");
    (api.getfield)(l, 2, c"sources".as_ptr());
    (api.checktype)(l, 3, TTABLE);
    let mut sources = Vec::new();
    loop {
        (api.rawgeti)(l, 3, sources.len() as c_int + 1);
        if (api.type_of)(l, -1) != TTABLE {
            break;
        }
        sources.push(read_source(l));
        (api.settop)(l, 3);
    }
    let intention = soldier_at(l, 1);
    with_soldier(intention, |soldier| {
        let mut look = Look::new(sources, tuning);
        // its first look round phased by its address, one of eight shares of its interval
        look.phase_friend(((soldier.entity >> 4) % 8) as f32 / 8.0);
        soldier.head = Some(Head {
            look,
            now: 0.0,
            interval,
        })
    });
    0
}

/// `f` on the head of the soldier at `index` (which must not call into Lua or the engine),
/// or a Lua error, raised once nothing is held.
unsafe fn with_head<R>(l: L, index: c_int, f: impl FnOnce(&mut Head) -> R) -> R {
    let intention = soldier_at(l, index);
    match with_soldier(intention, |soldier| soldier.head.as_mut().map(f)).flatten() {
        Some(value) => value,
        None => foundation::lua::raise_where(l, "this soldier's head has no config".into()),
    }
}

/// engine.LookWatch(soldier, on): whether its head logs, for the LOOK_AT layer.
unsafe extern "C-unwind" fn look_watch(l: L) -> c_int {
    let on = (api().toboolean)(l, 2) != 0;
    with_head(l, 1, |head| head.look.watch(on));
    0
}

/// engine.LookClock(soldier) -> the head's own clock, as far as its ticks have taken it.
unsafe extern "C-unwind" fn look_clock(l: L) -> c_int {
    let now = with_head(l, 1, |head| head.now);
    (api().pushnumber)(l, now as f64);
    1
}

/// engine.LookLines(soldier, name, now) -> the LOOK_AT layer's lines, in the game's time.
unsafe extern "C-unwind" fn look_lines(l: L) -> c_int {
    let api = api();
    let name = foundation::lua::string_at(l, 2)
        .map(|text| String::from_utf8_lossy(text).into_owned())
        .unwrap_or_default();
    let game_now = (api.tonumber)(l, 3) as f32;
    let lines = with_head(l, 1, |head| head.look.lines(&name, game_now - head.now));
    (api.createtable)(l, lines.len() as c_int, 0);
    for (place, line) in lines.iter().enumerate() {
        foundation::lua::push_str(l, line);
        (api.rawseti)(l, -2, place as c_int + 1);
    }
    1
}

/// What `reach` must have read: unset, with `ReachRefused` saying why, where it did not.
const REACH_FUNCTIONS: &[(&CStr, CFunction)] = &[
    (c"Drive", crate::nb_player::drive_bind::drive),
    (c"Undrive", crate::nb_player::drive_bind::undrive),
];

/// The index of the entity at `entity` in the engine's entity list, found by its address; none
/// for null or one not in it (so an entity removed is not found, and nothing at its address is
/// read).
pub(crate) unsafe fn index_of_entity(entity: usize) -> Option<usize> {
    let list = binding().entity_list + ENTITY_LIST_ENTRIES;
    (entity != 0)
        .then(|| {
            (0..MAX_EDICTS).find(|&i| *((list + i * ENTITY_INFO_SIZE) as *const usize) == entity)
        })
        .flatten()
}

/// Pushes the entity at `entity` as Lua has it (`Entity(index)`), found in the entity list by
/// its address; nil for null or one not in it.
pub(crate) unsafe fn push_entity(l: L, entity: usize) {
    let api = api();
    let found = index_of_entity(entity);
    let Some(index) = found else {
        (api.pushnil)(l);
        return;
    };
    (api.getfield)(l, GLOBALSINDEX, c"Entity".as_ptr());
    (api.pushnumber)(l, index as f64);
    (api.call)(l, 1, 1);
}

/// Pushes the Vector at `at` as Lua has it (`Vector(x, y, z)`); nil for null.
pub(crate) unsafe fn push_vector(l: L, at: *const [f32; 3]) {
    let api = api();
    if at.is_null() {
        (api.pushnil)(l);
        return;
    }
    (api.getfield)(l, GLOBALSINDEX, c"Vector".as_ptr());
    for axis in *at {
        (api.pushnumber)(l, axis as f64);
    }
    (api.call)(l, 3, 1);
}
