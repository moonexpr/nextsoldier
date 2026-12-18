//! `engine.Drive (ply, orders)`: a NextSoldier bot player driven as TF2's bots drive theirs,
//! its keys made every tick in its Upkeep (`main_nextbotplayer`) from standing orders its mode
//! sends at think intervals, with no Lua in the tick (`body::drive`).
//!
//! Each tick: where it stands and looks, how it moves and whether it stands on something are
//! read from the player (`engine::eye_position`, `eye_angles`, `abs_velocity`, `on_ground`),
//! its enemy and where it believes it is from its vision (`engine.SetupVision`'s, recognized
//! and in sight), and the command made of them and the orders: its eyes set, its move as its
//! input's button scale (its locomotion answering `GetRunSpeed` with its gait's speed, the base
//! `ILocomotion`'s being 0: `player_locomotion`), its crouch as its body's posture (the base
//! `IBody` answering every posture, so a bot player crouched: `player_posture`), its keys
//! pressed or released.
//!
//! With `orders.path` (a PathFollower its mode computed) the engine's own follower walks it:
//! run each tick before the keys are made (`follow_bind`), it asks the bot's locomotion where to
//! go and look, which stand in for the orders' `target` and, where they look nowhere, their
//! `look`. No Lua follows the path, and none runs in the tick.

use crate::engine::{
    abs_velocity, binding, entity_at, eye_angles, eye_position, intention_of, on_ground,
    with_soldier,
};
use crate::memory::layout::PLAYER_INEXTBOT_OFFSET;
use crate::nb_intention::main_nextbotplayer::Soldier;
use crate::nb_locomotion::path_compute_bind::path_at;
use crate::nb_player::actors::Kind;
use crate::nb_player::actors_bind::{adopt_player, player_component, unadopt};
use crate::nb_player::component::{Actor, Vector};
use crate::nb_player::drive::{lifted, presses, Angles, Drive, Pan, Sense, Weapon, V3};
use crate::nb_player::follow::{judge_outcome, Leash, Outcome};
use crate::nb_player::follow_bind::{self, Run, Slot};
use crate::nb_player::input::{button_named, OFFSET, SET_BUTTON_SCALE};
use crate::nb_player::locomotion::PlayerLocomotion;
use crate::nb_player::measures::{Measures, RawMeasures};
use crate::nb_player::posture::PlayerPosture;
use foundation::lua::{push_str, raise_where, L, TBOOLEAN, TNIL, TNUMBER, TTABLE, TUSERDATA};
use std::ffi::{c_int, CStr};
use std::rc::Rc;

/// A driven soldier's drive: its keys' memory, its orders, its locomotion and its clock.
pub(crate) struct Driven {
    drive: Drive,
    /// Its standing orders, as a Sense whose readings each tick fills in.
    orders: Sense,
    loco: Rc<PlayerLocomotion>,
    posture: Rc<PlayerPosture>,
    /// Game time as of its last orders, carried on a tick at a time.
    now: f64,
    /// A tick's length.
    interval: f64,
    /// The path the engine's follower walks it along (`orders.path`), kept while it does.
    leash: Leash,
    /// Its entity index: its place among the paths kept.
    entindex: usize,
}

impl Driven {
    /// It follows no path from now on, as it stops being driven or goes: the one kept for it is
    /// let go of.
    ///
    /// # Safety
    /// On the game's thread, while Lua's state is open.
    pub(crate) unsafe fn let_go_path(&mut self) {
        self.leash
            .let_go(&mut Slot::of(binding().lua, self.entindex));
    }
}

// Reading the orders -------------------------------------------------------------------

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
            format!("the orders' {} is not a number", name.to_string_lossy()),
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
            format!("the orders' {} is not a point", name.to_string_lossy()),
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
            format!("the orders' {} is not a table", name.to_string_lossy()),
        ),
    }
}

