//! A computed `Path`'s segments as plain values, read from the bytes of its `m_path` and written
//! back: what `path_fit` moves. The layout is the SDK's `Path::Segment` (`layout.toml`'s
//! [path]), which nothing in the binary names, so every path is held to it before it is
//! trusted: as many segments as a path may have, each of a type and a traverse the SDK has, its
//! length the distance to the next. A build that laid a path out otherwise is refused here, and
//! nothing of it is written.

use crate::nb_locomotion::path_fit::{Kind, Opening, Waypoint, P3};

include!(concat!(env!("OUT_DIR"), "/path.rs"));

/// `Path::SegmentType`'s `ON_GROUND`, `DROP_DOWN`, `CLIMB_UP` and its last, `LADDER_DOWN`.
const ON_GROUND: i32 = 0;
const DROP_DOWN: i32 = 1;
const CLIMB_UP: i32 = 2;
const LADDER_UP: i32 = 4;
const LADDER_DOWN: i32 = 5;
/// `NavTraverseType`'s last a path holds: `NUM_TRAVERSE_TYPES`, how its first point was come by.
const TRAVERSE_MOST: i32 = 9;
/// How far a length may be from the distance it measures, and beyond that for each unit of it.
const LENGTH_SLACK: f32 = 1.0;
/// Where a map ends.
const WORLD_MOST: f32 = 65536.0;

/// How many bytes a path's segments take: what [`read`] and [`write`] are handed.
pub const BYTES: usize = PATH_SEGMENT_MOST * PATH_SEGMENT_SIZE;
/// Where they begin in a path.
pub const FIRST: usize = PATH_SEGMENTS;
/// Where a path's count of them is.
pub const COUNT: usize = PATH_SEGMENT_COUNT;

/// A segment of a path, as far as the fit reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Segment {
    /// Its point.
    pub pos: P3,
    /// How its area was entered (a `NavTraverseType`).
    pub how: i32,
    /// How it is traversed (a `Path::SegmentType`).
    pub kind: i32,
    /// Whether a ladder takes it there.
    pub ladder: bool,
    /// The middle of the opening it was laid on, and how far that reaches either way.
    pub portal: (P3, f32),
}

fn float(memory: &[u8], at: usize) -> f32 {
    f32::from_le_bytes([memory[at], memory[at + 1], memory[at + 2], memory[at + 3]])
}

fn int(memory: &[u8], at: usize) -> i32 {
    i32::from_le_bytes([memory[at], memory[at + 1], memory[at + 2], memory[at + 3]])
}

fn point(memory: &[u8], at: usize) -> P3 {
    [
        float(memory, at),
        float(memory, at + 4),
        float(memory, at + 8),
    ]
}

