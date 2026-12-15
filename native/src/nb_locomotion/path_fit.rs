//! A computed path's points laid where the body that walks it fits. The engine lays each point
//! on the opening between two nav areas nearest where the path comes from
//! (`Path::ComputeAreaCrossing`), and stands a drop's top where a hull pushed out from that
//! point first finds no floor: both by the mesh alone. Where the mesh joins two areas along more
//! than a body can cross (an opening wider on the mesh than the doorway in it; a ledge only part
//! of which is open below), the point lies in a jamb or over floor, and the engine's follower
//! presses a bot against the one or stands it on the other for good.
//!
//! So, once a path is computed and before anything follows it:
//!
//! - a level leg the body's hull cannot be swept along is moved sideways, both its ends
//!   together, by the least that clears it, as long as the leg before stays clear and each
//!   moved end still has floor under it;
//! - a drop whose top has floor under it is moved along the opening it crosses, and out from
//!   it, to the nearest place the hull does fall to the landing's height, which the walk there
//!   reaches; its landing goes under it.
//!
//! Before either, a climb onto no ledge is made a walk ([`level`]): the mesh
//! can hold an area above the floor with nothing under it, and the engine's follower waits at
//! such a climb's foot for a ledge that is not there.
//!
//! The first and last points stay (where the bot stands, where it is going), as does whatever is
//! climbed, jumped up to or on a ladder. What cannot be fitted is left as the engine laid it.
//! The world is asked through [`Ground`], so the rule is plain values here and the engine's
//! traces in `path_fit_bind`.

/// A point in the world.
pub type P3 = [f32; 3];

/// How far apart the sideways moves tried for a leg are, and the farthest.
pub const SHIFT_STEP: f32 = 8.0;
/// See [`SHIFT_STEP`].
pub const SHIFT_MOST: f32 = 64.0;
/// How far apart the places tried along a drop's opening are.
pub const PORTAL_STEP: f32 = 8.0;
/// How far apart the places tried out from a drop's opening are, and the farthest.
pub const PUSH_STEP: f32 = 10.0;
/// See [`PUSH_STEP`].
pub const PUSH_MOST: f32 = 100.0;
/// A leg rising or falling more than this is no level leg: a stair or a ramp, left alone.
pub const LEVEL: f32 = 18.0;

/// What a point of the path is to the fit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// Walked to across the ground: it may be moved.
    Ground,
    /// The top of a drop, the point after it its landing: moved only along its opening.
    Drop(Opening),
    /// The foot of a climb, the point after it the ledge climbed onto: never moved for a leg.
    Climb,
    /// On a ladder, a drop's landing: never moved for a leg.
    Fixed,
}

/// The opening a drop's top was laid on: the edge between the area above and the one below.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opening {
    /// Its middle.
    pub center: P3,
    /// How far it reaches either way along the edge.
    pub half_width: f32,
    /// The way across it, a unit vector over the ground.
    pub out: [f32; 2],
}

/// A point of the path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Waypoint {
    /// Where it is.
    pub pos: P3,
    /// What it is to the fit.
    pub kind: Kind,
}

/// The world as the fit asks it, for one body.
pub trait Ground {
    /// Whether the body's hull, lifted a step, can be swept from `from` to `to` past everything
    /// that stays where it is.
    fn clear(&self, from: P3, to: P3) -> bool;
    /// Whether the body has floor under it at `at`.
    fn stands(&self, at: P3) -> bool;
    /// Whether the body at `top` has no floor under it and comes down at the height `landing`.
    fn falls(&self, top: P3, landing: f32) -> bool;
    /// How high the floor under `at` is, looked for down to `depth` below it with a probe
    /// narrower than the body (a point of the path may lie in a jamb); none where even that does
    /// not fit at `at` or no floor lies that near under it.
    fn floor_below(&self, at: P3, depth: f32) -> Option<f32>;
}

fn distance(a: P3, b: P3) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn moved(p: P3, way: [f32; 2], by: f32) -> P3 {
    [p[0] + way[0] * by, p[1] + way[1] * by, p[2]]
}