/// What the table at 2 orders, and its gait's speed, game time and tick length.
unsafe fn orders_at(l: L) -> (Sense, f32, f64, f64) {
    let t = 2;
    let pan = table(l, t, c"pan", |p| Pan {
        frequency: required(l, p, c"frequency"),
        damping: required(l, p, c"damping"),
        pursuit: required(l, p, c"pursuit"),
    })
    .unwrap_or_else(|| raise_where(l, "the orders have no pan".into()));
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

/// `orders.path`, left on the stack (at 3): the PathFollower's address, or none for nil or
/// false. A Lua error for anything else, or where this build follows no path.
unsafe fn path_ordered(l: L) -> Option<usize> {
    match field(l, 2, c"path") {
        TNIL | TBOOLEAN if l.toboolean(-1) == 0 => None,
        TUSERDATA => {
            if let Some(why) = follow_bind::refused() {
                raise_where(l, format!("the orders' path cannot be followed: {why}"));
            }
            match path_at(l.gettop()) {
                Ok(path) if !path.is_null() => Some(path as usize),
                _ => raise_where(l, "the orders' path is not a PathFollower".into()),
            }
        }
        _ => raise_where(l, "the orders' path is not a PathFollower".into()),
    }
}

/// The soldier the bot player at 1 is, by its intention; a Lua error for any other.
pub(crate) unsafe fn soldier_at(l: L) -> (usize, usize) {
    let b = binding();
    let (entity, entindex) = entity_at(l, 1);
    if entity == 0 || *(entity as *const usize) != b.player_vtable {
        raise_where(l, format!("entity {entindex} is not a NextBot player"));
    }
    let intention = intention_of(entity + PLAYER_INEXTBOT_OFFSET);
    if with_soldier(intention, |_| ()).is_none() {
        raise_where(
            l,
            format!("player {entindex} was not made with player.CreateNextBot2"),
        );
    }
    (entity, intention)
}

/// engine.Drive(ply, orders): the soldier drives itself every tick by these orders until the
/// next: `now` (game time), `interval` (a tick), `speed` (its gait's), `target` (where it is
/// sent, or nil), `crouchArea`, `jumpArea`, `hop`, `lowBlocked`, `headBlocked`, `doorAhead`,
/// `look` (or nil) and `lookPriority`, `pan` ({ frequency, damping, pursuit }), `aimRadius`,
/// `aimLift` (how far above the enemy's centre it aims, or nil: 0),
/// `chase` and `avoid` (or nil), `fire`, `weapon` ({ automatic, melee, reach, clip, reserve },
/// or nil), `path` (a PathFollower the engine's follower walks it along in place of `target`, or
/// nil: kept from collection while it is followed) and, read as its drive is made, `audit`
/// (true: every slot of its locomotion is counted, `engine.DriveReport`). Its locomotion answers
/// `GetRunSpeed` with `speed` from the first.
pub(crate) unsafe extern "C-unwind" fn drive(l: L) -> c_int {
    l.settop(2);
    l.checktype(2, TTABLE);
    let (entity, intention) = soldier_at(l);
    let entindex = entity_at(l, 1).1;
    let (orders, speed, now, interval) = orders_at(l);
    let audit = flag(l, 2, c"audit");
    // from here the stack is the player, the orders and their path
    let path = path_ordered(l);
    let driving = with_soldier(intention, |s| match s.drive.as_mut() {
        Some(driven) => {
            driven.orders = orders.clone();
            driven.loco.set_run_speed(speed);
            driven.now = now;
            driven.interval = interval;
            driven
                .leash
                .hold(path, &mut Slot::of(l, entindex).holding(3));
            true
        }
        None => false,
    })
    .unwrap_or(false);
    if driving {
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
        Actor::Locomotion(loco.clone()),
        None,
    ) {
        raise_where(l, format!("its locomotion cannot be driven: {why}"))
    }
    let posture = Rc::new(PlayerPosture::new(measures));
    let body = player_component(entity, Kind::Body);
    if let Err(why) = adopt_player(
        b,
        entity,
        Kind::Body,
        body,
        Actor::Body(posture.clone()),
        None,
    ) {
        unadopt(b, component);
        raise_where(l, format!("its body cannot be driven: {why}"))
    }
    let mut leash = Leash::new();
    leash.hold(path, &mut Slot::of(l, entindex).holding(3));
    with_soldier(intention, |s| {
        s.drive = Some(Driven {
            drive: Drive::new(),
            orders,
            loco,
            posture,
            now,
            interval,
            leash,
            entindex,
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

/// engine.SetBodyMeasures(ply, measures): what the bot player's locomotion and body answer the engine of
/// its legs and hull from now on (`measures_at`), driven now or later. Given once, read from the
/// player; until then they are a GMod player's (`Measures::PLAYER`).
pub(crate) unsafe extern "C-unwind" fn body(l: L) -> c_int {
    l.settop(2);
    let (_, intention) = soldier_at(l);
    let measures = measures_at(l, 2);
    with_soldier(intention, |s| {
        s.measures = measures;
        if let Some(driven) = s.drive.as_ref() {
            driven.loco.set_measures(measures);
            driven.posture.set_measures(measures);
        }
    });
    0
}

/// engine.StopDriving(ply) -> whether it was driven: its keys its own again, its locomotion plain.
pub(crate) unsafe extern "C-unwind" fn undrive(l: L) -> c_int {
    let (entity, intention) = soldier_at(l);
    let driven = with_soldier(intention, |s: &mut Soldier| s.drive.take()).flatten();
    let was = driven.is_some();
    if let Some(mut driven) = driven {
        driven.let_go_path();
    }
    if was {
        unadopt(binding(), player_component(entity, Kind::Locomotion));
        unadopt(binding(), player_component(entity, Kind::Body));
    }
    l.pushboolean(was as c_int);
    1
}

/// engine.DriveReport(ply) -> { following (whether a path is followed), updates (how often the
/// engine's follower was run on its paths), counts ({ slot = calls } of its locomotion, where
/// its drive was made with `audit`) }, or nil for a bot not driven.
pub(crate) unsafe extern "C-unwind" fn report(l: L) -> c_int {
    l.settop(1);
    let (_, intention) = soldier_at(l);
    let Some((following, updates, counts)) = with_soldier(intention, |s| {
        s.drive.as_ref().map(|driven| {
            (
                driven.leash.path().is_some(),
                driven.leash.updates(),
                driven.loco.counts(),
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

/// engine.PathOutcome(ply) -> how the path its orders name ended, once the engine's follower has
/// let it go: "arrived" (at its end) or "failed" (short of it); nil while it is under way, with
/// no path ordered, and for a bot not driven. Judged in the tick the follower let go.
pub(crate) unsafe extern "C-unwind" fn path_outcome(l: L) -> c_int {
    l.settop(1);
    let (_, intention) = soldier_at(l);
    let outcome = with_soldier(intention, |s| {
        s.drive.as_ref().and_then(|driven| driven.leash.outcome())
    })
    .flatten();
    match outcome {
        Some(Outcome::Arrived) => push_str(l, "arrived"),
        Some(Outcome::Failed) => push_str(l, "failed"),
        None => l.pushnil(),
    }
    1
}

// Each tick ------------------------------------------------------------------------------

fn v3(p: [f32; 3]) -> V3 {
    [p[0] as f64, p[1] as f64, p[2] as f64]
}

/// A driven soldier's tick: the engine's follower run on the path it follows, if it follows one,
/// then its command, made and pressed. The soldier at `intention` must be alive; one not driven
/// is left as it is.
pub(crate) unsafe fn upkeep(intention: usize, entity: usize) {
    let stands = on_ground(entity);
    // its locomotion's tick: what the engine's follower asks of it between its beginning and its
    // end is where it goes and looks this tick. The follower is run with the drive left where it
    // is and nothing of the soldiers borrowed: its events may run Lua, which may send orders.
    let Some((loco, path, entindex)) = with_soldier(intention, |s| {
        s.drive.as_mut().map(|driven| {
            driven.now += driven.interval;
            driven.loco.begin_tick(driven.now, stands);
            (driven.loco.clone(), driven.leash.path(), driven.entindex)
        })
    })
    .flatten() else {
        return;
    };
    let run = path.map_or(Run::Refused, |path| {
        follow_bind::update(entindex, path, entity)
    });
    let at = eye_position(entity);
    let asked = loco.end_tick(Vector(at), Vector(at));
    let Some(mut driven) = with_soldier(intention, |s| s.drive.take()).flatten() else {
        return;
    };
    match run {
        Run::Refused => {}
        Run::UnderWay => driven.leash.count_update(None),
        // judged where it stood as its follower let go, before this tick's keys move it on
        Run::LetGo(end) => {
            driven
                .leash
                .count_update(Some(judge_outcome(at, end, driven.posture.stand_height())))
        }
    }
    let b = binding();
    let eye = v3(at);
    let was = eye_angles(entity);
    let velocity = v3(abs_velocity(entity));
    let mut sense = driven.orders.clone();
    if path.is_some() {
        sense.target = asked.goal.map(|goal| v3(goal.0));
        // it faces a point at the height of its eyes, as PlayerLocomotion::FaceTowards does,
        // unless its orders look elsewhere; a jump's facing outranks them
        let face = asked
            .face
            .map(|face| [face.0[0] as f64, face.0[1] as f64, eye[2]]);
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
            .filter(|&enemy| vision.visible(enemy) && vision.recognized(enemy, driven.now));
        if let Some(estimate) = engaged.and_then(|enemy| vision.estimate(enemy, driven.now)) {
            let moving = estimate.velocity;
            sense.aim = Some(lifted(estimate.position, sense.aim_lift));
            sense.aim_velocity = [
                moving[0] - velocity[0],
                moving[1] - velocity[1],
                moving[2] - velocity[2],
            ];
        }
    }
    let cmd = driven.drive.command(driven.now, driven.interval, &sense);
    let keys = presses(&cmd);
    // what its PhysicsSimulate asks its body, which presses IN_DUCK for a crouch
    driven.posture.set_crouched(keys.crouch);
    let turned = [cmd.pitch as f32, cmd.yaw as f32, 0.0];
    if turned[0] != was.pitch || turned[1] != was.yaw {
        let set: unsafe extern "C" fn(usize, *const [f32; 3]) =
            std::mem::transmute(b.set_eye_angles);
        set(entity, &turned);
    }
    if let Ok(vtable) = b.player_input {
        let input = (entity + OFFSET) as *mut u8;
        if *(input as *const usize) == vtable {
            let slot = |n: usize| *(*(input as *const *const usize)).add(n);
            let scale: unsafe extern "C" fn(*mut u8, f32, f32) =
                std::mem::transmute(slot(SET_BUTTON_SCALE));
            scale(input, keys.forward as f32, keys.right as f32);
            for (name, wanted) in [
                ("Crouch", keys.crouch),
                ("Jump", keys.jump),
                ("Use", keys.use_ahead),
                ("Fire", keys.fire),
                ("Reload", keys.reload),
            ] {
                let Some(button) = button_named(name) else {
                    continue;
                };
                if wanted {
                    let press: unsafe extern "C" fn(*mut u8, f32) =
                        std::mem::transmute(slot(button.press));
                    press(input, -1.0);
                } else {
                    let release: unsafe extern "C" fn(*mut u8) =
                        std::mem::transmute(slot(button.release));
                    release(input);
                }
            }
        }
    }
    with_soldier(intention, |s| {
        if s.drive.is_none() {
            s.drive = Some(driven);
        }
    });
}
