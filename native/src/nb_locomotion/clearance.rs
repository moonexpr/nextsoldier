//! Whether a body's hull fits a nav area and crosses a link, measured by sweeps of the map's
//! solid brushes (`Brushes`, the engine's traces on a server) and kept for the hull: what a path
//! search asks of every move (`path_compute_bind`, `path_cost_bind`), answered out of memory.
//!
//! A search never sweeps. A verdict costs sweeps, and a search over a mesh not yet measured meets
//! hundreds of areas and links with none: measured there and then they would stall its tick. So
//! `Clearances::measure` measures a budget at a time, outside any search, and a search that meets
//! a move with no verdict takes it as the mesh has it (it fits) and asks for it to be measured
//! first. A route that must not be laid through what was never measured waits until its hull's
//! clearance is warm (`is_warm`): every area and link measured.
//!
//! The mesh is held as a copy (`Mesh`: each area's corners, attributes and connections), so no
//! pointer of the engine's outlives a call. Read again after its links change, it keeps the
//! verdicts of what is as it was (`read`). `forget` drops every verdict: the brushes they were
//! measured against have moved.

use std::collections::VecDeque;

/// Source's `NAV_MESH_CROUCH`: an area a walker must crouch in.
const NAV_MESH_CROUCH: u32 = 1;
/// `StepHeight`: what a walker steps up without a jump.
const STEP_HEIGHT: f64 = 18.0;
/// How thick the sole of a body is measured when finding where it rests.
const SOLE: f64 = 1.0;

/// A box swept from one point to another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sweep {
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub mins: [f32; 3],
    pub maxs: [f32; 3],
    /// The contents that stop it.
    pub mask: u32,
}

/// What a sweep met.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swept {
    /// Whether anything stopped it, or stood where it began.
    pub hit: bool,
    /// Whether it began in something solid.
    pub start_solid: bool,
    /// The height it ended at.
    pub end_z: f32,
}

/// The map's solid brushes: the world, and the brush entities that do not move of themselves.
pub trait Brushes {
    fn sweep(&self, sweep: &Sweep) -> Swept;
}

/// A body, as its clearance is measured: two with the same of it share one memo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hull {
    pub mins: [f32; 3],
    pub maxs: [f32; 3],
    /// The contents that stop it.
    pub mask: u32,
    /// How tall it is crouched, where it crouches: so it passes a crouch area.
    pub crouch_height: Option<f32>,
    /// How high it climbs, where it does: it crosses a link over what stands no higher.
    pub climb: Option<f32>,
}

/// A nav area as its clearance is measured.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub id: u32,
    pub attributes: u32,
    /// The least x and y, and the height there.
    pub nw: [f32; 3],
    /// The greatest x and y, and the height there.
    pub se: [f32; 3],
    pub ne_z: f32,
    pub sw_z: f32,
    pub center: [f32; 3],
}

impl Area {
    /// `CNavArea::GetZ`: its floor's height at a point, held to its extent.
    fn z_at(&self, x: f64, y: f64) -> f64 {
        let along = |at: f32, low: f32, high: f32| {
            (high > low).then(|| ((at - low) * (1.0 / (high - low))).clamp(0.0, 1.0))
        };
        let (Some(u), Some(v)) = (
            along(x as f32, self.nw[0], self.se[0]),
            along(y as f32, self.nw[1], self.se[1]),
        ) else {
            return f64::from(self.ne_z);
        };
        let north = self.nw[2] + u * (self.ne_z - self.nw[2]);
        let south = self.sw_z + u * (self.se[2] - self.sw_z);
        f64::from(north + v * (south - north))
    }

    /// `CNavArea::GetClosestPointOnArea`: the point of its floor nearest `p` across the
    /// ground, `p` held to its extent and set on its floor there.
    pub fn closest_point(&self, p: [f64; 3]) -> [f64; 3] {
        let x = p[0].clamp(f64::from(self.nw[0]), f64::from(self.se[0]));
        let y = p[1].clamp(f64::from(self.nw[1]), f64::from(self.se[1]));
        [x, y, self.z_at(x, y)]
    }