fn put(memory: &mut [u8], at: usize, value: f32) {
    memory[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

fn put_point(memory: &mut [u8], at: usize, value: P3) {
    for (axis, coordinate) in value.into_iter().enumerate() {
        put(memory, at + axis * 4, coordinate);
    }
}

fn distance(a: P3, b: P3) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// The `count` segments in `memory` (a path's `m_path`, [`BYTES`] long), or why it is not a path
/// as the layout has one.
pub fn read(memory: &[u8], count: i32) -> Result<Vec<Segment>, String> {
    if memory.len() != BYTES {
        return Err(format!("{} bytes are not a path's segments", memory.len()));
    }
    let count = usize::try_from(count)
        .ok()
        .filter(|count| (2..=PATH_SEGMENT_MOST).contains(count))
        .ok_or_else(|| format!("a path of {count} segments has no leg to fit"))?;
    let mut segments = Vec::with_capacity(count);
    for index in 0..count {
        let at = index * PATH_SEGMENT_SIZE;
        let segment = Segment {
            pos: point(memory, at + SEGMENT_POS),
            how: int(memory, at + SEGMENT_HOW),
            kind: int(memory, at + SEGMENT_TYPE),
            ladder: memory[at + SEGMENT_LADDER..at + SEGMENT_LADDER + 8] != [0; 8],
            portal: (
                point(memory, at + SEGMENT_PORTAL_CENTER),
                float(memory, at + SEGMENT_PORTAL_HALF_WIDTH),
            ),
        };
        let placed = segment
            .pos
            .iter()
            .all(|c| c.is_finite() && c.abs() < WORLD_MOST);
        if !placed
            || !(0..=LADDER_DOWN).contains(&segment.kind)
            || !(0..=TRAVERSE_MOST).contains(&segment.how)
        {
            return Err(format!("segment {index} is no segment: {segment:?}"));
        }
        segments.push(segment);
    }
    for index in 0..count - 1 {
        let length = float(memory, index * PATH_SEGMENT_SIZE + SEGMENT_LENGTH);
        let apart = distance(segments[index].pos, segments[index + 1].pos);
        if !length.is_finite() || (length - apart).abs() > LENGTH_SLACK + apart * 0.001 {
            return Err(format!(
                "segment {index}'s length is {length}, its ends {apart} apart"
            ));
        }
    }
    Ok(segments)
}

/// Where a path of `count` segments in `memory` ([`BYTES`] long) ends: its last segment's point.
/// None for a path with none (one its follower let go of: `Path::IsValid` is a count above 0) or
/// a count no path has.
pub fn last_point(memory: &[u8], count: i32) -> Option<P3> {
    let count = usize::try_from(count)
        .ok()
        .filter(|count| (1..=PATH_SEGMENT_MOST).contains(count))?;
    (memory.len() == BYTES).then(|| point(memory, (count - 1) * PATH_SEGMENT_SIZE + SEGMENT_POS))
}

/// A segment a nav ladder takes its path along (`LADDER_UP` or `LADDER_DOWN`), as a bot player's
/// climb reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LadderLeg {
    /// Its place in the path.
    pub index: usize,
    /// The `CNavLadder` it climbs, by its address.
    pub ladder: u64,
    /// Whether it goes up the ladder (`LADDER_UP`); else down.
    pub up: bool,
    /// The point the path laid for it: out from the ladder's foot going up, in from its top
    /// going down.
    pub laid: P3,
    /// The `CNavArea` the ladder takes it to, by its address: the dismount's.
    pub area: u64,
    /// The point after it, where the path goes on to; none where it ends there.
    pub next: Option<P3>,
}

/// Every ladder leg of a path of `count` segments in `memory`, in order. None for a count no path
/// has, or a path let go of.
pub fn ladder_legs(memory: &[u8; BYTES], count: i32) -> Vec<LadderLeg> {
    let Some(count) = usize::try_from(count)
        .ok()
        .filter(|count| (1..=PATH_SEGMENT_MOST).contains(count))
    else {
        return Vec::new();
    };
    let address = |at: usize| {
        let mut bytes = [0; 8];
        bytes.copy_from_slice(&memory[at..at + 8]);
        u64::from_le_bytes(bytes)
    };
    let pos = |index: usize| point(memory, index * PATH_SEGMENT_SIZE + SEGMENT_POS);
    (0..count)
        .filter_map(|index| {
            let at = index * PATH_SEGMENT_SIZE;
            let ladder = address(at + SEGMENT_LADDER);
            let kind = int(memory, at + SEGMENT_TYPE);
            (ladder != 0 && (kind == LADDER_UP || kind == LADDER_DOWN)).then(|| LadderLeg {
                index,
                ladder,
                up: kind == LADDER_UP,
                laid: pos(index),
                area: address(at + SEGMENT_AREA),
                next: (index + 1 < count).then(|| pos(index + 1)),
            })
        })
        .collect()
}

/// The way across an opening entered `how`: a `NavDirType`'s direction, north toward -y.
fn way(how: i32) -> Option<[f32; 2]> {
    match how {
        0 => Some([0.0, -1.0]),
        1 => Some([1.0, 0.0]),
        2 => Some([0.0, 1.0]),
        3 => Some([-1.0, 0.0]),
        _ => None,
    }
}

/// What the fit makes of each segment: a drop's top with the opening it was laid on, a climb's
/// foot, a drop's landing and whatever is on a ladder fixed, the rest ground.
pub fn waypoints(segments: &[Segment]) -> Vec<Waypoint> {
    let mut after_drop = false;
    segments
        .iter()
        .map(|segment| {
            let on_ladder = segment.ladder || matches!(segment.kind, LADDER_UP | LADDER_DOWN);
            let drop = (segment.kind == DROP_DOWN && !segment.ladder)
                .then(|| way(segment.how))
                .flatten()
                .map(|out| Opening {
                    center: segment.portal.0,
                    half_width: segment.portal.1.max(0.0),
                    out,
                });
            let kind = match drop {
                Some(opening) => Kind::Drop(opening),
                None if on_ladder || after_drop || segment.kind == DROP_DOWN => Kind::Fixed,
                None if segment.kind == CLIMB_UP => Kind::Climb,
                None => Kind::Ground,
            };
            after_drop = drop.is_some();
            Waypoint {
                pos: segment.pos,
                kind,
            }
        })
        .collect()
}

/// Writes `laid` over the segments in `memory` (as [`read`] took it, as many): each point, with
/// each segment's direction, length and distance from the start as the engine's
/// `Path::PostProcess` makes them, and a climb laid as a walk (a `CLIMB_UP` whose waypoint is
/// ground now) as a segment on the ground. How many segments changed: nothing is written where
/// none did.
pub fn write(memory: &mut [u8], segments: &[Segment], laid: &[Waypoint]) -> usize {
    let walked = |segment: &Segment, waypoint: &Waypoint| {
        segment.kind == CLIMB_UP && waypoint.kind == Kind::Ground
    };
    let changed = segments
        .iter()
        .zip(laid)
        .filter(|(segment, waypoint)| segment.pos != waypoint.pos || walked(segment, waypoint))
        .count();
    if changed == 0 || segments.len() != laid.len() || memory.len() != BYTES {
        return 0;
    }
    for (index, (segment, waypoint)) in segments.iter().zip(laid).enumerate() {
        if walked(segment, waypoint) {
            let at = index * PATH_SEGMENT_SIZE + SEGMENT_TYPE;
            memory[at..at + 4].copy_from_slice(&ON_GROUND.to_le_bytes());
        }
    }
    let points: Vec<P3> = laid.iter().map(|waypoint| waypoint.pos).collect();
    let mut travelled = 0.0;
    for (index, at) in points.iter().enumerate() {
        let base = index * PATH_SEGMENT_SIZE;
        put_point(memory, base + SEGMENT_POS, *at);
        put(memory, base + SEGMENT_DISTANCE, travelled);
        let Some(next) = points.get(index + 1) else {
            break;
        };
        let length = distance(*at, *next);
        if length > f32::EPSILON {
            let forward = [
                (next[0] - at[0]) / length,
                (next[1] - at[1]) / length,
                (next[2] - at[2]) / length,
            ];
            put_point(memory, base + SEGMENT_FORWARD, forward);
        }
        put(memory, base + SEGMENT_LENGTH, length);
        travelled += length;
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A path's segments as the engine lays them out: (point, type, how).
    fn path(points: &[(P3, i32, i32)]) -> Vec<u8> {
        let mut memory = vec![0u8; BYTES];
        let mut travelled = 0.0;
        for (index, (pos, kind, how)) in points.iter().enumerate() {
            let base = index * PATH_SEGMENT_SIZE;
            put_point(&mut memory, base + SEGMENT_POS, *pos);
            memory[base + SEGMENT_TYPE..base + SEGMENT_TYPE + 4]
                .copy_from_slice(&kind.to_le_bytes());
            memory[base + SEGMENT_HOW..base + SEGMENT_HOW + 4].copy_from_slice(&how.to_le_bytes());
            put_point(
                &mut memory,
                base + SEGMENT_PORTAL_CENTER,
                [pos[0], pos[1] - 5.0, pos[2]],
            );
            put(&mut memory, base + SEGMENT_PORTAL_HALF_WIDTH, 100.0);
            put(&mut memory, base + SEGMENT_DISTANCE, travelled);
            if let Some((next, _, _)) = points.get(index + 1) {
                let length = distance(*pos, *next);
                put(&mut memory, base + SEGMENT_LENGTH, length);
                travelled += length;
            }
        }
        memory
    }

    const WALK: [(P3, i32, i32); 5] = [
        ([0.0, 0.0, 0.0], 0, 9),
        ([100.0, 0.0, 0.0], 0, 1),
        ([100.0, 80.0, 0.0], DROP_DOWN, 2),
        ([100.0, 80.0, -188.0], 0, 2),
        ([100.0, 300.0, -188.0], 0, 2),
    ];

    #[test]
    fn test_read_takes_a_paths_segments_as_the_layout_has_them() -> Result<(), String> {
        let segments = read(&path(&WALK), 5)?;
        assert_eq!(segments.len(), 5);
        assert_eq!(segments[2].pos, [100.0, 80.0, 0.0]);
        assert_eq!((segments[2].kind, segments[2].how), (DROP_DOWN, 2));
        assert_eq!(segments[2].portal, ([100.0, 75.0, 0.0], 100.0));
        assert!(!segments[2].ladder);
        Ok(())
    }

    #[test]
    fn test_last_point_is_where_a_path_of_that_many_segments_ends() {
        let memory = path(&WALK);
        assert_eq!(last_point(&memory, 5), Some([100.0, 300.0, -188.0]));
        assert_eq!(last_point(&memory, 3), Some([100.0, 80.0, 0.0]));
        assert_eq!(last_point(&memory, 1), Some([0.0, 0.0, 0.0]));
    }

    #[test]
    fn test_last_point_a_path_let_go_or_no_path_ends_nowhere() {
        let memory = path(&WALK);
        for count in [0, -1, PATH_SEGMENT_MOST as i32 + 1] {
            assert_eq!(last_point(&memory, count), None, "{count}");
        }
        assert_eq!(last_point(&memory[1..], 5), None, "not a path's bytes");
    }

    #[test]
    fn test_read_refuses_a_count_no_path_has() {
        let memory = path(&WALK);
        for count in [-1, 0, 1, PATH_SEGMENT_MOST as i32 + 1] {
            assert!(read(&memory, count).is_err(), "{count}");
        }
        assert!(read(&memory[1..], 5).is_err(), "not a path's bytes");
    }

    #[test]
    fn test_read_refuses_bytes_that_are_laid_out_otherwise() {
        // a type the SDK has not
        let mut odd = path(&WALK);
        odd[PATH_SEGMENT_SIZE + SEGMENT_TYPE] = 77;
        assert!(read(&odd, 5).is_err());
        // a length that is not the distance between its ends
        let mut stretched = path(&WALK);
        put(&mut stretched, SEGMENT_LENGTH, 500.0);
        assert!(read(&stretched, 5).is_err());
        // a point that is no number
        let mut nowhere = path(&WALK);
        put(&mut nowhere, SEGMENT_POS, f32::NAN);
        assert!(read(&nowhere, 5).is_err());
        // more segments claimed than were laid: the sixth is nothing, a length of 0 to nowhere
        assert!(read(&path(&WALK), 7).is_err());
    }

    #[test]
    fn test_waypoints_a_drop_has_its_opening_and_its_landing_stays_under_it() -> Result<(), String>
    {
        let way = waypoints(&read(&path(&WALK), 5)?);
        assert_eq!(way[1].kind, Kind::Ground);
        let opening = Opening {
            center: [100.0, 75.0, 0.0],
            half_width: 100.0,
            out: [0.0, 1.0],
        };
        assert_eq!(way[2].kind, Kind::Drop(opening), "entered going south");
        assert_eq!(way[3].kind, Kind::Fixed, "the landing");
        assert_eq!(way[4].kind, Kind::Ground);
        Ok(())
    }

    #[test]
    fn test_ladder_legs_are_the_segments_a_ladder_takes_with_their_ladder_and_area(
    ) -> Result<(), String> {
        let mut memory = path(&[
            ([0.0, 0.0, 0.0], 0, 9),
            ([60.0, 0.0, 0.0], LADDER_UP, 4),
            ([90.0, 0.0, 80.0], 0, 9),
            ([90.0, 40.0, 80.0], LADDER_DOWN, 5),
        ]);
        let (ladder, area) = (0x7F00_1234_5678_u64, 0x7F00_0000_9000_u64);
        for index in [1, 3] {
            let at = index * PATH_SEGMENT_SIZE;
            memory[at + SEGMENT_LADDER..at + SEGMENT_LADDER + 8]
                .copy_from_slice(&ladder.to_le_bytes());
            memory[at + SEGMENT_AREA..at + SEGMENT_AREA + 8].copy_from_slice(&area.to_le_bytes());
        }
        let memory: &[u8; BYTES] = memory.as_slice().try_into().map_err(|_| "a path's bytes")?;
        let legs = ladder_legs(memory, 4);
        assert_eq!(
            legs,
            [
                LadderLeg {
                    index: 1,
                    ladder,
                    up: true,
                    laid: [60.0, 0.0, 0.0],
                    area,
                    next: Some([90.0, 0.0, 80.0]),
                },
                LadderLeg {
                    index: 3,
                    ladder,
                    up: false,
                    laid: [90.0, 40.0, 80.0],
                    area,
                    next: None,
                },
            ]
        );
        assert_eq!(ladder_legs(memory, 2).len(), 1, "the first two segments");
        assert!(ladder_legs(memory, 0).is_empty(), "let go of");
        Ok(())
    }

    #[test]
    fn test_waypoints_what_is_climbed_or_on_a_ladder_is_fixed() -> Result<(), String> {
        let mut memory = path(&[
            ([0.0, 0.0, 0.0], 0, 9),
            ([50.0, 0.0, 0.0], CLIMB_UP, 1),
            ([60.0, 0.0, 40.0], 0, 1),
            ([60.0, 0.0, 200.0], LADDER_UP, 4),
            ([90.0, 0.0, 200.0], 0, 1),
        ]);
        memory[4 * PATH_SEGMENT_SIZE + SEGMENT_LADDER] = 1;
        let kinds: Vec<Kind> = waypoints(&read(&memory, 5)?)
            .iter()
            .map(|w| w.kind)
            .collect();
        assert_eq!(
            kinds,
            [
                Kind::Ground,
                Kind::Climb,
                Kind::Ground,
                Kind::Fixed,
                Kind::Fixed
            ]
        );
        Ok(())
    }

    /// A walk the mesh takes up onto a sliver and down off it.
    const SILL: [(P3, i32, i32); 5] = [
        ([0.0, 0.0, 0.0], 0, 9),
        ([100.0, 0.0, 0.0], CLIMB_UP, 1),
        ([120.0, 0.0, 19.0], 0, 1),
        ([125.0, 0.0, 19.0], DROP_DOWN, 1),
        ([125.0, 0.0, 0.0], 0, 1),
    ];

    #[test]
    fn test_write_a_climb_laid_as_a_walk_is_a_segment_on_the_ground() -> Result<(), String> {
        let mut memory = path(&SILL);
        let segments = read(&memory, 5)?;
        let mut laid = waypoints(&segments);
        laid[1].kind = Kind::Ground;
        laid[2].pos = [120.0, 0.0, 0.0];
        assert_eq!(
            write(&mut memory, &segments, &laid),
            2,
            "one retyped, one moved"
        );
        let again = read(&memory, 5)?;
        assert_eq!(again[1].kind, ON_GROUND, "walked");
        assert_eq!(again[2].pos, [120.0, 0.0, 0.0]);
        assert_eq!(again[3].kind, DROP_DOWN, "a drop left a drop stays one");
        Ok(())
    }

    #[test]
    fn test_write_retypes_nothing_but_a_climb_laid_as_a_walk() -> Result<(), String> {
        let mut memory = path(&SILL);
        let before = memory.clone();
        let segments = read(&memory, 5)?;
        assert_eq!(write(&mut memory, &segments, &waypoints(&segments)), 0);
        assert_eq!(memory, before);
        Ok(())
    }

    #[test]
    fn test_write_moves_the_points_and_keeps_the_path_one_read_takes() -> Result<(), String> {
        let mut memory = path(&WALK);
        let segments = read(&memory, 5)?;
        let mut laid = waypoints(&segments);
        laid[1].pos = [100.0, -30.0, 0.0];
        laid[2].pos = [140.0, 90.0, 0.0];
        laid[3].pos = [140.0, 90.0, -188.0];
        let points: Vec<P3> = laid.iter().map(|w| w.pos).collect();
        assert_eq!(write(&mut memory, &segments, &laid), 3);
        let again = read(&memory, 5)?;
        let read_back: Vec<P3> = again.iter().map(|s| s.pos).collect();
        assert_eq!(read_back, points, "and its lengths are its distances still");
        assert_eq!(
            point(&memory, 2 * PATH_SEGMENT_SIZE + SEGMENT_FORWARD),
            [0.0, 0.0, -1.0],
            "a drop goes straight down"
        );
        let last = float(&memory, 4 * PATH_SEGMENT_SIZE + SEGMENT_DISTANCE);
        let whole: f32 = points.windows(2).map(|leg| distance(leg[0], leg[1])).sum();
        assert!((last - whole).abs() < 0.01);
        Ok(())
    }

    #[test]
    fn test_write_writes_nothing_where_no_point_moved() -> Result<(), String> {
        let mut memory = path(&WALK);
        let before = memory.clone();
        let segments = read(&memory, 5)?;
        assert_eq!(write(&mut memory, &segments, &waypoints(&segments)), 0);
        assert_eq!(memory, before);
        Ok(())
    }
}
