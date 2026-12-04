//! A physics flyer's movement, whole: what `CLuaNextBotFlight` flies a body by. Each
//! `THINK_INTERVAL` it works out the velocity it wants (`CNPC_BaseScanner::MoveExecute_Alive`:
//! `flight::steer` toward its heading, `flight::avoid` what its traces meet, `flight::noise`,
//! `flight::limit`; then `flight::brake`, held to what its motor can stop from short of its
//! heading), and every tick the push its motion controller gives its physics object toward
//! it (`flight::thrust`). Its heading, in order: where the engine asked it to fly (a
//! `PathFollower`'s or a Lua `loco:Approach`'s steering, which routes it itself), straight there;
//! else the point it holds (`hover`), straight there; else its order's goal (`fly_to`), along its
//! course over the map's air nodes (`node_routes`), planned at once for a new goal. Each is
//! at its own height, lifted to `hover` over the floor beneath it where nearer, held under what
//! is above it (`flight_point`). Its push is held to its motor
//! (`Config::force`, `Config::turn`). What it reads of the world comes through `Surroundings`;
//! its body's state, the time and its bob are passed in.

use crate::nb_locomotion::flight::{self, Pose, TurnRates, NOISE_SCALE, THINK_INTERVAL};
use crate::nb_locomotion::nextbot_flight::Steering;
use crate::nb_locomotion::node_routes::{distance, Course, Routes, REPLAN_DISTANCE};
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
    /// The height of the floor under `from`, down to `to`; none when `from` is in the solid.
    fn floor(&self, from: Vector, to: Vector) -> Option<f32>;
    /// The highest its hull's centre fits going up from `from` toward `to`: `to`'s height
    /// where nothing is above, else just under what is.
    fn ceiling(&self, from: Vector, to: Vector) -> f32;
    /// Whether its hull moves straight from `a` to `b`, nothing in the way.
    fn clear(&self, a: Vector, b: Vector) -> bool;
}