    fn must_crouch(&self) -> bool {
        self.attributes & NAV_MESH_CROUCH != 0
    }
}

/// How many sides an area has: north (-y), east (+x), south (+y), west (-x).
pub const SIDES: usize = 4;

/// A connection from one area into another, over the edge of its side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Link {
    /// Places in the mesh's areas.
    from: u32,
    to: u32,
    side: u8,
}

/// No area of the mesh.
const NO_AREA: u32 = u32::MAX;
/// The greatest id an area may have: past it the ids are no ids.
const ID_MOST: u32 = 1 << 22;

/// The nav mesh as the clearances are measured over it: its areas and their connections, each
/// pair of areas once.
#[derive(Clone, Debug, Default)]
pub struct Mesh {
    areas: Vec<Area>,
    /// An area's place by its id.
    places: Vec<u32>,
    links: Vec<Link>,
    /// Where each area's links begin in `links`, and the end of the last's.
    starts: Vec<u32>,
}

impl Mesh {
    /// The mesh of these areas, each with the ids it connects to by side; or why they are none.
    pub fn new(areas: Vec<(Area, [Vec<u32>; SIDES])>) -> Result<Mesh, String> {
        let mut mesh = Mesh::default();
        for (place, (area, _)) in areas.iter().enumerate() {
            if area.id > ID_MOST {
                return Err(format!("an area's id is {}", area.id));
            }
            let id = area.id as usize;
            if mesh.places.len() <= id {
                mesh.places.resize(id + 1, NO_AREA);
            }
            if mesh.places[id] != NO_AREA {
                return Err(format!("two areas have the id {id}"));
            }
            mesh.places[id] = place as u32;
            mesh.areas.push(*area);
        }
        for (place, (area, sides)) in areas.iter().enumerate() {
            let start = mesh.links.len();
            mesh.starts.push(start as u32);
            for (side, others) in sides.iter().enumerate() {
                for &other in others {
                    let to = mesh.place(other).ok_or_else(|| {
                        format!("area {} connects to {other}, which is none", area.id)
                    })? as u32;
                    if !mesh.links[start..].iter().any(|link| link.to == to) {
                        mesh.links.push(Link {
                            from: place as u32,
                            to,
                            side: side as u8,
                        });
                    }
                }
            }
        }
        mesh.starts.push(mesh.links.len() as u32);
        Ok(mesh)
    }

    fn place(&self, id: u32) -> Option<usize> {
        let place = *self.places.get(id as usize)?;
        (place != NO_AREA).then_some(place as usize)
    }

    /// Where the link from one area into another is, by their places.
    fn link(&self, from: usize, to: usize) -> Option<usize> {
        let (start, end) = (self.starts[from] as usize, self.starts[from + 1] as usize);
        self.links[start..end]
            .iter()
            .position(|link| link.to as usize == to)
            .map(|at| start + at)
    }

    /// What there is to measure: the areas, then the links.
    fn measures(&self) -> usize {
        self.areas.len() + self.links.len()
    }
}

// Where a body is swept across a link -------------------------------------------------

/// How far a crossing begins inside the area left, and ends inside the one entered.
const DEPTH_FROM: f64 = 64.0;
const DEPTH_INTO: f64 = 8.0;
/// How far apart the lines across an opening are.
const LINE_SPACING: f64 = 4.0;

/// A line across a link's edge, its start and its finish.
type Line = [[f64; 2]; 2];

