//! `engine.DispatchVInputs (ply, commands)`: a NextSoldier bot player's virtual inputs (VInputs)
//! made as TF2's bots make theirs, its keys made every tick in its Upkeep (`main_nextbotplayer`)
//! from the standing VInput commands its mode sends at think intervals, with no Lua in the tick
//! (`nb_player::vinputs`).
//!
//! Each tick: where it stands and looks, how it moves and whether it stands on something are
//! read from the player (`engine::eye_position`, `eye_angles`, `abs_velocity`, `on_ground`),
//! its enemy and where it believes it is from its vision (`engine.SetupVision`'s, recognized
//! and in sight), and the command made of them and the commands: its eyes set, its move as its
//! input's button scale (its locomotion answering `GetRunSpeed` with its gait's speed, the base
//! `ILocomotion`'s being 0: `player_locomotion`), its crouch as its body's posture (the base
//! `IBody` answering every posture, so a bot player crouched: `player_posture`), its keys
//! pressed or released.
//!
//! With `commands.path` (a PathFollower its mode computed) the engine's own follower walks it:
//! run each tick before the keys are made (`follow_bind`), it asks the bot's locomotion where to
//! go and look, which stand in for the commands' `target` and, where they look nowhere, their
//! `look`. No Lua follows the path, and none runs in the tick.

use crate::engine::{
    abs_velocity, binding, ducked, entity_at, eye_angles, eye_position, intention_of, move_type,
    on_ground, on_ladder, with_soldier,
};
use crate::memory::layout::PLAYER_INEXTBOT_OFFSET;
use crate::nb_intention::main_nextbotplayer::Soldier;
use crate::nb_locomotion::path_compute_bind::path_at;
use crate::nb_locomotion::path_segments::{self, LadderLeg};
use crate::nb_player::component::{Implementation, Vector};
use crate::nb_player::component_slots::{place_of, Kind, IS_STUCK};
use crate::nb_player::follow::{judge_outcome, Leash, Outcome, StuckJudge};
use crate::nb_player::follow_bind::{self, Run, Slot};
use crate::nb_player::input::{button_named, OFFSET, SET_BUTTON_SCALE};
use crate::nb_player::ladder::{
    due, feet_under, jumps_off, Climb, Hold, Ladder, LetGo, Way, LADDER_BOTTOM, LADDER_TOP,
};
use crate::nb_player::locomotion::PlayerLocomotion;
use crate::nb_player::measures::{Measures, RawMeasures};
use crate::nb_player::override_bind::{adopt_player, player_component, unadopt};
use crate::nb_player::posture::PlayerPosture;
use crate::nb_player::vinputs::{
    ladder_keys, lifted, presses, Angles, LadderKeys, Pan, Sense, VInputCmd, VInputs, Weapon, V3,
};
use foundation::lua::{push_str, raise_where, L, TBOOLEAN, TNIL, TNUMBER, TTABLE, TUSERDATA};
use std::ffi::{c_int, CStr};
use std::rc::Rc;

/// A soldier's VInputs being dispatched: its keys' memory, its commands, its locomotion and its
/// clock.
pub(crate) struct Dispatching {
    vinputs: VInputs,
    /// Its standing commands, as a Sense whose readings each tick fills in.
    commands: Sense,
    loco: Rc<PlayerLocomotion>,
    posture: Rc<PlayerPosture>,
    /// Game time as of its last commands, carried on a tick at a time.
    now: f64,
    /// A tick's length.
    interval: f64,
    /// The path the engine's follower walks it along (`commands.path`), kept while it does.
    leash: Leash,
    /// Its entity index: its place among the paths kept.
    entindex: usize,
    /// Whether the path it follows is to be given up for being stuck.
    stuck: StuckJudge,
    /// The ladder legs of the path it follows it has set out on.
    climbed: Climbed,
    /// Its last tick's VInputCmd.
    last: VInputCmd,
    /// The mouse counts made since `engine.VInputCmd` last took them, across and up and down.
    mouse_owed: (i32, i32),
}

/// The ladder legs of a followed path a bot player has set out on: the path, by its address, the
/// place in it the next leg is looked for from, and the ladder climbed now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Climbed {
    path: usize,
    from: usize,
    ladder: Option<u64>,
}

impl Dispatching {
    /// It follows no path from now on, as its VInputs stop being dispatched or it goes: the one
    /// kept for it is let go of.
    ///
    /// # Safety
    /// On the game's thread, while Lua's state is open.
    pub(crate) unsafe fn let_go_path(&mut self) {
        self.leash
            .let_go(&mut Slot::of(binding().lua, self.entindex));
    }
}

// Reading the commands -----------------------------------------------------------------

/// The field `name` of the table at `index` (absolute) on the top of the stack.
unsafe fn field(l: L, index: c_int, name: &CStr) -> c_int {
    l.getfield(index, name);
    l.type_of(-1)
}

unsafe fn number(l: L, index: c_int, name: &CStr) -> Option<f64> {
    let found = (field(l, index, name) == TNUMBER).then(|| l.tonumber(-1));
    l.settop(-2);
    found
}

