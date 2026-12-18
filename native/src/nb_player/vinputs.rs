//! A soldier in a player's body, its virtual inputs (VInputs) made as TF2's bots make theirs
//! (`PlayerBody`, `PlayerLocomotion`): each tick, where it is sent, where it looks and what it
//! shoots become the command a player's keys would make. `nextsoldier.body.player_body`'s
//! `Command`, moved here so it runs every tick in a soldier's Upkeep, from the standing VInput
//! commands its mode sends at think intervals, with no Lua in the tick.
//!
//! Its moves and its aim are apart, as a player's are: it walks one way (the command's move
//! yaw) and looks another (its eyes), turning no faster than [`TURN_RATE`]. Its aim at an
//! enemy pans as a hand does ([`pan`]): a spring and damper pulling it onto where it believes
//! the enemy is, matching the enemy's own sweep across its view by its pursuit gain. A quick
//! hand (damping under 1) overshoots and settles; pursuit under 1 trails a crossing enemy; a
//! slow one (low frequency) is late onto it. Its gun fires where it points.
//!
//! Angles are Source's, in degrees: yaw 0 along +x, 90 along +y; pitch positive looking down.

/// A point or velocity, `[x, y, z]`, in Source's units.
pub type V3 = [f64; 3];

/// How fast it turns its eyes, degrees a second (CTFBot's head turning, about a human's
/// flick).
pub const TURN_RATE: f64 = 720.0;
/// How near its target it stops.
pub const ARRIVE: f64 = 16.0;
/// Trying to move, slower than `STUCK_SPEED` for `STUCK_TIME` seconds on the ground: stuck, it
/// jumps, ducking in the air for `CROUCH_JUMP_TIME` (a crouch jump clears what a plain one does
/// not).
pub const STUCK_SPEED: f64 = 30.0;
/// See [`STUCK_SPEED`].
pub const STUCK_TIME: f64 = 0.8;
/// See [`STUCK_SPEED`].
pub const CROUCH_JUMP_TIME: f64 = 0.5;
/// Trying to move, held still in the air for `STUCK_TIME`: wedged between slopes too steep to
/// stand on, with no ground to jump from; it backs away from where it is sent for
/// `BACKOFF_TIME`, then goes on.
pub const BACKOFF_TIME: f64 = 0.6;
/// A gun fires once its aim is within the enemy's width at its distance, or `FIRE_CONE`
/// degrees of its centre, whichever is wider; a melee weapon strikes within `MELEE_CONE`.
pub const FIRE_CONE: f64 = 2.0;
/// See [`FIRE_CONE`].
pub const MELEE_CONE: f64 = 30.0;
/// A door ahead is used once while it is in view, and again only after `USE_INTERVAL` seconds
/// if it still stands in the way.
pub const USE_INTERVAL: f64 = 2.0;

/// Degrees one mouse count turns the eyes at a sensitivity of 1: Source's `m_yaw` and `m_pitch`
/// defaults.
pub const DEGREES_PER_COUNT: f64 = 0.022;
/// The sensitivity its mouse counts are reckoned at when its pan names none. An assumption, not
/// a reading of any player's convar.
pub const SENSITIVITY: f64 = 3.0;

/// `IN_ATTACK`: fires.
pub const IN_ATTACK: u32 = 1 << 0;
/// `IN_JUMP`.
pub const IN_JUMP: u32 = 1 << 1;
/// `IN_DUCK`.
pub const IN_DUCK: u32 = 1 << 2;
/// `IN_USE`: uses what is ahead.
pub const IN_USE: u32 = 1 << 5;
/// `IN_RELOAD`.
pub const IN_RELOAD: u32 = 1 << 13;
/// `IN_WALK`: at a walk. Set in the command and pressed on no input slot: GMod's input has no
/// walk of its own (its `Walk` presses `IN_SPEED`, the sprint).
pub const IN_WALK: u32 = 1 << 18;

/// How its hand pans its aim: a spring of `frequency` hertz, damped by `damping` (1:
/// critically), following `pursuit`'s share of the enemy's own sweep.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pan {
    /// The spring's frequency, hertz.
    pub frequency: f64,
    /// Its damping: 1 critical, under it an overshoot.
    pub damping: f64,
    /// The share of a crossing enemy's sweep it keeps up with.
    pub pursuit: f64,
    /// Its mouse's sensitivity, as a player's `sensitivity` convar: given, its eyes turn by whole
    /// mouse counts ([`DEGREES_PER_COUNT`] times it each), as a player's do; none, they turn as the
    /// pan says and the counts follow them, the remainder carried to the next tick.
    pub sensitivity: Option<f64>,
}

/// What it holds, as its fire needs it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weapon {
    /// Held trigger fires again; else pressed again for each shot.
    pub automatic: bool,
    /// Strikes within its reach and `MELEE_CONE`.
    pub melee: bool,
    /// How far it strikes or carries.
    pub reach: f64,
    /// Rounds in it; -1 for none to count.
    pub clip: i32,
    /// Rounds to reload it with.
    pub reserve: i32,
}

/// Eye angles, degrees.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Angles {
    /// Down is positive.
    pub pitch: f64,
    /// Around, 0 along +x.
    pub yaw: f64,
}

/// What a tick's command is made from: what it is (its place, eyes and motion, read each tick)
/// and what it is told (its standing VInput commands, sent at think intervals).
#[derive(Clone, Debug, PartialEq)]
pub struct Sense {
    /// Where it stands.
    pub pos: V3,
    /// Where its eyes are.
    pub eye_pos: V3,
    /// Where its eyes point.
    pub eye: Angles,
    /// Its speed across the ground.
    pub speed: f64,
    /// Its speed up (negative: falling).
    pub climb: f64,
    /// Whether it stands on something.
    pub on_ground: bool,
    /// Where it is sent, or none.
    pub target: Option<V3>,
    /// At a walk.
    pub walk: bool,
    /// The nav mesh's word where it stands: crouch here.
    pub crouch_area: bool,
    /// The nav mesh's word where it stands: jump here.
    pub jump_area: bool,
    /// Its commands ask a jump.
    pub hop: bool,
    /// Something ahead at its knees.
    pub low_blocked: bool,
    /// Something ahead at its head.
    pub head_blocked: bool,
    /// A door it can use stands ahead.
    pub door_ahead: bool,
    /// Where to face, or none.
    pub look: Option<V3>,
    /// Hold that look over an enemy's aim.
    pub look_priority: bool,
    /// Where it believes its enemy's centre is, while recognized and in sight, or none.
    pub aim: Option<V3>,
    /// How fast that moves, relative to the eye.
    pub aim_velocity: V3,
    /// How far above that centre it aims ([`lifted`]): its head, where a sniper has a clear line to
    /// it; 0 its centre.
    pub aim_lift: f64,
    /// Its hand.
    pub pan: Pan,
    /// The enemy's width, half across.
    pub aim_radius: f64,
    /// Sent nowhere, it closes on an enemy past this range...
    pub chase: Option<f64>,
    /// ...and backs off from one inside this.
    pub avoid: Option<f64>,
    /// It may shoot.
    pub fire: bool,
    /// What it holds, or nothing.
    pub weapon: Option<Weapon>,
}