/// The lines across a link's edge to sweep a body along, until one clears: at the middle of the
/// two areas' overlap first and on outward both ways, both ends included (a corridor the mesh
/// splits into two strips abreast is passed on their shared edge, an end of each strip's
/// opening); one line, at the nearer ends, where the edges do not overlap.
fn crossing_lines(from: &Area, to: &Area, side: u8) -> impl Iterator<Item = Line> {
    let wide = |corner: [f32; 3]| [f64::from(corner[0]), f64::from(corner[1])];
    let (low, high) = (wide(from.nw), wide(from.se));
    let (other_low, other_high) = (wide(to.nw), wide(to.se));
    // the axis the link crosses, the one its edge runs along, and which way it goes
    let (axis, edge_axis) = if side % 2 == 1 { (0, 1) } else { (1, 0) };
    let onward = side == 1 || side == 2;
    let begins = low[edge_axis].max(other_low[edge_axis]);
    let ends = high[edge_axis].min(other_high[edge_axis]);
    let depth = DEPTH_FROM.min((high[axis] - low[axis]) / 2.0);
    let (start, finish) = if onward {
        let edge = high[axis];
        (edge - depth, edge.max(other_low[axis]) + DEPTH_INTO)
    } else {
        let edge = low[axis];
        (edge + depth, edge.min(other_high[axis]) - DEPTH_INTO)
    };
    let overlaps = begins <= ends;
    let middle = (begins + ends) / 2.0;
    let reach = if overlaps {
        ((ends - middle) / LINE_SPACING).ceil() as u32
    } else {
        0
    };
    let first = if overlaps {
        middle
    } else if other_high[edge_axis] < low[edge_axis] {
        low[edge_axis]
    } else {
        high[edge_axis]
    };
    let outward = (1..=reach).flat_map(move |i| {
        let offset = f64::from(i) * LINE_SPACING;
        let (up, down) = (ends.min(middle + offset), begins.max(middle - offset));
        [Some(up), (down < up).then_some(down)]
    });
    std::iter::once(Some(first))
        .chain(outward)
        .flatten()
        .map(move |along| {
            let mut line = [[along; 2]; 2];
            line[0][axis] = start;
            line[1][axis] = finish;
            line
        })
}

// The measuring -----------------------------------------------------------------------

/// A body as the sweeps measure it. It stands where its box comes to rest, not on the nav mesh's
/// floor: a body wider than a stair's tread, or across a slope, rides on what stands highest
/// under its footprint, feet and head together, as far above the floor as that lifts it. What it
/// clears is measured above a step, which it steps over.
struct Body<'a> {
    brushes: &'a dyn Brushes,
    /// Its box above a step.
    mins: [f32; 3],
    maxs: [f32; 3],
    /// Its sole: the box's bottom.
    sole: ([f32; 3], [f32; 3]),
    /// How high over a floor its sole is dropped from: its head against a ceiling then.
    height: f64,
    mask: u32,
}