unsafe fn required(l: L, index: c_int, name: &CStr) -> f64 {
    number(l, index, name).unwrap_or_else(|| {
        raise_where(
            l,
            format!("the commands' {} is not a number", name.to_string_lossy()),
        )
    })
}

unsafe fn flag(l: L, index: c_int, name: &CStr) -> bool {
    field(l, index, name);
    let on = l.toboolean(-1) != 0;
    l.settop(-2);
    on
}

/// A point: a Vector or a table with x, y and z; none for nil.
unsafe fn point(l: L, index: c_int, name: &CStr) -> Option<V3> {
    let kind = field(l, index, name);
    if kind == TNIL {
        l.settop(-2);
        return None;
    }
    if kind != TTABLE && kind != TUSERDATA {
        raise_where(
            l,
            format!("the commands' {} is not a point", name.to_string_lossy()),
        )
    }
    let at = l.gettop();
    let axis = |n: &CStr| required(l, at, n);
    let p = [axis(c"x"), axis(c"y"), axis(c"z")];
    l.settop(-2);
    Some(p)
}

/// The sub-table `name`, read by `read`; none for nil.
unsafe fn table<T>(l: L, index: c_int, name: &CStr, read: impl FnOnce(c_int) -> T) -> Option<T> {
    match field(l, index, name) {
        TNIL => {
            l.settop(-2);
            None
        }
        TTABLE => {
            let found = read(l.gettop());
            l.settop(-2);
            Some(found)
        }
        _ => raise_where(
            l,
            format!("the commands' {} is not a table", name.to_string_lossy()),
        ),
    }
}

/// What the commands at 2 ask, and its gait's speed, game time and tick length.
unsafe fn commands_at(l: L) -> (Sense, f32, f64, f64) {
    let t = 2;
    let pan = table(l, t, c"pan", |p| Pan {
        frequency: required(l, p, c"frequency"),
        damping: required(l, p, c"damping"),
        pursuit: required(l, p, c"pursuit"),
        sensitivity: number(l, p, c"sensitivity"),
    })
    .unwrap_or_else(|| raise_where(l, "the commands have no pan".into()));
    let weapon = table(l, t, c"weapon", |w| Weapon {
        automatic: flag(l, w, c"automatic"),
        melee: flag(l, w, c"melee"),
        reach: required(l, w, c"reach"),
        clip: required(l, w, c"clip") as i32,
        reserve: required(l, w, c"reserve") as i32,
    });
    let sense = Sense {
        pos: [0.0; 3],
        eye_pos: [0.0; 3],
        eye: Angles::default(),
        speed: 0.0,
        climb: 0.0,
        on_ground: true,
        target: point(l, t, c"target"),
        walk: false,
        crouch_area: flag(l, t, c"crouchArea"),
        jump_area: flag(l, t, c"jumpArea"),
        hop: flag(l, t, c"hop"),
        low_blocked: flag(l, t, c"lowBlocked"),
        head_blocked: flag(l, t, c"headBlocked"),
        door_ahead: flag(l, t, c"doorAhead"),
        look: point(l, t, c"look"),
        look_priority: flag(l, t, c"lookPriority"),
        aim: None,
        aim_velocity: [0.0; 3],
        aim_lift: number(l, t, c"aimLift").unwrap_or(0.0),
        pan,
        aim_radius: number(l, t, c"aimRadius").unwrap_or(0.0),
        chase: number(l, t, c"chase"),
        avoid: number(l, t, c"avoid"),
        fire: flag(l, t, c"fire"),
        weapon,
    };
    (
        sense,
        required(l, t, c"speed") as f32,
        required(l, t, c"now"),
        required(l, t, c"interval"),
    )
}

/// `commands.path`, left on the stack (at 3): the PathFollower's address, or none for nil or
/// false. A Lua error for anything else, or where this build follows no path.
unsafe fn path_commanded(l: L) -> Option<usize> {
    match field(l, 2, c"path") {
        TNIL | TBOOLEAN if l.toboolean(-1) == 0 => None,
        TUSERDATA => {
            if let Some(why) = follow_bind::refused() {
                raise_where(l, format!("the commands' path cannot be followed: {why}"));
            }
            match path_at(l.gettop()) {
                Ok(path) if !path.is_null() => Some(path as usize),
                _ => raise_where(l, "the commands' path is not a PathFollower".into()),
            }
        }
        _ => raise_where(l, "the commands' path is not a PathFollower".into()),
    }
}

/// The soldier the bot player at 1 is, by its intention; a Lua error for any other.
pub(crate) unsafe fn soldier_at(l: L) -> (usize, usize) {
    let (entity, intention, ()) = soldier_reading(l, |_| ());
    (entity, intention)
}

/// The soldier the bot player at 1 is, by its intention, and what `read` reads of its state;
/// a Lua error for any other. `read` must not call into Lua or the engine.
unsafe fn soldier_reading<R>(l: L, read: impl FnOnce(&mut Soldier) -> R) -> (usize, usize, R) {
    let b = binding();
    let (entity, entindex) = entity_at(l, 1);
    if entity == 0 || *(entity as *const usize) != b.player_vtable {
        raise_where(l, format!("entity {entindex} is not a NextBot player"));
    }
    let intention = intention_of(entity + PLAYER_INEXTBOT_OFFSET);
    match with_soldier(intention, read) {
        Some(read) => (entity, intention, read),
        None => raise_where(
            l,
            format!("player {entindex} was not made with player.CreateNextBot2"),
        ),
    }
}