/// The point it aims at: an enemy's `centre` raised by `lift`.
pub fn lifted(centre: V3, lift: f64) -> V3 {
    [centre[0], centre[1], centre[2] + lift]
}

/// A tick's VInputCmd: what a player's keys and mouse would make of it, in the shape of the
/// engine's `CUserCmd` (its view angles, its moves, its `IN_` buttons, its mouse counts), so Lua's
/// user command and the binary's speak one language.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VInputCmd {
    /// Its eyes' new pitch (`viewangles`' pitch).
    pub pitch: f64,
    /// Its eyes' new yaw (`viewangles`' yaw).
    pub yaw: f64,
    /// Its move along its eyes, a share of its run speed from -1 to 1 (`forwardmove`, as the
    /// input's `SetButtonScale` takes it).
    pub forward: f64,
    /// Its move across its eyes, to its right, a share of its run speed from -1 to 1
    /// (`sidemove`).
    pub side: f64,
    /// Its `IN_` buttons.
    pub buttons: u32,
    /// How far a player's mouse would have moved for its eyes' turn this tick, in counts across
    /// (`mousedx`, positive turning right).
    pub mousedx: i32,
    /// The same, up and down (`mousedy`, positive looking down).
    pub mousedy: i32,
}

impl VInputCmd {
    /// Whether it presses `bit`.
    pub fn has(&self, bit: u32) -> bool {
        self.buttons & bit != 0
    }

    /// The command moving along `way` (none: standing), its move split against its eyes' yaw as
    /// Source's is (right is yaw - 90).
    pub fn with_move(self, way: Option<f64>) -> VInputCmd {
        let (forward, side) = match way {
            Some(way) => {
                let off = (way - self.yaw).to_radians();
                (off.cos(), -off.sin())
            }
            None => (0.0, 0.0),
        };
        VInputCmd {
            forward,
            side,
            ..self
        }
    }

    /// The way it moves, or none while it stands.
    pub fn move_yaw(&self) -> Option<f64> {
        if self.forward == 0.0 && self.side == 0.0 {
            return None;
        }
        Some(normal(
            self.yaw + (-self.side).atan2(self.forward).to_degrees(),
        ))
    }
}

/// A mouse's counts for a turn of `degrees` at `per_count` degrees a count, with the remainder
/// `rest` carried from the last: the whole counts, and the remainder left. Clamped to a `short`,
/// as `CUserCmd` holds them.
fn counts(degrees: f64, per_count: f64, rest: &mut f64) -> i32 {
    let exact = degrees / per_count + *rest;
    let whole = exact.round().clamp(i16::MIN as f64, i16::MAX as f64);
    *rest = exact - whole;
    whole as i32
}

/// A hand's rates, degrees a second: its aim's pan.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hand {
    /// Pitch rate.
    pub pitch: f64,
    /// Yaw rate.
    pub yaw: f64,
}

/// A soldier's VInputs: what its keys remember from tick to tick.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VInputs {
    /// When it began to make no headway, on the ground.
    stuck_since: Option<f64>,
    /// When it began to hang still in the air.
    wedged_since: Option<f64>,
    /// Backing away, wedged, until then.
    backing_until: Option<f64>,
    /// Its last jump's time, for the crouch in the air.
    jumped_at: Option<f64>,
    /// It pressed jump last tick: the key is let go before another.
    jumped: bool,
    /// It pressed attack last tick.
    attacked: bool,
    /// When it last used a door.
    used_at: Option<f64>,
    /// Its aim's pan.
    hand: Hand,
    in_jump_area: bool,
    /// The mouse counts' remainders, across and up and down, carried from tick to tick.
    mouse_rest: (f64, f64),
}

/// An angle in (-180, 180].
fn normal(a: f64) -> f64 {
    let a = a.rem_euclid(360.0);
    if a > 180.0 {
        a - 360.0
    } else {
        a
    }
}

fn distance_2d(a: V3, b: V3) -> f64 {
    ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt()
}

fn yaw_to(from: V3, to: V3) -> f64 {
    (to[1] - from[1]).atan2(to[0] - from[0]).to_degrees()
}

/// The eye angles toward `p` from the eye at `eye_pos`.
/// The point its eyes go to, and whether it is its enemy's (its combat aim) rather than a look:
/// a priority look wins over combat aim while it uses a door, the aim over any other look; none
/// where it neither looks nor aims, and faces the way it moves.
pub fn looks_at(sense: &Sense) -> Option<(V3, bool)> {
    match (sense.look_priority, sense.look, sense.aim) {
        (true, Some(look), _) => Some((look, false)),
        (_, _, Some(aim)) => Some((aim, true)),
        (_, Some(look), None) => Some((look, false)),
        _ => None,
    }
}

fn angles_to(eye_pos: V3, p: V3) -> (f64, f64) {
    let flat = distance_2d(eye_pos, p);
    (
        -(p[2] - eye_pos[2]).atan2(flat).to_degrees(),
        yaw_to(eye_pos, p),
    )
}

/// One tick's turn from (pitch, yaw) toward (to_pitch, to_yaw): both axes scaled together so
/// the larger moves at most `step`.
fn turn(pitch: f64, yaw: f64, to_pitch: f64, to_yaw: f64, step: f64) -> (f64, f64) {
    let (dp, dy) = (to_pitch - pitch, normal(to_yaw - yaw));
    let largest = dp.abs().max(dy.abs());
    if largest <= step {
        return (to_pitch, normal(to_yaw));
    }
    let scale = step / largest;
    (pitch + dp * scale, normal(yaw + dy * scale))
}

