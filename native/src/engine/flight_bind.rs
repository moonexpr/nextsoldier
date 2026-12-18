//! A physics flyer in Lua: the handle `engine.SetupFlight` returns (`CLuaNextBotFlight`), which
//! flies its body whole (`nb_locomotion::flyer`) over the engine's own traces and pushes its
//! physics object itself (`engine::physics`); and a map's routes for it, `engine.NodeRoutes`
//! (`nb_locomotion::node_routes`).

use crate::engine::module;
use crate::engine::physics::PhysicsObject;
use crate::engine::trace::Ray;
use crate::engine::world::Engine;
use crate::engine::{binding, push_vector};
use crate::nb_locomotion::flight::{bob_rates, TurnRates, FORCE_LIMIT};
use crate::nb_locomotion::flyer::{Config, Flyer, Intent, Motion, Order, Surroundings};
use crate::nb_locomotion::nextbot_flight::CLuaNextBotFlight;
use crate::nb_locomotion::node_routes::{Link, Medium, Node, Routes};
use crate::nb_player::component::Vector;
use foundation::lua::{raise_where, CFunction, L, TNIL, TNUMBER, TTABLE, TUSERDATA};
use foundation::userdata::{self, Native};
use std::ffi::{c_int, CStr};
use std::rc::Rc;

/// `CONTENTS_SOLID | CONTENTS_MOVEABLE | CONTENTS_WINDOW | CONTENTS_GRATE`: the world's brushes.
const MASK_SOLID_BRUSHONLY: u32 = 0x0000_400B;
/// `MASK_SOLID_BRUSHONLY | CONTENTS_MONSTERCLIP | CONTENTS_MONSTER`: what an NPC is stopped by.
const MASK_NPCSOLID: u32 = 0x0202_400B;
/// `MASK_SOLID_BRUSHONLY | CONTENTS_MONSTERCLIP`.
const MASK_NPCSOLID_BRUSHONLY: u32 = 0x0002_400B;
/// `CONTENTS_WATER`, which a flyer keeps out of.
const CONTENTS_WATER: u32 = 0x20;

/// The engine's traces, for a flyer's hull, its own body not in the way.
struct EngineSurroundings {
    engine: Engine,
    pass: usize,
    mins: [f32; 3],
    maxs: [f32; 3],
}

impl Surroundings for EngineSurroundings {
    fn ahead(&self, from: Vector, to: Vector) -> Option<Vector> {
        let ray = Ray::hull(from.0, to.0, self.mins, self.maxs);
        // SAFETY: called from Lua's one thread, the engine's interfaces bound
        let trace = unsafe {
            self.engine
                .trace_ray(ray, self.pass, MASK_NPCSOLID | CONTENTS_WATER)
        };
        hit(&trace).then(|| Vector(trace.normal()))
    }
    fn ground(&self, from: Vector, to: Vector) -> Option<f32> {
        let ray = Ray::line(from.0, to.0);
        // SAFETY: as `ahead`
        let trace = unsafe {
            self.engine
                .trace_ray(ray, self.pass, MASK_NPCSOLID_BRUSHONLY | CONTENTS_WATER)
        };
        hit(&trace).then(|| trace.fraction())
    }
    fn floor(&self, from: Vector, to: Vector) -> Option<f32> {
        // SAFETY: as `ahead`
        let trace = unsafe {
            self.engine
                .trace_ray(Ray::line(from.0, to.0), 0, MASK_SOLID_BRUSHONLY)
        };
        (!trace.start_solid()).then(|| trace.end_position()[2])
    }
    fn ceiling(&self, from: Vector, to: Vector) -> f32 {
        // SAFETY: as `ahead`
        let trace = unsafe {
            self.engine
                .trace_ray(Ray::line(from.0, to.0), 0, MASK_SOLID_BRUSHONLY)
        };
        // set out from the solid (a goal on the floor's surface): nothing learned of above
        if !hit(&trace) || trace.start_solid() {
            return to.0[2];
        }
        // its hull's top just under what the line met, and never below where it set out
        (trace.end_position()[2] - self.maxs[2]).max(from.0[2])
    }
    fn clear(&self, a: Vector, b: Vector) -> bool {
        let ray = Ray::hull(a.0, b.0, self.mins, self.maxs);
        // SAFETY: as `ahead`
        let trace = unsafe { self.engine.trace_ray(ray, self.pass, MASK_NPCSOLID) };
        !hit(&trace)
    }
}