/// engine.DispatchVInputs(ply, commands)
///
/// Dispatches a bot player's virtual inputs (VInputs): its keys are made every tick from these
/// commands, until it is given the next. Its
/// locomotion answers `GetRunSpeed` with `speed` from the first.
///
/// With `path`, it follows that path with the engine's own follower. It climbs a ladder the path
/// takes itself: it starts the climb once its feet are within 32 units of the ladder's point, since
/// GMod's follower passes that point without asking `ClimbLadder` or `DescendLadder`. It crouches
/// into a top area marked `NAV_MESH_CROUCH`, and jumps off forward where a ceiling over the top
/// keeps it held on the ladder. Going down, it looks down over the top as it walks off, since
/// GMod's movement takes a player onto a ladder below it only along where the player looks. Held on
/// a ladder it uses none of, it jumps off. A path it is stuck on for 3 seconds it gives up, as
/// "stuck".
///
/// @param ply Player A bot player made by `player.CreateNextBot2`; any other is refused with a Lua error.
/// @param commands table Its VInput commands: `now`, the game's time; `interval`, a tick; `speed`, its gait's; `target`, where it is sent, or nil; `crouchArea`, `jumpArea`, `hop`, `lowBlocked`, `headBlocked` and `doorAhead`; `look`, or nil, and `lookPriority`; `pan`, `{ frequency, damping, pursuit }`; `aimRadius`; `aimLift`, how far above the enemy's centre it aims (0 where none is given); `chase` and `avoid`, or nil; `fire`; `weapon`, `{ automatic, melee, reach, clip, reserve }`, or nil; `path`, a PathFollower walked in place of `target`, or nil, kept from collection while it is followed; and `audit`, read as its dispatch is set up, true to count every slot of its locomotion for `engine.VInputsReport`.
/// @return nil
pub(crate) unsafe extern "C-unwind" fn dispatch_vinputs(l: L) -> c_int {
    l.settop(2);
    l.checktype(2, TTABLE);
    let (entity, intention) = soldier_at(l);
    let entindex = entity_at(l, 1).1;
    let (commands, speed, now, interval) = commands_at(l);
    let audit = flag(l, 2, c"audit");
    // from here the stack is the player, the commands and their path
    let path = path_commanded(l);
    let dispatching = with_soldier(intention, |s| match s.vinputs.as_mut() {
        Some(dispatching) => {
            dispatching.commands = commands.clone();
            dispatching.loco.set_run_speed(speed);
            dispatching.now = now;
            dispatching.interval = interval;
            dispatching
                .leash
                .hold(path, &mut Slot::of(l, entindex).holding(3));
            true
        }
        None => false,
    })
    .unwrap_or(false);
    if dispatching {
        return 0;
    }
    let b = binding();
    let measures = with_soldier(intention, |s| s.measures).unwrap_or_default();
    let loco = Rc::new(if audit {
        PlayerLocomotion::audited(speed, measures)
    } else {
        PlayerLocomotion::new(speed, measures)
    });
    let component = player_component(entity, Kind::Locomotion);
    if let Err(why) = adopt_player(
        b,
        entity,
        Kind::Locomotion,
        component,
        Implementation::Locomotion(loco.clone()),
        None,
    ) {
        raise_where(l, format!("its locomotion cannot take VInputs: {why}"))
    }
    let posture = Rc::new(PlayerPosture::new(measures));
    let body = player_component(entity, Kind::Body);
    if let Err(why) = adopt_player(
        b,
        entity,
        Kind::Body,
        body,
        Implementation::Body(posture.clone()),
        None,
    ) {
        unadopt(b, component);
        raise_where(l, format!("its body cannot take VInputs: {why}"))
    }
    let mut leash = Leash::new();
    leash.hold(path, &mut Slot::of(l, entindex).holding(3));
    with_soldier(intention, |s| {
        // dispatched VInputs jump off a ladder they use none of themselves (`jumps_off`)
        s.letting_go = false;
        s.vinputs = Some(Dispatching {
            vinputs: VInputs::new(),
            commands,
            loco,
            posture,
            now,
            interval,
            leash,
            entindex,
            stuck: StuckJudge::default(),
            climbed: Climbed::default(),
            last: VInputCmd::default(),
            mouse_owed: (0, 0),
        });
    });
    0
}