/// The sideways moves tried, nearest first, each side in turn.
fn shifts() -> impl Iterator<Item = f32> {
    let steps = (SHIFT_MOST / SHIFT_STEP) as usize;
    (1..=steps).flat_map(|n| [n as f32 * SHIFT_STEP, -(n as f32) * SHIFT_STEP])
}

/// The leg from `at` to the point after it, moved to where the hull passes: its two ends as
/// they should be, or none where it is clear already, is no level leg, or no move clears it.
fn fit_leg(route: &[Waypoint], points: &[P3], at: usize, ground: &dyn Ground) -> Option<(P3, P3)> {
    let (a, b) = (points[at], points[at + 1]);
    let movable = |i: usize| i > 0 && i + 1 < route.len() && route[i].kind == Kind::Ground;
    let walked = |i: usize| !matches!(route[i].kind, Kind::Drop(_));
    if !(movable(at) || movable(at + 1)) || !walked(at) || (a[2] - b[2]).abs() > LEVEL {
        return None;
    }
    let length = distance(a, b);
    if length <= f32::EPSILON || ground.clear(a, b) {
        return None;
    }
    let left = [-(b[1] - a[1]) / length, (b[0] - a[0]) / length];
    shifts().find_map(|by| {
        let place = |i: usize, p: P3| if movable(i) { moved(p, left, by) } else { p };
        let (to_a, to_b) = (place(at, a), place(at + 1, b));
        let reached = at == 0 || !walked(at - 1) || ground.clear(points[at - 1], to_a);
        let footed =
            (!movable(at) || ground.stands(to_a)) && (!movable(at + 1) || ground.stands(to_b));
        (footed && reached && ground.clear(to_a, to_b)).then_some((to_a, to_b))
    })
}

/// A drop's top moved to where the hull falls: the nearest such place along its opening and out
/// from it that the walk from `before` reaches; none where it falls already or nowhere does.
fn fit_drop(
    before: P3,
    top: P3,
    landing: f32,
    opening: Opening,
    ground: &dyn Ground,
) -> Option<P3> {
    if ground.falls(top, landing) {
        return None;
    }
    let along = [-opening.out[1], opening.out[0]];
    let across = (opening.half_width / PORTAL_STEP) as i32;
    let pushes = (PUSH_MOST / PUSH_STEP) as i32;
    let mut best: Option<(f32, P3)> = None;
    for step in -across..=across {
        let on_edge = moved(
            [opening.center[0], opening.center[1], top[2]],
            along,
            step as f32 * PORTAL_STEP,
        );
        for push in 0..=pushes {
            let place = moved(on_edge, opening.out, push as f32 * PUSH_STEP);
            let range = distance(place, top);
            if best.is_some_and(|(nearest, _)| nearest <= range) {
                continue;
            }
            if ground.falls(place, landing) && ground.clear(before, place) {
                best = Some((range, place));
            }
        }
    }
    best.map(|(_, place)| place)
}

/// The floor under `top` where it is no ledge above `low`: within [`LEVEL`] of it, as a stair
/// is. None where a ledge stands there, or nothing is known of the floor (the body does not fit
/// at `top`, or nothing lies under it that near).
fn floor_for_walking(top: P3, low: f32, ground: &dyn Ground) -> Option<f32> {
    ground
        .floor_below(top, top[2] - low + LEVEL)
        .filter(|floor| (floor - low).abs() <= LEVEL)
}

