//! HL2's physics flyer, `CAI_BasePhysicsFlyingBot` (source-sdk-2013's
//! `ai_basenpc_physicsflyer.h` and `.cpp`), as plain functions over points, with the scanner's own
//! use of it (`CNPC_BaseScanner`'s `MoveToTarget` and `MoveExecute_Alive`, `npc_basescanner.cpp`).
//! Such a flyer is a physics object its motion controller pushes, each physics step, toward a
//! velocity it wants (`thrust`: `IMotionEvent::Simulate` and `ClampMotorForces`); each think it
//! works that velocity out: `steer` toward where it goes (`MoveToTarget`, `MoveInDirection`),
//! `avoid` what is near (`VelocityToAvoidObstacles`), `noise` so it is never bolted in place
//! (`AddNoiseToVelocity`), and `limit` (`LimitSpeed`); then, not HL2's, `brake`, so that its
//! motor can stop it short of where it goes. The traces `avoid` reads and the draws `bob_rates`
//! takes are the caller's.

use crate::nb_player::component::Vector;

/// `MoveToTarget`'s acceleration toward a target in front of it (its velocity's dot with the way
/// to it above `AHEAD_DOT`), and away from it.
pub const ACCEL_AHEAD: f32 = 250.0;
/// See `ACCEL_AHEAD`.
pub const ACCEL_BEHIND: f32 = 128.0;
/// `MoveToTarget`'s acceleration upward and downward.
pub const ACCEL_Z: f32 = 400.0;
/// How much of its velocity is left after a second (`ExponentialDecay`'s `decayTo` over a
/// `decayTime` of 1).
pub const DECAY: f32 = 0.15;
/// See `ACCEL_AHEAD`.
pub const AHEAD_DOT: f32 = 0.25;
/// `MoveExecute_Alive`'s noise.
pub const NOISE_SCALE: f32 = 3.0;
/// The roll its banking is scaled to.
pub const BANK_ROLL: f32 = 120.0;
/// `ClampMotorForces`: each axis of its push held to this.
pub const FORCE_LIMIT: f32 = 3000.0;
/// `ClampMotorForces`: added upward against the physics environment's gravity.
pub const WEIGHTLESS: f32 = 800.0;
/// `VelocityToAvoidObstacles`: a wall ahead bounces it off at this share of its speed.
pub const BOUNCE: f32 = 0.5;
/// `VelocityToAvoidObstacles`: the ground nearer than its least height lifts it by this over the
/// share of that height left, that share no less than `LIFT_FLOOR`.
pub const LIFT: f32 = 50.0;
/// See `LIFT`.
pub const LIFT_FLOOR: f32 = 0.1;
/// How often it works out the velocity it wants: `CAI_BaseNPC::NPCThink`'s next think at normal
/// efficiency, where `MoveExecute_Alive` runs. Noise and avoiding add to the velocity each time,
/// so a flyer working it out more often bobs harder; its push (`thrust`) runs every physics step
/// between.
pub const THINK_INTERVAL: f64 = 0.1;

fn add(a: Vector, b: Vector) -> Vector {
    Vector([a.0[0] + b.0[0], a.0[1] + b.0[1], a.0[2] + b.0[2]])
}

fn sub(a: Vector, b: Vector) -> Vector {
    Vector([a.0[0] - b.0[0], a.0[1] - b.0[1], a.0[2] - b.0[2]])
}

fn scale(a: Vector, by: f32) -> Vector {
    Vector([a.0[0] * by, a.0[1] * by, a.0[2] * by])
}

fn dot(a: Vector, b: Vector) -> f32 {
    a.0[0] * b.0[0] + a.0[1] * b.0[1] + a.0[2] * b.0[2]
}

/// A vector's length.
pub fn length(a: Vector) -> f32 {
    dot(a, a).sqrt()
}

/// `VectorNormalize`'s: the unit vector and the length; the zero vector stays zero.
fn normalize(a: Vector) -> (Vector, f32) {
    let length = length(a);
    if length == 0.0 {
        return (Vector([0.0; 3]), 0.0);
    }
    (scale(a, 1.0 / length), length)
}