/// The measures the table at `index` gives: `stepHeight`, `maxJumpHeight`, `deathDropHeight`,
/// `hullWidth`, `standHeight`, `crouchHeight` (numbers), `solidMask` (a contents mask), `climbs`
/// and `jumpsGaps` (whether it jumps up to ledges and across gaps). A Lua error names what is
/// missing or no measure.
pub(crate) unsafe fn measures_at(l: L, index: c_int) -> Measures {
    l.checktype(index, TTABLE);
    let length = |name: &CStr| required(l, index, name) as f32;
    let raw = RawMeasures {
        step_height: length(c"stepHeight"),
        max_jump_height: length(c"maxJumpHeight"),
        death_drop_height: length(c"deathDropHeight"),
        hull_width: length(c"hullWidth"),
        stand_height: length(c"standHeight"),
        crouch_height: length(c"crouchHeight"),
        solid_mask: required(l, index, c"solidMask") as u32,
        climbs: flag(l, index, c"climbs"),
        jumps_gaps: flag(l, index, c"jumpsGaps"),
    };
    Measures::new(raw).unwrap_or_else(|why| raise_where(l, format!("its body's {why}")))
}

/// engine.SetBodyMeasures(ply, measures)
///
/// Tells the binary a bot player's legs and hull, which its locomotion and body answer the engine
/// from now on, dispatched now or later. It is given once, read from the player; until then the
/// measures are a GMod player's. A class on `base_nextbot_player` never calls it: its base gives
/// the class's `GetBodyMeasures` once a life, before the life's first search or dispatch. It is
/// called directly only for a bot player with no class, such as one `engine.CreateBotPlayer` makes
/// alone.
///
/// @param ply Player A bot player made by `player.CreateNextBot2`.
/// @param measures table `stepHeight`, `maxJumpHeight`, `deathDropHeight`, `hullWidth`, `standHeight` and `crouchHeight` (numbers), `solidMask`, a contents mask, and `climbs` and `jumpsGaps`, whether it jumps up to ledges and across gaps. One missing, or no measure, is refused with a Lua error naming it.
/// @return nil
pub(crate) unsafe extern "C-unwind" fn body(l: L) -> c_int {
    l.settop(2);
    let (_, intention) = soldier_at(l);
    let measures = measures_at(l, 2);
    with_soldier(intention, |s| {
        s.measures = measures;
        if let Some(dispatching) = s.vinputs.as_ref() {
            dispatching.loco.set_measures(measures);
            dispatching.posture.set_measures(measures);
        }
    });
    0
}

/// engine.StopDispatchingVInputs(ply)
///
/// Stops dispatching a bot player's VInputs and gives it its keys back, and its locomotion is plain
/// again. Where the game holds it on a ladder, or is moving it onto one, it jumps off in the ticks
/// after (`engine.LettingGoOfLadder`): GMod's ladders hold a player for as long as its ladder is
/// set, and only the jump key clears it.
///
/// @param ply Player A bot player made by `player.CreateNextBot2`.
/// @return boolean dispatched Whether its VInputs were dispatched.
pub(crate) unsafe extern "C-unwind" fn stop_dispatching_vinputs(l: L) -> c_int {
    let (entity, intention) = soldier_at(l);
    // a bot let go of on a ladder would stay on it for good: no key of its own lets go, and the
    // game puts a ladder's move type back each tick while its ladder is set (`Hold`)
    let by_ladder = Hold::of(move_type(entity)) != Hold::Free;
    let dispatching = with_soldier(intention, |s: &mut Soldier| {
        let dispatching = s.vinputs.take();
        s.letting_go = dispatching.is_some() && by_ladder;
        dispatching
    })
    .flatten();
    let was = dispatching.is_some();
    if let Some(mut dispatching) = dispatching {
        dispatching.let_go_path();
    }
    if was {
        unadopt(binding(), player_component(entity, Kind::Locomotion));
        unadopt(binding(), player_component(entity, Kind::Body));
    }
    l.pushboolean(was as c_int);
    1
}

/// engine.VInputCmd(ply)
///
/// Gives the VInputCmd a bot player's dispatched VInputs made last tick, in the shape of the
/// engine's `CUserCmd`. Its mouse counts are those made since the last call, which takes them, so
/// a class that writes them into the engine's command writes each count once.
///
/// @param ply Player A bot player made by `player.CreateNextBot2`.
/// @return table|nil cmd `{ pitch, yaw, forward, side, buttons, mousedx, mousedy }`: its eyes' angles, its moves as shares of its run speed, its `IN_` buttons, and the mouse counts owed; nil for a bot player whose VInputs are not dispatched.
pub(crate) unsafe extern "C-unwind" fn vinput_cmd(l: L) -> c_int {
    l.settop(1);
    let (_, intention) = soldier_at(l);
    let Some((cmd, (mousedx, mousedy))) = with_soldier(intention, |s| {
        s.vinputs.as_mut().map(|dispatching| {
            (
                dispatching.last,
                std::mem::take(&mut dispatching.mouse_owed),
            )
        })
    })
    .flatten() else {
        l.pushnil();
        return 1;
    };
    l.createtable(0, 7);
    for (name, value) in [
        (c"pitch", cmd.pitch),
        (c"yaw", cmd.yaw),
        (c"forward", cmd.forward),
        (c"side", cmd.side),
        (c"buttons", cmd.buttons as f64),
        (c"mousedx", mousedx as f64),
        (c"mousedy", mousedy as f64),
    ] {
        l.pushnumber(value);
        l.setfield(-2, name);
    }
    1
}