/// How fast the eye angles toward `at` sweep, degrees a second, as `at` moves at `velocity`
/// (relative to the eye): pitch rate, yaw rate. Straight above or below, there is no yaw.
pub fn angular_rate(eye_pos: V3, at: V3, velocity: V3) -> (f64, f64) {
    let (dx, dy, dz) = (at[0] - eye_pos[0], at[1] - eye_pos[1], at[2] - eye_pos[2]);
    let flat_squared = dx * dx + dy * dy;
    if flat_squared == 0.0 {
        return (0.0, 0.0);
    }
    let flat = flat_squared.sqrt();
    let yaw_rate = (dx * velocity[1] - dy * velocity[0]) / flat_squared;
    let flat_rate = (dx * velocity[0] + dy * velocity[1]) / flat;
    let pitch_rate = -(flat * velocity[2] - dz * flat_rate) / (flat_squared + dz * dz);
    (pitch_rate.to_degrees(), yaw_rate.to_degrees())
}

/// One tick's pan of the eye at (pitch, yaw) toward (to_pitch, to_yaw), which sweeps at
/// `rates`: the hand's rates pulled by a spring of `pan.frequency` and damped by `pan.damping`
/// toward `pan.pursuit`'s share of the sweep, held together to `TURN_RATE`. The eye's new pitch
/// and yaw; the hand keeps its rates.
#[allow(clippy::too_many_arguments)] // the Lua twin's signature, its eye and target apart
pub fn pan(
    hand: &mut Hand,
    pitch: f64,
    yaw: f64,
    to_pitch: f64,
    to_yaw: f64,
    rates: (f64, f64),
    dt: f64,
    pan: Pan,
) -> (f64, f64) {
    let omega = 2.0 * std::f64::consts::PI * pan.frequency;
    let (stiffness, damping) = (omega * omega, 2.0 * pan.damping * omega);
    let mut pitch_speed = hand.pitch
        + (stiffness * (to_pitch - pitch) - damping * (hand.pitch - pan.pursuit * rates.0)) * dt;
    let mut yaw_speed = hand.yaw
        + (stiffness * normal(to_yaw - yaw) - damping * (hand.yaw - pan.pursuit * rates.1)) * dt;
    let largest = pitch_speed.abs().max(yaw_speed.abs());
    if largest > TURN_RATE {
        let scale = TURN_RATE / largest;
        pitch_speed *= scale;
        yaw_speed *= scale;
    }
    hand.pitch = pitch_speed;
    hand.yaw = yaw_speed;
    (pitch + pitch_speed * dt, normal(yaw + yaw_speed * dt))
}

/// How far the eye at (pitch, yaw) is off the line from `eye_pos` to `at`, on its worse axis.
fn off(eye_pos: V3, at: V3, pitch: f64, yaw: f64) -> f64 {
    let (to_pitch, to_yaw) = angles_to(eye_pos, at);
    (to_pitch - pitch).abs().max(normal(to_yaw - yaw).abs())
}

/// Whether a gun at the eye's (pitch, yaw) from `eye_pos` is on an enemy at `at`, `radius`
/// wide: within its width at its range, or `FIRE_CONE` degrees, whichever is wider.
pub fn aimed(eye_pos: V3, at: V3, radius: f64, pitch: f64, yaw: f64) -> bool {
    let cone = radius
        .atan2(distance_2d(eye_pos, at))
        .to_degrees()
        .max(FIRE_CONE);
    off(eye_pos, at, pitch, yaw) <= cone
}

/// Whether its weapon at the eye's (pitch, yaw) would hit the enemy at `aim`.
fn on_target(sense: &Sense, weapon: Weapon, aim: V3, pitch: f64, yaw: f64) -> bool {
    if weapon.melee {
        let distance = distance_2d(sense.eye_pos, aim);
        let dz = aim[2] - sense.eye_pos[2];
        return (distance * distance + dz * dz).sqrt() <= weapon.reach
            && off(sense.eye_pos, aim, pitch, yaw) <= MELEE_CONE;
    }
    aimed(sense.eye_pos, aim, sense.aim_radius, pitch, yaw)
}

fn looking_at(sense: &Sense, pitch: f64, yaw: f64, target: V3) -> bool {
    let (to_pitch, to_yaw) = angles_to(sense.eye_pos, target);
    (to_pitch - pitch).abs() <= FIRE_CONE && normal(to_yaw - yaw).abs() <= FIRE_CONE
}

/// Sent nowhere, the way it moves for its enemy: toward it past chase, away from it inside
/// avoid, nowhere between; none without ranges or an enemy in sight.
fn engage(sense: &Sense) -> Option<f64> {
    let (aim, chase) = (sense.aim?, sense.chase?);
    let distance = distance_2d(sense.pos, aim);
    if distance > chase {
        return Some(yaw_to(sense.pos, aim));
    }
    match sense.avoid {
        Some(avoid) if distance < avoid => Some(normal(yaw_to(sense.pos, aim) + 180.0)),
        _ => None,
    }
}

impl VInputs {
    /// VInputs with nothing behind them.
    pub fn new() -> VInputs {
        VInputs::default()
    }

    /// The jump key this tick: pressed for one tick, let go the next.
    fn jump(&mut self, now: f64, want: bool) -> bool {
        if want && !self.jumped {
            self.jumped = true;
            self.jumped_at = Some(now);
            self.stuck_since = None;
            return true;
        }
        self.jumped = false;
        false
    }

