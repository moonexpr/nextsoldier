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
    /// Climbed to, on a ladder, a drop's landing: never moved for a leg.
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
    }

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
}
