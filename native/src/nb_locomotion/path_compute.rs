//! What `engine.ComputePath` needs of GMod's `Path:Compute` (a PathFollower's Lua method), read
//! from that method's own code: the engine computes a path with any `IPathCost` object, whose
//! cost it asks through the object's vtable (slot 0, `operator()`), so the binding hands it one
//! of ours and the engine's own search prices each link in Rust, with no Lua between.
//!
//! GMod's method (its entry `jmp`s to the body):
//!
//!   lea rcx, [rip + path_type]; mov edx, 1; call get_userdata   the PathFollower at 1
//!   ucomiss xmm6, [rax + computing]                               refused while it computes
//!   ...; mov ecx, 3; call get_vector                              the goal at 3
//!   lea r14, [rip + cost_vtable]                                  its IPathCost (Lua's)
//!   mov dword [rdi + computing], 1.0; ...; call compute           Path::Compute(path, bot,
//!                                                                 &goal, &cost, 0, true)
//!   ...; call [rdx + after]                                       the path's own, after
//!   ucomiss xmm6, [rdi + doomed]                                  deleted then, if Lua asked
//!
//! and its IPathCost's `operator()`, which reads a ladder's length at `ladder_length`.
//! A GMod update that moves any of these moves what is read, or refuses the binding of
//! ComputePath alone; it never calls a stale address.

use crate::memory::image::Image;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComputeLayout {
    /// GMod's `void* (const TypeInfo*, int stack_index)`: a typed userdata's object.
    pub get_userdata: usize,
    /// The PathFollower's type, as get_userdata takes it.
    pub path_type: usize,
    /// GMod's `Vector* (int stack_index)`.
    pub get_vector: usize,
    /// `bool Path::Compute(INextBot*, const Vector&, IPathCost&, float, bool)` as GMod
    /// instantiated it (its `this` the path).
    pub compute: usize,
    /// The path's float set to 1 while it computes.
    pub computing: usize,
    /// The path's float set when Lua deleted it mid-compute: deleted once done.
    pub doomed: usize,
    /// The vtable offset of the path's method GMod calls once computed.
    pub after: usize,
    /// `float CNavLadder::m_length`.
    pub ladder_length: usize,
}

fn rel32_target(code: &[u8], rva: usize, at: usize, end: usize) -> Option<usize> {
    let rel = i32::from_le_bytes(code.get(at..at + 4)?.try_into().ok()?);
    Some((rva + end).wrapping_add_signed(rel as isize))
}

fn disp32(code: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(code.get(at..at + 4)?.try_into().ok()?) as usize)
}

fn find(code: &[u8], from: usize, pattern: &[u8]) -> Option<usize> {
    code.get(from..)?
        .windows(pattern.len())
        .position(|w| w == pattern)
        .map(|at| from + at)
}

/// The body of GMod's `Path:Compute`: its entry jumps there.
fn body<'a>(image: &'a Image) -> Result<(usize, &'a [u8]), String> {
    let entry = image.lua_method("Compute").ok_or("no Lua method Compute")?;
    let code = image.code(entry, 0x40).ok_or("Compute is not code")?;
    let jmp = find(code, 0, &[0xE9]).ok_or("Compute's entry jumps nowhere")?;
    let target = rel32_target(code, entry, jmp + 1, jmp + 5).ok_or("its jump is cut short")?;
    let code = image
        .code(target, 0x270)
        .ok_or("Compute's body is not code")?;
    Ok((target, code))
}

