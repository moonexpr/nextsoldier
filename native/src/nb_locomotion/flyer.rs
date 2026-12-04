//! A physics flyer's movement, whole: what `CLuaNextBotFlight` flies a body by. Each
//! `THINK_INTERVAL` it works out the velocity it wants (`CNPC_BaseScanner::MoveExecute_Alive`:
//! `flight::steer` toward its heading, `flight::avoid` what its traces meet, `flight::noise`,
//! `flight::limit`), and every tick the push its motion controller gives its physics object toward
//! it (`flight::thrust`). Its heading, in order: where the engine asked it to fly (a
//! `PathFollower`'s or a Lua `loco:Approach`'s steering, which routes it itself), straight there;
//! else its order's goal (`fly_to`) or the point it holds (`hover`), along its course over the
//! map's air nodes (`node_routes`). Each is `hover` over the floor beneath it. What it reads of the
//! world comes through `Surroundings`; its body's state, the time and its bob are passed in.

use crate::nb_locomotion::flight::{self, Pose, NOISE_SCALE, THINK_INTERVAL};
use crate::nb_locomotion::nextbot_flight::Steering;
use crate::nb_locomotion::node_routes::{Course, Routes};
use crate::nb_player::component::Vector;
use std::rc::Rc;

/// How far below a point it looks for the floor it hovers over.
pub const FLOOR_DEPTH: f32 = 4096.0;

/// What a flyer's traces read of the world, for its hull.
pub trait Surroundings {
    /// The normal of what its hull meets moving from `from` to `to`, or none.
    fn ahead(&self, from: Vector, to: Vector) -> Option<Vector>;
    /// The fraction of the line from `from` to `to` at which it meets the ground, or none.
    fn ground(&self, from: Vector, to: Vector) -> Option<f32>;
    /// The height of the floor under `from`, down to `to`.
    fn floor(&self, from: Vector, to: Vector) -> f32;
    /// Whether its hull moves straight from `a` to `b`, nothing in the way.
    fn clear(&self, a: Vector, b: Vector) -> bool;
}

/// A flyer's own measures.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Config {
    /// Its top speed (`SCANNER_MAX_SPEED`).
    pub speed: f32,
    /// How high over the floor beneath its goal it flies, and the least height it keeps
    /// (`MinGroundDist`).
    pub hover: f32,
}

/// Its physics object as it is now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    pub pos: Vector,
    /// Pitch, yaw, roll.
    pub angles: [f32; 3],
    pub velocity: Vector,
    /// Degrees a second about its own axes: x roll, y pitch, z yaw.
    pub angular_velocity: Vector,
}

/// What it was ordered to do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order {
    /// Fly to the point (`hover` over the floor beneath it).
    FlyTo(Vector),
    /// Hold over the point.
    Hold(Vector),
}

/// What the class tells it each tick beside its body: what it faces when the engine says nothing
/// (its enemy, whom it inspects), and whether it has an enemy (its fall held less).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Intent {
    pub look: Option<Vector>,
    pub alarmed: bool,
}

/// A physics flyer's movement.
#[derive(Clone, Debug)]
pub struct Flyer {
    config: Config,
    rates: Vector,
    order: Order,
    routes: Option<Rc<Routes>>,
    course: Course,
    desired: Vector,
    banking: Vector,
    head_yaw: f32,
    last_think: f64,
    next_think: f64,
}

fn add(a: Vector, b: Vector) -> Vector {
    Vector([a.0[0] + b.0[0], a.0[1] + b.0[1], a.0[2] + b.0[2]])
}

fn scale(a: Vector, by: f32) -> Vector {
    Vector([a.0[0] * by, a.0[1] * by, a.0[2] * by])
}

/// `AngleVectors`' right vector of pitch, yaw, roll in degrees.
pub fn right_of(angles: [f32; 3]) -> Vector {
    let [p, y, r] = angles.map(f32::to_radians);
    let (sp, cp, sy, cy, sr, cr) = (p.sin(), p.cos(), y.sin(), y.cos(), r.sin(), r.cos());
    Vector([-sr * sp * cy + cr * sy, -sr * sp * sy - cr * cy, -sr * cp])
}

/// The yaw, in degrees, of the way from `from` to `to`.
fn yaw_toward(from: Vector, to: Vector) -> f32 {
    (to.0[1] - from.0[1])
        .atan2(to.0[0] - from.0[0])
        .to_degrees()
}

impl Flyer {
    /// A flyer holding at `at`, facing `yaw`, its bob `rates` (`flight::bob_rates`), its first
    /// think at `now`.
    pub fn new(config: Config, rates: Vector, at: Vector, yaw: f32, now: f64) -> Flyer {
        Flyer {
            config,
            rates,
            order: Order::Hold(at),
            routes: None,
            course: Course::default(),
            desired: Vector([0.0; 3]),
            banking: Vector([0.0; 3]),
            head_yaw: yaw,
            last_think: now,
            next_think: now,
        }
    }