/// `CGameTrace::DidHit`.
fn hit(trace: &crate::engine::trace::Trace) -> bool {
    trace.fraction() < 1.0 || trace.all_solid() || trace.start_solid()
}

// Reading Lua -------------------------------------------------------------------------

/// The x, y and z of the value at `index` (absolute): a Vector or a `{ x, y, z }` table.
pub(crate) unsafe fn point_at(l: L, index: c_int) -> Option<Vector> {
    // indexing anything else (nil, a number) raises
    if !matches!(l.type_of(index), TTABLE | TUSERDATA) {
        return None;
    }
    let mut axes = [0f32; 3];
    for (axis, name) in axes.iter_mut().zip([c"x", c"y", c"z"]) {
        l.getfield(index, name);
        let number = (l.type_of(-1) == TNUMBER).then(|| l.tonumber(-1) as f32);
        l.settop(-2);
        *axis = number?;
    }
    Some(Vector(axes))
}

/// The point at `index` (absolute), or a Lua error naming `what`.
unsafe fn point_arg(l: L, index: c_int, what: &str) -> Vector {
    match point_at(l, index) {
        Some(point) => point,
        None => raise_where(l, format!("{what} is not a Vector")),
    }
}

/// The point in the field `name` of the table at `index` (absolute), or a Lua error.
unsafe fn point_field(l: L, index: c_int, name: &CStr) -> Vector {
    l.getfield(index, name);
    let top = l.gettop();
    let point = point_arg(l, top, &format!("config.{}", name.to_string_lossy()));
    l.settop(-2);
    point
}

/// The number in the field `name` of the table at `index` (absolute), or a Lua error.
unsafe fn number_field(l: L, index: c_int, name: &CStr) -> f64 {
    match foundation::lua::field_number(l, index, name) {
        Some(number) => number,
        None => raise_where(
            l,
            format!("config.{} is not a number", name.to_string_lossy()),
        ),
    }
}

/// The `turn` field of the config at `index` (absolute): its head's turn rates, or unheld when
/// absent; a Lua error when one of its three is not a number.
unsafe fn turn_rates(l: L, index: c_int) -> TurnRates {
    l.getfield(index, c"turn");
    let at = l.gettop();
    let rates = match l.type_of(at) {
        TTABLE => TurnRates {
            calm: number_field(l, at, c"calm") as f32,
            inspecting: number_field(l, at, c"inspecting") as f32,
            alarmed: number_field(l, at, c"alarmed") as f32,
        },
        TNIL => TurnRates::UNHELD,
        _ => raise_where(l, "config.turn is not { calm, inspecting, alarmed }".into()),
    };
    l.settop(-2);
    rates
}

// The flight handle -------------------------------------------------------------------

/// A flyer's locomotion, as `engine.SetupFlight` returns it: what the engine asked to steer it
/// (`flight`, its adopted `ILocomotion`), and its movement.
pub(crate) struct NextBotFlight {
    flight: Rc<CLuaNextBotFlight>,
    flyer: Flyer,
    /// Its body, never in its own traces' way; only compared, never read.
    pass: usize,
    mins: [f32; 3],
    maxs: [f32; 3],
}

