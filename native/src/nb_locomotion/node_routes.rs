//! Routes over a map's AI nodes (`maps/graphs/<map>.ain`, as foundation's `nodegraph` decodes
//! it) for a body that does not walk the nav mesh, as HL2's navigator routes its flyers: the
//! graph's nodes of its medium and the links its hull may take in it (`m_iAcceptedMoveTypes`), a
//! route found over them by foundation's A* from the node nearest the body to the one nearest its
//! goal. A course (`Course`) follows a route: the point to steer at now, advanced and planned
//! again as it goes. Whether the body can move straight from one point to another is the caller's
//! to trace (`reach`).
//!
//! Aerial routes are HL2's air nodes (`NODE_AIR`) over the links its hull flies
//! (`bits_CAP_MOVE_FLY`). Naval routes would be its water nodes (`NODE_WATER`) over the links it
//! swims (`bits_CAP_MOVE_SWIM`), which HL2 itself left undone: asked for, they are refused.

use crate::nb_player::component::Vector;
use foundation::astar::{AStar, Costs, Status};
use std::fmt;

/// `NodeType_e` (`ai_node.h`): an air node, linked only to air nodes.
pub const NODE_AIR: u8 = 3;
/// `NodeType_e`: a water node.
pub const NODE_WATER: u8 = 5;
/// `Capability_t` (`basecombatcharacter.h`): flying, among a link's moves for a hull.
pub const CAP_MOVE_FLY: u8 = 0x04;
/// `Capability_t`: swimming.
pub const CAP_MOVE_SWIM: u8 = 0x10;
/// `ProgressFlyPath`'s strict point tolerance, as `CNPC_BaseScanner::OverridePathMove` passes it.
pub const WAYPOINT_REACH: f32 = 64.0;
/// How far a course's goal moves before it is planned again (this port's own: HL2's navigator
/// plans again as its goal entity moves).
pub const REPLAN_DISTANCE: f32 = 128.0;
/// How often at most a course is planned again for a moved goal, in seconds.
pub const REPLAN_INTERVAL: f64 = 1.0;
/// How many of the nodes nearest a point it tries to reach, nearest first, before it gives up.
pub const NEAREST_TRIES: usize = 8;
/// How many nodes a search expands before it gives up (foundation's `graph.pathfinder`'s).
pub const MAX_EXPANDED: u32 = 4000;

/// What a body moves through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Medium {
    /// Air nodes, flown.
    Air,
    /// Water nodes, swum: refused for now.
    Water,
}

impl Medium {
    /// Its node type and the move a link must accept.
    fn node_and_move(self) -> (u8, u8) {
        match self {
            Medium::Air => (NODE_AIR, CAP_MOVE_FLY),
            Medium::Water => (NODE_WATER, CAP_MOVE_SWIM),
        }
    }
}

/// Why routes could not be made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RoutesError {
    /// Routes through this medium are not written yet.
    Unimplemented(Medium),
    /// A link names a node the graph lacks.
    NoSuchNode { link: usize, node: usize },
}

impl fmt::Display for RoutesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RoutesError::Unimplemented(medium) => {
                write!(f, "{medium:?} routes are not implemented")
            }
            RoutesError::NoSuchNode { link, node } => {
                write!(f, "link {link} names node {node}, which the graph lacks")
            }
        }
    }
}

impl std::error::Error for RoutesError {}

/// A node of a decoded graph: where it is and its `NodeType_e`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Node {
    pub pos: Vector,
    pub kind: u8,
}

/// A link of a decoded graph, both ways: its nodes (from 0) and the moves it accepts for the hull
/// routes are made for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Link {
    pub a: usize,
    pub b: usize,
    pub moves: u8,
}

/// The straight-line distance from `a` to `b`.
pub fn distance(a: Vector, b: Vector) -> f32 {
    let [dx, dy, dz] = [a.0[0] - b.0[0], a.0[1] - b.0[1], a.0[2] - b.0[2]];
    (dx * dx + dy * dy + dz * dz).sqrt()
}

/// A body's routes through one medium of a map, for one hull.
#[derive(Clone, Debug, PartialEq)]
pub struct Routes {
    positions: Vec<Vector>,
    neighbors: Vec<Vec<u32>>,
}

