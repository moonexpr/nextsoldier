use super::*;
use std::cell::{Cell, RefCell};

const MASK: u32 = 7;
const CLEAR: Swept = Swept {
    hit: false,
    start_solid: false,
    end_z: 0.0,
};
const STOPPED: Swept = Swept { hit: true, ..CLEAR };
const IN_SOLID: Swept = Swept {
    start_solid: true,
    ..STOPPED
};

impl<F: Fn(&Sweep) -> Swept> Brushes for F {
    fn sweep(&self, sweep: &Sweep) -> Swept {
        self(sweep)
    }
}

/// A flat area.
fn area(id: u32, low: [f32; 2], high: [f32; 2], z: f32) -> Area {
    Area {
        id,
        attributes: 0,
        nw: [low[0], low[1], z],
        se: [high[0], high[1], z],
        ne_z: z,
        sw_z: z,
        center: [(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0, z],
    }
}

/// Flat areas 100 wide in a row along x, each joined to the next both ways, from id 1.
fn row(count: u32) -> Vec<(Area, [Vec<u32>; SIDES])> {
    (1..=count)
        .map(|id| {
            let x = (id - 1) as f32 * 100.0;
            let east = (id < count).then_some(id + 1).into_iter().collect();
            let west = (id > 1).then(|| id - 1).into_iter().collect();
            let sides = [vec![], east, vec![], west];
            (area(id, [x, 0.0], [x + 100.0, 100.0], 0.0), sides)
        })
        .collect()
}

fn hull(x: f32, y: f32, height: f32) -> Hull {
    Hull {
        mins: [-x, -y, 0.0],
        maxs: [x, y, height],
        mask: MASK,
        crouch_height: None,
        climb: None,
    }
}

const SOLDIER: Hull = Hull {
    mins: [-24.0, -24.0, 0.0],
    maxs: [24.0, 24.0, 82.0],
    mask: MASK,
    crouch_height: None,
    climb: None,
};

/// A room with a solid floor up to `top` and a ceiling at `ceiling`.
fn room(top: f32, ceiling: f32) -> impl Fn(&Sweep) -> Swept {
    move |sweep| {
        let z = sweep.from[2];
        if z + sweep.mins[2] < top || z + sweep.maxs[2] > ceiling {
            return IN_SOLID;
        }
        let rest = top - sweep.mins[2];
        if sweep.to[2] < z && rest > sweep.to[2] {
            return Swept {
                end_z: rest,
                ..STOPPED
            };
        }
        CLEAR
    }
}

/// Every area and link of the mesh measured.
fn warm(clearances: &mut Clearances, brushes: &dyn Brushes) {
    clearances.measure(brushes, &mut || false);
    assert_eq!(clearances.left(), 0);
}

/// One area, and whether the hull stands in it.
fn fits(hull: Hull, area: Area, brushes: &dyn Brushes) -> bool {
    hull.fits_area(&area, brushes)
}

// What a body clears ------------------------------------------------------------------

#[test]
fn test_fits_area_sweeps_the_hull_above_a_step_in_the_middle_of_the_area() {
    let swept = RefCell::new(Vec::new());
    let brushes = |sweep: &Sweep| {
        swept.borrow_mut().push(*sweep);
        CLEAR
    };
    assert!(fits(
        hull(10.0, 8.0, 64.0),
        area(1, [0.0; 2], [100.0; 2], 5.0),
        &brushes
    ));
    let at = [50.0, 50.0, 6.0];
    assert_eq!(
        swept.take(),
        [Sweep {
            from: at,
            to: at,
            mins: [-10.0, -8.0, STEP_HEIGHT as f32],
            maxs: [10.0, 8.0, 64.0],
            mask: MASK,
        }]
    );
}

#[test]
fn test_fits_area_is_refused_by_the_world_not_by_the_areas_extent() {
    let body = hull(10.0, 8.0, 64.0);
    let blocked_at_20 = |sweep: &Sweep| {
        if sweep.from[0] == 20.0 {
            IN_SOLID
        } else {
            CLEAR
        }
    };
    let narrow = area(2, [0.0; 2], [19.0, 100.0], 0.0);
    assert!(fits(body, narrow, &blocked_at_20), "narrower than the body");
    let in_solid = area(3, [10.0, 0.0], [30.0, 100.0], 0.0);
    assert!(!fits(body, in_solid, &blocked_at_20));
}

#[test]
fn test_fits_area_rides_a_stair_with_room_for_its_head() {
    let step = STEP_HEIGHT as f32;
    let stair = area(1, [0.0; 2], [100.0; 2], 0.0);
    assert!(fits(SOLDIER, stair, &room(step + 8.0, 1000.0)));
    assert!(!fits(SOLDIER, stair, &room(step + 8.0, 82.0 + step / 2.0)));
}

#[test]
fn test_fits_area_crouches_in_a_crouch_area_only() {
    let low_ceiling = |sweep: &Sweep| if sweep.maxs[2] > 36.0 { STOPPED } else { CLEAR };
    let open = area(1, [0.0; 2], [100.0; 2], 0.0);
    let low = Area {
        attributes: NAV_MESH_CROUCH,
        ..open
    };
    let standing = hull(10.0, 10.0, 72.0);
    let crouching = Hull {
        crouch_height: Some(36.0),
        ..standing
    };
    assert!(fits(crouching, low, &low_ceiling));
    assert!(!fits(crouching, open, &low_ceiling), "it stands there");
    assert!(!fits(standing, low, &low_ceiling), "it does not crouch");
}

/// Whether the hull crosses the first link of two areas side by side, and the one back.
fn crossings(hull: Hull, areas: [Area; 2], brushes: &dyn Brushes) -> (bool, bool) {
    let [from, to] = areas;
    (
        hull.crosses_link(&from, &to, 1, brushes),
        hull.crosses_link(&to, &from, 3, brushes),
    )
}

fn pair() -> [Area; 2] {
    let areas = row(2);
    [areas[0].0, areas[1].0]
}

#[test]
fn test_crosses_link_takes_the_hull_through_an_opening_it_fits() {
    // an opening from y 42 to 58 across the link
    let opening = |sweep: &Sweep| {
        let across = sweep.from[0] != sweep.to[0];
        let (low, high) = (sweep.from[1] + sweep.mins[1], sweep.from[1] + sweep.maxs[1]);
        if across && (low < 42.0 || high > 58.0) {
            STOPPED
        } else {
            CLEAR
        }
    };
    let crosses = |half| crossings(hull(10.0, half, 64.0), pair(), &opening);
    assert_eq!(crosses(8.0), (true, true));
    assert_eq!(crosses(16.0), (false, false));
}

#[test]
fn test_crosses_link_is_level_at_the_higher_floor() {
    let areas = [
        area(1, [0.0; 2], [100.0; 2], 0.0),
        area(2, [100.0, 0.0], [200.0, 100.0], 24.0),
    ];
    let level = |sweep: &Sweep| {
        assert_eq!((sweep.from[2], sweep.to[2]), (25.0, 25.0));
        CLEAR
    };
    assert_eq!(
        crossings(hull(10.0, 8.0, 64.0), areas, &level),
        (true, true)
    );
}

#[test]
fn test_crosses_link_crouches_where_either_end_is_a_crouch_area() {
    let low_ceiling = |sweep: &Sweep| if sweep.maxs[2] > 36.0 { STOPPED } else { CLEAR };
    let body = Hull {
        crouch_height: Some(36.0),
        ..hull(10.0, 10.0, 72.0)
    };
    let [open, mut low] = pair();
    assert_eq!(crossings(body, [open, low], &low_ceiling), (false, false));
    low.attributes = NAV_MESH_CROUCH;
    assert_eq!(crossings(body, [open, low], &low_ceiling), (true, true));
}

#[test]
fn test_crosses_link_rides_a_stair_with_room_for_its_head() {
    let step = STEP_HEIGHT as f32;
    let stair = room(step + 8.0, 1000.0);
    assert_eq!(crossings(SOLDIER, pair(), &stair), (true, true));
    let low = room(step + 8.0, 82.0 + step / 2.0);
    assert_eq!(crossings(SOLDIER, pair(), &low), (false, false));
}

/// An obstacle `height` high across the link of two areas 40 apart.
fn obstacle(height: f32) -> impl Fn(&Sweep) -> Swept {
    move |sweep| {
        let low = sweep.from[0].min(sweep.to[0]) + sweep.mins[0];
        let high = sweep.from[0].max(sweep.to[0]) + sweep.maxs[0];
        let across = high > 45.0 && low < 55.0;
        if sweep.to[2] < sweep.from[2] {
            let end_z = if across { height } else { 0.0 };
            if sweep.from[2] + sweep.mins[2] < end_z {
                return IN_SOLID;
            }
            return Swept { end_z, ..STOPPED };
        }
        let bottom = sweep.from[2].min(sweep.to[2]) + sweep.mins[2];
        if across && bottom < height {
            STOPPED
        } else {
            CLEAR
        }
    }
}

#[test]
fn test_crosses_link_climbs_no_higher_than_the_body_does() {
    let from = area(1, [0.0; 2], [30.0, 100.0], 0.0);
    let to = area(2, [70.0, 0.0], [100.0; 2], 0.0);
    let walks = hull(10.0, 10.0, 72.0);
    let climbs = Hull {
        climb: Some(64.0),
        ..walks
    };
    let crosses = |body: Hull, height| body.crosses_link(&from, &to, 1, &obstacle(height));
    assert!(!crosses(walks, 64.0));
    assert!(crosses(climbs, 64.0));
    assert!(!crosses(climbs, 96.0));
}

#[test]
fn test_z_at_is_the_floor_between_the_corners() {
    let slope = Area {
        nw: [0.0, 0.0, 0.0],
        se: [100.0, 200.0, 30.0],
        ne_z: 10.0,
        sw_z: 20.0,
        ..area(1, [0.0; 2], [100.0, 200.0], 0.0)
    };
    assert_eq!(slope.z_at(50.0, 0.0), 5.0, "half way along the north");
    assert_eq!(slope.z_at(50.0, 100.0), 15.0, "the middle");
    assert_eq!(slope.z_at(-10.0, 300.0), 20.0, "held to the extent");
    let flat = Area {
        se: [0.0, 200.0, 30.0],
        ..slope
    };
    assert_eq!(flat.z_at(0.0, 100.0), 10.0, "no width: the engine's word");
}

#[test]
fn test_crossing_lines_go_outward_from_the_middle_and_end_at_the_overlaps_ends() {
    let [from, mut to] = pair();
    (to.nw[1], to.se[1]) = (90.0, 190.0);
    let lines: Vec<Line> = crossing_lines(&from, &to, 1).collect();
    let along: Vec<f64> = lines.iter().map(|line| line[0][1]).collect();
    assert_eq!(along, [95.0, 99.0, 91.0, 100.0, 90.0]);
    assert!(
        lines.iter().all(|l| l[0][0] == 50.0 && l[1][0] == 108.0),
        "from within the area left, no further than its middle, to within the one entered"
    );
}

#[test]
fn test_crossing_lines_of_edges_that_do_not_overlap_run_at_the_nearer_end() {
    let [from, mut to] = pair();
    (to.nw[1], to.se[1]) = (120.0, 220.0);
    let along = |to: &Area| -> Vec<f64> {
        crossing_lines(&from, to, 1)
            .map(|line| line[0][1])
            .collect()
    };
    assert_eq!(along(&to), [100.0]);
    (to.nw[1], to.se[1]) = (-120.0, -20.0);
    assert_eq!(along(&to), [0.0]);
}

// A section of a map ------------------------------------------------------------------

/// What a Lua table of numbers and tables holds.
enum Value {
    Number(f32),
    List(Vec<Value>),
}

impl Value {
    fn number(&self) -> f32 {
        match self {
            Value::Number(number) => *number,
            Value::List(_) => panic!("a number is wanted"),
        }
    }

    fn list(&self) -> &[Value] {
        match self {
            Value::List(values) => values,
            Value::Number(_) => panic!("a list is wanted"),
        }
    }

    /// The table opening at the front of `text`, and what comes after it.
    fn read(text: &str) -> (Value, &str) {
        let Some(mut rest) = text.strip_prefix('{') else {
            let end = text.find([',', '}', ' ', '\n']).unwrap_or(text.len());
            let number = text[..end].parse().expect("a number");
            return (Value::Number(number), &text[end..]);
        };
        let mut values = Vec::new();
        loop {
            rest = rest.trim_start_matches([',', ' ', '\n', '\t']);
            if let Some(after) = rest.strip_prefix('}') {
                return (Value::List(values), after);
            }
            let (value, after) = Value::read(rest);
            values.push(value);
            rest = after;
        }
    }
}

/// A world of solid columns `cell` wide from (x, y), by row then column: each cell's solids from
/// the top, a top and its bottom, the lowest a top alone.
struct Columns {
    cell: f32,
    x: f32,
    y: f32,
    rows: Vec<Vec<Vec<f32>>>,
}

impl Columns {
    /// The cells whose centres stand under the span, each measured where it was sampled, or the
    /// nearest when it is narrower than a cell.
    fn cells(&self, low: f32, high: f32, origin: f32) -> std::ops::RangeInclusive<i32> {
        let first = ((low - origin) / self.cell - 0.5).ceil() as i32;
        let last = ((high - origin) / self.cell - 0.5).floor() as i32;
        if first <= last {
            return first..=last;
        }
        let nearest = (((low + high) / 2.0 - origin) / self.cell).floor() as i32;
        nearest..=nearest
    }

    /// The solids under a box's footprint at (x, y): each a top and a bottom.
    fn solids(&self, x: f32, y: f32, sweep: &Sweep) -> Vec<(f32, f32)> {
        let mut solids = Vec::new();
        for row in self.cells(y + sweep.mins[1], y + sweep.maxs[1], self.y) {
            for col in self.cells(x + sweep.mins[0], x + sweep.maxs[0], self.x) {
                let cell = usize::try_from(row)
                    .ok()
                    .zip(usize::try_from(col).ok())
                    .and_then(|(row, col)| self.rows.get(row)?.get(col));
                for solid in cell.into_iter().flat_map(|spans| spans.chunks(2)) {
                    solids.push((solid[0], *solid.get(1).unwrap_or(&f32::NEG_INFINITY)));
                }
            }
        }
        solids
    }

    fn blocked(&self, x: f32, y: f32, z: f32, sweep: &Sweep) -> bool {
        self.solids(x, y, sweep)
            .iter()
            .any(|&(top, bottom)| z + sweep.mins[2] < top && z + sweep.maxs[2] > bottom)
    }
}

impl Brushes for Columns {
    /// A box swept straight down or level, as a body's clearance sweeps it.
    fn sweep(&self, sweep: &Sweep) -> Swept {
        let ([x, y, z], to) = (sweep.from, sweep.to);
        if self.blocked(x, y, z, sweep) {
            return IN_SOLID;
        }
        if to[2] < z {
            let end_z = self
                .solids(x, y, sweep)
                .iter()
                .map(|(top, _)| top - sweep.mins[2])
                .filter(|rest| *rest <= z)
                .fold(to[2], f32::max);
            return Swept {
                hit: end_z > to[2],
                start_solid: false,
                end_z,
            };
        }
        let way = [to[0] - x, to[1] - y];
        let steps = (way[0].hypot(way[1]) / 8.0).ceil() as i32;
        let stopped = (1..=steps).any(|i| {
            let share = i as f32 / steps as f32;
            self.blocked(x + way[0] * share, y + way[1] * share, z, sweep)
        });
        if stopped {
            STOPPED
        } else {
            CLEAR
        }
    }
}

/// A flat floor at height 0 with a crate `height` high standing on it from x = 112 on.
fn crate_floor(height: f32) -> Columns {
    let cells = (0..=60).map(|col| vec![if col * 4 >= 112 { height } else { 0.0 }]);
    Columns {
        cell: 4.0,
        x: 0.0,
        y: -120.0,
        rows: vec![cells.collect(); 61],
    }
}

#[test]
fn test_crosses_link_steps_up_a_step_and_no_more() {
    let from = area(1, [50.0, -50.0], [100.0, 50.0], 0.0);
    let to = area(2, [100.0, -50.0], [200.0, 50.0], 0.0);
    let step = STEP_HEIGHT as f32;
    let high = crate_floor(2.0 * step + 8.0);
    assert!(!SOLDIER.crosses_link(&from, &to, 1, &high));
    assert!(fits(SOLDIER, to, &high), "though it fits on top of it");
    assert!(SOLDIER.crosses_link(&from, &to, 1, &crate_floor(step)));
}

#[test]
fn test_crosses_link_steps_off_a_ledge_and_on_under_a_beam() {
    let from = area(1, [0.0, -50.0], [100.0, 50.0], 64.0);
    let to = area(2, [200.0, -50.0], [300.0, 50.0], 0.0);
    // the ledge up to x = 100; a beam from x = 192 on, too low to pass at the ledge's height
    let cells = (0..=80).map(|col| match col * 4 {
        x if x < 100 => vec![64.0],
        x if x < 192 => vec![0.0],
        _ => vec![300.0, 100.0, 0.0],
    });
    let world = Columns {
        cell: 4.0,
        x: 0.0,
        y: -120.0,
        rows: vec![cells.collect(); 61],
    };
    assert!(SOLDIER.crosses_link(&from, &to, 1, &world));
    assert!(!SOLDIER.crosses_link(&to, &from, 3, &world), "not back up");
}

#[test]
fn test_rest_is_nowhere_when_something_solid_stands_where_the_drop_begins() {
    let room = room(10.0, 50.0);
    let body = Body::new(&SOLDIER, false, &room);
    assert_eq!(body.rest([0.0; 2], 49.5, 0.0), None, "in the ceiling");
    assert_eq!(body.rest([0.0; 2], 40.0, 0.0), Some(10.0));
    assert_eq!(body.rest([0.0; 2], 40.0, 20.0), Some(20.0), "no further");
}

/// The bridge at cp_5gorge's point B, as captured: a gorge floor sloping up to both sides, under
/// a deck about 134 above it and on piers, its ends meeting the slopes.
struct Bridge {
    world: Columns,
    mesh: Mesh,
}

const GORGE_EAST: u32 = 15844;
const GORGE_WEST: u32 = 1575;
const DECK: u32 = 15286;
const UNDER_NORTH: u32 = 15268;
const UNDER_SOUTH: u32 = 16965;
/// The slope against the deck's side, where the mesh links up to a deck too high to climb, and
/// the one further along that meets it within a jump.
const BESIDE_THE_DECK: u32 = 15838;
const DECK_ONRAMP: u32 = 15839;

impl Bridge {
    fn captured() -> Bridge {
        const SECTION: &str = include_str!("cp_5gorge_bridge.lua");
        let table = |name: &str| {
            let (_, after) = SECTION.split_once(name).expect("the section names it");
            Value::read(after.trim_start()).0
        };
        let numbers = |value: &Value| value.list().iter().map(Value::number).collect();
        let rows = table("columns =")
            .list()
            .iter()
            .map(|row| row.list().iter().map(numbers).collect())
            .collect();
        let areas = table("areas =")
            .list()
            .iter()
            .map(|row| {
                let row = row.list();
                let at = |i: usize| row[i].number();
                let (low, high) = ([at(1), at(2)], [at(3), at(4)]);
                let mut area = area(at(0) as u32, low, high, 0.0);
                (area.nw[2], area.ne_z, area.se[2], area.sw_z) = (at(5), at(6), at(7), at(8));
                area.center[2] = (at(5) + at(7)) / 2.0;
                area.attributes = at(9) as u32;
                let side = |i: usize| -> Vec<u32> {
                    let ids: Vec<f32> = numbers(&row[10].list()[i]);
                    ids.into_iter().map(|id| id as u32).collect()
                };
                (area, [side(0), side(1), side(2), side(3)])
            })
            .collect::<Vec<_>>();
        // the section's links out of it lead to areas it does not have
        let inside: Vec<u32> = areas.iter().map(|(area, _)| area.id).collect();
        let areas = areas
            .into_iter()
            .map(|(area, sides)| {
                let kept = |ids: Vec<u32>| ids.into_iter().filter(|id| inside.contains(id));
                (area, sides.map(|ids| kept(ids).collect()))
            })
            .collect();
        Bridge {
            world: Columns {
                cell: 32.0,
                x: -6880.0,
                y: 3680.0,
                rows,
            },
            mesh: Mesh::new(areas).expect("the section is a mesh"),
        }
    }

    /// The bridge's clearances with `hull`'s measured over all of it.
    fn measured(&self, hull: Hull) -> (Clearances, HullId) {
        let mut clearances = Clearances::default();
        let hull = clearances.of(hull);
        clearances.read(self.mesh.clone());
        warm(&mut clearances, &self.world);
        (clearances, hull)
    }

    /// The height a link changes by, edge to edge at the middle of the overlap, as the engine's
    /// `ComputeAdjacentConnectionHeightChange` has it.
    fn rise(&self, link: &Link) -> f64 {
        let (from, to) = (
            &self.mesh.areas[link.from as usize],
            &self.mesh.areas[link.to as usize],
        );
        let portal = |area: &Area, other: &Area, side: u8| {
            let middle = |axis: usize| {
                let (low, high) = (
                    area.nw[axis].max(other.nw[axis]),
                    area.se[axis].min(other.se[axis]),
                );
                f64::from((low + high) / 2.0)
            };
            let edge = |axis: usize| {
                let onward = side == 1 || side == 2;
                f64::from(if onward { area.se[axis] } else { area.nw[axis] })
            };
            if side % 2 == 0 {
                area.z_at(middle(0), edge(1))
            } else {
                area.z_at(edge(0), middle(1))
            }
        };
        portal(to, from, (link.side + 2) % 4) - portal(from, to, link.side)
    }

    fn walkable(&self, link: &Link) -> bool {
        use crate::nb_locomotion::path_cost::Limits;
        Limits {
            jump_height: 72.0,
            death_drop_height: 1000.0,
        }
        .walkable(self.rise(link))
    }

    /// Every area a body reaches from GORGE_EAST over what it fits through and climbs.
    fn reached(&self, hull: Hull) -> Vec<u32> {
        let (mut clearances, hull) = self.measured(hull);
        let start = self.mesh.place(GORGE_EAST).expect("it is in the section");
        let (mut seen, mut open) = (vec![start], vec![start]);
        while let Some(at) = open.pop() {
            for link in self.mesh.links.iter().filter(|l| l.from as usize == at) {
                let to = link.to as usize;
                let (from_id, to_id) = (self.mesh.areas[at].id, self.mesh.areas[to].id);
                if !seen.contains(&to)
                    && clearances.admits(hull, from_id, to_id, true)
                    && self.walkable(link)
                {
                    seen.push(to);
                    open.push(to);
                }
            }
        }
        seen.into_iter().map(|at| self.mesh.areas[at].id).collect()
    }

    fn link(&self, from: u32, to: u32) -> &Link {
        let place = |id| self.mesh.place(id).expect("it is in the section");
        let at = self.mesh.link(place(from), place(to));
        &self.mesh.links[at.expect("they are linked")]
    }
}

// The path follower tool's bodies, by model.
fn small_bodies() -> [Hull; 3] {
    [
        hull(13.0, 13.0, 72.0),
        hull(19.3, 16.6, 83.1),
        hull(34.5, 16.0, 54.4),
    ]
}
fn hatman() -> Hull {
    hull(25.6, 38.2, 138.5)
}
fn merasmus() -> Hull {
    hull(92.8, 49.7, 190.4)
}
fn tank() -> Hull {
    hull(117.4, 79.2, 176.2)
}

#[test]
fn test_measure_a_bridge_says_who_fits_under_its_deck() {
    let bridge = Bridge::captured();
    let small = small_bodies().map(|body| (body, true));
    let big = [hatman(), merasmus(), tank()].map(|body| (body, false));
    for (body, under) in small.into_iter().chain(big) {
        let (clearances, hull) = bridge.measured(body);
        for span in [UNDER_NORTH, UNDER_SOUTH] {
            assert_eq!(clearances.area(hull, span), Some(under), "{body:?} {span}");
        }
    }
}

#[test]
fn test_measure_a_bridge_has_a_wide_body_ride_the_slopes_it_overlaps() {
    let bridge = Bridge::captured();
    for body in [merasmus(), tank()] {
        let (clearances, hull) = bridge.measured(body);
        assert_eq!(clearances.area(hull, GORGE_WEST), Some(true), "{body:?}");
        assert_eq!(clearances.area(hull, DECK), Some(true), "{body:?}");
    }
}

#[test]
fn test_admits_takes_a_body_too_big_for_the_gap_over_the_deck_never_under_it() {
    let bridge = Bridge::captured();
    for body in [hatman(), tank()] {
        let reached = bridge.reached(body);
        assert!(reached.contains(&GORGE_WEST), "{body:?}: the far side");
        assert!(reached.contains(&DECK), "{body:?}: by the deck");
        assert!(!reached.contains(&UNDER_NORTH) && !reached.contains(&UNDER_SOUTH));
    }
    let [_, scout, _] = small_bodies();
    let reached = bridge.reached(scout);
    for under in [UNDER_NORTH, UNDER_SOUTH, GORGE_WEST] {
        assert!(reached.contains(&under), "a soldier passes under it");
    }
}

#[test]
fn test_admits_takes_the_tank_round_to_where_the_deck_is_within_a_jump() {
    let bridge = Bridge::captured();
    assert!(!bridge.walkable(bridge.link(BESIDE_THE_DECK, DECK)));
    assert!(bridge.walkable(bridge.link(DECK_ONRAMP, DECK)));
    assert!(bridge.reached(tank()).contains(&DECK_ONRAMP));
}

// The memo ----------------------------------------------------------------------------

/// Brushes where nothing stands, counting what is swept.
#[derive(Default)]
struct Counted(Cell<usize>);

impl Brushes for Counted {
    fn sweep(&self, _: &Sweep) -> Swept {
        self.0.set(self.0.get() + 1);
        CLEAR
    }
}

/// Clearances over a row of `count` areas, and one hull's.
fn over_a_row(count: u32) -> (Clearances, HullId) {
    let mut clearances = Clearances::default();
    clearances.read(Mesh::new(row(count)).unwrap());
    let hull = clearances.of(SOLDIER);
    (clearances, hull)
}

#[test]
fn test_of_shares_one_memo_between_bodies_of_the_same_measures() {
    let mut clearances = Clearances::default();
    let soldier = clearances.of(SOLDIER);
    assert_eq!(clearances.of(SOLDIER), soldier);
    let others = [
        Hull { mask: 8, ..SOLDIER },
        Hull {
            crouch_height: Some(62.0),
            ..SOLDIER
        },
        Hull {
            climb: Some(64.0),
            ..SOLDIER
        },
        Hull {
            climb: Some(32.0),
            ..SOLDIER
        },
        hull(24.0, 24.0, 62.0),
    ];
    for (i, other) in others.iter().enumerate() {
        assert_eq!(clearances.of(*other), HullId(i + 1), "{other:?}");
    }
}

#[test]
fn test_measure_stops_once_its_budget_is_spent_and_is_warm_when_all_is_measured() {
    let (mut clearances, hull) = over_a_row(3);
    let brushes = Counted::default();
    let mut calls = 0;
    while !clearances.is_warm(hull) {
        let before = clearances.left();
        let mut measured = 0;
        clearances.measure(&brushes, &mut || {
            measured += 1;
            measured == 2
        });
        let done = before - clearances.left();
        assert!(done == 2 || clearances.left() == 0, "{done} measured");
        calls += 1;
    }
    assert_eq!(calls, 4, "three areas and four links, two a call");
    assert_eq!(clearances.area(hull, 3), Some(true));
    assert_eq!(clearances.link(hull, 2, 1), Some(true));
    let swept = brushes.0.get();
    clearances.measure(&brushes, &mut || false);
    assert_eq!(brushes.0.get(), swept, "nothing is measured again");
}

#[test]
fn test_measure_spends_no_budget_on_less_than_one_measure() {
    let (mut clearances, _) = over_a_row(3);
    let before = clearances.left();
    clearances.measure(&Counted::default(), &mut || true);
    assert_eq!(clearances.left(), before - 1);
}

#[test]
fn test_is_warm_waits_for_the_mesh() {
    let mut clearances = Clearances::default();
    let hull = clearances.of(SOLDIER);
    assert!(!clearances.is_warm(hull), "no mesh read");
    assert!(clearances.admits(hull, 1, 2, true), "taken as it is asked");
    clearances.read(Mesh::new(vec![]).unwrap());
    assert!(clearances.is_warm(hull), "a map with no mesh");
}

#[test]
fn test_admits_takes_an_unmeasured_move_to_fit_and_has_it_measured_first() {
    let (mut clearances, hull) = over_a_row(9);
    let walled = |_: &Sweep| STOPPED;
    assert!(clearances.admits(hull, 8, 9, true), "not known yet");
    assert!(clearances.admits(hull, 8, 9, true), "asked again");
    let mut measured = 0;
    clearances.measure(&walled, &mut || {
        measured += 1;
        measured == 2
    });
    assert_eq!(clearances.area(hull, 9), Some(false));
    assert_eq!(clearances.link(hull, 8, 9), Some(false));
    assert_eq!(clearances.area(hull, 1), None, "the rest waits");
    assert!(!clearances.admits(hull, 8, 9, true));
    warm(&mut clearances, &walled);
}

#[test]
fn test_admits_asks_no_link_of_a_move_by_a_ladder() {
    let (mut clearances, hull) = over_a_row(2);
    // a wall across the link, both areas free
    let wall = |sweep: &Sweep| {
        if sweep.from == sweep.to {
            CLEAR
        } else {
            STOPPED
        }
    };
    warm(&mut clearances, &wall);
    assert!(!clearances.admits(hull, 1, 2, true));
    assert!(clearances.admits(hull, 1, 2, false));
    assert!(!clearances.is_outdated());
}

/// What is measured against a brush that has since gone, or come, is wrong: an impassable route
/// on a map that opens its doors at a capture.
#[test]
fn test_forget_has_what_a_moved_brush_stood_in_measured_again() {
    let (mut clearances, hull) = over_a_row(3);
    let closed = Cell::new(true);
    // a brush across the link between the first two areas, while it is closed
    let brushes = |sweep: &Sweep| {
        let (low, high) = (
            sweep.from[0].min(sweep.to[0]),
            sweep.from[0].max(sweep.to[0]),
        );
        if closed.get() && low <= 100.0 && high >= 100.0 {
            STOPPED
        } else {
            CLEAR
        }
    };
    warm(&mut clearances, &brushes);
    assert!(!clearances.admits(hull, 1, 2, true));
    closed.set(false);
    assert!(!clearances.admits(hull, 1, 2, true), "kept till forgotten");
    clearances.forget();
    assert!(!clearances.is_warm(hull));
    assert_eq!(clearances.link(hull, 1, 2), None);
    warm(&mut clearances, &brushes);
    assert!(clearances.admits(hull, 1, 2, true));
    assert!(clearances.is_warm(hull));
    // and closed again
    closed.set(true);
    clearances.forget();
    warm(&mut clearances, &brushes);
    assert!(!clearances.admits(hull, 1, 2, true));
}

#[test]
fn test_read_keeps_the_verdicts_of_what_is_as_it_was() {
    let (mut clearances, hull) = over_a_row(3);
    let brushes = Counted::default();
    warm(&mut clearances, &brushes);
    let mut grown = row(4);
    // the first area moved: it, and the links at it, are measured again
    grown[0].0.nw[0] = -50.0;
    clearances.read(Mesh::new(grown).unwrap());
    assert_eq!(clearances.area(hull, 1), None);
    assert_eq!(clearances.link(hull, 1, 2), None);
    assert_eq!(clearances.link(hull, 2, 1), None);
    assert_eq!(clearances.area(hull, 2), Some(true));
    assert_eq!(clearances.link(hull, 2, 3), Some(true));
    assert_eq!(clearances.area(hull, 4), None);
    assert_eq!(clearances.left(), 6, "two areas, and two links each way");
    warm(&mut clearances, &brushes);
    assert!(clearances.is_warm(hull));
}

#[test]
fn test_read_measures_a_link_again_whose_side_has_changed() {
    let (mut clearances, hull) = over_a_row(2);
    warm(&mut clearances, &Counted::default());
    let mut turned = row(2);
    turned[0].1 = [vec![2], vec![], vec![], vec![]];
    clearances.read(Mesh::new(turned).unwrap());
    assert_eq!(clearances.link(hull, 1, 2), None);
    assert_eq!(clearances.link(hull, 2, 1), Some(true));
}

#[test]
fn test_admits_a_move_the_mesh_lacks_asks_for_it_to_be_read_again() {
    let (mut clearances, hull) = over_a_row(3);
    assert!(clearances.admits(hull, 1, 3, true), "linked since");
    assert!(clearances.is_outdated());
    clearances.read(Mesh::new(row(3)).unwrap());
    assert!(!clearances.is_outdated());
    assert!(clearances.admits(hull, 3, 7, true), "an area made since");
    assert!(clearances.is_outdated());
}

#[test]
fn test_mesh_new_takes_a_pair_of_areas_once_by_its_first_side() {
    let mut areas = row(2);
    areas[0].1 = [vec![], vec![2], vec![2], vec![]];
    let mesh = Mesh::new(areas).unwrap();
    assert_eq!(mesh.links.len(), 2);
    assert_eq!(mesh.links[0].side, 1);
}

#[test]
fn test_mesh_new_refuses_what_is_no_mesh() {
    let refused = |areas| Mesh::new(areas).unwrap_err();
    let mut areas = row(2);
    areas[1].1[1] = vec![9];
    assert!(refused(areas).contains("connects to 9"));
    let mut areas = row(2);
    areas[1].0.id = 1;
    assert!(refused(areas).contains("two areas"));
    let mut areas = row(1);
    areas[0].0.id = u32::MAX;
    assert!(refused(areas).contains("id"));
}

#[test]
fn test_closest_point_is_held_to_the_areas_extent_on_its_floor() {
    let mut slope = area(1, [0.0, 0.0], [100.0, 100.0], 0.0);
    slope.ne_z = 10.0;
    slope.se[2] = 10.0;
    assert_eq!(slope.closest_point([50.0, 50.0, 99.0]), [50.0, 50.0, 5.0]);
    assert_eq!(slope.closest_point([150.0, -20.0, 0.0]), [100.0, 0.0, 10.0]);
    assert_eq!(slope.closest_point([-5.0, 200.0, 0.0]), [0.0, 100.0, 0.0]);
}