    /// The command for this tick.
    pub fn command(&mut self, now: f64, dt: f64, sense: &Sense) -> VInputCmd {
        let pos = sense.pos;
        let mut move_yaw = match sense.target {
            Some(target) if distance_2d(pos, target) > ARRIVE => Some(yaw_to(pos, target)),
            Some(_) => None,
            None => engage(sense),
        };
        // wedged: hanging still in the air, trying to move; it backs away
        if move_yaw.is_some()
            && !sense.on_ground
            && sense.speed < STUCK_SPEED
            && sense.climb.abs() < STUCK_SPEED
        {
            let since = *self.wedged_since.get_or_insert(now);
            if now - since >= STUCK_TIME {
                self.backing_until = Some(now + BACKOFF_TIME);
                self.wedged_since = None;
            }
        } else {
            self.wedged_since = None;
        }
        if let (Some(yaw), Some(until)) = (move_yaw, self.backing_until) {
            if now < until {
                move_yaw = Some(normal(yaw + 180.0));
            }
        }
        // stuck: counted only on the ground, trying to move
        if move_yaw.is_some() && sense.on_ground && sense.speed < STUCK_SPEED {
            self.stuck_since.get_or_insert(now);
        } else {
            self.stuck_since = None;
        }
        let stuck = self
            .stuck_since
            .is_some_and(|since| now - since >= STUCK_TIME);
        let entered_jump_area = sense.jump_area && !self.in_jump_area;
        self.in_jump_area = sense.jump_area;
        // an obstacle at its knees with room above is jumped; one at its head with room below
        // ducked under; a wall is neither
        let moving = move_yaw.is_some();
        let hurdle = moving && sense.low_blocked && !sense.head_blocked;
        let lintel = moving && sense.head_blocked && !sense.low_blocked;
        let want_jump = sense.on_ground && (stuck || entered_jump_area || sense.hop || hurdle);
        let jump = self.jump(now, want_jump);
        let crouch_jump = !sense.on_ground
            && self
                .jumped_at
                .is_some_and(|at| now - at <= CROUCH_JUMP_TIME);
        let eye = sense.eye;
        let using_door = sense.door_ahead
            && sense.look_priority
            && sense
                .look
                .is_some_and(|look| looking_at(sense, eye.pitch, eye.yaw, look));
        let use_ahead =
            moving && using_door && self.used_at.is_none_or(|at| now - at >= USE_INTERVAL);
        if use_ahead {
            self.used_at = Some(now);
        }
        let (mut to_pitch, mut to_yaw) = (eye.pitch, eye.yaw);
        let mut aiming = None;
        match looks_at(sense) {
            Some((aim, true)) => {
                (to_pitch, to_yaw) = angles_to(sense.eye_pos, aim);
                aiming = Some(aim);
            }
            Some((look, false)) => (to_pitch, to_yaw) = angles_to(sense.eye_pos, look),
            None => {
                if let Some(yaw) = move_yaw {
                    (to_pitch, to_yaw) = (0.0, yaw);
                }
            }
        }
        let (pitch, yaw) = match aiming {
            Some(aim) => {
                let rates = angular_rate(sense.eye_pos, aim, sense.aim_velocity);
                pan(
                    &mut self.hand,
                    eye.pitch,
                    eye.yaw,
                    to_pitch,
                    to_yaw,
                    rates,
                    dt,
                    sense.pan,
                )
            }
            None => {
                self.hand = Hand::default();
                turn(eye.pitch, eye.yaw, to_pitch, to_yaw, TURN_RATE * dt)
            }
        };
        // its turn as a mouse's counts: a player's eyes move a whole count at a time
        let per_count = DEGREES_PER_COUNT * sense.pan.sensitivity.unwrap_or(SENSITIVITY);
        let (mousedx, mousedy, pitch, yaw) = match sense.pan.sensitivity {
            Some(_) => {
                // the eyes go where the counts take them; what is left of the turn is the pan's
                // next tick
                self.mouse_rest = (0.0, 0.0);
                let dx = counts(-normal(yaw - eye.yaw), per_count, &mut self.mouse_rest.0);
                let dy = counts(pitch - eye.pitch, per_count, &mut self.mouse_rest.1);
                self.mouse_rest = (0.0, 0.0);
                (
                    dx,
                    dy,
                    eye.pitch + dy as f64 * per_count,
                    normal(eye.yaw - dx as f64 * per_count),
                )
            }
            None => (
                counts(-normal(yaw - eye.yaw), per_count, &mut self.mouse_rest.0),
                counts(pitch - eye.pitch, per_count, &mut self.mouse_rest.1),
                pitch,
                yaw,
            ),
        };
        let (mut attack, mut reload) = (false, false);
        if let Some(weapon) = sense.weapon {
            let loaded = weapon.melee || weapon.clip != 0;
            if !loaded {
                reload = weapon.reserve > 0;
            } else if let (Some(aim), true) = (sense.aim, sense.fire) {
                if on_target(sense, weapon, aim, pitch, yaw) {
                    attack = weapon.automatic || !self.attacked;
                }
            }
        }
        self.attacked = attack;
        let mut buttons = 0;
        for (bit, pressed) in [
            (IN_WALK, sense.walk && move_yaw.is_some()),
            (IN_DUCK, sense.crouch_area || crouch_jump || lintel),
            (IN_JUMP, jump),
            (IN_USE, use_ahead),
            (IN_ATTACK, attack),
            (IN_RELOAD, reload),
        ] {
            if pressed {
                buttons |= bit;
            }
        }
        VInputCmd {
            pitch,
            yaw,
            buttons,
            mousedx,
            mousedy,
            ..VInputCmd::default()
        }
        .with_move(move_yaw)
    }
}

/// What a command presses on a bot player's input: its move as `SetButtonScale`'s forward
/// and right (the engine's PhysicsSimulate moves it at its run speed times each, whatever
/// move keys are held), split against the eyes' new yaw as Source's are (right is yaw - 90);
/// its other keys as they are.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Presses {
    /// Along its eyes, -1 to 1.
    pub forward: f64,
    /// Across them, to its right, -1 to 1.
    pub right: f64,
    /// `IN_DUCK`.
    pub crouch: bool,
    /// `IN_JUMP`.
    pub jump: bool,
    /// `IN_USE`.
    pub use_ahead: bool,
    /// `IN_ATTACK`.
    pub fire: bool,
    /// `IN_RELOAD`.
    pub reload: bool,
}

/// How far along a way its move must lie for a ladder's key that way to be held: within 60
/// degrees of it.
pub const LADDER_KEY: f64 = 0.5;

/// The keys a player held on a ladder moves by: `IN_FORWARD`, `IN_BACK`, `IN_MOVELEFT` and
/// `IN_MOVERIGHT` (the game's ladder move reads its buttons, not its move's scale).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LadderKeys {
    /// `IN_FORWARD`: into the ladder's face, up it.
    pub forward: bool,
    /// `IN_BACK`.
    pub back: bool,
    /// `IN_MOVELEFT`.
    pub left: bool,
    /// `IN_MOVERIGHT`.
    pub right: bool,
}

/// The ladder's keys for the move `presses` makes: each way's held where the move lies within
/// [`LADDER_KEY`] of it.
pub fn ladder_keys(presses: &Presses) -> LadderKeys {
    LadderKeys {
        forward: presses.forward >= LADDER_KEY,
        back: presses.forward <= -LADDER_KEY,
        left: presses.right <= -LADDER_KEY,
        right: presses.right >= LADDER_KEY,
    }
}