impl Routes {
    /// The routes through `medium` over `nodes` and `links` (each link's moves for the body's
    /// hull): its nodes of that medium, linked where a link accepts its move.
    pub fn new(medium: Medium, nodes: &[Node], links: &[Link]) -> Result<Routes, RoutesError> {
        if medium == Medium::Water {
            return Err(RoutesError::Unimplemented(medium));
        }
        let (kind, cap) = medium.node_and_move();
        let mut index = vec![None; nodes.len()];
        let mut positions = Vec::new();
        for (i, node) in nodes.iter().enumerate() {
            if node.kind == kind {
                index[i] = Some(positions.len() as u32);
                positions.push(node.pos);
            }
        }
        let mut neighbors = vec![Vec::new(); positions.len()];
        for (i, link) in links.iter().enumerate() {
            let of = |node: usize| {
                index
                    .get(node)
                    .copied()
                    .ok_or(RoutesError::NoSuchNode { link: i, node })
            };
            // HL2's navigator asks whether a link accepts the move, among the others it may
            if let (Some(a), Some(b)) = (of(link.a)?, of(link.b)?) {
                if link.moves & cap != 0 {
                    neighbors[a as usize].push(b);
                    neighbors[b as usize].push(a);
                }
            }
        }
        Ok(Routes {
            positions,
            neighbors,
        })
    }

    /// How many nodes of its medium it routes over.
    pub fn count(&self) -> usize {
        self.positions.len()
    }

    /// The node nearest `p` that `reach(p, its position)` says it can move to straight, of the
    /// `NEAREST_TRIES` nearest (a tie to the earlier node); or none.
    pub fn nearest(
        &self,
        p: Vector,
        reach: &mut impl FnMut(Vector, Vector) -> bool,
    ) -> Option<u32> {
        let mut order: Vec<(f32, u32)> = (0..self.positions.len() as u32)
            .map(|node| (distance(p, self.positions[node as usize]), node))
            .collect();
        order.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)));
        order
            .into_iter()
            .take(NEAREST_TRIES)
            .map(|(_, node)| node)
            .find(|&node| reach(p, self.positions[node as usize]))
    }

    /// The points to move through from `from` to `to`, the goal last (only the goal where it can
    /// move there straight), or none for no route.
    pub fn route(
        &self,
        from: Vector,
        to: Vector,
        reach: &mut impl FnMut(Vector, Vector) -> bool,
    ) -> Option<Vec<Vector>> {
        if reach(from, to) {
            return Some(vec![to]);
        }
        let start = self.nearest(from, reach)?;
        let goal = self.nearest(to, reach)?;
        let nodes = if start == goal {
            vec![start]
        } else {
            self.search(start, goal)?
        };
        let mut points: Vec<Vector> = nodes
            .into_iter()
            .map(|node| self.positions[node as usize])
            .collect();
        points.push(to);
        Some(points)
    }

    fn search(&self, start: u32, goal: u32) -> Option<Vec<u32>> {
        let mut costs = Prices { routes: self, goal };
        let mut search = AStar::new(self.positions.len(), &mut costs, start, goal, MAX_EXPANDED);
        while search.step(&mut costs, MAX_EXPANDED + 1) == Status::Running {}
        (search.status() == Status::Found).then(|| search.route(None))
    }
}

/// The search's prices over a body's routes: each step its length.
struct Prices<'a> {
    routes: &'a Routes,
    goal: u32,
}

impl Costs for Prices<'_> {
    fn neighbors(&mut self, node: u32, out: &mut Vec<(usize, u32)>) {
        out.clear();
        out.extend(
            self.routes.neighbors[node as usize]
                .iter()
                .map(|&next| (0, next)),
        );
    }
    fn cost(&mut self, from: u32, _link: usize, to: u32, so_far: f64) -> f64 {
        let positions = &self.routes.positions;
        so_far + f64::from(distance(positions[from as usize], positions[to as usize]))
    }
    fn estimate(&mut self, node: u32) -> f64 {
        let positions = &self.routes.positions;
        f64::from(distance(
            positions[node as usize],
            positions[self.goal as usize],
        ))
    }
}

/// A body's way along its routes toward a goal that may move.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Course {
    route: Option<Vec<Vector>>,
    goal: Option<Vector>,
    planned_at: Option<f64>,
    next: usize,
}

impl Course {
    /// Its route planned again at the next `toward`, however near its goal or soon.
    pub fn replan(&mut self) {
        self.goal = None;
        self.planned_at = None;
    }