/// A flyer's own measures.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Config {
    /// Its top speed (`SCANNER_MAX_SPEED`).
    pub speed: f32,
    /// The least height over the floor beneath its goal it flies at (`MinGroundDist`).
    pub hover: f32,
    /// What each axis of its push is held to (`ClampMotorForces`: the base flyer's
    /// `flight::FORCE_LIMIT`, the scanner's 500).
    pub force: f32,
    /// How fast its head may turn (the base flyer's unheld, the scanner's `GetHeadTurnRate`).
    pub turn: TurnRates,
    /// Its physics environment's gravity, downward, which `flight::WEIGHTLESS` works against
    /// and its braking (`flight::brake`) reckons with.
    pub gravity: f32,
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
    /// Fly to the point (at least `hover` over the floor beneath it).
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
    /// What its yaw's push is held to, as its last think's intent picked it.
    turn: f32,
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
            turn: config.turn.calm,
            last_think: now,
            next_think: now,
        }
    }

    /// Its orders: fly to `p`. A goal that jumps `REPLAN_DISTANCE` from its last order's, or
    /// one after holding, is a new goal, planned at its next think; one that drifts a tick at a
    /// time (a target chased) keeps the course's pace.
    pub fn fly_to(&mut self, p: Vector) {
        let new = match self.order {
            Order::FlyTo(was) => distance(was, p) > REPLAN_DISTANCE,
            Order::Hold(_) => true,
        };
        if new {
            self.course.replan();
        }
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

    /// Where it flies for `goal` (`IdealGoalForMovement`'s lift): the goal's own height, lifted
    /// to `hover` over the floor beneath it where it is nearer, never pulled down, held under
    /// what is above the goal; `hover` over the goal itself where the goal is in the solid.
    pub fn flight_point(&self, world: &dyn Surroundings, goal: Vector) -> Vector {
        let [x, y, z] = goal.0;
        let hover = self.config.hover;
        // up from the goal, no higher than its hull fits under what is above (a room's ceiling,
        // an overhang), so the floor is traced from inside the room the goal is in
        let top = world.ceiling(goal, Vector([x, y, z + hover]));
        let floor = world
            .floor(Vector([x, y, top]), Vector([x, y, top - FLOOR_DEPTH]))
            .unwrap_or(z);
        Vector([x, y, z.max(floor + hover).min(top.max(floor))])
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
            return self.flight_point(world, toward);
        }
        // holding, it flies straight to its point: no course
        let goal = match self.order {
            Order::FlyTo(p) => p,
            Order::Hold(p) => return self.flight_point(world, p),
        };
        let point = self.flight_point(world, goal);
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
                    force: self.config.force,
                    turn: self.turn,
                },
                dt,
            );
            (scale(linear, dt), scale(angular, dt))
        });
        (push, thought)
    }

    /// The velocity it wants (`MoveToTarget`, then `MoveExecute_Alive`'s avoiding, bob and
    /// limits, then braked short of its heading), and the yaw its head faces.
    fn think(
        &mut self,
        world: &dyn Surroundings,
        motion: &Motion,
        steering: Steering,
        intent: Intent,
        now: f64,
    ) {
        self.turn = self.config.turn.of(intent.alarmed, intent.look.is_some());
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
        let velocity = flight::limit(velocity, limits.speed, limits.fall);
        self.desired = flight::brake(
            velocity,
            pos,
            toward,
            interval,
            self.config.force,
            self.config.gravity,
        );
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
        force: flight::FORCE_LIMIT,
        turn: TurnRates::UNHELD,
        gravity: 600.0,
    };

    /// An open world over a floor at 0: nothing ahead, the ground only within `ground_at`, clear
    /// within `reach`; under `roof`, a slab from its bottom to its top, everywhere.
    struct Open {
        wall: Option<Vector>,
        ground_at: Option<f32>,
        reach: f32,
        floors: Cell<u32>,
        roof: Option<(f32, f32)>,
    }

    impl Open {
        fn new() -> Open {
            Open {
                wall: None,
                ground_at: None,
                reach: f32::INFINITY,
                floors: Cell::new(0),
                roof: None,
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
        fn floor(&self, from: Vector, _to: Vector) -> Option<f32> {
            self.floors.set(self.floors.get() + 1);
            let z = from.0[2];
            match self.roof {
                Some((_, top)) if z >= top => Some(top),
                Some((bottom, _)) if z > bottom => None,
                _ if z < 0.0 => None,
                _ => Some(0.0),
            }
        }
        fn ceiling(&self, from: Vector, to: Vector) -> f32 {
            match self.roof {
                Some((bottom, _)) if from.0[2] < bottom => to.0[2].min(bottom),
                _ => to.0[2],
            }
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

    /// Indoors: hovering 72 over the floor under a roof 100 up whose top is 130, it flies at 72,
    /// not on the roof, its floor traced from under the roof (the trace from its own height
    /// plus its hover started above it).
    #[test]
    fn test_flight_point_under_a_roof_stays_under_it() {
        let (mut world, flyer) = (Open::new(), flyer());
        world.roof = Some((100.0, 130.0));
        let point = flyer.flight_point(&world, v(300.0, 0.0, 0.0));
        assert_eq!(point, v(300.0, 0.0, 72.0));
    }

    /// A room lower than its hover: as high as its hull fits, under the ceiling.
    #[test]
    fn test_flight_point_a_room_lower_than_its_hover_keeps_under_the_ceiling() {
        let (mut world, flyer) = (Open::new(), flyer());
        world.roof = Some((50.0, 80.0));
        let point = flyer.flight_point(&world, v(300.0, 0.0, 0.0));
        assert_eq!(point, v(300.0, 0.0, 50.0));
    }

    /// A goal in the solid (a point under the floor): no floor read there, its own height kept.
    #[test]
    fn test_flight_point_a_goal_in_the_solid_keeps_its_height() {
        let (world, flyer) = (Open::new(), flyer());
        let point = flyer.flight_point(&world, v(300.0, 0.0, -200.0));
        assert_eq!(point, v(300.0, 0.0, -128.0), "hover over the goal itself");
    }

    /// In the air higher than its hover over the floor (HL2's attack hover, 150 over its enemy):
    /// its own height, never pulled down (`IdealGoalForMovement` only lifts).
    #[test]
    fn test_flight_point_a_goal_in_the_air_keeps_its_height() {
        let (world, flyer) = (Open::new(), flyer());
        let point = flyer.flight_point(&world, v(300.0, 0.0, 500.0));
        assert_eq!(point, v(300.0, 0.0, 500.0));
    }

    /// Nearer the floor than its hover: lifted to its hover over it (`MinGroundDist`).
    #[test]
    fn test_flight_point_a_goal_near_the_floor_is_lifted_to_its_hover() {
        let (world, flyer) = (Open::new(), flyer());
        let point = flyer.flight_point(&world, v(300.0, 0.0, 30.0));
        assert_eq!(point, v(300.0, 0.0, 72.0));
    }

    /// High in a room, over its hover and under the ceiling: its own height.
    #[test]
    fn test_flight_point_a_goal_high_under_a_roof_keeps_its_height() {
        let (mut world, flyer) = (Open::new(), flyer());
        world.roof = Some((100.0, 130.0));
        let point = flyer.flight_point(&world, v(300.0, 0.0, 90.0));
        assert_eq!(point, v(300.0, 0.0, 90.0));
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

    /// The row of air nodes at 0, 500 and 1000 the course tests fly, each flown to the next.
    fn on_row(flyer: &mut Flyer) -> Open {
        let mut world = Open::new();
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
        world
    }

    /// Ordered somewhere else (ScannerFollow to ScannerEvacuate) within REPLAN_INTERVAL of its
    /// last plan, it plans for its new goal at once, not along the old one's route.
    #[test]
    fn test_heading_a_new_goal_is_planned_at_once() {
        let mut flyer = flyer();
        let world = on_row(&mut flyer);
        let from = v(-100.0, 0.0, 72.0);
        flyer.fly_to(v(1100.0, 0.0, 0.0));
        assert_eq!(
            flyer.heading(&world, from, Steering::default(), 0.0),
            v(0.0, 0.0, 72.0)
        );
        flyer.fly_to(v(-1100.0, 0.0, 0.0));
        assert_eq!(
            flyer.heading(&world, from, Steering::default(), 0.2),
            v(-1100.0, 0.0, 72.0),
            "no air node near its new goal: straight there"
        );
    }

    /// A goal that drifts a little each tick (a target chased) keeps its course until the next
    /// plan is due.
    #[test]
    fn test_heading_a_goal_drifting_keeps_its_course() {
        let mut flyer = flyer();
        let world = on_row(&mut flyer);
        let from = v(-100.0, 0.0, 72.0);
        for (step, now) in [0.0, 0.1, 0.2, 0.3].into_iter().enumerate() {
            flyer.fly_to(v(1100.0 + 20.0 * step as f32, 0.0, 0.0));
            assert_eq!(
                flyer.heading(&world, from, Steering::default(), now),
                v(0.0, 0.0, 72.0),
                "along its course at {now}"
            );
        }
    }

    /// Holding, it flies straight to its point, whatever course an earlier order left.
    #[test]
    fn test_heading_holding_flies_straight_to_its_point() {
        let mut flyer = flyer();
        let world = on_row(&mut flyer);
        let from = v(-100.0, 0.0, 72.0);
        flyer.fly_to(v(1100.0, 0.0, 0.0));
        flyer.heading(&world, from, Steering::default(), 0.0);
        flyer.hover(v(-90.0, 0.0, 72.0));
        assert_eq!(
            flyer.heading(&world, from, Steering::default(), 0.1),
            v(-90.0, 0.0, 72.0)
        );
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

    /// The scanner's motor: its push held to 500 an axis, its yaw to its head's turn rate as its
    /// intent at its last think picks it.
    #[test]
    fn test_update_push_held_to_its_motor_by_its_intent() {
        let world = Open::new();
        let mut flyer = Flyer::new(
            Config {
                force: 500.0,
                turn: TurnRates {
                    calm: 350.0,
                    inspecting: 500.0,
                    alarmed: 800.0,
                },
                ..CONFIG
            },
            v(0.0, 0.0, 0.0),
            v(0.0, 0.0, 72.0),
            0.0,
            0.0,
        );
        let motion = still(v(0.0, 0.0, 72.0));
        let behind = Intent {
            look: Some(v(-100.0, 0.0, 72.0)),
            alarmed: false,
        };
        let turn = |flyer: &mut Flyer, intent: Intent, now: f64| {
            let (push, _) = flyer.update(&world, &motion, Steering::default(), intent, now, 0.1);
            (push.expect("a push").1 .0[2] / 0.1).abs()
        };
        assert!(
            (turn(&mut flyer, behind, 0.1) - 500.0).abs() < 1e-3,
            "inspecting"
        );
        let alarmed = Intent {
            alarmed: true,
            ..behind
        };
        assert!(
            (turn(&mut flyer, alarmed, 0.2) - 800.0).abs() < 1e-3,
            "alarmed"
        );
        flyer.fly_to(v(-1000.0, 0.0, 0.0));
        let fast = Motion {
            velocity: v(400.0, 0.0, 0.0),
            ..motion
        };
        let (push, _) = flyer.update(
            &world,
            &fast,
            Steering::default(),
            Intent::default(),
            0.3,
            0.1,
        );
        let (linear, _) = push.expect("a push");
        assert!(
            (linear.0[0] / 0.1 + 500.0).abs() < 1e-3,
            "{linear:?}: its push held to 500"
        );
    }

    /// A floor at 0 and nothing else: the ground its downward trace meets where the floor is.
    struct Floor;

    impl Surroundings for Floor {
        fn ahead(&self, _from: Vector, _to: Vector) -> Option<Vector> {
            None
        }
        fn ground(&self, from: Vector, to: Vector) -> Option<f32> {
            let (a, b) = (from.0[2], to.0[2]);
            (b < 0.0 && a >= 0.0).then(|| a / (a - b))
        }
        fn floor(&self, _from: Vector, _to: Vector) -> Option<f32> {
            Some(0.0)
        }
        fn ceiling(&self, _from: Vector, to: Vector) -> f32 {
            to.0[2]
        }
        fn clear(&self, _a: Vector, _b: Vector) -> bool {
            true
        }
    }

    /// The scanner's measures (HL2's motor), under sv_gravity's 600.
    const SCANNER: Config = Config {
        speed: 250.0,
        hover: 72.0,
        force: 500.0,
        turn: TurnRates::UNHELD,
        gravity: GRAVITY,
    };
    const GRAVITY: f32 = 600.0;
    const TICK: f32 = 1.0 / 66.0;

    /// Its physics object flown for `seconds` from `at`, at rest, toward its order: each tick its
    /// push added, then gravity, then its velocity moving it (Euler, as the step goes). Its height
    /// each tick.
    fn flown(config: Config, rates: Vector, at: Vector, order: Order, seconds: f32) -> Vec<Vector> {
        let mut flyer = Flyer::new(config, rates, at, 0.0, 0.0);
        match order {
            Order::FlyTo(p) => flyer.fly_to(p),
            Order::Hold(p) => flyer.order = Order::Hold(p),
        }
        let mut motion = still(at);
        let mut heights = Vec::new();
        for tick in 1..=(seconds / TICK) as usize {
            let now = tick as f64 * TICK as f64;
            let (push, _) = flyer.update(
                &Floor,
                &motion,
                Steering::default(),
                Intent::default(),
                now,
                TICK,
            );
            let (linear, _) = push.expect("a push");
            let mut vel = add(motion.velocity, linear);
            vel.0[2] -= GRAVITY * TICK;
            motion.velocity = vel;
            motion.pos = add(motion.pos, scale(vel, TICK));
            heights.push(motion.pos);
        }
        heights
    }

    /// Its bob, as `flight::bob_rates` might draw it.
    const BOB: Vector = Vector([1.5, -1.0, 3.0]);
    /// Ticks in its last two seconds.
    const SETTLED: usize = 132;

    fn heights(points: &[Vector]) -> (f32, f32) {
        points.iter().fold((f32::MAX, f32::MIN), |(low, high), p| {
            (low.min(p.0[2]), high.max(p.0[2]))
        })
    }

    #[test]
    fn test_update_a_takeoff_from_the_floor_settles_at_its_hover() {
        let path = flown(
            SCANNER,
            BOB,
            v(0.0, 0.0, 4.0),
            Order::Hold(v(0.0, 0.0, 4.0)),
            6.0,
        );
        let (_, peak) = heights(&path);
        assert!(peak <= 80.0, "{peak}: past its hover of 72");
        let (low, high) = heights(&path[path.len() - SETTLED..]);
        assert!(
            low >= 70.0 && high <= 78.0,
            "{low}..{high}: not settled at its hover"
        );
    }

    #[test]
    fn test_update_a_climb_stops_at_its_goal() {
        let order = Order::FlyTo(v(0.0, 0.0, 400.0));
        let path = flown(SCANNER, BOB, v(0.0, 0.0, 72.0), order, 6.0);
        let (_, peak) = heights(&path);
        assert!(peak <= 412.0, "{peak}: past its goal at 400");
        let (low, high) = heights(&path[path.len() - SETTLED..]);
        assert!(low >= 396.0 && high <= 406.0, "{low}..{high}: not settled");
    }

    #[test]
    fn test_update_a_descent_stops_at_its_goal() {
        let order = Order::FlyTo(v(0.0, 0.0, 100.0));
        let (low, _) = heights(&flown(SCANNER, BOB, v(0.0, 0.0, 400.0), order, 6.0));
        assert!(low >= 95.0, "{low}: past its goal at 100");
    }

    #[test]
    fn test_update_a_flight_across_stops_at_its_goal_as_soon() {
        let order = Order::FlyTo(v(600.0, 0.0, 100.0));
        let path = flown(SCANNER, BOB, v(0.0, 0.0, 100.0), order, 8.0);
        let farthest = path.iter().map(|p| p.0[0]).fold(f32::MIN, f32::max);
        assert!(farthest <= 610.0, "{farthest}: past its goal at 600");
        let there = path
            .iter()
            .position(|p| p.0[0] > 590.0)
            .map(|t| t as f32 * TICK);
        assert!(
            there.is_some_and(|t| t <= 4.8),
            "{there:?}: slower than its unbraked flight's 4.64 s"
        );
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