/// What `cmd` presses.
pub fn presses(cmd: &VInputCmd) -> Presses {
    Presses {
        forward: cmd.forward,
        right: cmd.side,
        crouch: cmd.has(IN_DUCK),
        jump: cmd.has(IN_JUMP),
        use_ahead: cmd.has(IN_USE),
        fire: cmd.has(IN_ATTACK),
        reload: cmd.has(IN_RELOAD),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::FRAC_1_SQRT_2;

    fn moving(forward: f64, right: f64) -> Presses {
        Presses {
            forward,
            right,
            crouch: false,
            jump: false,
            use_ahead: false,
            fire: false,
            reload: false,
        }
    }

    #[test]
    fn test_ladder_keys_hold_the_way_the_move_lies_along() {
        assert_eq!(
            ladder_keys(&moving(1.0, 0.0)),
            LadderKeys {
                forward: true,
                ..LadderKeys::default()
            }
        );
        assert_eq!(
            ladder_keys(&moving(-0.9, 0.3)),
            LadderKeys {
                back: true,
                ..LadderKeys::default()
            }
        );
        // half left, half ahead: both
        let both = ladder_keys(&moving(FRAC_1_SQRT_2, -FRAC_1_SQRT_2));
        assert!(both.forward && both.left && !both.right && !both.back);
        assert_eq!(
            ladder_keys(&moving(0.0, 0.0)),
            LadderKeys::default(),
            "no move"
        );
    }

    const TICK: f64 = 0.015;
    /// How it pans its aim: a quick, steady hand following fully.
    const PAN: Pan = Pan {
        frequency: 3.0,
        damping: 1.0,
        pursuit: 1.0,
        sensitivity: None,
    };
    /// Settled aim, degrees.
    const SETTLED: f64 = 0.5;
    const ORIGIN: V3 = [0.0, 0.0, 0.0];
    const EAST: V3 = [1000.0, 0.0, 0.0];
    const NORTH: V3 = [0.0, 1000.0, 0.0];
    const GUN: Weapon = Weapon {
        automatic: true,
        melee: false,
        reach: 1500.0,
        clip: 30,
        reserve: 90,
    };

    fn sense() -> Sense {
        Sense {
            pos: ORIGIN,
            eye_pos: [0.0, 0.0, 64.0],
            eye: Angles::default(),
            speed: 200.0,
            climb: 0.0,
            on_ground: true,
            target: None,
            walk: false,
            crouch_area: false,
            jump_area: false,
            hop: false,
            low_blocked: false,
            head_blocked: false,
            door_ahead: false,
            look: None,
            look_priority: false,
            aim: None,
            aim_velocity: [0.0; 3],
            aim_lift: 0.0,
            pan: PAN,
            aim_radius: 0.0,
            chase: None,
            avoid: None,
            fire: true,
            weapon: Some(GUN),
        }
    }

    fn aiming(at: V3) -> Sense {
        Sense {
            aim: Some(at),
            aim_radius: 16.0,
            ..sense()
        }
    }

    fn sent(to: V3) -> Sense {
        Sense {
            target: Some(to),
            ..sense()
        }
    }

    /// Commands for seconds of ticks, the eye following the VInputs' own turns and the clock
    /// running on; the last command.
    fn run(vinputs: &mut VInputs, now: f64, seconds: f64, mut sense: Sense) -> VInputCmd {
        let mut cmd = VInputCmd::default();
        for i in 1..=((seconds / TICK + 0.5).floor() as usize) {
            cmd = vinputs.command(now + i as f64 * TICK, TICK, &sense);
            sense.eye = Angles {
                pitch: cmd.pitch,
                yaw: cmd.yaw,
            };
        }
        cmd
    }

    fn near(a: f64, b: f64, within: f64) -> bool {
        (a - b).abs() <= within
    }

    #[test]
    fn test_command_sent_somewhere_moves_straight_at_it_and_stands_once_there() {
        let mut vinputs = VInputs::new();
        let cmd = vinputs.command(0.0, TICK, &sent(NORTH));
        assert!(near(cmd.move_yaw().expect("moves"), 90.0, 1e-6), "north");
        assert!(!cmd.has(IN_WALK), "runs");
        let cmd = vinputs.command(
            0.0,
            TICK,
            &Sense {
                walk: true,
                ..sent(NORTH)
            },
        );
        assert!(cmd.has(IN_WALK), "walks at a walk");
        assert_eq!(
            vinputs
                .command(0.0, TICK, &sent([ARRIVE - 1.0, 0.0, 0.0]))
                .move_yaw(),
            None,
            "there: stands"
        );
        assert_eq!(
            vinputs.command(0.0, TICK, &sense()).move_yaw(),
            None,
            "sent nowhere: stands"
        );
    }

    #[test]
    fn test_command_aims_at_its_enemy_whichever_way_it_moves() {
        let cmd = run(
            &mut VInputs::new(),
            0.0,
            1.0,
            Sense {
                target: Some(EAST),
                ..aiming(NORTH)
            },
        );
        assert!(
            near(cmd.move_yaw().expect("moves"), 0.0, 1e-6),
            "moving east"
        );
        assert!(near(cmd.yaw, 90.0, SETTLED), "aiming north: {}", cmd.yaw);
    }

    #[test]
    fn test_command_with_no_enemy_faces_where_told_to_look_else_the_way_it_goes() {
        let mut vinputs = VInputs::new();
        let looking = run(
            &mut vinputs,
            0.0,
            1.0,
            Sense {
                look: Some(NORTH),
                ..sense()
            },
        );
        assert!(near(looking.yaw, 90.0, 1e-6), "standing, looking north");
        let going = run(&mut vinputs, 1.0, 1.0, sent([-1000.0, 0.0, 0.0]));
        assert!(
            near(going.yaw, 180.0, 1e-6),
            "moving west, facing west: {}",
            going.yaw
        );
    }

    #[test]
    fn test_command_turns_no_faster_than_its_turn_rate() {
        let cmd = VInputs::new().command(0.0, TICK, &aiming([-1000.0, 1.0, 64.0]));
        assert!(
            near(cmd.yaw.abs(), TURN_RATE * TICK, 1e-6),
            "one tick's turn toward the enemy behind"
        );
        assert!(near(cmd.pitch, 0.0, 1e-6), "level");
    }

    #[test]
    fn test_pan_a_quick_hand_overshoots_and_settles_a_steady_one_does_not() {
        let pan_with = |damping: f64| {
            let mut vinputs = VInputs::new();
            let mut s = Sense {
                pan: Pan {
                    frequency: 2.0,
                    damping,
                    pursuit: 1.0,
                    sensitivity: None,
                },
                ..aiming(NORTH)
            };
            let (mut furthest, mut cmd) = (0.0f64, VInputCmd::default());
            for i in 1..=((2.0 / TICK) as usize) {
                cmd = vinputs.command(i as f64 * TICK, TICK, &s);
                s.eye = Angles {
                    pitch: cmd.pitch,
                    yaw: cmd.yaw,
                };
                furthest = furthest.max(cmd.yaw);
            }
            (furthest, cmd.yaw)
        };
        let (furthest, settled) = pan_with(0.5);
        assert!(furthest > 91.0, "quick: past it, {furthest}");
        assert!(near(settled, 90.0, SETTLED), "then on it");
        let (furthest, settled) = pan_with(1.0);
        assert!(furthest <= 90.0 + 1e-6, "steady: never past it, {furthest}");
        assert!(near(settled, 90.0, SETTLED), "and on it");
    }

    #[test]
    fn test_pan_full_pursuit_stays_on_a_crossing_enemy_less_trails_it() {
        const SPEED: f64 = 300.0;
        const RANGE: f64 = 1000.0;
        let trail = |pursuit: f64| {
            let mut vinputs = VInputs::new();
            let mut s = Sense {
                aim_radius: 16.0,
                aim_velocity: [0.0, SPEED, 0.0],
                pan: Pan {
                    frequency: 2.0,
                    damping: 1.0,
                    pursuit,
                    sensitivity: None,
                },
                ..sense()
            };
            let mut cmd = VInputCmd::default();
            let mut aim = [0.0; 3];
            for i in 1..=((3.0 / TICK) as usize) {
                let t = i as f64 * TICK;
                aim = [RANGE, SPEED * (t - 1.5), 64.0];
                s.aim = Some(aim);
                cmd = vinputs.command(t, TICK, &s);
                s.eye = Angles {
                    pitch: cmd.pitch,
                    yaw: cmd.yaw,
                };
            }
            cmd.yaw - aim[1].atan2(RANGE).to_degrees()
        };
        assert!(trail(1.0).abs() < 0.5, "full: on it, {}", trail(1.0));
        assert!(
            trail(0.5) < trail(1.0) - 0.5,
            "half: behind full pursuit, {}",
            trail(0.5)
        );
        assert!(trail(0.5) < 0.0, "and behind the enemy");
    }

    #[test]
    fn test_pan_with_nothing_to_aim_at_the_hand_comes_to_rest() {
        let mut vinputs = VInputs::new();
        let mut s = Sense {
            aim_radius: 16.0,
            aim_velocity: [0.0, 300.0, 0.0],
            ..sense()
        };
        for i in 1..=((2.0 / TICK) as usize) {
            s.aim = Some([1000.0, 300.0 * i as f64 * TICK, 64.0]);
            let cmd = vinputs.command(i as f64 * TICK, TICK, &s);
            s.eye = Angles {
                pitch: cmd.pitch,
                yaw: cmd.yaw,
            };
        }
        s.aim = None;
        s.aim_velocity = [0.0; 3];
        let cmd = vinputs.command(2.0, TICK, &s);
        s.eye = Angles {
            pitch: cmd.pitch,
            yaw: cmd.yaw,
        };
        let yaw = cmd.yaw.to_radians();
        s.aim = Some([1000.0 * yaw.cos(), 1000.0 * yaw.sin(), 64.0]);
        let still = vinputs.command(2.0 + TICK, TICK, &s);
        assert!(
            near(still.yaw, cmd.yaw, 1e-6),
            "an enemy dead ahead: the hand does not swing on past it"
        );
    }

    #[test]
    fn test_command_aims_up_and_down_at_an_enemy_above_or_below() {
        let cmd = run(
            &mut VInputs::new(),
            0.0,
            1.0,
            aiming([1000.0, 0.0, 64.0 + 1000.0]),
        );
        assert!(
            near(cmd.pitch, -45.0, SETTLED),
            "up is negative pitch, as Source's: {}",
            cmd.pitch
        );
    }

    #[test]
    fn test_command_fires_only_once_on_the_enemy_and_not_when_told_to_hold() {
        let mut vinputs = VInputs::new();
        assert!(
            !vinputs.command(0.0, TICK, &aiming(NORTH)).has(IN_ATTACK),
            "still turning"
        );
        assert!(
            run(&mut vinputs, 0.0, 1.0, aiming(NORTH)).has(IN_ATTACK),
            "on target"
        );
        let held = run(
            &mut vinputs,
            1.0,
            0.1,
            Sense {
                fire: false,
                ..aiming(NORTH)
            },
        );
        assert!(!held.has(IN_ATTACK), "held");
    }

    #[test]
    fn test_aimed_within_the_enemys_width_at_its_range_or_fire_cone_whichever_is_wider() {
        let eye = [0.0, 0.0, 64.0];
        let (near_at, far_at) = ([100.0, 0.0, 64.0], [3000.0, 0.0, 64.0]);
        let wide = 16.0f64.atan2(100.0).to_degrees();
        assert!(
            aimed(eye, near_at, 16.0, 0.0, wide - 0.1),
            "near: within its width"
        );
        assert!(!aimed(eye, near_at, 16.0, 0.0, wide + 0.1), "near: past it");
        assert!(
            aimed(eye, far_at, 16.0, 0.0, FIRE_CONE - 0.1),
            "far: within the cone"
        );
        assert!(
            !aimed(eye, far_at, 16.0, FIRE_CONE + 0.1, 0.0),
            "far: above it"
        );
    }

    #[test]
    fn test_command_a_semi_automatics_trigger_is_pressed_again_an_automatics_held() {
        let semi = Weapon {
            automatic: false,
            reach: 750.0,
            clip: 18,
            reserve: 150,
            ..GUN
        };
        let s = Sense {
            weapon: Some(semi),
            ..aiming([1000.0, 0.0, 64.0])
        };
        let mut vinputs = VInputs::new();
        let presses: Vec<bool> = (0..3)
            .map(|i| vinputs.command(i as f64 * TICK, TICK, &s).has(IN_ATTACK))
            .collect();
        assert_eq!(
            presses,
            [true, false, true],
            "pressed, released, pressed again"
        );
        let s = Sense {
            weapon: Some(GUN),
            ..s
        };
        let mut vinputs = VInputs::new();
        assert!(
            vinputs.command(0.0, TICK, &s).has(IN_ATTACK)
                && vinputs.command(TICK, TICK, &s).has(IN_ATTACK),
            "held"
        );
    }

    #[test]
    fn test_command_an_empty_gun_is_reloaded_not_fired() {
        let mut empty = Weapon { clip: 0, ..GUN };
        let cmd = VInputs::new().command(
            0.0,
            TICK,
            &Sense {
                weapon: Some(empty),
                ..aiming(EAST)
            },
        );
        assert!(!cmd.has(IN_ATTACK), "no shot");
        assert!(cmd.has(IN_RELOAD), "reloads");
        empty.reserve = 0;
        let cmd = VInputs::new().command(
            0.0,
            TICK,
            &Sense {
                weapon: Some(empty),
                ..aiming(EAST)
            },
        );
        assert!(!cmd.has(IN_RELOAD), "nothing to reload with");
    }

    #[test]
    fn test_command_a_melee_weapon_strikes_only_within_its_reach() {
        let crowbar = Weapon {
            automatic: true,
            melee: true,
            reach: 64.0,
            clip: -1,
            reserve: 0,
        };
        let at = |x: f64| {
            VInputs::new().command(
                0.0,
                TICK,
                &Sense {
                    weapon: Some(crowbar),
                    ..aiming([x, 0.0, 64.0])
                },
            )
        };
        assert!(at(40.0).has(IN_ATTACK), "in reach");
        assert!(!at(200.0).has(IN_ATTACK), "out of reach");
    }

    #[test]
    fn test_command_stuck_it_crouch_jumps_once_then_waits_to_be_stuck_again() {
        let mut vinputs = VInputs::new();
        let stuck = Sense {
            speed: 0.0,
            ..sent(EAST)
        };
        let cmd = run(&mut vinputs, 0.0, STUCK_TIME - 0.1, stuck.clone());
        assert!(!cmd.has(IN_JUMP), "not stuck long enough");
        let cmd = run(&mut vinputs, STUCK_TIME - 0.1, 0.1 + TICK, stuck.clone());
        assert!(cmd.has(IN_JUMP), "jumps");
        let cmd = vinputs.command(
            STUCK_TIME + 2.0 * TICK,
            TICK,
            &Sense {
                on_ground: false,
                ..stuck.clone()
            },
        );
        assert!(!cmd.has(IN_JUMP), "the jump is let go");
        assert!(cmd.has(IN_DUCK), "ducks in the air: a crouch jump");
        let cmd = vinputs.command(STUCK_TIME + CROUCH_JUMP_TIME + 0.1, TICK, &stuck);
        assert!(!cmd.has(IN_DUCK), "stands again on landing");
        assert!(!cmd.has(IN_JUMP), "and waits to be stuck again");
        assert!(
            !run(&mut VInputs::new(), 0.0, STUCK_TIME + 0.1, sent(EAST)).has(IN_JUMP),
            "a soldier on the move never jumps"
        );
        assert!(
            !run(
                &mut VInputs::new(),
                0.0,
                STUCK_TIME + 0.1,
                Sense {
                    speed: 0.0,
                    ..sense()
                }
            )
            .has(IN_JUMP),
            "nor one standing by choice"
        );
    }

    #[test]
    fn test_command_ducks_where_the_mesh_says_crouch_and_jumps_once_where_it_says_jump() {
        let mut vinputs = VInputs::new();
        assert!(
            vinputs
                .command(
                    0.0,
                    TICK,
                    &Sense {
                        crouch_area: true,
                        ..sent(EAST)
                    }
                )
                .has(IN_DUCK),
            "crouch area"
        );
        let jump_area = Sense {
            jump_area: true,
            ..sent(EAST)
        };
        assert!(
            vinputs.command(TICK, TICK, &jump_area).has(IN_JUMP),
            "jump area"
        );
        assert!(
            !vinputs.command(2.0 * TICK, TICK, &jump_area).has(IN_JUMP),
            "once, not held"
        );
        assert!(
            !vinputs.command(3.0 * TICK, TICK, &sent(EAST)).has(IN_JUMP),
            "left it"
        );
        assert!(
            vinputs.command(4.0 * TICK, TICK, &jump_area).has(IN_JUMP),
            "a jump area again"
        );
    }

    #[test]
    fn test_command_sent_nowhere_closes_past_chase_backs_off_inside_avoid_holds_between() {
        let (chase, avoid) = (1000.0, 750.0);
        let engage_at = |x: f64| {
            VInputs::new().command(
                0.0,
                TICK,
                &Sense {
                    chase: Some(chase),
                    avoid: Some(avoid),
                    ..aiming([x, 0.0, 64.0])
                },
            )
        };
        assert!(
            near(
                engage_at(chase + 100.0).move_yaw().expect("moves"),
                0.0,
                1e-6
            ),
            "closes in"
        );
        assert!(
            near(
                engage_at(avoid - 100.0).move_yaw().expect("moves").abs(),
                180.0,
                1e-6
            ),
            "backs off"
        );
        assert_eq!(engage_at((chase + avoid) / 2.0).move_yaw(), None, "holds");
        let sent_north = VInputs::new().command(
            0.0,
            TICK,
            &Sense {
                target: Some(NORTH),
                chase: Some(chase),
                avoid: Some(avoid),
                ..aiming([5000.0, 0.0, 64.0])
            },
        );
        assert!(
            near(sent_north.move_yaw().expect("moves"), 90.0, 1e-6),
            "sent somewhere, it goes there whatever its enemy"
        );
        assert_eq!(
            VInputs::new()
                .command(0.0, TICK, &aiming([5000.0, 0.0, 64.0]))
                .move_yaw(),
            None,
            "no ranges: it stands"
        );
    }

    #[test]
    fn test_command_jumps_a_low_obstacle_ducks_a_high_one_and_uses_a_door() {
        let low = VInputs::new().command(
            0.0,
            TICK,
            &Sense {
                low_blocked: true,
                ..sent(EAST)
            },
        );
        assert!(low.has(IN_JUMP), "jumps the low obstacle");
        let head = VInputs::new().command(
            0.0,
            TICK,
            &Sense {
                head_blocked: true,
                ..sent(EAST)
            },
        );
        assert!(head.has(IN_DUCK), "ducks under the high one");
        assert!(!head.has(IN_JUMP), "and does not jump into it");
        let wall = VInputs::new().command(
            0.0,
            TICK,
            &Sense {
                low_blocked: true,
                head_blocked: true,
                ..sent(EAST)
            },
        );
        assert!(
            !(wall.has(IN_JUMP) || wall.has(IN_DUCK)),
            "a wall is neither: being stuck deals with it"
        );
        assert!(
            !VInputs::new()
                .command(
                    0.0,
                    TICK,
                    &Sense {
                        low_blocked: true,
                        ..sense()
                    }
                )
                .has(IN_JUMP),
            "standing still, nothing"
        );
        let mut vinputs = VInputs::new();
        let focused = Sense {
            door_ahead: true,
            look: Some([100.0, 0.0, 64.0]),
            look_priority: true,
            ..sent(EAST)
        };
        assert!(
            vinputs.command(0.0, TICK, &focused).has(IN_USE),
            "uses the door while looking at it"
        );
        assert!(
            !vinputs.command(TICK, TICK, &focused).has(IN_USE),
            "once, not held"
        );
        assert!(
            !vinputs
                .command(USE_INTERVAL - TICK, TICK, &focused)
                .has(IN_USE),
            "not again while it swings"
        );
        assert!(
            vinputs
                .command(USE_INTERVAL + TICK, TICK, &focused)
                .has(IN_USE),
            "again when it stayed shut"
        );
    }

    #[test]
    fn test_command_door_focus_takes_priority_over_an_enemy_until_it_can_use_it() {
        let mut vinputs = VInputs::new();
        let mut fields = Sense {
            door_ahead: true,
            look: Some([0.0, 1000.0, 64.0]),
            look_priority: true,
            target: Some(EAST),
            ..aiming(EAST)
        };
        let first = vinputs.command(0.0, TICK, &fields);
        assert!(!first.has(IN_USE), "does not use before turning");
        assert!(
            first.yaw > 0.0,
            "turns toward the door instead of the enemy"
        );
        fields.eye = Angles {
            pitch: 0.0,
            yaw: 90.0,
        };
        let command = vinputs.command(1.0, TICK, &fields);
        assert!(near(command.yaw, 90.0, 1e-6), "looks directly at the door");
        assert!(command.has(IN_USE), "uses once it is looking at the door");
    }

    #[test]
    fn test_command_a_hop_its_commands_ask_for_is_a_jump_toward_its_target() {
        let cmd = VInputs::new().command(
            0.0,
            TICK,
            &Sense {
                hop: true,
                ..sent(EAST)
            },
        );
        assert!(cmd.has(IN_JUMP), "jumps");
        assert!(
            near(cmd.move_yaw().expect("moves"), 0.0, 1e-6),
            "toward the target"
        );
    }

    /// Held up in the air between two slopes too steep to stand on, it cannot jump, having no
    /// ground; it backs away from where it is sent for BACKOFF_TIME, then goes on.
    fn wedged() -> Sense {
        Sense {
            on_ground: false,
            speed: 0.0,
            climb: 0.0,
            ..sent(EAST)
        }
    }

    #[test]
    fn test_command_held_still_in_the_air_it_backs_away_from_where_it_is_sent() {
        let mut vinputs = VInputs::new();
        let cmd = run(&mut vinputs, 0.0, STUCK_TIME / 2.0, wedged());
        assert!(
            near(cmd.move_yaw().expect("moves"), 0.0, 1e-6),
            "not yet: still toward it"
        );
        let cmd = run(&mut vinputs, STUCK_TIME / 2.0, STUCK_TIME, wedged());
        assert!(
            near(cmd.move_yaw().expect("moves").abs(), 180.0, 1e-6),
            "wedged: away"
        );
        assert!(!cmd.has(IN_JUMP), "no ground to jump from");
    }

    #[test]
    fn test_command_having_backed_away_it_goes_on_toward_where_it_is_sent() {
        let mut vinputs = VInputs::new();
        run(&mut vinputs, 0.0, STUCK_TIME * 1.5, wedged());
        let cmd = run(
            &mut vinputs,
            STUCK_TIME * 1.5,
            BACKOFF_TIME * 1.5,
            sent(EAST),
        );
        assert!(
            near(cmd.move_yaw().expect("moves"), 0.0, 1e-6),
            "toward it again"
        );
    }

    #[test]
    fn test_command_falling_straight_down_is_not_being_wedged() {
        let falling = Sense {
            climb: -400.0,
            ..wedged()
        };
        let cmd = run(&mut VInputs::new(), 0.0, STUCK_TIME * 2.0, falling);
        assert!(near(cmd.move_yaw().expect("moves"), 0.0, 1e-6), "toward it");
    }

    #[test]
    fn test_presses_a_move_along_its_eyes_is_forward_and_none_is_nothing() {
        let along = presses(
            &VInputCmd {
                yaw: 30.0,
                ..VInputCmd::default()
            }
            .with_move(Some(30.0)),
        );
        assert!(
            near(along.forward, 1.0, 1e-9) && near(along.right, 0.0, 1e-9),
            "{along:?}"
        );
        let still = presses(
            &VInputCmd {
                yaw: 30.0,
                ..VInputCmd::default()
            }
            .with_move(None),
        );
        assert_eq!(
            (still.forward, still.right),
            (0.0, 0.0),
            "standing: no scale"
        );
    }

    #[test]
    fn test_presses_a_move_to_its_left_is_negative_right_and_behind_is_backward() {
        let left = presses(
            &VInputCmd {
                yaw: 0.0,
                ..VInputCmd::default()
            }
            .with_move(Some(90.0)),
        );
        assert!(
            near(left.forward, 0.0, 1e-9) && near(left.right, -1.0, 1e-9),
            "Source's right is yaw - 90: {left:?}"
        );
        let right = presses(
            &VInputCmd {
                yaw: 0.0,
                ..VInputCmd::default()
            }
            .with_move(Some(-90.0)),
        );
        assert!(near(right.right, 1.0, 1e-9), "{right:?}");
        let behind = presses(
            &VInputCmd {
                yaw: 0.0,
                ..VInputCmd::default()
            }
            .with_move(Some(180.0)),
        );
        assert!(
            near(behind.forward, -1.0, 1e-9) && near(behind.right, 0.0, 1e-9),
            "{behind:?}"
        );
        let diagonal = presses(
            &VInputCmd {
                yaw: 0.0,
                ..VInputCmd::default()
            }
            .with_move(Some(45.0)),
        );
        let half = 0.5f64.sqrt();
        assert!(
            near(diagonal.forward, half, 1e-9) && near(diagonal.right, -half, 1e-9),
            "{diagonal:?}"
        );
    }

    #[test]
    fn test_presses_carry_the_commands_keys() {
        let keys = presses(&VInputCmd {
            buttons: IN_DUCK | IN_JUMP | IN_USE | IN_ATTACK,
            ..VInputCmd::default()
        });
        assert_eq!(
            (
                keys.crouch,
                keys.jump,
                keys.use_ahead,
                keys.fire,
                keys.reload
            ),
            (true, true, true, true, false)
        );
    }

    #[test]
    fn test_lifted_raises_the_centre_by_the_lift() {
        assert_eq!(lifted([10.0, 20.0, 30.0], 28.0), [10.0, 20.0, 58.0]);
        assert_eq!(lifted(EAST, 0.0), EAST);
    }

    #[test]
    fn test_command_aims_at_the_lifted_point() {
        let mut lifted_sense = aiming(EAST);
        lifted_sense.aim_lift = 28.0;
        lifted_sense.aim = Some(lifted(EAST, lifted_sense.aim_lift));
        let level = VInputs::new().command(0.0, TICK, &aiming(EAST));
        let raised = VInputs::new().command(0.0, TICK, &lifted_sense);
        assert!(
            raised.pitch < level.pitch,
            "aimed higher: {} vs {}",
            raised.pitch,
            level.pitch
        );
    }
}