/// engine.VInputsReport(ply)
///
/// Reports on the dispatch of a bot player's VInputs.
///
/// @param ply Player A bot player made by `player.CreateNextBot2`.
/// @return table|nil report `{ following, updates, counts }`: whether a path is followed, how often the engine's follower was run on its paths, and `{ slot = calls }` of its locomotion where its commands set up the dispatch with `audit`; nil for a bot whose VInputs are not dispatched.
pub(crate) unsafe extern "C-unwind" fn vinputs_report(l: L) -> c_int {
    l.settop(1);
    let (_, intention) = soldier_at(l);
    let Some((following, updates, counts)) = with_soldier(intention, |s| {
        s.vinputs.as_ref().map(|dispatching| {
            (
                dispatching.leash.path().is_some(),
                dispatching.leash.updates(),
                dispatching.loco.counts(),
            )
        })
    })
    .flatten() else {
        l.pushnil();
        return 1;
    };
    l.createtable(0, 3);
    l.pushboolean(following as c_int);
    l.setfield(-2, c"following");
    l.pushnumber(updates as f64);
    l.setfield(-2, c"updates");
    l.createtable(0, counts.len() as c_int);
    for (name, count) in counts {
        push_str(l, name);
        l.pushnumber(count as f64);
        (foundation::lua::api().rawset)(l, -3);
    }
    l.setfield(-2, c"counts");
    1
}

/// engine.PathOutcome(ply)
///
/// Says how the path a bot player's commands name ended, once the engine's follower let it go. It
/// is judged in the tick the path was let go, and kept until the path is computed again.
///
/// @param ply Player A bot player made by `player.CreateNextBot2`.
/// @return string|nil outcome "arrived" at its end, "failed" short of it, or "stuck", given up after the bot was stuck on the way for 3 seconds; nil while it is under way, with no path commanded, and for a bot whose VInputs are not dispatched.
pub(crate) unsafe extern "C-unwind" fn path_outcome(l: L) -> c_int {
    l.settop(1);
    let (_, intention) = soldier_at(l);
    let outcome = with_soldier(intention, |s| {
        s.vinputs
            .as_ref()
            .and_then(|dispatching| dispatching.leash.outcome())
    })
    .flatten();
    match outcome {
        Some(Outcome::Arrived) => push_str(l, "arrived"),
        Some(Outcome::Failed) => push_str(l, "failed"),
        Some(Outcome::Stuck) => push_str(l, "stuck"),
        None => l.pushnil(),
    }
    1
}

/// engine.LettingGoOfLadder(ply)
///
/// Says whether a bot player jumps off a ladder this tick: its VInputs stopped being dispatched
/// with the game holding it on the ladder or moving it onto one, and the ladder holds it now. A
/// command written in Lua takes the place of the keys the binary presses, so
/// `base_nextbot_player`'s `StartCommand` presses jump while this is true.
///
/// @param ply Player A bot player made by `player.CreateNextBot2`.
/// @return boolean jumps True while it jumps off.
pub(crate) unsafe extern "C-unwind" fn letting_go_of_ladder(l: L) -> c_int {
    l.settop(1);
    let (entity, _, letting_go) = soldier_reading(l, |s| s.letting_go);
    let jumps = letting_go && Hold::of(move_type(entity)).let_go() == LetGo::Jump;
    l.pushboolean(jumps as c_int);
    1
}

// Each tick ------------------------------------------------------------------------------

/// `NAV_MESH_CROUCH`: an area a body crouches in.
const NAV_MESH_CROUCH: u32 = 1;

/// The ladder legs of the path at `path`, as its segments lay them.
///
/// # Safety
/// `path` is the live PathFollower followed, on the game's thread.
unsafe fn ladder_legs_of(path: usize) -> Vec<LadderLeg> {
    let at = path as *const u8;
    // SAFETY: as `follow_bind::end_of` reads a path: its segments' bytes and their count
    let count = at.add(path_segments::COUNT).cast::<i32>().read_unaligned();
    let memory = &*at
        .add(path_segments::FIRST)
        .cast::<[u8; path_segments::BYTES]>();
    path_segments::ladder_legs(memory, count)
}