/// mathlib's: what is left of a value after `dt`, decaying to `decay_to` over `decay_time`.
pub fn exponential_decay(decay_to: f32, decay_time: f32, dt: f32) -> f32 {
    (decay_to.ln() / decay_time * dt).exp()
}

/// mathlib's `AngleDiff` (`UTIL_AngleDiff`): `dest` less `src` in degrees, the short way round; a
/// half turn is taken back the way it came.
pub fn angle_diff(dest: f32, src: f32) -> f32 {
    let delta = (dest - src) % 360.0;
    if dest > src {
        if delta >= 180.0 {
            return delta - 360.0;
        }
    } else if delta <= -180.0 {
        return delta + 360.0;
    }
    delta
}

/// mathlib's `SimpleSpline`: an ease in and out over 0 to 1.
fn simple_spline(value: f32) -> f32 {
    let squared = value * value;
    3.0 * squared - 2.0 * squared * value
}

/// `CAI_BasePhysicsFlyingBot::MoveInDirection`.
fn move_in_direction(
    velocity: Vector,
    dir: Vector,
    interval: f32,
    accel_xy: f32,
    accel_z: f32,
) -> Vector {
    let decay = exponential_decay(DECAY, 1.0, interval);
    let (xy, z) = (accel_xy * interval, accel_z * interval);
    Vector([
        decay * velocity.0[0] + xy * dir.0[0],
        decay * velocity.0[1] + xy * dir.0[1],
        decay * velocity.0[2] + z * dir.0[2],
    ])
}

/// `CNPC_BaseScanner::MoveToTarget`'s flight model: the velocity it wants after `interval`,
/// flying from `from` toward `target` at `velocity`, harder when the target is ahead, never harder
/// than would carry it past the target this think; and the way to the target, which its banking
/// leans toward (`banking`).
pub fn steer(velocity: Vector, from: Vector, target: Vector, interval: f32) -> (Vector, Vector) {
    let (current, _) = normalize(velocity);
    let (dir, distance) = normalize(sub(target, from));
    let accel = if dot(dir, current) > AHEAD_DOT {
        ACCEL_AHEAD
    } else {
        ACCEL_BEHIND
    };
    let reach = distance / interval;
    let wanted = move_in_direction(
        velocity,
        dir,
        interval,
        accel.min(reach),
        ACCEL_Z.min(reach),
    );
    (wanted, dir)
}

/// `MoveToTarget`'s banking: pitched by the way's x and rolled by how far it turns right (`right`,
/// its own right vector), both by how fast it goes of its most (`SimpleSplineRemapVal`, clamped).
pub fn banking(dir: Vector, right: Vector, speed: f32, max_speed: f32) -> Vector {
    let share = simple_spline(speed / max_speed).clamp(0.0, 1.0);
    let turn = dot(right, dir);
    Vector([dir.0[0] * share, 0.0, BANK_ROLL * turn * share])
}

/// `AddNoiseToVelocity`: time-coherent noise on each axis its bob (`rates`) has.
pub fn noise(velocity: Vector, rates: Vector, time: f32, scale: f32) -> Vector {
    let [rx, ry, rz] = rates.0;
    let mut v = velocity.0;
    if rx != 0.0 {
        v[0] += scale * (rx * time + rx).sin();
    }
    if ry != 0.0 {
        v[1] += scale * (ry * time + ry).cos();
    }
    if rz != 0.0 {
        v[2] -= scale * (rz * time + rz).cos();
    }
    Vector(v)
}

/// `CNPC_BaseScanner::Spawn`'s bob: x and y within 2, z between 2 and 4, turned down on a coin
/// flip; `draw` is the caller's, from 0 to 1.
pub fn bob_rates(mut draw: impl FnMut() -> f32) -> Vector {
    let (x, y, mut z) = (-2.0 + 4.0 * draw(), -2.0 + 4.0 * draw(), 2.0 + 2.0 * draw());
    if draw() < 0.5 {
        z = -z;
    }
    Vector([x, y, z])
}