/// `route` with every climb onto no ledge made a walk across the ground. The mesh can hold an
/// area above the floor with nothing under it (a sliver in a doorway, laid on a door that has
/// since opened): the engine's path climbs onto it and drops off it, and its follower waits at
/// the foot for a ledge to climb. So where the floor under a climb's top is within a step of the
/// climb's foot, the climb is a walk and its top is on that floor, as is every point walked at
/// the top's height after it. The drop off it stays a drop: its follower takes one for done once
/// it stands at the landing's height.
pub fn level(route: &[Waypoint], ground: &dyn Ground) -> Vec<Waypoint> {
    let mut levelled = route.to_vec();
    for at in 0..levelled.len().saturating_sub(1) {
        if levelled[at].kind != Kind::Climb {
            continue;
        }
        let (foot, top) = (levelled[at].pos, levelled[at + 1].pos);
        if floor_for_walking(top, foot[2], ground).is_none() {
            continue;
        }
        levelled[at].kind = Kind::Ground;
        // what was walked up there is walked down here
        let walked = levelled[at + 1..]
            .iter_mut()
            .take_while(|waypoint| (waypoint.pos[2] - top[2]).abs() < 1.0)
            .take_while(|waypoint| waypoint.kind == Kind::Ground);
        for waypoint in walked {
            if let Some(floor) = floor_for_walking(waypoint.pos, foot[2], ground) {
                waypoint.pos[2] = floor;
            }
        }
    }
    levelled
}

/// `route` as the body `ground` answers for walks it: levelled ([`level`]), then each point where
/// it fits ([`fit`]).
pub fn lay(route: &[Waypoint], ground: &dyn Ground) -> Vec<Waypoint> {
    let levelled = level(route, ground);
    let points = fit(&levelled, ground);
    levelled
        .iter()
        .zip(points)
        .map(|(waypoint, pos)| Waypoint {
            pos,
            kind: waypoint.kind,
        })
        .collect()
}