/// The handle of `flight`, the locomotion adopted for the NPC at `entity`, by the config table
/// at `index` (absolute): `{ speed, hover, mins, maxs, draws, at, yaw, now, gravity, force?,
/// turn? }` (`draws`: four numbers from 0 to 1, the draws its bob is made from:
/// `flight::bob_rates`; `gravity`: its physics environment's, downward; `force`: what each axis
/// of its push is held to, `FORCE_LIMIT` when absent; `turn`: `{ calm, inspecting, alarmed }`,
/// how fast its head may turn, unheld when absent).
pub(crate) unsafe fn new_flight(
    l: L,
    index: c_int,
    entity: usize,
    flight: Rc<CLuaNextBotFlight>,
) -> NextBotFlight {
    if l.type_of(index) != TTABLE {
        raise_where(l, "SetupFlight's config is not a table".into());
    }
    let config = Config {
        speed: number_field(l, index, c"speed") as f32,
        hover: number_field(l, index, c"hover") as f32,
        force: foundation::lua::field_number(l, index, c"force").map_or(FORCE_LIMIT, |f| f as f32),
        turn: turn_rates(l, index),
        gravity: number_field(l, index, c"gravity") as f32,
    };
    l.getfield(index, c"draws");
    let draws_at = l.gettop();
    if l.type_of(draws_at) != TTABLE {
        raise_where(
            l,
            "config.draws is not a list of four numbers from 0 to 1".into(),
        );
    }
    let mut draws = [0f32; 4];
    for (i, draw) in draws.iter_mut().enumerate() {
        l.rawgeti(draws_at, i as c_int + 1);
        if l.type_of(-1) != TNUMBER {
            raise_where(
                l,
                "config.draws is not a list of four numbers from 0 to 1".into(),
            );
        }
        *draw = l.tonumber(-1) as f32;
        l.settop(-2);
    }
    l.settop(-2);
    let mut next = draws.into_iter();
    let rates = bob_rates(|| next.next().unwrap_or(0.0));
    let flyer = Flyer::new(
        config,
        rates,
        point_field(l, index, c"at"),
        number_field(l, index, c"yaw") as f32,
        number_field(l, index, c"now"),
    );
    NextBotFlight {
        flight,
        flyer,
        pass: entity,
        mins: point_field(l, index, c"mins").0,
        maxs: point_field(l, index, c"maxs").0,
    }
}

/// flight:Steering()
///
/// Gives where the engine asked the flyer to fly toward, and where to face, over the tick before its
/// last engine `Update`, as a PathFollower or a Lua `loco:Approach` asks it.
///
/// @return Vector|nil toward Where to fly toward, or nil where nobody asked.
/// @return Vector|nil face Where to face, or nil where nobody asked.
unsafe extern "C-unwind" fn flight_steering(l: L) -> c_int {
    let steering = userdata::get::<NextBotFlight>(l, 1).flight.steering();
    for point in [steering.toward, steering.face] {
        match point {
            Some(at) => push_vector(l, &at.0),
            None => l.pushnil(),
        }
    }
    2
}

/// flight:FlyTo(p)
///
/// Orders the flyer to fly to a point, at least its hover height over the floor beneath it.
///
/// @param p Vector The point.
/// @return nil
unsafe extern "C-unwind" fn flight_fly_to(l: L) -> c_int {
    let p = point_arg(l, 2, "the point to fly to");
    userdata::check::<NextBotFlight>(l, 1).flyer.fly_to(p);
    0
}

/// flight:Hover(at)
///
/// Orders the flyer to hold where it was ordered to hold, else at a point.
///
/// @param at Vector Where it holds when it was ordered nowhere.
/// @return nil
unsafe extern "C-unwind" fn flight_hover(l: L) -> c_int {
    let at = point_arg(l, 2, "where it is");
    userdata::check::<NextBotFlight>(l, 1).flyer.hover(at);
    0
}