/// `VelocityToAvoidObstacles`: what to add to its velocity. `wall`: the normal of what a trace
/// along its velocity this think hit; `ground`: the fraction of its least height a trace down met
/// the ground at (1 and over for none).
pub fn avoid(velocity: Vector, wall: Option<Vector>, ground: Option<f32>) -> Vector {
    if let Some(normal) = wall {
        return scale(normal, BOUNCE * length(velocity));
    }
    match ground {
        Some(fraction) if fraction < 1.0 => Vector([0.0, 0.0, LIFT / fraction.max(LIFT_FLOOR)]),
        _ => Vector([0.0; 3]),
    }
}

/// `LimitSpeed`: held to `speed`, then its fall to `fall` (none when `fall` is not above 0).
pub fn limit(velocity: Vector, speed: f32, fall: f32) -> Vector {
    let (dir, length) = normalize(velocity);
    let mut v = if length > speed {
        scale(dir, speed)
    } else {
        velocity
    };
    if fall > 0.0 && v.0[2] < -fall {
        v.0[2] = -fall;
    }
    v
}

/// The velocity held, axis by axis, to what its motor can stop within the way left from `from`
/// to `target` once it has flown it `interval`, until its next think: `v` where
/// `v^2 = 2 a (d - v interval)`, `a` what its push (`thrust`, held to `force`) can take off that
/// axis's speed. Across, its motor whole; up, its motor less what `WEIGHTLESS` leaves over
/// `gravity`, and down, more. Not HL2's: under `CNPC_BaseScanner`'s 500 against sv_gravity's 600
/// it slows a climb at 300 a second, and its velocity, wanted at its speed until its target,
/// carried a climb some hundred units past it. An axis moving away, or that its motor cannot slow
/// at all, is left.
pub fn brake(
    want: Vector,
    from: Vector,
    target: Vector,
    interval: f32,
    force: f32,
    gravity: f32,
) -> Vector {
    let lift = WEIGHTLESS - gravity;
    let mut v = want.0;
    for (axis, speed) in v.iter_mut().enumerate() {
        let left = target.0[axis] - from.0[axis];
        if *speed * left <= 0.0 {
            continue;
        }
        let stopping = match axis {
            2 if *speed > 0.0 => force - lift,
            2 => force + lift,
            _ => force,
        };
        if stopping <= 0.0 {
            continue;
        }
        let lag = stopping * interval;
        let most = (lag * lag + 2.0 * stopping * left.abs()).sqrt() - lag;
        *speed = speed.clamp(-most, most);
    }
    Vector(v)
}

/// What `MoveExecute_Alive` passes `LimitSpeed`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    /// Its speed (`m_flSpeed`, its `GetMaxSpeed` at spawn).
    pub speed: f32,
    /// Its fall.
    pub fall: f32,
}

/// What `MoveExecute_Alive` passes `LimitSpeed`: its "max speed", doubled with an enemy, goes in
/// as the fall limit (`LimitSpeed`'s first argument is `zLimit`), so its speed stays its own.
/// HL2's as written, followed here.
pub fn limits(max_speed: f32, has_enemy: bool) -> Limits {
    Limits {
        speed: max_speed,
        fall: if has_enemy {
            max_speed * 2.0
        } else {
            max_speed
        },
    }
}

/// What its motion controller pushes from: its physics object now, and what it wants.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// The velocity it wants.
    pub want: Vector,
    /// Its object's velocity.
    pub velocity: Vector,
    /// Its object's angles: pitch, yaw, roll.
    pub angles: [f32; 3],
    /// Its object's angular velocity, degrees a second: x roll, y pitch, z yaw.
    pub angular_velocity: Vector,
    /// `banking`'s.
    pub banking: Vector,
    /// The yaw it faces.
    pub head_yaw: f32,
    /// What each axis of its push is held to (`FORCE_LIMIT` for the base flyer).
    pub force: f32,
    /// What its yaw's push is held to, degrees a second (`TurnRates::of`; infinite: unheld).
    pub turn: f32,
}