/// The layout as the binary has it, or what it no longer holds.
pub fn read(image: &Image) -> Result<ComputeLayout, String> {
    let (rva, code) = body(image)?;
    // mov edx, 1; lea rcx, [rip + path_type]; call get_userdata
    let lea = find(code, 0, &[0x48, 0x8D, 0x0D]).ok_or("no path type")?;
    let path_type = rel32_target(code, rva, lea + 3, lea + 7).ok_or("cut short")?;
    if lea < 5
        || code.get(lea - 5..lea) != Some(&[0xBA, 0x01, 0x00, 0x00, 0x00][..])
        || code.get(lea + 7) != Some(&0xE8)
    {
        return Err("the path is not asked of the first argument".into());
    }
    let get_userdata = rel32_target(code, rva, lea + 8, lea + 12).ok_or("cut short")?;
    // ucomiss xmm6, [rax + disp32]
    let at = find(code, lea, &[0x0F, 0x2E, 0xB0]).ok_or("no computing check")?;
    let computing = disp32(code, at + 3).ok_or("cut short")?;
    // mov ecx, 3; then, within a register's save, call get_vector
    let at = find(code, at, &[0xB9, 0x03, 0x00, 0x00, 0x00]).ok_or("no goal asked")?;
    let call = (at + 5..(at + 16).min(code.len()))
        .find(|&i| code[i] == 0xE8)
        .ok_or("the goal's getter is not called")?;
    let get_vector = rel32_target(code, rva, call + 1, call + 5).ok_or("cut short")?;
    let at = call;
    // lea r14, [rip + cost_vtable]
    let at = find(code, at, &[0x4C, 0x8D, 0x35]).ok_or("no IPathCost")?;
    let cost_vtable = rel32_target(code, rva, at + 3, at + 7).ok_or("cut short")?;
    // mov dword [rdi + computing], 1.0
    let mut set = vec![0xC7, 0x87];
    set.extend_from_slice(&(computing as u32).to_le_bytes());
    set.extend_from_slice(&[0x00, 0x00, 0x80, 0x3F]);
    let at = find(code, 0, &set).ok_or("the computing flag is not set to 1")?;
    // the first call after: Path::Compute
    let call = find(code, at + set.len(), &[0xE8]).ok_or("no compute")?;
    let compute = rel32_target(code, rva, call + 1, call + 5).ok_or("cut short")?;
    // call [rdx + after]
    let at = find(code, call, &[0xFF, 0x92]).ok_or("no call after")?;
    let after = disp32(code, at + 2).ok_or("cut short")?;
    // ucomiss xmm6, [rdi + doomed]
    let at = find(code, at, &[0x0F, 0x2E, 0xB7]).ok_or("no deferred delete")?;
    let doomed = disp32(code, at + 3).ok_or("cut short")?;
    // the IPathCost's operator(): movss xmm6, [rbp + ladder_length] (rbp: the ladder)
    let operator = *image
        .slots(cost_vtable)
        .first()
        .ok_or("the IPathCost has no operator()")?;
    let code = image
        .code(operator, 0x180)
        .ok_or("its operator() is not code")?;
    let at = find(code, 0, &[0xF3, 0x0F, 0x10, 0x75]).ok_or("no ladder length read")?;
    let ladder_length = *code.get(at + 4).ok_or("cut short")? as usize;
    for (name, address) in [
        ("get_userdata", get_userdata),
        ("get_vector", get_vector),
        ("compute", compute),
    ] {
        if !image.is_code(address) {
            return Err(format!("{name} is not code"));
        }
    }
    if computing % 4 != 0 || doomed != computing + 4 || after % 8 != 0 {
        return Err("the path's fields are not as read".into());
    }
    Ok(ComputeLayout {
        get_userdata,
        path_type,
        get_vector,
        compute,
        computing,
        doomed,
        after,
        ladder_length,
    })
}

/// How a path was computed, as `Path::OnPathChanged` is told (the SDK's `ResultType`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathResult {
    /// It reaches the goal.
    Complete = 0,
    /// It reaches the area nearest the goal the search came to.
    Partial = 1,
    /// There is none.
    NoPath = 2,
}

/// What the SDK's `Path::Compute(bot, goal, costFunc)` asks of the engine, its path, its bot and
/// the mesh, in its own words: the port below calls these in the SDK's order. An area is a
/// `CNavArea*`, never null (`None` where the engine gives null).
pub trait PathEngine {
    /// What `bot->GetPosition()` gives: a reference, read again by `ComputePathDetails`.
    type Position: Copy;
    /// `Path::Invalidate`.
    fn invalidate(&mut self);
    /// `bot->GetPosition()`.
    fn position(&mut self) -> Self::Position;
    /// `bot->GetEntity()->GetLastKnownArea()`.
    fn start_area(&mut self) -> Option<usize>;
    /// `TheNavMesh->GetNearestNavArea(goal, true, reach, true)`.
    fn nearest_area(&mut self, goal: &[f32; 3], reach: f32) -> Option<usize>;
    /// `Path::BuildTrivialPath(bot, goal)`.
    fn build_trivial_path(&mut self, goal: &[f32; 3]);
    /// `area->GetZ(x, y)`.
    fn z_at(&mut self, area: usize, x: f32, y: f32) -> f32;
    /// `TheNavMesh->GetGroundHeight(pos, &pos.z)`.
    fn ground_height(&mut self, pos: &mut [f32; 3]);
    /// `bot->GetEntity()->GetTeamNumber()`.
    fn team(&mut self) -> i32;
    /// `NavAreaBuildPath(start, goalArea, &goal, costFunc, &closest, 0, team)`: whether it
    /// reached the goal, and the closest area it came to.
    fn build_path(
        &mut self,
        start: usize,
        goal_area: Option<usize>,
        goal: &[f32; 3],
        team: i32,
    ) -> (bool, Option<usize>);
    /// `area->GetParent()`.
    fn parent(&mut self, area: usize) -> Option<usize>;
    /// `area->GetParentHow()`.
    fn parent_how(&mut self, area: usize) -> i32;
    /// `m_segmentCount = count`.
    fn set_segment_count(&mut self, count: usize);
    /// `m_path[i].area = area; .how = how; .type = ON_GROUND`.
    fn set_area_segment(&mut self, i: usize, area: usize, how: i32);
    /// `m_path[i]`: `area`, `pos`, no ladder, `NUM_TRAVERSE_TYPES`, `ON_GROUND`.
    fn set_goal_segment(&mut self, i: usize, area: usize, pos: [f32; 3]);
    /// `Path::ComputePathDetails(bot, start)`.
    fn compute_details(&mut self, start: Self::Position) -> bool;
    /// `Path::Optimize(bot)`.
    fn optimize(&mut self);
    /// `Path::PostProcess()`.
    fn post_process(&mut self);
    /// `Path::OnPathChanged(bot, result)`.
    fn on_path_changed(&mut self, result: PathResult);
}