impl Body<'_> {
    fn new<'a>(hull: &Hull, crouched: bool, brushes: &'a dyn Brushes) -> Body<'a> {
        let (mins, mut maxs) = (hull.mins, hull.maxs);
        if let (true, Some(height)) = (crouched, hull.crouch_height) {
            maxs[2] = maxs[2].min(height);
        }
        let (bottom, top) = (f64::from(mins[2]), f64::from(maxs[2]));
        let step = STEP_HEIGHT.min((top - bottom) / 2.0);
        Body {
            brushes,
            mins: [mins[0], mins[1], (bottom + step) as f32],
            maxs,
            sole: (mins, [maxs[0], maxs[1], (bottom + SOLE) as f32]),
            height: top - bottom - SOLE,
            mask: hull.mask,
        }
    }

    fn clear(&self, from: [f64; 3], to: [f64; 3]) -> bool {
        !self
            .brushes
            .sweep(&Sweep {
                from: from.map(|axis| axis as f32),
                to: to.map(|axis| axis as f32),
                mins: self.mins,
                maxs: self.maxs,
                mask: self.mask,
            })
            .hit
    }

    /// The height its sole comes down to at `at`, dropped from `above` no further than `floor`;
    /// None where something solid stands in the way at `above`.
    fn rest(&self, at: [f64; 2], above: f64, floor: f64) -> Option<f64> {
        let met = self.brushes.sweep(&Sweep {
            from: [at[0], at[1], above].map(|axis| axis as f32),
            to: [at[0], at[1], floor].map(|axis| axis as f32),
            mins: self.sole.0,
            maxs: self.sole.1,
            mask: self.mask,
        });
        if met.start_solid {
            return None;
        }
        Some(if met.hit { f64::from(met.end_z) } else { floor })
    }

    /// Whether it stands over this floor, on it or on what lifts it. It starts from its height
    /// over the floor: a ceiling lower than it refuses it however it rests.
    fn stands(&self, at: [f64; 2], floor: f64) -> bool {
        let fits_at = |z: f64| self.clear([at[0], at[1], z], [at[0], at[1], z]);
        fits_at(floor + 1.0)
            || self
                .rest(at, floor + self.height, floor)
                .is_some_and(|rest| fits_at(rest + 1.0))
    }

    /// Whether it crosses along `line`, from over a floor at `from_z` to over one at `to_z`:
    /// level at the higher floor, else walked stride by stride, rising no more than a step in
    /// each, so a slope carries it up and a crate stops it.
    fn crosses(&self, line: Line, from_z: f64, to_z: f64) -> bool {
        let [start, finish] = line;
        let level = from_z.max(to_z) + 1.0;
        if self.clear([start[0], start[1], level], [finish[0], finish[1], level]) {
            return true;
        }
        let floor = from_z.min(to_z) - 1.0;
        let Some(mut z) = self.rest(start, from_z + self.height, floor) else {
            return false;
        };
        let way = [finish[0] - start[0], finish[1] - start[1]];
        let strides = ((way[0] * way[0] + way[1] * way[1]).sqrt() / STEP_HEIGHT)
            .ceil()
            .max(1.0);
        let mut at = start;
        for stride in 1..=strides as u32 {
            let along = |axis: usize| start[axis] + way[axis] * f64::from(stride) / strides;
            let next = [along(0), along(1)];
            let Some(next_z) = self.rest(next, z + STEP_HEIGHT, floor) else {
                return false;
            };
            let level = z.max(next_z) + 1.0;
            if !self.clear([at[0], at[1], level], [next[0], next[1], level]) {
                return false;
            }
            (at, z) = (next, next_z);
        }
        true
    }

    /// Whether it crosses along `line` over what stands between no higher than `climb` above the
    /// higher floor: room to rise there at the start, and clear across at that height.
    fn crosses_over(&self, [start, finish]: Line, from_z: f64, to_z: f64, climb: f64) -> bool {
        let (low, high) = (from_z + 1.0, from_z.max(to_z) + climb + 1.0);
        let risen = [start[0], start[1], high];
        self.clear([start[0], start[1], low], risen)
            && self.clear(risen, [finish[0], finish[1], high])
    }
}

impl Hull {
    /// Whether it stands in the middle of `area`.
    fn fits_area(&self, area: &Area, brushes: &dyn Brushes) -> bool {
        let at = [f64::from(area.center[0]), f64::from(area.center[1])];
        Body::new(self, area.must_crouch(), brushes).stands(at, area.z_at(at[0], at[1]))
    }

    /// Whether it crosses from one area into another over the edge of `side`. Either end a crouch
    /// area, it crosses crouched.
    fn crosses_link(&self, from: &Area, to: &Area, side: u8, brushes: &dyn Brushes) -> bool {
        let body = Body::new(self, from.must_crouch() || to.must_crouch(), brushes);
        crossing_lines(from, to, side).any(|line| {
            // where the engine has the points: in its own floats
            let line = line.map(|end| end.map(|axis| f64::from(axis as f32)));
            let from_z = from.z_at(line[0][0], line[0][1]);
            let to_z = to.z_at(line[1][0], line[1][1]);
            body.crosses(line, from_z, to_z)
                || self
                    .climb
                    .is_some_and(|climb| body.crosses_over(line, from_z, to_z, f64::from(climb)))
        })
    }
}

// The memo ----------------------------------------------------------------------------

/// What is known of one area or link.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    Unmeasured,
    /// Unmeasured, and in the queue of what a search asked for.
    Wanted,
    Fits,
    Blocked,
}

impl Verdict {
    fn measured(self) -> Option<bool> {
        match self {
            Verdict::Fits => Some(true),
            Verdict::Blocked => Some(false),
            Verdict::Unmeasured | Verdict::Wanted => None,
        }
    }
}