    /// The point to steer at now, at `pos` going to `goal`: the route's next, reached within
    /// `WAYPOINT_REACH`, planned again once the goal has drifted `REPLAN_DISTANCE`, at most each
    /// `REPLAN_INTERVAL` (a goal that jumps is a new one: its owner calls `replan`); the goal
    /// itself with no routes or no route.
    pub fn toward(
        &mut self,
        routes: Option<&Routes>,
        pos: Vector,
        goal: Vector,
        now: f64,
        reach: &mut impl FnMut(Vector, Vector) -> bool,
    ) -> Vector {
        let Some(routes) = routes else { return goal };
        let moved = self
            .goal
            .is_none_or(|planned| distance(planned, goal) > REPLAN_DISTANCE);
        let due = self.planned_at.is_none_or(|at| now - at >= REPLAN_INTERVAL);
        if moved && due {
            self.route = routes.route(pos, goal, reach);
            self.goal = Some(goal);
            self.planned_at = Some(now);
            self.next = 0;
        }
        let Some(route) = &self.route else {
            return goal;
        };
        while self.next + 1 < route.len() && distance(pos, route[self.next]) <= WAYPOINT_REACH {
            self.next += 1;
        }
        // its last point is the goal as it was planned; the goal as it is now, once there
        if self.next + 1 == route.len() {
            return goal;
        }
        route[self.next]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TINY: u8 = CAP_MOVE_FLY;
    const NONE: u8 = 0;

    fn p(x: f32, y: f32) -> Vector {
        Vector([x, y, 72.0])
    }

    fn node(x: f32, kind: u8) -> Node {
        Node {
            pos: p(x, 0.0),
            kind,
        }
    }

    /// Three air nodes in a row 500 apart, A-B and B-C flown by the hull, A-C not; a ground node
    /// beside A, walked to it (`NODE_GROUND`, 2).
    fn row() -> (Vec<Node>, Vec<Link>) {
        let nodes = vec![
            node(0.0, NODE_AIR),
            node(500.0, NODE_AIR),
            node(1000.0, NODE_AIR),
            node(-50.0, 2),
        ];
        let links = vec![
            Link {
                a: 0,
                b: 1,
                moves: TINY,
            },
            Link {
                a: 1,
                b: 2,
                moves: TINY,
            },
            Link {
                a: 0,
                b: 2,
                moves: NONE,
            },
            Link {
                a: 3,
                b: 0,
                moves: 1,
            },
        ];
        (nodes, links)
    }

    fn routes() -> Routes {
        let (nodes, links) = row();
        Routes::new(Medium::Air, &nodes, &links).expect("air routes")
    }

    fn within(range: f32) -> impl FnMut(Vector, Vector) -> bool {
        move |a, b| distance(a, b) <= range
    }

    fn xs(points: &[Vector]) -> Vec<f32> {
        points.iter().map(|v| v.0[0]).collect()
    }

    #[test]
    fn test_new_its_nodes_are_the_air_nodes() {
        assert_eq!(routes().count(), 3, "the ground node left out");
    }

    #[test]
    fn test_new_naval_refused_as_unimplemented() {
        let (nodes, links) = row();
        let refused = Routes::new(Medium::Water, &nodes, &links);
        assert_eq!(refused, Err(RoutesError::Unimplemented(Medium::Water)));
        assert_eq!(
            RoutesError::Unimplemented(Medium::Water).to_string(),
            "Water routes are not implemented"
        );
    }

    #[test]
    fn test_new_link_to_a_missing_node_refused() {
        let (nodes, mut links) = row();
        links.push(Link {
            a: 0,
            b: 9,
            moves: TINY,
        });
        assert_eq!(
            Routes::new(Medium::Air, &nodes, &links),
            Err(RoutesError::NoSuchNode { link: 4, node: 9 })
        );
    }

    #[test]
    fn test_new_a_link_accepting_flight_among_other_moves_is_flown() {
        let (nodes, mut links) = row();
        links[2].moves = CAP_MOVE_FLY | 1;
        let routes = Routes::new(Medium::Air, &nodes, &links).expect("air routes");
        let route = routes.route(p(-100.0, 0.0), p(1100.0, 0.0), &mut within(300.0));
        assert_eq!(
            route.as_deref().map(xs),
            Some(vec![0.0, 1000.0, 1100.0]),
            "A to C"
        );
    }

    #[test]
    fn test_route_straight_where_it_can() {
        let route = routes().route(p(-100.0, 0.0), p(1100.0, 0.0), &mut within(5000.0));
        assert_eq!(route.as_deref().map(xs), Some(vec![1100.0]));
    }

    #[test]
    fn test_route_over_the_links_its_hull_flies() {
        let route = routes().route(p(-100.0, 0.0), p(1100.0, 0.0), &mut within(300.0));
        assert_eq!(
            route.as_deref().map(xs),
            Some(vec![0.0, 500.0, 1000.0, 1100.0]),
            "A, B, C, the goal: not A to C"
        );
    }

    #[test]
    fn test_route_never_in_by_a_ground_node() {
        let from = Vector([-60.0, 0.0, 8.0]);
        let route = routes().route(from, p(1100.0, 0.0), &mut within(120.0));
        assert_eq!(
            route.as_deref().map(xs),
            Some(vec![0.0, 500.0, 1000.0, 1100.0])
        );
    }

    #[test]
    fn test_route_the_nearest_unreachable_passed_over() {
        let mut reach = |a: Vector, b: Vector| b.0[0] != 0.0 && distance(a, b) <= 700.0;
        let route = routes().route(p(-100.0, 0.0), p(1100.0, 0.0), &mut reach);
        assert_eq!(
            route.as_deref().map(xs),
            Some(vec![500.0, 1000.0, 1100.0]),
            "in at B"
        );
    }

    #[test]
    fn test_route_none_without_a_way() {
        let (nodes, mut links) = row();
        links.remove(1);
        let cut = Routes::new(Medium::Air, &nodes, &links).expect("air routes");
        assert_eq!(
            cut.route(p(-100.0, 0.0), p(1100.0, 0.0), &mut within(300.0)),
            None
        );
        assert_eq!(
            routes().route(p(-100.0, 0.0), p(5000.0, 0.0), &mut within(300.0)),
            None,
            "no node near its goal"
        );
    }

    #[test]
    fn test_toward_steers_at_each_next_point() {
        let routes = routes();
        let mut course = Course::default();
        let goal = p(1100.0, 0.0);
        let mut at = |x: f32, now: f64| {
            course
                .toward(Some(&routes), p(x, 0.0), goal, now, &mut within(300.0))
                .0[0]
        };
        assert_eq!(at(-100.0, 0.0), 0.0, "to A");
        assert_eq!(at(0.0 - WAYPOINT_REACH + 1.0, 0.1), 500.0, "A reached");
        assert_eq!(at(480.0, 0.2), 1000.0, "B reached");
        assert_eq!(at(990.0, 0.3), 1100.0, "C reached: the goal");
    }

    #[test]
    fn test_toward_replans_a_moved_goal_at_most_each_interval() {
        let routes = routes();
        let mut course = Course::default();
        let (from, goal) = (p(-100.0, 0.0), p(1100.0, 0.0));
        let moved = p(1100.0, REPLAN_DISTANCE + 1.0);
        course.toward(Some(&routes), from, goal, 0.0, &mut within(300.0));
        let planned = course.planned_at;
        course.toward(Some(&routes), from, goal, 0.1, &mut within(300.0));
        assert_eq!(course.planned_at, planned, "the same goal: the same route");
        course.toward(Some(&routes), from, moved, 0.2, &mut within(300.0));
        assert_eq!(course.planned_at, planned, "moved, but too soon");
        course.toward(
            Some(&routes),
            from,
            moved,
            REPLAN_INTERVAL,
            &mut within(300.0),
        );
        assert_eq!(
            course.planned_at,
            Some(REPLAN_INTERVAL),
            "moved, its interval over"
        );
    }

    #[test]
    fn test_replan_plans_again_at_the_next_turn() {
        let routes = routes();
        let mut course = Course::default();
        let (from, goal) = (p(-100.0, 0.0), p(1100.0, 0.0));
        course.toward(Some(&routes), from, goal, 0.0, &mut within(300.0));
        course.replan();
        course.toward(Some(&routes), from, goal, 0.1, &mut within(300.0));
        assert_eq!(
            course.planned_at,
            Some(0.1),
            "the same goal, soon: planned again"
        );
    }

    #[test]
    fn test_toward_straight_at_its_goal_without_routes_or_route() {
        let mut course = Course::default();
        let goal = p(900.0, 0.0);
        assert_eq!(
            course.toward(None, p(0.0, 0.0), goal, 0.0, &mut within(1.0)),
            goal
        );
        let far = p(5000.0, 0.0);
        assert_eq!(
            course.toward(
                Some(&routes()),
                p(-100.0, 0.0),
                far,
                0.0,
                &mut within(300.0)
            ),
            far,
            "no route: straight, its traces bounce it"
        );
    }
}