/// flight:Order()
///
/// Gives what the flyer was ordered.
///
/// @return string order "flyto" or "hold".
/// @return Vector point The point.
unsafe extern "C-unwind" fn flight_order(l: L) -> c_int {
    let order = userdata::get::<NextBotFlight>(l, 1).flyer.order();
    let (name, point) = match order {
        Order::FlyTo(p) => (c"flyto", p),
        Order::Hold(p) => (c"hold", p),
    };
    l.pushlstring(name.as_ptr(), name.to_bytes().len());
    push_vector(l, &point.0);
    2
}

/// flight:Replan()
///
/// Has the flyer plan its course over the air nodes again at its next think.
///
/// @return nil
unsafe extern "C-unwind" fn flight_replan(l: L) -> c_int {
    userdata::check::<NextBotFlight>(l, 1).flyer.replan();
    0
}

/// flight:SetRoutes(routes)
///
/// Gives the flyer the routes its course takes.
///
/// @param routes userdata The routes `engine.NodeRoutes` made, or nil to fly straight at its goal.
/// @return nil
unsafe extern "C-unwind" fn flight_set_routes(l: L) -> c_int {
    let routes = (l.type_of(2) > 0).then(|| userdata::get::<NodeRoutes>(l, 2).0.clone());
    userdata::check::<NextBotFlight>(l, 1)
        .flyer
        .set_routes(routes);
    0
}

/// flight:Update(phys, now, dt[, look[, alarmed]])
///
/// Runs a tick of the flight. At its think it works out the velocity it wants: toward the engine's
/// steering, else along its course to its order, facing the engine's face, else `look`, else its
/// way. Then its push is added to the NPC's physics object. It is refused with a Lua error where the
/// engine's traces or its physics are not bound, or `phys` is no physics object.
///
/// @param phys PhysObj The NPC's physics object, valid.
/// @param now number The game's time.
/// @param dt number The seconds since the last tick.
/// @param look Vector Where it faces where the engine asked nothing.
/// @param alarmed boolean True to hold its fall less.
/// @return nil
unsafe extern "C-unwind" fn flight_update(l: L) -> c_int {
    let b = binding();
    let engine = match &b.world {
        Ok(engine) => *engine,
        Err(why) => raise_where(l, format!("the engine's traces are not bound: {why}")),
    };
    let object: PhysicsObject = match &b.physics {
        Ok(physics) => match physics.object_at(l, 2) {
            Ok(object) => object,
            Err(why) => raise_where(l, why),
        },
        Err(why) => raise_where(l, format!("{} is not bound: {why}", module::VPHYSICS)),
    };
    if l.type_of(3) != TNUMBER || l.type_of(4) != TNUMBER {
        raise_where(l, "now and dt are not numbers".into());
    }
    let (now, dt) = (l.tonumber(3), l.tonumber(4) as f32);
    let look = point_at(l, 5);
    let alarmed = l.toboolean(6) != 0;
    let (pos, angles) = object.position();
    let (velocity, angular_velocity) = object.velocity();
    let motion = Motion {
        pos,
        angles,
        velocity,
        angular_velocity,
    };
    let (push, thought) = {
        let mut handle = userdata::check::<NextBotFlight>(l, 1);
        let world = EngineSurroundings {
            engine,
            pass: handle.pass,
            mins: handle.mins,
            maxs: handle.maxs,
        };
        let steering = handle.flight.steering();
        handle
            .flyer
            .update(&world, &motion, steering, Intent { look, alarmed }, now, dt)
    };
    if let Some((linear, angular)) = push {
        object.add_velocity(linear, angular);
    }
    if thought {
        object.wake();
    }
    0
}

/// flight:Desired()
///
/// Gives what the flyer's last think worked out.
///
/// @return Vector velocity The velocity it wants.
/// @return Vector banking How it banks.
/// @return number headYaw Where its head turns.
unsafe extern "C-unwind" fn flight_desired(l: L) -> c_int {
    let handle = userdata::get::<NextBotFlight>(l, 1);
    let (desired, banking, yaw) = (
        handle.flyer.desired(),
        handle.flyer.banking(),
        handle.flyer.head_yaw(),
    );
    drop(handle);
    push_vector(l, &desired.0);
    push_vector(l, &banking.0);
    l.pushnumber(f64::from(yaw));
    3
}