/// One hull's verdicts over the mesh: its areas', then its links'.
#[derive(Debug)]
struct Memo {
    hull: Hull,
    verdicts: Vec<Verdict>,
    /// What searches asked for, first asked first.
    wanted: VecDeque<u32>,
    /// Everything before it is measured or wanted.
    next: usize,
    left: usize,
}

impl Memo {
    fn new(hull: Hull, measures: usize) -> Memo {
        let mut memo = Memo {
            hull,
            verdicts: Vec::new(),
            wanted: VecDeque::new(),
            next: 0,
            left: 0,
        };
        memo.begin(vec![Verdict::Unmeasured; measures]);
        memo
    }

    /// Takes up these verdicts, what is unmeasured of them still to do.
    fn begin(&mut self, verdicts: Vec<Verdict>) {
        self.left = verdicts.iter().filter(|v| v.measured().is_none()).count();
        self.verdicts = verdicts;
        self.wanted.clear();
        self.next = 0;
    }

    /// The verdict at `at`; with none, asks for it and takes it to fit.
    fn fits_or_ask(&mut self, at: usize) -> bool {
        match self.verdicts[at] {
            Verdict::Fits | Verdict::Wanted => true,
            Verdict::Blocked => false,
            Verdict::Unmeasured => {
                self.verdicts[at] = Verdict::Wanted;
                self.wanted.push_back(at as u32);
                true
            }
        }
    }

    /// What to measure next: what a search asked for, else the next of the mesh; None when all
    /// is measured.
    fn next_unmeasured(&mut self) -> Option<usize> {
        if let Some(at) = self.wanted.pop_front() {
            return Some(at as usize);
        }
        let ahead = self.verdicts[self.next..]
            .iter()
            .position(|v| *v == Verdict::Unmeasured)?;
        self.next += ahead;
        Some(self.next)
    }

    fn measure(&mut self, at: usize, mesh: &Mesh, brushes: &dyn Brushes) {
        let fits = match at.checked_sub(mesh.areas.len()) {
            None => self.hull.fits_area(&mesh.areas[at], brushes),
            Some(link) => {
                let link = mesh.links[link];
                let (from, to) = (
                    &mesh.areas[link.from as usize],
                    &mesh.areas[link.to as usize],
                );
                self.hull.crosses_link(from, to, link.side, brushes)
            }
        };
        self.verdicts[at] = if fits {
            Verdict::Fits
        } else {
            Verdict::Blocked
        };
        self.left -= 1;
    }
}

/// Which of the hulls a clearance was made for: its place in `Clearances`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HullId(usize);

/// Every hull's clearance over the one mesh.
#[derive(Debug, Default)]
pub struct Clearances {
    mesh: Option<Mesh>,
    memos: Vec<Memo>,
    /// Whether a search met a move the mesh as read does not have.
    outdated: bool,
}

impl Clearances {
    /// The clearance of `hull`, made the first time it is asked for.
    pub fn of(&mut self, hull: Hull) -> HullId {
        let known = self.memos.iter().position(|memo| memo.hull == hull);
        HullId(known.unwrap_or_else(|| {
            let measures = self.mesh.as_ref().map_or(0, Mesh::measures);
            self.memos.push(Memo::new(hull, measures));
            self.memos.len() - 1
        }))
    }

    /// Takes the mesh as it is now. The verdicts of an area that is as it was, and of a link
    /// between two such over the same side, are kept.
    pub fn read(&mut self, mesh: Mesh) {
        let before = self.mesh.take().unwrap_or_default();
        let was: Vec<Option<usize>> = mesh
            .areas
            .iter()
            .map(|area| {
                before
                    .place(area.id)
                    .filter(|&place| before.areas[place] == *area)
            })
            .collect();
        let kept: Vec<Option<usize>> = was
            .iter()
            .copied()
            .chain(mesh.links.iter().map(|link| {
                let (from, to) = (was[link.from as usize]?, was[link.to as usize]?);
                let at = before.link(from, to)?;
                (before.links[at].side == link.side).then_some(before.areas.len() + at)
            }))
            .collect();
        for memo in &mut self.memos {
            let verdicts = kept
                .iter()
                .map(|at| match at.and_then(|at| memo.verdicts[at].measured()) {
                    Some(true) => Verdict::Fits,
                    Some(false) => Verdict::Blocked,
                    None => Verdict::Unmeasured,
                })
                .collect();
            memo.begin(verdicts);
        }
        self.mesh = Some(mesh);
        self.outdated = false;
    }