    /// Its orders: fly to `p`.
    pub fn fly_to(&mut self, p: Vector) {
        self.order = Order::FlyTo(p);
    }

    /// Hold where it was ordered to hold, else at `at`.
    pub fn hover(&mut self, at: Vector) {
        if let Order::FlyTo(_) = self.order {
            self.order = Order::Hold(at);
        }
    }

    /// The routes its course takes (none: straight at its goal).
    pub fn set_routes(&mut self, routes: Option<Rc<Routes>>) {
        self.routes = routes;
        self.course.replan();
    }

    /// Its course planned again at its next think.
    pub fn replan(&mut self) {
        self.course.replan();
    }

    pub fn order(&self) -> Order {
        self.order
    }

    pub fn desired(&self) -> Vector {
        self.desired
    }

    pub fn banking(&self) -> Vector {
        self.banking
    }

    pub fn head_yaw(&self) -> f32 {
        self.head_yaw
    }

    /// Where it flies over `goal`: `hover` over the floor beneath it.
    pub fn flight_point(&self, world: &dyn Surroundings, pos: Vector, goal: Vector) -> Vector {
        let [x, y, z] = goal.0;
        let from = Vector([x, y, z.max(pos.0[2]) + self.config.hover]);
        let floor = world.floor(from, Vector([x, y, from.0[2] - FLOOR_DEPTH]));
        Vector([x, y, floor + self.config.hover])
    }

    /// Where it steers this think.
    pub fn heading(
        &mut self,
        world: &dyn Surroundings,
        pos: Vector,
        steering: Steering,
        now: f64,
    ) -> Vector {
        if let Some(toward) = steering.toward {
            return self.flight_point(world, pos, toward);
        }
        let goal = match self.order {
            Order::FlyTo(p) | Order::Hold(p) => p,
        };
        let point = self.flight_point(world, pos, goal);
        let mut reach = |a, b| world.clear(a, b);
        self.course
            .toward(self.routes.as_deref(), pos, point, now, &mut reach)
    }

    /// The tick at `now`, `dt` since the last: a think when one is due, then the push its
    /// controller gives its physics object over `dt`, linear and angular (its own axes), as
    /// velocities to add; none when no time has passed. Whether it thought, for the caller to
    /// wake its object.
    pub fn update(
        &mut self,
        world: &dyn Surroundings,
        motion: &Motion,
        steering: Steering,
        intent: Intent,
        now: f64,
        dt: f32,
    ) -> (Option<(Vector, Vector)>, bool) {
        let thought = now >= self.next_think;
        if thought {
            self.next_think = now + THINK_INTERVAL;
            self.think(world, motion, steering, intent, now);
        }
        let push = (dt > 0.0).then(|| {
            let (linear, angular) = flight::thrust(
                &Pose {
                    want: self.desired,
                    velocity: motion.velocity,
                    angles: motion.angles,
                    angular_velocity: motion.angular_velocity,
                    banking: self.banking,
                    head_yaw: self.head_yaw,
                },
                dt,
            );
            (scale(linear, dt), scale(angular, dt))
        });
        (push, thought)
    }