/// flight:Read(phys)
///
/// Reads a physics object as the engine has it, as the flyer's push reads it, so that a test can hold
/// the binding to GMod's own `PhysObj` methods.
///
/// @param phys PhysObj The physics object.
/// @return Vector pos Its position.
/// @return Vector angles Its angles, as a Vector.
/// @return Vector velocity Its velocity.
/// @return Vector angularVelocity Its angular velocity.
unsafe extern "C-unwind" fn flight_read(l: L) -> c_int {
    let object = match &binding().physics {
        Ok(physics) => match physics.object_at(l, 2) {
            Ok(object) => object,
            Err(why) => raise_where(l, why),
        },
        Err(why) => raise_where(l, format!("{} is not bound: {why}", module::VPHYSICS)),
    };
    let (pos, angles) = object.position();
    let (velocity, angular) = object.velocity();
    for v in [pos.0, angles, velocity.0, angular.0] {
        push_vector(l, &v);
    }
    4
}

impl Native for NextBotFlight {
    const NAME: &'static CStr = c"CLuaNextBotFlight";
    const METHODS: &'static [(&'static CStr, CFunction)] = &[
        (c"Steering", flight_steering),
        (c"FlyTo", flight_fly_to),
        (c"Hover", flight_hover),
        (c"Order", flight_order),
        (c"Replan", flight_replan),
        (c"SetRoutes", flight_set_routes),
        (c"Update", flight_update),
        (c"Desired", flight_desired),
        (c"Read", flight_read),
    ];
}

// Routes ------------------------------------------------------------------------------

/// A body's routes over a map's nodes, as `engine.NodeRoutes` returns them.
pub(crate) struct NodeRoutes(Rc<Routes>);

/// The decoded graph at `index` (absolute), foundation's `nodegraph.Decode`'s `{ nodes = { { pos,
/// type } }, links = { { a, b (from 1), moves = { [hull] = moves } } } }`, its links' moves for
/// `hull`; or why not.
unsafe fn graph_at(l: L, index: c_int, hull: c_int) -> Result<(Vec<Node>, Vec<Link>), String> {
    if l.type_of(index) != TTABLE {
        return Err("the graph is not a table".into());
    }
    l.getfield(index, c"nodes");
    let nodes_at = l.gettop();
    let mut nodes = Vec::with_capacity(l.objlen(nodes_at));
    for i in 1..=l.objlen(nodes_at) {
        l.rawgeti(nodes_at, i as c_int);
        let node = l.gettop();
        l.getfield(node, c"pos");
        let pos = point_at(l, l.gettop());
        l.settop(-2);
        let kind = foundation::lua::field_number(l, node, c"type");
        l.settop(-2);
        match (pos, kind) {
            (Some(pos), Some(kind)) => nodes.push(Node {
                pos,
                kind: kind as u8,
            }),
            _ => return Err(format!("node {i} has no pos or type")),
        }
    }
    l.settop(-2);
    l.getfield(index, c"links");
    let links_at = l.gettop();
    let mut links = Vec::with_capacity(l.objlen(links_at));
    for i in 1..=l.objlen(links_at) {
        l.rawgeti(links_at, i as c_int);
        let link = l.gettop();
        let (a, b) = (
            foundation::lua::field_number(l, link, c"a"),
            foundation::lua::field_number(l, link, c"b"),
        );
        l.getfield(link, c"moves");
        let moves = if l.type_of(-1) == TTABLE {
            l.rawgeti(l.gettop(), hull);
            let moves = (l.type_of(-1) == TNUMBER).then(|| l.tonumber(-1) as u8);
            l.settop(-2);
            moves
        } else {
            None
        };
        l.settop(-3);
        match (a, b, moves) {
            (Some(a), Some(b), Some(moves)) if a >= 1.0 && b >= 1.0 => links.push(Link {
                a: a as usize - 1,
                b: b as usize - 1,
                moves,
            }),
            _ => return Err(format!("link {i} has no a, b or moves for hull {hull}")),
        }
    }
    l.settop(-2);
    Ok((nodes, links))
}