    /// Drops every verdict: the brushes they were measured against are not as they were.
    pub fn forget(&mut self) {
        for memo in &mut self.memos {
            let measures = memo.verdicts.len();
            memo.begin(vec![Verdict::Unmeasured; measures]);
        }
    }

    /// Whether the hull makes the move from one area into another, as a search asks it: the area
    /// entered, and, where it is a walk across their edge (`walks`: by no ladder),
    /// the link. What is unmeasured is taken to fit, and measured next.
    pub fn admits(&mut self, hull: HullId, from: u32, to: u32, walks: bool) -> bool {
        self.admits_area(hull, to) && (!walks || self.admits_link(hull, from, to))
    }

    /// Whether the hull fits the area, as `admits` has it.
    pub fn admits_area(&mut self, hull: HullId, id: u32) -> bool {
        self.admits_at(hull, |mesh| mesh.place(id))
    }

    /// Whether the hull crosses from one area into another, as `admits` has it.
    pub fn admits_link(&mut self, hull: HullId, from: u32, to: u32) -> bool {
        self.admits_at(hull, |mesh| {
            let link = mesh.link(mesh.place(from)?, mesh.place(to)?)?;
            Some(mesh.areas.len() + link)
        })
    }

    /// The verdict at the place `find` gives, taken to fit where there is none.
    fn admits_at(&mut self, hull: HullId, find: impl Fn(&Mesh) -> Option<usize>) -> bool {
        let Some(mesh) = &self.mesh else {
            return true;
        };
        let Some(at) = find(mesh) else {
            self.outdated = true;
            return true;
        };
        self.memos[hull.0].fits_or_ask(at)
    }

    /// Whether the hull fits the area; None where that is not measured.
    pub fn area(&self, hull: HullId, id: u32) -> Option<bool> {
        let place = self.mesh.as_ref()?.place(id)?;
        self.memos[hull.0].verdicts[place].measured()
    }

    /// Whether the hull crosses from one area into another; None where that is not measured, or
    /// they are not connected.
    pub fn link(&self, hull: HullId, from: u32, to: u32) -> Option<bool> {
        let mesh = self.mesh.as_ref()?;
        let link = mesh.link(mesh.place(from)?, mesh.place(to)?)?;
        self.memos[hull.0].verdicts[mesh.areas.len() + link].measured()
    }

    /// Whether the hull's every area and link is measured.
    pub fn is_warm(&self, hull: HullId) -> bool {
        self.mesh.is_some() && self.memos[hull.0].left == 0
    }

    /// How much is left to measure, for every hull.
    pub fn left(&self) -> usize {
        self.memos.iter().map(|memo| memo.left).sum()
    }

    /// Whether a search met a move the mesh as read does not have: it is to be read again.
    pub fn is_outdated(&self) -> bool {
        self.outdated
    }

    /// Measures until `spent` says the budget is, at least one area or link a call while any is
    /// left: what searches asked for first, then the mesh, a hull at a time.
    pub fn measure(&mut self, brushes: &dyn Brushes, spent: &mut dyn FnMut() -> bool) {
        let Some(mesh) = &self.mesh else {
            return;
        };
        loop {
            let asked = self.memos.iter().position(|memo| !memo.wanted.is_empty());
            let cold = || self.memos.iter().position(|memo| memo.left > 0);
            let Some(memo) = asked.or_else(cold) else {
                return;
            };
            let memo = &mut self.memos[memo];
            let Some(at) = memo.next_unmeasured() else {
                return;
            };
            memo.measure(at, mesh, brushes);
            if spent() {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests;