/// What the build sets that the port takes: `MAX_PATH_SEGMENTS`, and how far from the goal
/// its area is looked for (`maxDistanceToArea`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ComputeLimits {
    /// `MAX_PATH_SEGMENTS`.
    pub max_segments: usize,
    /// `maxDistanceToArea`.
    pub reach: f32,
}

/// The SDK's `Path::Compute(bot, goal, costFunc, 0, true)` (NextBotPath.h), its steps in its
/// order: whether a path reaches the goal.
pub fn compute<E: PathEngine>(engine: &mut E, goal: &[f32; 3], limits: ComputeLimits) -> bool {
    engine.invalidate();
    let start = engine.position();
    let Some(start_area) = engine.start_area() else {
        engine.on_path_changed(PathResult::NoPath);
        return false;
    };
    // check line-of-sight to the goal position when finding its nav area
    let goal_area = engine.nearest_area(goal, limits.reach);
    // GMod's build passes no requireGoalArea: the SDK's default, false
    if goal_area == Some(start_area) {
        engine.build_trivial_path(goal);
        return true;
    }
    // make sure path end position is on the ground
    let mut path_end = *goal;
    match goal_area {
        Some(area) => path_end[2] = engine.z_at(area, path_end[0], path_end[1]),
        None => engine.ground_height(&mut path_end),
    }
    let team = engine.team();
    let (path_result, closest) = engine.build_path(start_area, goal_area, goal, team);
    let Some(closest) = closest else {
        return false;
    };
    // count the areas back from the closest, room saved for the goal
    let mut count = 0;
    let mut area = Some(closest);
    while let Some(at) = area {
        count += 1;
        if at == start_area || count >= limits.max_segments - 1 {
            break;
        }
        area = engine.parent(at);
    }
    if count == 1 {
        engine.build_trivial_path(goal);
        return path_result;
    }
    let segments = count;
    engine.set_segment_count(segments);
    let mut area = Some(closest);
    while let (true, Some(at)) = (count > 0, area) {
        count -= 1;
        let how = engine.parent_how(at);
        engine.set_area_segment(count, at, how);
        area = engine.parent(at);
    }
    // includeGoalIfPathFails, true as GMod calls it: the goal appended
    engine.set_goal_segment(segments, closest, path_end);
    engine.set_segment_count(segments + 1);
    if !engine.compute_details(start) {
        engine.invalidate();
        engine.on_path_changed(PathResult::NoPath);
        return false;
    }
    engine.optimize();
    engine.post_process();
    engine.on_path_changed(if path_result {
        PathResult::Complete
    } else {
        PathResult::Partial
    });
    path_result
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fake engine: areas are numbers, each's parent and how in tables; every call logged.
    #[derive(Default)]
    struct Fake {
        log: Vec<String>,
        start: Option<usize>,
        nearest: Option<usize>,
        found: bool,
        closest: Option<usize>,
        parents: std::collections::HashMap<usize, usize>,
        details: bool,
        segments: Vec<(usize, usize, i32, Option<[f32; 3]>)>,
        count: usize,
    }

    impl PathEngine for Fake {
        type Position = [f32; 3];
        fn invalidate(&mut self) {
            self.log.push("Invalidate".into());
        }
        fn position(&mut self) -> [f32; 3] {
            self.log.push("GetPosition".into());
            [1.0, 2.0, 3.0]
        }
        fn start_area(&mut self) -> Option<usize> {
            self.log.push("GetLastKnownArea".into());
            self.start
        }
        fn nearest_area(&mut self, goal: &[f32; 3], reach: f32) -> Option<usize> {
            self.log.push(format!("GetNearestNavArea {goal:?} {reach}"));
            self.nearest
        }
        fn build_trivial_path(&mut self, goal: &[f32; 3]) {
            self.log.push(format!("BuildTrivialPath {goal:?}"));
        }
        fn z_at(&mut self, area: usize, x: f32, y: f32) -> f32 {
            self.log.push(format!("GetZ {area} {x} {y}"));
            50.0
        }
        fn ground_height(&mut self, pos: &mut [f32; 3]) {
            self.log.push("GetGroundHeight".into());
            pos[2] = -5.0;
        }
        fn team(&mut self) -> i32 {
            self.log.push("GetTeamNumber".into());
            3
        }
        fn build_path(
            &mut self,
            start: usize,
            goal_area: Option<usize>,
            _goal: &[f32; 3],
            team: i32,
        ) -> (bool, Option<usize>) {
            self.log
                .push(format!("NavAreaBuildPath {start} {goal_area:?} {team}"));
            (self.found, self.closest)
        }
        fn parent(&mut self, area: usize) -> Option<usize> {
            self.parents.get(&area).copied()
        }
        fn parent_how(&mut self, area: usize) -> i32 {
            area as i32 % 4
        }
        fn set_segment_count(&mut self, count: usize) {
            self.count = count;
            self.segments
                .resize(count.max(self.segments.len()), (0, 0, 0, None));
        }
        fn set_area_segment(&mut self, i: usize, area: usize, how: i32) {
            self.segments[i] = (i, area, how, None);
        }
        fn set_goal_segment(&mut self, i: usize, area: usize, pos: [f32; 3]) {
            self.segments.resize(i + 1, (0, 0, 0, None));
            self.segments[i] = (i, area, 9, Some(pos));
            self.count = i + 1;
        }
        fn compute_details(&mut self, start: [f32; 3]) -> bool {
            self.log.push(format!("ComputePathDetails {start:?}"));
            self.details
        }
        fn optimize(&mut self) {
            self.log.push("Optimize".into());
        }
        fn post_process(&mut self) {
            self.log.push("PostProcess".into());
        }
        fn on_path_changed(&mut self, result: PathResult) {
            self.log.push(format!("OnPathChanged {result:?}"));
        }
    }

    const LIMITS: ComputeLimits = ComputeLimits {
        max_segments: 256,
        reach: 200.0,
    };
    const GOAL: [f32; 3] = [10.0, 20.0, 30.0];

    /// A chain 1 <- 2 <- 3 <- 4 (4's parent 3, ...), searched from 1.
    fn chained() -> Fake {
        Fake {
            start: Some(1),
            nearest: Some(4),
            found: true,
            closest: Some(4),
            parents: [(4, 3), (3, 2), (2, 1)].into_iter().collect(),
            details: true,
            ..Fake::default()
        }
    }

    #[test]
    fn test_compute_follows_the_sdks_order_to_a_complete_path() {
        let mut fake = chained();
        assert!(compute(&mut fake, &GOAL, LIMITS));
        assert_eq!(
            fake.log,
            [
                "Invalidate",
                "GetPosition",
                "GetLastKnownArea",
                "GetNearestNavArea [10.0, 20.0, 30.0] 200",
                "GetZ 4 10 20",
                "GetTeamNumber",
                "NavAreaBuildPath 1 Some(4) 3",
                "ComputePathDetails [1.0, 2.0, 3.0]",
                "Optimize",
                "PostProcess",
                "OnPathChanged Complete",
            ]
        );
        assert_eq!(fake.count, 5, "four areas and the goal");
        let areas: Vec<(usize, i32)> = fake.segments.iter().map(|s| (s.1, s.2)).collect();
        assert_eq!(areas, [(1, 1), (2, 2), (3, 3), (4, 0), (4, 9)]);
        assert_eq!(
            fake.segments[4].3,
            Some([10.0, 20.0, 50.0]),
            "the goal on its area"
        );
    }

    #[test]
    fn test_compute_without_a_start_area_is_no_path() {
        let mut fake = Fake::default();
        assert!(!compute(&mut fake, &GOAL, LIMITS));
        assert_eq!(
            fake.log,
            [
                "Invalidate",
                "GetPosition",
                "GetLastKnownArea",
                "OnPathChanged NoPath"
            ]
        );
    }

    #[test]
    fn test_compute_in_the_goals_area_is_trivial() {
        let mut fake = Fake {
            nearest: Some(1),
            ..chained()
        };
        assert!(compute(&mut fake, &GOAL, LIMITS));
        assert_eq!(
            fake.log.last().map(String::as_str),
            Some("BuildTrivialPath [10.0, 20.0, 30.0]")
        );
        assert!(!fake.log.iter().any(|l| l.starts_with("NavAreaBuildPath")));
    }

    #[test]
    fn test_compute_off_the_mesh_takes_the_ground_height() {
        let mut fake = Fake {
            nearest: None,
            found: false,
            ..chained()
        };
        assert!(!compute(&mut fake, &GOAL, LIMITS));
        assert!(fake.log.contains(&"GetGroundHeight".to_owned()));
        assert!(fake.log.contains(&"NavAreaBuildPath 1 None 3".to_owned()));
        assert_eq!(fake.segments[4].3, Some([10.0, 20.0, -5.0]));
        assert_eq!(
            fake.log.last().map(String::as_str),
            Some("OnPathChanged Partial")
        );
    }

    #[test]
    fn test_compute_with_no_closest_area_returns_false_and_tells_nothing() {
        let mut fake = Fake {
            closest: None,
            ..chained()
        };
        assert!(!compute(&mut fake, &GOAL, LIMITS));
        assert!(fake
            .log
            .last()
            .is_some_and(|l| l.starts_with("NavAreaBuildPath")));
    }

    #[test]
    fn test_compute_one_area_away_is_trivial_with_the_searchs_result() {
        let mut fake = Fake {
            closest: Some(1),
            found: false,
            ..chained()
        };
        assert!(!compute(&mut fake, &GOAL, LIMITS));
        assert_eq!(
            fake.log.last().map(String::as_str),
            Some("BuildTrivialPath [10.0, 20.0, 30.0]")
        );
    }

    #[test]
    fn test_compute_whose_details_fail_is_invalidated_and_no_path() {
        let mut fake = Fake {
            details: false,
            ..chained()
        };
        assert!(!compute(&mut fake, &GOAL, LIMITS));
        let tail: Vec<&str> = fake.log.iter().rev().take(2).map(String::as_str).collect();
        assert_eq!(tail, ["OnPathChanged NoPath", "Invalidate"]);
    }

    /// The chain is cut at MAX_PATH_SEGMENTS - 1 areas, its last ones kept, room left for the
    /// goal.
    #[test]
    fn test_compute_cuts_a_long_chain_to_the_segments_it_has() {
        let mut fake = Fake {
            nearest: Some(400),
            closest: Some(400),
            parents: (2..=400).map(|a| (a, a - 1)).collect(),
            ..chained()
        };
        assert!(compute(&mut fake, &GOAL, LIMITS));
        assert_eq!(fake.count, 256);
        assert_eq!(
            fake.segments[0].1, 146,
            "400 - 254: the 255 areas nearest the goal"
        );
        assert_eq!(fake.segments[254].1, 400);
    }

    #[test]
    fn test_rel32_target_is_relative_to_the_instruction_s_end() {
        let code = [0xE8, 0x10, 0x00, 0x00, 0x00];
        assert_eq!(rel32_target(&code, 0x1000, 1, 5), Some(0x1015));
        let back = [0xE8, 0xF0, 0xFF, 0xFF, 0xFF];
        assert_eq!(rel32_target(&back, 0x1000, 1, 5), Some(0xFF5));
    }

    #[test]
    fn test_read_holds_the_running_binary() {
        let Some(bytes) = crate::memory::image::server_dll() else {
            return;
        };
        let image = crate::memory::pe::parse(&bytes, None).unwrap();
        let layout = read(&image).unwrap();
        assert_eq!(layout.get_userdata, 0x13B0E0);
        assert_eq!(layout.path_type, 0xDC1C60);
        assert_eq!(layout.get_vector, 0x1C6E40);
        assert_eq!(layout.compute, 0x1AE0C0);
        assert_eq!((layout.computing, layout.doomed), (0x5664, 0x5668));
        assert_eq!(layout.after, 0xD8);
        assert_eq!(layout.ladder_length, 0x18);
    }
}