/// The climb of `leg`: its ladder's top and bottom read from the ladder, its face from the point
/// the path laid for it, where it is left for from the point after (none: past its end), and
/// whether it crouches at the top from the area it is left for. None where the leg's point has
/// no side. A path is followed only where the bound binary reads a ladder's length at
/// [`LADDER_LENGTH`](crate::nb_player::ladder::LADDER_LENGTH) (`follow_bind::refused`), so its
/// ladders are read as laid out here.
///
/// # Safety
/// `leg` is of the live path followed this tick, its ladder and area the engine's, on the game's
/// thread.
unsafe fn climb_of(leg: &LadderLeg) -> Option<Climb> {
    let ladder = leg.ladder as usize as *const u8;
    // SAFETY: a CNavLadder begins with its top and bottom, the length after them at the offset
    // GMod's own cost reads it (`path_compute`'s `ladder_length`, held to both binaries)
    let point = |field: usize| Vector(ladder.add(field).cast::<[f32; 3]>().read_unaligned());
    let (top, bottom) = (point(LADDER_TOP), point(LADDER_BOTTOM));
    let way = if leg.up { Way::Up } else { Way::Down };
    let laid = Vector(leg.laid);
    let normal = Ladder::laid(top, bottom, way, laid, laid)?.normal;
    let dismount = leg
        .next
        .map_or_else(|| Ladder::end_of(top, bottom, way, normal), Vector);
    // SAFETY: the area a path's segment names is a live CNavArea of the mesh, its flags where
    // the binding read GetAttributes reads them (`area_layout`, held to both binaries)
    let crouch_top = leg.up
        && leg.area != 0
        && crate::nb_locomotion::path_cost_bind::direct().is_some_and(|direct| {
            (leg.area as usize as *const u8)
                .add(direct.layout.attributes)
                .cast::<u32>()
                .read_unaligned()
                & NAV_MESH_CROUCH
                != 0
        });
    Some(Climb::new(
        Ladder {
            top,
            bottom,
            normal,
            dismount,
            crouch_top,
        },
        way,
    ))
}

/// The climb a bot player sets out on this tick on the path at `path`, its feet at `feet`: the
/// ladder its locomotion was asked of (`asked`), or else, using none, the next leg it has come
/// to by itself (`ladder::due`); `climbed` kept up to date. None where it sets out on none.
/// Asked of the ladder it climbs already, it goes on as it is.
///
/// # Safety
/// `path` is the live PathFollower followed, on the game's thread.
unsafe fn climb_due(
    path: usize,
    climbed: &mut Climbed,
    asked: Option<(usize, Way)>,
    using: bool,
    feet: Vector,
    height: f32,
) -> Option<Option<Climb>> {
    if climbed.path != path {
        *climbed = Climbed {
            path,
            ..Climbed::default()
        };
    }
    if !using {
        climbed.ladder = None;
    }
    let legs = ladder_legs_of(path);
    let leg = match asked {
        Some((ladder, _)) if using && climbed.ladder == Some(ladder as u64) => return None,
        Some((ladder, _)) => legs
            .iter()
            .find(|leg| leg.index >= climbed.from && leg.ladder == ladder as u64),
        None if using => return None,
        None => due(&legs, climbed.from, feet, height),
    };
    let Some(leg) = leg else {
        // asked of a ladder its path takes it along nowhere ahead: it uses none
        return asked.map(|_| None);
    };
    climbed.from = leg.index + 1;
    climbed.ladder = Some(leg.ladder);
    Some(climb_of(leg))
}

/// Whether the bot player at `entity` says it is stuck: its locomotion's `IsStuck`, the plain
/// `ILocomotion`'s stuck monitor (`PlayerLocomotion` leaves it to it), asked through its vtable.
///
/// # Safety
/// `entity` is a live bot player whose VInputs are dispatched, on the game's thread.
unsafe fn is_stuck(entity: usize) -> bool {
    /// `IsStuck`'s place in an `ILocomotion`'s vtable in the server's binary.
    const PLACE: usize = place_of(Kind::Locomotion, IS_STUCK);
    let component = player_component(entity, Kind::Locomotion);
    // SAFETY: the component is the player's live ILocomotion, whose slot at IsStuck's place
    // (`component_slots::place_of`) is `bool IsStuck() const`, its own or the implementation's
    // hook leaving it to its own.
    let ask: unsafe extern "C" fn(usize) -> bool =
        std::mem::transmute(*(*(component as *const *const usize)).add(PLACE));
    ask(component)
}

/// The bot player's input (`INextBotPlayerInput`, NextBotPlayer's), where the binding knows its
/// vtable and the player at `entity` has it.
///
/// # Safety
/// `entity` is a live bot player, on the game's thread.
unsafe fn player_input(entity: usize) -> Option<*mut u8> {
    let vtable = binding().player_input.as_ref().ok().copied()?;
    let input = (entity + OFFSET) as *mut u8;
    // SAFETY: a NextBotPlayer's input is at OFFSET within the live player, its vtable first
    (*(input as *const usize) == vtable).then_some(input)
}

/// Presses the button named `name` on the input `input` for this tick's command, or releases it.
///
/// # Safety
/// `input` is a live bot player's input (`player_input`), on the game's thread.
unsafe fn press(input: *mut u8, name: &str, wanted: bool) {
    let Some(button) = button_named(name) else {
        return;
    };
    // SAFETY: the input's vtable holds the button's press and release at the places
    // `button_named` gives, `void Press*Button(float duration)` and `void Release*Button()`
    let slot = |n: usize| *(*(input as *const *const usize)).add(n);
    if wanted {
        let press: unsafe extern "C" fn(*mut u8, f32) = std::mem::transmute(slot(button.press));
        press(input, -1.0);
    } else {
        let release: unsafe extern "C" fn(*mut u8) = std::mem::transmute(slot(button.release));
        release(input);
    }
}