/// How fast its head may turn (`GetHeadTurnRate`), by whom it faces: an enemy, someone to look
/// at (the scanner's inspect target), or neither.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TurnRates {
    pub calm: f32,
    pub inspecting: f32,
    pub alarmed: f32,
}

impl TurnRates {
    /// The base flyer's: its yaw unheld (`CAI_BasePhysicsFlyingBot::ClampMotorForces`).
    pub const UNHELD: TurnRates = TurnRates {
        calm: f32::INFINITY,
        inspecting: f32::INFINITY,
        alarmed: f32::INFINITY,
    };

    /// Its rate with an enemy (`alarmed`), else with someone to look at (`looking`), else calm.
    pub fn of(&self, alarmed: bool, looking: bool) -> f32 {
        if alarmed {
            self.alarmed
        } else if looking {
            self.inspecting
        } else {
            self.calm
        }
    }
}

/// `IMotionEvent::Simulate` and `ClampMotorForces`: the push its controller gives its physics
/// object over `dt`, linear and angular, as global accelerations; each linear axis held to its
/// `force` and its yaw to its `turn` (CNPC_BaseScanner's: 500, `GetHeadTurnRate`).
pub fn thrust(pose: &Pose, dt: f32) -> (Vector, Vector) {
    let by = (0.1 / dt) * 10.0;
    let linear = scale(sub(pose.want, pose.velocity), by);
    let [pitch, yaw, roll] = pose.angles;
    let spin = pose.angular_velocity.0;
    let bank = pose.banking.0;
    let angular = Vector([
        (angle_diff(bank[2], roll) - spin[0]) / dt,
        (angle_diff(bank[0], pitch) - spin[1]) / dt,
        (angle_diff(pose.head_yaw, yaw + spin[2] * 0.1) / dt).clamp(-pose.turn, pose.turn),
    ]);
    let held = |v: f32| v.clamp(-pose.force, pose.force);
    let linear = add(
        Vector([held(linear.0[0]), held(linear.0[1]), held(linear.0[2])]),
        Vector([0.0, 0.0, WEIGHTLESS]),
    );
    (linear, angular)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f32, y: f32, z: f32) -> Vector {
        Vector([x, y, z])
    }

    fn near(actual: Vector, expected: Vector, what: &str) {
        for axis in 0..3 {
            assert!(
                (actual.0[axis] - expected.0[axis]).abs() < 1e-3,
                "{what}: {actual:?} not {expected:?}"
            );
        }
    }

    #[test]
    fn test_brake_holds_a_climb_to_what_its_motor_stops_within_the_way_left() {
        // up: 500 less what weightlessness leaves over gravity (800 - 600): 300 to slow a climb
        let held = brake(
            v(0.0, 0.0, 250.0),
            v(0.0, 0.0, 0.0),
            v(0.0, 0.0, 24.0),
            0.0,
            500.0,
            600.0,
        );
        near(held, v(0.0, 0.0, (2.0f32 * 300.0 * 24.0).sqrt()), "a climb");
        // down: 500 and the 200 over gravity, 700 to slow a fall
        let held = brake(
            v(0.0, 0.0, -250.0),
            v(0.0, 0.0, 24.0),
            v(0.0, 0.0, 0.0),
            0.0,
            500.0,
            600.0,
        );
        near(held, v(0.0, 0.0, -(2.0f32 * 700.0 * 24.0).sqrt()), "a fall");
        // across: its motor whole
        let held = brake(
            v(-250.0, 0.0, 0.0),
            v(0.0, 0.0, 0.0),
            v(-10.0, 0.0, 0.0),
            0.0,
            500.0,
            600.0,
        );
        near(held, v(-(2.0f32 * 500.0 * 10.0).sqrt(), 0.0, 0.0), "across");
    }

    #[test]
    fn test_brake_stops_within_the_way_left_after_its_think() {
        // 300 to slow a climb, 24 left, a tenth of a second at it before its next think
        let held = brake(
            v(0.0, 0.0, 250.0),
            v(0.0, 0.0, 0.0),
            v(0.0, 0.0, 24.0),
            0.1,
            500.0,
            600.0,
        );
        let speed = held.0[2];
        assert!(
            (speed * speed - 2.0 * 300.0 * (24.0 - speed * 0.1)).abs() < 1e-2,
            "{speed}: stopped in what is left after flying a think at it"
        );
    }

    #[test]
    fn test_brake_leaves_what_it_can_stop_and_what_moves_away() {
        let slow = v(30.0, -20.0, 40.0);
        near(
            brake(
                slow,
                v(0.0, 0.0, 0.0),
                v(500.0, -500.0, 500.0),
                0.0,
                500.0,
                600.0,
            ),
            slow,
            "far enough to stop",
        );
        let away = v(-250.0, 0.0, -250.0);
        near(
            brake(away, v(0.0, 0.0, 0.0), v(1.0, 0.0, 1.0), 0.0, 500.0, 600.0),
            away,
            "moving away from its point",
        );
    }

    #[test]
    fn test_brake_a_motor_that_cannot_slow_a_climb_leaves_it() {
        // 100 less the 200 weightlessness leaves over gravity: nothing to slow a climb with
        let climb = v(0.0, 0.0, 250.0);
        near(
            brake(climb, v(0.0, 0.0, 0.0), v(0.0, 0.0, 1.0), 0.0, 100.0, 600.0),
            climb,
            "unheld",
        );
    }

    #[test]
    fn test_exponential_decay_is_mathlibs() {
        assert!((exponential_decay(0.15, 1.0, 1.0) - 0.15).abs() < 1e-6);
        assert!((exponential_decay(0.15, 1.0, 0.5) - 0.15f32.sqrt()).abs() < 1e-6);
        assert!((exponential_decay(0.15, 1.0, 0.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn test_steer_decays_and_accelerates_harder_ahead() {
        let (from_rest, _) = steer(v(0.0, 0.0, 0.0), v(0.0, 0.0, 0.0), v(1000.0, 0.0, 0.0), 0.1);
        near(
            from_rest,
            v(128.0 * 0.1, 0.0, 0.0),
            "from rest: the slower acceleration",
        );
        let decay = exponential_decay(0.15, 1.0, 0.1);
        let (ahead, dir) = steer(
            v(100.0, 0.0, 0.0),
            v(0.0, 0.0, 0.0),
            v(1000.0, 0.0, 0.0),
            0.1,
        );
        near(ahead, v(decay * 100.0 + 250.0 * 0.1, 0.0, 0.0), "ahead");
        near(dir, v(1.0, 0.0, 0.0), "its way");
        let (up, _) = steer(
            v(0.0, 0.0, 10.0),
            v(0.0, 0.0, 0.0),
            v(0.0, 0.0, 1000.0),
            0.1,
        );
        near(up, v(0.0, 0.0, decay * 10.0 + 400.0 * 0.1), "up: myZAccel");
    }

    #[test]
    fn test_steer_no_harder_than_would_carry_it_past() {
        let decay = exponential_decay(0.15, 1.0, 0.1);
        let (capped, _) = steer(v(0.0, 0.0, 1.0), v(0.0, 0.0, 0.0), v(0.0, 0.0, 2.0), 0.1);
        near(
            capped,
            v(0.0, 0.0, decay + 20.0 * 0.1),
            "2 off over 0.1 s: at most 20",
        );
    }

    #[test]
    fn test_steer_at_its_target_only_decays() {
        let decay = exponential_decay(0.15, 1.0, 0.1);
        let there = v(5.0, 5.0, 5.0);
        near(
            steer(v(10.0, 0.0, 0.0), there, there, 0.1).0,
            v(decay * 10.0, 0.0, 0.0),
            "there",
        );
    }

    #[test]
    fn test_noise_each_axis_its_own_none_without_rate() {
        let (rates, t) = (v(2.0, -1.0, 3.0), 1.5f32);
        let expected = v(
            3.0 * (2.0 * t + 2.0).sin(),
            3.0 * (-t - 1.0).cos(),
            -3.0 * (3.0 * t + 3.0).cos(),
        );
        near(noise(v(0.0, 0.0, 0.0), rates, t, 3.0), expected, "noise");
        near(
            noise(v(1.0, 1.0, 1.0), v(0.0, 0.0, 0.0), t, 3.0),
            v(1.0, 1.0, 1.0),
            "none",
        );
    }

    #[test]
    fn test_bob_rates_by_the_callers_draws() {
        let mut draws = [0.0, 1.0, 0.5, 0.9].into_iter();
        near(
            bob_rates(|| draws.next().unwrap_or(0.0)),
            v(-2.0, 2.0, 3.0),
            "first",
        );
        let mut draws = [0.5, 0.5, 0.0, 0.1].into_iter();
        near(
            bob_rates(|| draws.next().unwrap_or(0.0)),
            v(0.0, 0.0, -2.0),
            "z turned down",
        );
    }

    #[test]
    fn test_avoid_bounces_off_walls_and_lifts_off_the_ground() {
        let wall = Some(v(-1.0, 0.0, 0.0));
        near(
            avoid(v(100.0, 0.0, 0.0), wall, None),
            v(-50.0, 0.0, 0.0),
            "off the wall",
        );
        near(
            avoid(v(0.0, 0.0, 0.0), None, Some(0.5)),
            v(0.0, 0.0, 100.0),
            "half way",
        );
        near(
            avoid(v(0.0, 0.0, 0.0), None, Some(0.0)),
            v(0.0, 0.0, 500.0),
            "LIFT_FLOOR",
        );
        near(
            avoid(v(0.0, 0.0, 0.0), None, None),
            v(0.0, 0.0, 0.0),
            "nothing near",
        );
        near(
            avoid(v(0.0, 0.0, 0.0), None, Some(1.0)),
            v(0.0, 0.0, 0.0),
            "met at its end: none",
        );
        near(
            avoid(v(100.0, 0.0, 0.0), wall, Some(0.5)),
            v(-50.0, 0.0, 0.0),
            "a wall first",
        );
    }

    #[test]
    fn test_limit_holds_speed_and_fall() {
        near(
            limit(v(300.0, 400.0, 0.0), 250.0, -1.0),
            v(150.0, 200.0, 0.0),
            "held to 250",
        );
        near(
            limit(v(0.0, 0.0, -200.0), 250.0, 100.0),
            v(0.0, 0.0, -100.0),
            "its fall held",
        );
        near(
            limit(v(0.0, 0.0, -200.0), 250.0, -1.0),
            v(0.0, 0.0, -200.0),
            "no fall limit",
        );
    }

    #[test]
    fn test_limits_as_move_execute_alive_calls_it() {
        assert_eq!(
            limits(250.0, true),
            Limits {
                speed: 250.0,
                fall: 500.0
            }
        );
        assert_eq!(
            limits(250.0, false),
            Limits {
                speed: 250.0,
                fall: 250.0
            }
        );
    }

    #[test]
    fn test_banking_rolls_toward_its_turn_by_its_speed() {
        let right = v(0.0, 1.0, 0.0);
        near(
            banking(right, right, 250.0, 250.0),
            v(0.0, 0.0, 120.0),
            "full speed, wholly right",
        );
        near(
            banking(right, right, 0.0, 250.0),
            v(0.0, 0.0, 0.0),
            "at rest",
        );
        let half = 3.0 * 0.25 - 2.0 * 0.125;
        near(
            banking(v(1.0, 0.0, 0.0), right, 125.0, 250.0),
            v(half, 0.0, 0.0),
            "SimpleSpline",
        );
    }

    #[test]
    fn test_thrust_clamped_weightless_and_turned() {
        let (linear, angular) = thrust(
            &Pose {
                want: v(100.0, -10000.0, 0.0),
                velocity: v(0.0, 0.0, 0.0),
                angles: [0.0, 0.0, 0.0],
                angular_velocity: v(0.0, 0.0, 0.0),
                banking: v(0.0, 0.0, 0.0),
                head_yaw: 90.0,
                force: FORCE_LIMIT,
                turn: f32::INFINITY,
            },
            0.1,
        );
        near(
            linear,
            v(1000.0, -3000.0, 800.0),
            "clamped to 3000, and 800 up",
        );
        near(angular, v(0.0, 0.0, 900.0), "turned toward its head's yaw");
        let (_, rolled) = thrust(
            &Pose {
                want: v(0.0, 0.0, 0.0),
                velocity: v(0.0, 0.0, 0.0),
                angles: [0.0, 0.0, 350.0],
                angular_velocity: v(0.0, 0.0, 0.0),
                banking: v(0.0, 0.0, 20.0),
                head_yaw: 0.0,
                force: FORCE_LIMIT,
                turn: f32::INFINITY,
            },
            0.1,
        );
        near(rolled, v(300.0, 0.0, 0.0), "the short way round");
    }

    /// CNPC_BaseScanner::ClampMotorForces: its push held to 500 an axis, its yaw's to its head's
    /// turn rate (GetHeadTurnRate), which the base flyer leaves unheld.
    #[test]
    fn test_thrust_held_to_its_motors_force_and_turn_rate() {
        let pose = Pose {
            want: v(100.0, -10000.0, 0.0),
            velocity: v(0.0, 0.0, 0.0),
            angles: [0.0, 0.0, 0.0],
            angular_velocity: v(0.0, 0.0, 0.0),
            banking: v(0.0, 0.0, 0.0),
            head_yaw: 180.0,
            force: 500.0,
            turn: 350.0,
        };
        let (linear, angular) = thrust(&pose, 0.1);
        near(linear, v(500.0, -500.0, 800.0), "held to 500, and 800 up");
        near(
            angular,
            v(0.0, 0.0, -350.0),
            "its yaw held to its turn rate",
        );
        let (_, unheld) = thrust(
            &Pose {
                turn: f32::INFINITY,
                ..pose
            },
            0.1,
        );
        near(unheld, v(0.0, 0.0, -1800.0), "no turn rate: unheld");
    }

    #[test]
    fn test_turn_rate_is_the_scanners_by_whom_it_faces() {
        let rates = TurnRates {
            calm: 350.0,
            inspecting: 500.0,
            alarmed: 800.0,
        };
        assert_eq!(rates.of(false, false), 350.0);
        assert_eq!(rates.of(false, true), 500.0, "someone to look at");
        assert_eq!(rates.of(true, true), 800.0, "an enemy, over all");
        assert_eq!(TurnRates::UNHELD.of(true, true), f32::INFINITY);
    }

    #[test]
    fn test_angle_diff_is_util_angle_diff() {
        assert_eq!(angle_diff(10.0, 350.0), 20.0);
        assert_eq!(angle_diff(350.0, 10.0), -20.0);
        assert_eq!(
            angle_diff(180.0, 0.0),
            -180.0,
            "a half turn up is taken down"
        );
        assert_eq!(angle_diff(-180.0, 0.0), 180.0, "and down, up");
    }

    #[test]
    fn test_its_values_are_hl2s() {
        assert_eq!((ACCEL_AHEAD, ACCEL_BEHIND, ACCEL_Z), (250.0, 128.0, 400.0));
        assert_eq!(
            (DECAY, AHEAD_DOT, NOISE_SCALE, BANK_ROLL),
            (0.15, 0.25, 3.0, 120.0)
        );
        assert_eq!((FORCE_LIMIT, WEIGHTLESS), (3000.0, 800.0));
        assert_eq!(
            (BOUNCE, LIFT, LIFT_FLOOR, THINK_INTERVAL),
            (0.5, 50.0, 0.1, 0.1)
        );
    }
}