/// Where each point of `route` should be for the body `ground` answers for: see the module.
pub fn fit(route: &[Waypoint], ground: &dyn Ground) -> Vec<P3> {
    let mut points: Vec<P3> = route.iter().map(|waypoint| waypoint.pos).collect();
    for at in 0..route.len().saturating_sub(1) {
        if let Some((a, b)) = fit_leg(route, &points, at, ground) {
            points[at] = a;
            points[at + 1] = b;
        }
        let Kind::Drop(opening) = route[at].kind else {
            continue;
        };
        if at == 0 {
            continue;
        }
        let landing = points[at + 1][2];
        if let Some(top) = fit_drop(points[at - 1], points[at], landing, opening, ground) {
            points[at] = top;
            points[at + 1] = [top[0], top[1], landing];
        }
    }
    points
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A flat world: walls as boxes over the ground (x0, y0, x1, y1) that stop a hull `half`
    /// wide either side, and holes (boxes with no floor, their bottom at a height).
    struct Flat {
        half: f32,
        walls: Vec<[f32; 4]>,
        holes: Vec<([f32; 4], f32)>,
        /// Ledges: boxes over the ground, their tops at a height, which a hull stands on as
        /// soon as any of it is over one.
        ledges: Vec<([f32; 4], f32)>,
    }

    /// Half the width of the probe a floor is looked for with.
    const PROBE: f32 = 8.0;

    impl Flat {
        fn hits(&self, p: P3) -> bool {
            self.walls.iter().any(|w| {
                p[0] + self.half > w[0]
                    && p[0] - self.half < w[2]
                    && p[1] + self.half > w[1]
                    && p[1] - self.half < w[3]
            })
        }

        fn hole_at(&self, p: P3) -> Option<f32> {
            // the whole hull over the hole
            self.holes
                .iter()
                .find(|(h, _)| {
                    p[0] - self.half >= h[0]
                        && p[0] + self.half <= h[2]
                        && p[1] - self.half >= h[1]
                        && p[1] + self.half <= h[3]
                })
                .map(|(_, bottom)| *bottom)
        }
    }

    impl Ground for Flat {
        fn clear(&self, from: P3, to: P3) -> bool {
            let steps = (distance(from, to) / 2.0).ceil().max(1.0) as usize;
            (0..=steps).all(|i| {
                let t = i as f32 / steps as f32;
                !self.hits([
                    from[0] + (to[0] - from[0]) * t,
                    from[1] + (to[1] - from[1]) * t,
                    from[2],
                ])
            })
        }

        fn stands(&self, at: P3) -> bool {
            self.hole_at(at).is_none()
        }

        fn falls(&self, top: P3, landing: f32) -> bool {
            !self.hits(top) && self.hole_at(top) == Some(landing)
        }

        fn floor_below(&self, at: P3, depth: f32) -> Option<f32> {
            let over = |b: &[f32; 4]| {
                at[0] + PROBE > b[0]
                    && at[0] - PROBE < b[2]
                    && at[1] + PROBE > b[1]
                    && at[1] - PROBE < b[3]
            };
            let ledge = self
                .ledges
                .iter()
                .filter(|(ledge, _)| over(ledge))
                .map(|(_, top)| *top)
                .fold(f32::NEG_INFINITY, f32::max);
            let floor = ledge.max(self.hole_at(at).unwrap_or(0.0));
            let fits = !self.walls.iter().any(over);
            (fits && floor <= at[2] && at[2] - floor <= depth).then_some(floor)
        }
    }

    fn ground(pos: P3) -> Waypoint {
        Waypoint {
            pos,
            kind: Kind::Ground,
        }
    }

    fn route(points: &[P3]) -> Vec<Waypoint> {
        points.iter().copied().map(ground).collect()
    }

    /// A wall along x = 100 with a doorway from y = -55 to y = 55, for a hull 48 wide.
    fn doorway() -> Flat {
        Flat {
            half: 24.0,
            walls: vec![[98.0, -500.0, 102.0, -55.0], [98.0, 55.0, 102.0, 500.0]],
            holes: vec![],
            ledges: vec![],
        }
    }

    #[test]
    fn test_fit_leaves_a_route_that_is_clear_as_it_is() {
        let points = [
            [0.0, 0.0, 0.0],
            [60.0, 0.0, 0.0],
            [140.0, 0.0, 0.0],
            [300.0, 0.0, 0.0],
        ];
        assert_eq!(fit(&route(&points), &doorway()), points);
    }

    #[test]
    fn test_fit_moves_a_leg_through_a_jamb_into_the_doorway() {
        // the mesh's crossing lies 10 inside the jamb: the hull needs y within 31 of the middle
        let points = [
            [0.0, 65.0, 0.0],
            [60.0, 65.0, 0.0],
            [140.0, 65.0, 0.0],
            [300.0, 65.0, 0.0],
        ];
        let fitted = fit(&route(&points), &doorway());
        assert_eq!(fitted[0], points[0], "where it stands");
        assert_eq!(fitted[3], points[3], "where it is going");
        assert_eq!(
            fitted[1],
            [60.0, 25.0, 0.0],
            "the least that clears: five steps of 8"
        );
        assert_eq!(fitted[2], [140.0, 25.0, 0.0], "both ends together");
        let world = doorway();
        assert!(world.clear(fitted[1], fitted[2]));
    }

    #[test]
    fn test_fit_takes_no_move_that_blocks_the_leg_before() {
        // a pillar beside the way in: the only side the leg clears on is the pillar's
        let mut world = doorway();
        world.walls = vec![[98.0, -500.0, 102.0, 55.0], [98.0, 200.0, 102.0, 500.0]];
        world.walls.push([20.0, 100.0, 40.0, 190.0]);
        let points = [
            [0.0, 65.0, 0.0],
            [60.0, 65.0, 0.0],
            [140.0, 65.0, 0.0],
            [300.0, 65.0, 0.0],
        ];
        let fitted = fit(&route(&points), &world);
        let moved_first = fitted[1] != points[1];
        assert!(
            !moved_first || world.clear(fitted[0], fitted[1]),
            "a moved end is one the leg before reaches"
        );
    }

    #[test]
    fn test_fit_never_moves_the_first_or_the_last_point() {
        let points = [[60.0, 65.0, 0.0], [140.0, 65.0, 0.0]];
        assert_eq!(fit(&route(&points), &doorway()), points);
    }

    #[test]
    fn test_fit_leaves_a_stair_alone() {
        let points = [
            [0.0, 65.0, 0.0],
            [60.0, 65.0, 0.0],
            [140.0, 65.0, 40.0],
            [300.0, 65.0, 40.0],
        ];
        assert_eq!(fit(&route(&points), &doorway()), points);
    }

    #[test]
    fn test_fit_leaves_what_is_climbed_where_it_is() {
        let mut way = route(&[
            [0.0, 65.0, 0.0],
            [60.0, 65.0, 0.0],
            [140.0, 65.0, 0.0],
            [300.0, 65.0, 0.0],
        ]);
        way[1].kind = Kind::Fixed;
        way[2].kind = Kind::Fixed;
        let fitted = fit(&way, &doorway());
        assert_eq!(fitted[1], way[1].pos);
        assert_eq!(fitted[2], way[2].pos);
    }

    #[test]
    fn test_fit_takes_no_move_onto_no_floor() {
        // the open side of the leg is a pit: the leg stays where the engine laid it
        let mut world = doorway();
        world.holes = vec![([0.0, -200.0, 300.0, 60.0], -100.0)];
        let points = [
            [0.0, 65.0, 0.0],
            [60.0, 65.0, 0.0],
            [140.0, 65.0, 0.0],
            [300.0, 65.0, 0.0],
        ];
        assert_eq!(fit(&route(&points), &world), points);
    }

    /// A ledge whose edge runs along y = 0 from x = -200 to 200, open below only from x = 60
    /// to 160 and y = 10 to 110: 188 down.
    fn ledge() -> (Flat, Opening) {
        let world = Flat {
            half: 24.0,
            walls: vec![],
            holes: vec![([60.0, 10.0, 160.0, 110.0], -188.0)],
            ledges: vec![],
        };
        let opening = Opening {
            center: [0.0, 0.0, 0.0],
            half_width: 200.0,
            out: [0.0, 1.0],
        };
        (world, opening)
    }

    fn drop_route(top: P3, opening: Opening) -> Vec<Waypoint> {
        vec![
            ground([0.0, -300.0, 0.0]),
            ground([0.0, -100.0, 0.0]),
            Waypoint {
                pos: top,
                kind: Kind::Drop(opening),
            },
            Waypoint {
                pos: [top[0], top[1], -188.0],
                kind: Kind::Fixed,
            },
            ground([0.0, 300.0, -188.0]),
        ]
    }

    #[test]
    fn test_fit_leaves_a_drop_that_falls_where_it_is() {
        let (world, opening) = ledge();
        let way = drop_route([110.0, 60.0, 0.0], opening);
        let fitted = fit(&way, &world);
        assert_eq!(fitted[2], [110.0, 60.0, 0.0]);
        assert_eq!(fitted[3], [110.0, 60.0, -188.0]);
    }

    #[test]
    fn test_fit_moves_a_drop_over_floor_to_where_the_hull_falls() {
        let (world, opening) = ledge();
        // laid over floor, 100 from the opening below
        let way = drop_route([-40.0, 30.0, 0.0], opening);
        let fitted = fit(&way, &world);
        assert!(world.falls(fitted[2], -188.0), "{:?}", fitted[2]);
        assert_eq!(
            fitted[3],
            [fitted[2][0], fitted[2][1], -188.0],
            "its landing under it"
        );
        assert_eq!(fitted[2], [88.0, 40.0, 0.0], "the nearest place that falls");
        assert_eq!(fitted[1], way[1].pos, "the walk to it stays");
    }

    #[test]
    fn test_fit_leaves_a_drop_no_place_falls_from() {
        let (mut world, opening) = ledge();
        world.holes.clear();
        let way = drop_route([-40.0, 30.0, 0.0], opening);
        let fitted = fit(&way, &world);
        assert_eq!(fitted[2], way[2].pos);
        assert_eq!(fitted[3], way[3].pos);
    }

    #[test]
    fn test_fit_takes_no_drop_the_walk_does_not_reach() {
        let (mut world, opening) = ledge();
        // a wall between the walk and the opening below
        world.walls = vec![[30.0, -200.0, 34.0, 400.0]];
        let way = drop_route([-40.0, 30.0, 0.0], opening);
        assert_eq!(fit(&way, &world)[2], way[2].pos);
    }

    /// Open ground, with whatever ledges stand on it.
    fn open_ground(ledges: Vec<([f32; 4], f32)>) -> Flat {
        Flat {
            half: 24.0,
            walls: vec![],
            holes: vec![],
            ledges,
        }
    }

    /// A walk east that the mesh takes up onto something `rise` high at x = 120 and down off it
    /// at x = 125: the climb's foot, its top, the drop's top, its landing.
    fn over_a_sill(rise: f32) -> Vec<Waypoint> {
        let opening = Opening {
            center: [125.0, 0.0, rise],
            half_width: 50.0,
            out: [1.0, 0.0],
        };
        vec![
            ground([0.0, 0.0, 0.0]),
            Waypoint {
                pos: [100.0, 0.0, 0.0],
                kind: Kind::Climb,
            },
            ground([120.0, 0.0, rise]),
            Waypoint {
                pos: [125.0, 0.0, rise],
                kind: Kind::Drop(opening),
            },
            Waypoint {
                pos: [125.0, 0.0, 0.0],
                kind: Kind::Fixed,
            },
            ground([300.0, 0.0, 0.0]),
        ]
    }

    #[test]
    fn test_level_a_climb_onto_no_ledge_is_walked_across_the_floor() {
        // the mesh has a sliver 19 up in a doorway; nothing stands there
        let way = over_a_sill(19.0);
        let levelled = level(&way, &open_ground(vec![]));
        assert_eq!(levelled[1].kind, Kind::Ground, "nothing is climbed");
        assert_eq!(levelled[1].pos, [100.0, 0.0, 0.0], "the foot stays");
        assert_eq!(levelled[2].pos, [120.0, 0.0, 0.0], "the top, on the floor");
        assert_eq!(levelled[3..], way[3..], "the drop off it is the follower's");
    }

    #[test]
    fn test_level_puts_what_is_walked_at_the_tops_height_on_the_floor_too() {
        let mut way = over_a_sill(19.0);
        way.insert(3, ground([122.0, 0.0, 19.0]));
        let levelled = level(&way, &open_ground(vec![]));
        assert_eq!(levelled[3].pos, [122.0, 0.0, 0.0]);
        assert_eq!(levelled[4], way[4], "up to the drop");
    }

    #[test]
    fn test_level_leaves_a_climb_onto_a_ledge_and_the_drop_off_it() {
        let world = open_ground(vec![([110.0, -50.0, 126.0, 50.0], 40.0)]);
        let way = over_a_sill(40.0);
        assert_eq!(level(&way, &world), way);
    }

    #[test]
    fn test_level_leaves_a_climb_whose_top_is_in_a_wall() {
        // a wall where the top is: nothing is known of the floor there
        let mut world = open_ground(vec![]);
        world.walls = vec![[110.0, -10.0, 130.0, 10.0]];
        let way = over_a_sill(19.0);
        assert_eq!(level(&way, &world)[1].kind, Kind::Climb);
    }

    #[test]
    fn test_lay_levels_then_fits() {
        // the sill lies in a doorway's jamb: levelled, its leg is moved into the doorway
        let mut world = doorway();
        world.walls = vec![[108.0, -500.0, 112.0, -55.0], [108.0, 55.0, 112.0, 500.0]];
        let mut way = over_a_sill(19.0);
        for waypoint in &mut way {
            waypoint.pos[1] = 65.0;
        }
        let laid = lay(&way, &world);
        assert_eq!(laid[1].kind, Kind::Ground);
        assert_eq!(laid[0].pos, way[0].pos, "where it stands");
        assert!(world.clear(laid[1].pos, laid[2].pos), "{laid:?}");
        assert!(laid[2].pos[1] < 65.0, "moved into the doorway: {laid:?}");
    }
}