/// A soldier whose VInputs stopped being dispatched by a ladder, each tick until it is off: it
/// presses jump while the game holds it on the ladder, the ladder's move letting go of a player
/// whose jump key is down, and waits out a move onto the ladder or off it (`Hold::let_go`). Its
/// other keys are its own. A command its class writes in Lua takes the place of the keys pressed
/// here, so the class presses jump itself while `engine.LettingGoOfLadder` says so.
///
/// # Safety
/// `entity` is the live bot player of the soldier at `intention`, its VInputs not dispatched, on
/// the game's thread.
pub(crate) unsafe fn let_go(intention: usize, entity: usize) {
    match Hold::of(move_type(entity)).let_go() {
        LetGo::Jump => {
            if let Some(input) = player_input(entity) {
                press(input, "Jump", true);
            }
        }
        LetGo::Wait => {}
        LetGo::Done => {
            with_soldier(intention, |s| s.letting_go = false);
        }
    }
}

fn v3(p: [f32; 3]) -> V3 {
    [p[0] as f64, p[1] as f64, p[2] as f64]
}

/// A tick of a soldier whose VInputs are dispatched: the engine's follower run on the path it
/// follows, if it follows one, then its command, made and pressed. The soldier at `intention` must
/// be alive; one whose VInputs are not dispatched is left as it is.
/// What PlayerBody::Upkeep draws of a head under `nb_debug LOOK_AT`, for the head its VInputs
/// turn: its way ahead, an arrow to the point its eyes go to (red once facing it, green for its
/// enemy's, thinner while its eyes stay where they were). Its mouse takes no requests and keeps
/// no steady time, so it writes no request's line, no circle and no SIGHTED IN.
///
/// # Safety
/// In its upkeep, on Lua's one thread with the binding open; `entity` is the live bot player,
/// and nothing of the soldiers is borrowed.
unsafe fn debug_head(
    entity: usize,
    interval: f64,
    sense: &crate::nb_player::vinputs::Sense,
    was: crate::nb_body::look::Angles,
    turned: [f32; 3],
) {
    use crate::debug::nextbot_debug::{self, Debugger, NEXTBOT_LOOK_AT};
    use crate::nb_body::look;
    use crate::nb_player::component::Entity;
    let debug = crate::engine::nextbot_debug_bind::debugger();
    let Some(me) = Entity::from_raw(entity) else {
        return;
    };
    if !debug.is_debugging(me, NEXTBOT_LOOK_AT) {
        return;
    }
    let to = |point: [f64; 3]| Vector(point.map(|axis| axis as f32));
    let eye = to(sense.eye_pos);
    let ahead = look::forward(was);
    let target = crate::nb_player::vinputs::looks_at(sense);
    let sighted_in = target.is_some_and(|(point, _)| {
        let way: Vec<f32> = (0..3).map(|i| point[i] as f32 - eye.0[i]).collect();
        let length = way.iter().map(|axis| axis * axis).sum::<f32>().sqrt();
        length > 0.0 && (0..3).map(|i| ahead[i] * way[i] / length).sum::<f32>() > 0.98
    });
    let head = nextbot_debug::Head {
        eye,
        forward: Some(Vector(ahead)),
        steady_for: None,
        target: target.map(|(point, _)| to(point)),
        subject: target.is_some_and(|(_, enemy)| enemy),
        sighted_in,
        newly_sighted_in: false,
        steady: turned[0] == was.pitch && turned[1] == was.yaw,
    };
    let now = crate::engine::nextbot_bind::cur_time();
    nextbot_debug::head_upkeep(&debug, now, me, interval as f32, &head);
}