/// engine.NodeRoutes(graph, medium, hull)
///
/// Makes a body's routes over a map's node graph, by the links its hull may take.
/// `nextbot2.locomotion.flight.Routes` calls it.
///
/// @param graph table A node graph as foundation's `nodegraph.Decode` gives it.
/// @param medium string "air", its air nodes flown; "water" is refused as not implemented.
/// @param hull number The body's hull, a `HULL_*` value.
/// @return userdata routes The routes' handle, a `NodeRoutes`. A graph that cannot be read is refused with a Lua error saying why.
pub(crate) unsafe extern "C-unwind" fn node_routes(l: L) -> c_int {
    let medium = match foundation::lua::string_at(l, 2) {
        Some(b"air") => Some(Medium::Air),
        Some(b"water") => Some(Medium::Water),
        _ => None,
    };
    let Some(medium) = medium else {
        raise_where(l, "medium is not \"air\" or \"water\"".into());
    };
    if l.type_of(3) != TNUMBER {
        raise_where(l, "hull is not a number".into());
    }
    let hull = l.tonumber(3) as c_int;
    let routes = graph_at(l, 1, hull)
        .and_then(|(nodes, links)| Routes::new(medium, &nodes, &links).map_err(|e| e.to_string()));
    match routes {
        Ok(routes) => userdata::push(l, NodeRoutes(Rc::new(routes))),
        Err(why) => raise_where(l, why),
    }
    1
}

/// routes:Count()
///
/// Counts the nodes of its medium the routes go over.
///
/// @return number count How many.
unsafe extern "C-unwind" fn routes_count(l: L) -> c_int {
    let count = userdata::get::<NodeRoutes>(l, 1).0.count();
    l.pushnumber(count as f64);
    1
}

/// routes:Route(from, to, mins, maxs)
///
/// Finds a route between two points, as a box moves by the engine's traces.
///
/// @param from Vector Where it starts.
/// @param to Vector Where it ends.
/// @param mins Vector The box's lower corner.
/// @param maxs Vector The box's upper corner.
/// @return table|nil points The points from `from` to `to`, the goal last, or nil where there is none.
unsafe extern "C-unwind" fn routes_route(l: L) -> c_int {
    let engine = match &binding().world {
        Ok(engine) => *engine,
        Err(why) => raise_where(l, format!("the engine's traces are not bound: {why}")),
    };
    let (from, to) = (point_arg(l, 2, "from"), point_arg(l, 3, "to"));
    let (mins, maxs) = (point_arg(l, 4, "mins").0, point_arg(l, 5, "maxs").0);
    let world = EngineSurroundings {
        engine,
        pass: 0,
        mins,
        maxs,
    };
    let route = userdata::get::<NodeRoutes>(l, 1)
        .0
        .route(from, to, &mut |a, b| world.clear(a, b));
    match route {
        Some(points) => {
            l.createtable(points.len() as c_int, 0);
            let list = l.gettop();
            for (i, point) in points.iter().enumerate() {
                push_vector(l, &point.0);
                l.rawseti(list, i as c_int + 1);
            }
        }
        None => l.pushnil(),
    }
    1
}

impl Native for NodeRoutes {
    const NAME: &'static CStr = c"NodeRoutes";
    const METHODS: &'static [(&'static CStr, CFunction)] =
        &[(c"Count", routes_count), (c"Route", routes_route)];
}