    /// The velocity it wants (`MoveToTarget`, then `MoveExecute_Alive`'s avoiding, bob and
    /// limits), and the yaw its head faces.
    fn think(
        &mut self,
        world: &dyn Surroundings,
        motion: &Motion,
        steering: Steering,
        intent: Intent,
        now: f64,
    ) {
        let interval = (now - self.last_think) as f32;
        self.last_think = now;
        if interval <= 0.0 {
            return;
        }
        let pos = motion.pos;
        let toward = self.heading(world, pos, steering, now);
        let (velocity, dir) = flight::steer(self.desired, pos, toward, interval);
        let right = right_of(motion.angles);
        self.banking = flight::banking(dir, right, flight::length(velocity), self.config.speed);
        let wall = world.ahead(pos, add(pos, scale(velocity, interval)));
        let ground = match wall {
            Some(_) => None,
            None => world.ground(pos, add(pos, Vector([0.0, 0.0, -self.config.hover]))),
        };
        let velocity = add(velocity, flight::avoid(velocity, wall, ground));
        let velocity = flight::noise(velocity, self.rates, now as f32, NOISE_SCALE);
        let limits = flight::limits(self.config.speed, intent.alarmed);
        self.desired = flight::limit(velocity, limits.speed, limits.fall);
        let look = steering.face.or(intent.look).unwrap_or(toward);
        self.head_yaw = yaw_toward(pos, look);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nb_locomotion::node_routes::{Link, Medium, Node, CAP_MOVE_FLY, NODE_AIR};
    use std::cell::Cell;

    const CONFIG: Config = Config {
        speed: 250.0,
        hover: 72.0,
    };

    /// An open world over a floor at 0: nothing ahead, the ground only within `ground_at`, clear
    /// within `reach`.
    struct Open {
        wall: Option<Vector>,
        ground_at: Option<f32>,
        reach: f32,
        floors: Cell<u32>,
    }

    impl Open {
        fn new() -> Open {
            Open {
                wall: None,
                ground_at: None,
                reach: f32::INFINITY,
                floors: Cell::new(0),
            }
        }
    }

    impl Surroundings for Open {
        fn ahead(&self, _from: Vector, _to: Vector) -> Option<Vector> {
            self.wall
        }
        fn ground(&self, _from: Vector, _to: Vector) -> Option<f32> {
            self.ground_at
        }
        fn floor(&self, _from: Vector, _to: Vector) -> f32 {
            self.floors.set(self.floors.get() + 1);
            0.0
        }
        fn clear(&self, a: Vector, b: Vector) -> bool {
            let d = (0..3)
                .map(|i| (a.0[i] - b.0[i]).powi(2))
                .sum::<f32>()
                .sqrt();
            d <= self.reach
        }
    }

    fn v(x: f32, y: f32, z: f32) -> Vector {
        Vector([x, y, z])
    }

    fn still(pos: Vector) -> Motion {
        Motion {
            pos,
            angles: [0.0; 3],
            velocity: v(0.0, 0.0, 0.0),
            angular_velocity: v(0.0, 0.0, 0.0),
        }
    }

    fn flyer() -> Flyer {
        Flyer::new(CONFIG, v(0.0, 0.0, 0.0), v(0.0, 0.0, 72.0), 0.0, 0.0)
    }

    #[test]
    fn test_update_thinks_each_interval_and_pushes_every_tick() {
        let (world, mut flyer) = (Open::new(), flyer());
        let motion = still(v(0.0, 0.0, 72.0));
        let tick = |flyer: &mut Flyer, now: f64| {
            flyer.update(
                &world,
                &motion,
                Steering::default(),
                Intent::default(),
                now,
                0.015,
            )
        };
        assert!(tick(&mut flyer, 0.0).1, "its first think at once");
        let (push, thought) = tick(&mut flyer, 0.05);
        assert!(!thought, "not again within THINK_INTERVAL");
        assert!(push.is_some(), "but pushed");
        assert!(tick(&mut flyer, 0.1).1, "again at THINK_INTERVAL");
    }

    #[test]
    fn test_update_no_push_without_time() {
        let (world, mut flyer) = (Open::new(), flyer());
        let (push, _) = flyer.update(
            &world,
            &still(v(0.0, 0.0, 72.0)),
            Steering::default(),
            Intent::default(),
            0.0,
            0.0,
        );
        assert_eq!(push, None);
    }

    #[test]
    fn test_update_push_is_thrust_over_dt_weightless() {
        let (world, mut flyer) = (Open::new(), flyer());
        let (push, _) = flyer.update(
            &world,
            &still(v(0.0, 0.0, 72.0)),
            Steering::default(),
            Intent::default(),
            0.0,
            0.1,
        );
        let (linear, _) = push.expect("a push");
        assert!(
            (linear.0[2] - flight::WEIGHTLESS * 0.1).abs() < 1e-3,
            "{linear:?}: held up, nothing wanted"
        );
    }

    #[test]
    fn test_think_flies_toward_its_order_hover_over_the_floor() {
        let (world, mut flyer) = (Open::new(), flyer());
        flyer.fly_to(v(1000.0, 0.0, 0.0));
        let motion = still(v(0.0, 0.0, 72.0));
        flyer.update(
            &world,
            &motion,
            Steering::default(),
            Intent::default(),
            0.0,
            0.0,
        );
        flyer.update(
            &world,
            &motion,
            Steering::default(),
            Intent::default(),
            0.1,
            0.0,
        );
        let want = flyer.desired();
        assert!(want.0[0] > 0.0, "{want:?}: toward x");
        assert!(
            want.0[1].abs() < 1e-3 && want.0[2].abs() < 1e-3,
            "{want:?}: level, at its height"
        );
        assert_eq!(flyer.head_yaw(), 0.0, "facing its way");
    }

    #[test]
    fn test_heading_engine_steering_first_straight() {
        let (mut world, mut flyer) = (Open::new(), flyer());
        world.reach = 10.0;
        flyer.fly_to(v(-1000.0, 0.0, 0.0));
        let steering = Steering {
            toward: Some(v(500.0, 0.0, 0.0)),
            face: None,
        };
        assert_eq!(
            flyer.heading(&world, v(0.0, 0.0, 72.0), steering, 0.0),
            v(500.0, 0.0, 72.0)
        );
    }

    #[test]
    fn test_heading_order_along_its_course_over_air_nodes() {
        let (mut world, mut flyer) = (Open::new(), flyer());
        world.reach = 300.0;
        let nodes = [0.0, 500.0, 1000.0].map(|x| Node {
            pos: v(x, 0.0, 72.0),
            kind: NODE_AIR,
        });
        let links = [(0, 1), (1, 2)].map(|(a, b)| Link {
            a,
            b,
            moves: CAP_MOVE_FLY,
        });
        let routes = Routes::new(Medium::Air, &nodes, &links).expect("air routes");
        flyer.set_routes(Some(Rc::new(routes)));
        flyer.fly_to(v(1100.0, 0.0, 0.0));
        let toward = flyer.heading(&world, v(-100.0, 0.0, 72.0), Steering::default(), 0.0);
        assert_eq!(toward, v(0.0, 0.0, 72.0), "in by the first air node");
    }

    #[test]
    fn test_hover_holds_where_it_is_and_an_order_already_holding_keeps_its_point() {
        let mut flyer = flyer();
        flyer.fly_to(v(1000.0, 0.0, 0.0));
        flyer.hover(v(10.0, 0.0, 72.0));
        assert_eq!(flyer.order(), Order::Hold(v(10.0, 0.0, 72.0)));
        flyer.hover(v(99.0, 0.0, 72.0));
        assert_eq!(
            flyer.order(),
            Order::Hold(v(10.0, 0.0, 72.0)),
            "still its first"
        );
    }

    #[test]
    fn test_think_faces_the_engines_face_then_its_look_then_its_way() {
        let (world, mut flyer) = (Open::new(), flyer());
        flyer.fly_to(v(1000.0, 0.0, 0.0));
        let motion = still(v(0.0, 0.0, 72.0));
        let look = Intent {
            look: Some(v(0.0, 100.0, 72.0)),
            alarmed: true,
        };
        flyer.update(&world, &motion, Steering::default(), look, 0.0, 0.0);
        flyer.update(&world, &motion, Steering::default(), look, 0.1, 0.0);
        assert!((flyer.head_yaw() - 90.0).abs() < 1e-3, "its look");
        let face = Steering {
            toward: None,
            face: Some(v(0.0, -100.0, 72.0)),
        };
        flyer.update(&world, &motion, face, look, 0.2, 0.0);
        assert!(
            (flyer.head_yaw() + 90.0).abs() < 1e-3,
            "the engine's face over its look"
        );
    }

    #[test]
    fn test_think_a_wall_ahead_bounces_back_half_its_speed() {
        let wanted = |wall: Option<Vector>| {
            let (mut world, mut flyer) = (Open::new(), flyer());
            world.wall = wall;
            flyer.fly_to(v(1000.0, 0.0, 0.0));
            let motion = still(v(0.0, 0.0, 72.0));
            flyer.update(
                &world,
                &motion,
                Steering::default(),
                Intent::default(),
                0.0,
                0.0,
            );
            flyer.update(
                &world,
                &motion,
                Steering::default(),
                Intent::default(),
                0.1,
                0.0,
            );
            flyer.desired().0[0]
        };
        let (free, walled) = (wanted(None), wanted(Some(v(-1.0, 0.0, 0.0))));
        assert!(free > 0.0);
        assert!(
            (walled - free * 0.5).abs() < 1e-3,
            "{walled} not half {free}"
        );
    }

    #[test]
    fn test_think_lifted_off_the_ground_near() {
        let (mut world, mut flyer) = (Open::new(), flyer());
        world.ground_at = Some(0.5);
        let motion = still(v(0.0, 0.0, 72.0));
        flyer.update(
            &world,
            &motion,
            Steering::default(),
            Intent::default(),
            0.0,
            0.0,
        );
        flyer.update(
            &world,
            &motion,
            Steering::default(),
            Intent::default(),
            0.1,
            0.0,
        );
        assert!(flyer.desired().0[2] > 0.0, "{:?}: lifted", flyer.desired());
    }

    #[test]
    fn test_right_of_is_angle_vectors() {
        let right = right_of([0.0, 0.0, 0.0]);
        assert!(
            (right.0[1] + 1.0).abs() < 1e-6,
            "{right:?}: facing x, its right is -y"
        );
        let right = right_of([0.0, 90.0, 0.0]);
        assert!(
            (right.0[0] - 1.0).abs() < 1e-6,
            "{right:?}: facing y, its right is x"
        );
    }
}