pub(crate) unsafe fn upkeep(intention: usize, entity: usize) {
    let stands = on_ground(entity);
    let held = on_ladder(entity);
    // its locomotion's tick: what the engine's follower asks of it between its beginning and its
    // end is where it goes and looks this tick. The follower is run with the dispatch left where it
    // is and nothing of the soldiers borrowed: its events may run Lua, which may send commands.
    let Some((loco, posture, path, entindex)) = with_soldier(intention, |s| {
        s.vinputs.as_mut().map(|dispatching| {
            dispatching.now += dispatching.interval;
            dispatching.loco.begin_tick(dispatching.now, stands, held);
            (
                dispatching.loco.clone(),
                dispatching.posture.clone(),
                dispatching.leash.path(),
                dispatching.entindex,
            )
        })
    })
    .flatten() else {
        return;
    };
    let run = path.map_or(Run::Refused, |path| {
        follow_bind::update(entindex, path, entity)
    });
    let at = eye_position(entity);
    let measures = posture.measures();
    let feet = feet_under(
        at,
        measures.stand_height(),
        measures.crouch_height(),
        ducked(entity),
    );
    let asked_ladder = loco.take_ladder_asked();
    if let Some(path) = path.filter(|_| !matches!(run, Run::Refused)) {
        let climb = with_soldier(intention, |s| {
            s.vinputs.as_mut().and_then(|dispatching| {
                climb_due(
                    path,
                    &mut dispatching.climbed,
                    asked_ladder,
                    loco.using_ladder(),
                    feet,
                    loco.max_jump_height(),
                )
            })
        })
        .flatten();
        if let Some(climb) = climb {
            loco.start_climb(climb);
        }
    } else if asked_ladder.is_some() {
        loco.start_climb(None);
    }
    let asked = loco.end_tick(feet, Vector(at));
    let Some(mut dispatching) = with_soldier(intention, |s| s.vinputs.take()).flatten() else {
        return;
    };
    let stuck = matches!(run, Run::UnderWay) && is_stuck(entity);
    match run {
        Run::Refused => {}
        Run::UnderWay => dispatching.leash.count_update(None),
        Run::Idle => dispatching.leash.count_idle(),
        // judged where it stood as its follower let go, before this tick's keys move it on
        Run::LetGo(end) => dispatching.leash.count_update(Some(judge_outcome(
            at,
            end,
            dispatching.posture.stand_height(),
        ))),
    }
    // the engine's follower never fails a path for being stuck: held stuck, it is given up
    if let (true, Some(path)) = (dispatching.stuck.judge(dispatching.now, stuck), path) {
        follow_bind::give_up(path);
        dispatching.leash.give_up();
        dispatching.stuck = StuckJudge::default();
    }
    let b = binding();
    let eye = v3(at);
    let was = eye_angles(entity);
    let velocity = v3(abs_velocity(entity));
    let mut sense = dispatching.commands.clone();
    if path.is_some() {
        sense.target = asked.goal.map(|goal| v3(goal.0));
        // it faces a point at the height of its eyes, as PlayerLocomotion::FaceTowards does,
        // unless its commands look elsewhere; a jump's facing outranks them, and a ladder's looks
        // up or down it
        let face = asked.face.map(|face| {
            let height = if asked.pitched {
                face.0[2] as f64
            } else {
                eye[2]
            };
            [face.0[0] as f64, face.0[1] as f64, height]
        });
        if asked.face_matters || sense.look.is_none() {
            sense.look = face.or(sense.look);
            sense.look_priority = sense.look_priority || asked.face_matters;
        }
        sense.hop = sense.hop || asked.jump;
    }
    sense.pos = eye;
    sense.eye_pos = eye;
    sense.eye = Angles {
        pitch: was.pitch as f64,
        yaw: was.yaw as f64,
    };
    sense.speed = velocity[0].hypot(velocity[1]);
    sense.climb = velocity[2];
    sense.on_ground = stands;
    if let Some(vision) = crate::engine::nextbot_bind::vision_of(b, entity) {
        let engaged = vision
            .enemy()
            .filter(|&enemy| vision.visible(enemy) && vision.recognized(enemy, dispatching.now));
        if let Some(estimate) = engaged.and_then(|enemy| vision.estimate(enemy, dispatching.now)) {
            let moving = estimate.velocity;
            sense.aim = Some(lifted(estimate.position, sense.aim_lift));
            sense.aim_velocity = [
                moving[0] - velocity[0],
                moving[1] - velocity[1],
                moving[2] - velocity[2],
            ];
        }
    }
    let cmd = dispatching
        .vinputs
        .command(dispatching.now, dispatching.interval, &sense);
    dispatching.last = cmd;
    dispatching.mouse_owed = (
        dispatching.mouse_owed.0.saturating_add(cmd.mousedx),
        dispatching.mouse_owed.1.saturating_add(cmd.mousedy),
    );
    let mut keys = presses(&cmd);
    // off a ladder: its climb's end, or held on one it uses none of
    keys.jump |= jumps_off(held, loco.using_ladder(), asked.let_go);
    keys.crouch |= asked.crouch;
    // what its PhysicsSimulate asks its body, which presses IN_DUCK for a crouch
    dispatching.posture.set_crouched(keys.crouch);
    let turned = [cmd.pitch as f32, cmd.yaw as f32, 0.0];
    debug_head(entity, dispatching.interval, &sense, was, turned);
    if turned[0] != was.pitch || turned[1] != was.yaw {
        let set: unsafe extern "C" fn(usize, *const [f32; 3]) =
            std::mem::transmute(b.set_eye_angles);
        set(entity, &turned);
    }
    if let Some(input) = player_input(entity) {
        let slot = |n: usize| *(*(input as *const *const usize)).add(n);
        let scale: unsafe extern "C" fn(*mut u8, f32, f32) =
            std::mem::transmute(slot(SET_BUTTON_SCALE));
        scale(input, keys.forward as f32, keys.right as f32);
        // held on a ladder, its move is the direction keys, as the game's ladder move reads
        // them; anywhere else they are let go of and the scale moves it
        let ladder = if held {
            ladder_keys(&keys)
        } else {
            LadderKeys::default()
        };
        for (name, wanted) in [
            ("Forward", ladder.forward),
            ("Backward", ladder.back),
            ("Left", ladder.left),
            ("Right", ladder.right),
            ("Crouch", keys.crouch),
            ("Jump", keys.jump),
            ("Use", keys.use_ahead),
            ("Fire", keys.fire),
            ("Reload", keys.reload),
        ] {
            press(input, name, wanted);
        }
    }
    with_soldier(intention, |s| {
        if s.vinputs.is_none() {
            s.vinputs = Some(dispatching);
        }
    });
}
