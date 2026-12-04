//! What the engine's `IEngineTrace::TraceRay` is handed and hands back, as plain values: the
//! `Ray_t` of a line and the `trace_t` it fills, and whether a line reached its target.
//! `engine_world` calls the engine with them; nothing here touches it.
//!
//! The layouts are the Source SDK's, but for the one thing found live on win64: `Ray_t` is four
//! 16-byte aligned vectors, a pointer and two flags, 80 bytes (win64's build has the flags
//! before the pointer, linux64's after it, as the SDK's header); `trace_t` begins with
//! `CBaseTrace` (its fraction at 44, its `allsolid` and `startsolid` flags at 54 and 55) and
//! `CGameTrace` ends with the entity hit, a pointer at 88, on both. They are what the smoke run checks the engine's own traces against
//! (`ns_smoke.lua`), not something read from the binary.

/// `MASK_SHOT`: what a bullet is stopped by (`CONTENTS_SOLID | MOVEABLE | MONSTER | WINDOW |
/// DEBRIS | HITBOX`), which a bot's sight is too.
pub const MASK_SHOT: u32 = 0x4600_4003;

/// `Ray_t`, the SDK's, for a line: where it starts and its delta.
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    start: [f32; 4],
    delta: [f32; 4],
    start_offset: [f32; 4],
    extents: [f32; 4],
    /// On win64 at 64 and 65, before the transform: found by writing the two flags at each byte
    /// past the vectors and holding a trace to `util.TraceLine`.
    #[cfg(windows)]
    is_ray: bool,
    #[cfg(windows)]
    is_swept: bool,
    world_axis_transform: usize,
    /// On linux64 at 72 and 73, after the transform, as the SDK's header has them: where
    /// engine.so's CM_BoxTrace reads them.
    #[cfg(not(windows))]
    is_ray: bool,
    #[cfg(not(windows))]
    is_swept: bool,
}

const _: () = assert!(std::mem::size_of::<Ray>() == 80);
const _: () = assert!(std::mem::align_of::<Ray>() == 16);

impl Ray {
    /// The ray of the line from `from` to `to`: a point, swept along their difference.
    pub fn line(from: [f32; 3], to: [f32; 3]) -> Ray {
        let delta = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
        Ray {
            start: [from[0], from[1], from[2], 0.0],
            delta: [delta[0], delta[1], delta[2], 0.0],
            start_offset: [0.0; 4],
            extents: [0.0; 4],
            world_axis_transform: 0,
            is_ray: true,
            is_swept: delta != [0.0; 3],
        }
    }
}

/// How many bytes a `trace_t` may take: the SDK's takes 104 on win64, and what the engine fills
/// is only what it is.
pub const TRACE_BYTES: usize = 256;
const FRACTION: usize = 44;
const ALL_SOLID: usize = 54;
const START_SOLID: usize = 55;
const ENTITY: usize = 88;

/// A `trace_t` for the engine to fill, zeroed: a line that has not hit (fraction 0) is not one
/// that reached its end, so a trace the engine did not fill is never read as a clear one.
#[repr(C, align(16))]
#[derive(Clone, Copy)]
pub struct Trace(pub [u8; TRACE_BYTES]);

impl Default for Trace {
    fn default() -> Trace {
        Trace([0; TRACE_BYTES])
    }
}

impl Trace {
    /// How far along its line it got, from 0 to 1.
    pub fn fraction(&self) -> f32 {
        f32::from_le_bytes([
            self.0[FRACTION],
            self.0[FRACTION + 1],
            self.0[FRACTION + 2],
            self.0[FRACTION + 3],
        ])
    }

    /// Where it ended, as the engine says (`endpos`, after the start position at 0).
    pub fn end_position(&self) -> [f32; 3] {
        let f = |at: usize| {
            f32::from_le_bytes([self.0[at], self.0[at + 1], self.0[at + 2], self.0[at + 3]])
        };
        [f(12), f(16), f(20)]
    }

    /// The contents it stopped at (`contents`, after the fraction).
    pub fn contents(&self) -> i32 {
        i32::from_le_bytes([self.0[48], self.0[49], self.0[50], self.0[51]])
    }

    /// Whether it began inside something solid.
    pub fn start_solid(&self) -> bool {
        self.0[START_SOLID] != 0
    }

    /// Whether the whole of it was inside something solid.
    pub fn all_solid(&self) -> bool {
        self.0[ALL_SOLID] != 0
    }

    /// The entity it hit, as an address; none (0) for the world, or nothing.
    pub fn entity(&self) -> usize {
        let mut bytes = [0u8; 8];
        bytes.copy_from_slice(&self.0[ENTITY..ENTITY + 8]);
        usize::from_le_bytes(bytes)
    }

    /// Whether the line reached `target` or nothing: it got all the way, or what stopped it was
    /// the target (an address, 0 for none).
    pub fn reached(&self, target: usize) -> bool {
        self.fraction() >= 1.0 || (target != 0 && self.entity() == target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ray_line_starts_where_the_line_does_and_sweeps_along_it() {
        let ray = Ray::line([1.0, 2.0, 3.0], [4.0, 6.0, 3.0]);
        assert_eq!(ray.start, [1.0, 2.0, 3.0, 0.0]);
        assert_eq!(ray.delta, [3.0, 4.0, 0.0, 0.0]);
        assert_eq!(ray.extents, [0.0; 4], "a line has no extent");
        assert!(ray.is_ray && ray.is_swept);
        assert_eq!(ray.world_axis_transform, 0);
    }

    /// Where the ray's flags and transform are in it.
    fn offsets(ray: &Ray) -> [usize; 3] {
        let at = |field: *const u8| field as usize - ray as *const Ray as usize;
        [
            at(&ray.is_ray as *const bool as *const u8),
            at(&ray.is_swept as *const bool as *const u8),
            at(&ray.world_axis_transform as *const usize as *const u8),
        ]
    }

    #[cfg(windows)]
    #[test]
    fn test_ray_the_flags_are_at_64_and_65_and_the_transform_at_72() {
        let ray = Ray::line([0.0; 3], [1.0, 0.0, 0.0]);
        assert_eq!(offsets(&ray), [64, 65, 72]);
    }

    /// linux64's engine.so has the SDK's order: the transform after the vectors, then the flags.
    #[cfg(not(windows))]
    #[test]
    fn test_ray_the_transform_is_at_64_and_the_flags_at_72_and_73() {
        let ray = Ray::line([0.0; 3], [1.0, 0.0, 0.0]);
        assert_eq!(offsets(&ray), [72, 73, 64]);
    }

    /// GMod's linux64 engine.so, when NEXTSOLDIER_ENGINE_SO names it: TraceRay's trace of the
    /// world (the call it makes with `computeEndpt` 1, CM_BoxTrace) reads a byte of the ray at
    /// each flag's offset (`movzx r32, byte [reg + disp8]`).
    #[cfg(not(windows))]
    #[test]
    fn test_ray_engine_so_reads_the_flags_where_the_ray_has_them(
    ) -> Result<(), Box<dyn std::error::Error>> {
        use crate::memory::abi::itanium::ENGINE_TRACE_RAY;
        let Some(file) = crate::memory::image::engine_so() else {
            return Ok(());
        };
        let image = crate::memory::elf::parse_file(&file)?;
        let found =
            crate::memory::engine_layout::read(&crate::memory::rtti::Itanium, &image, "engine.so")?;
        let trace_ray = image.slots(found.trace)[ENGINE_TRACE_RAY];
        let code = image.code_upto(trace_ray, 0x200).ok_or("no code")?;
        // mov ecx, 1; ...; call rel32
        let set = code
            .windows(5)
            .position(|w| w == [0xB9, 1, 0, 0, 0])
            .ok_or("no mov ecx, 1")?;
        let call = (set + 5..set + 20)
            .find(|&at| code[at] == 0xE8)
            .ok_or("no call after it")?;
        let rel = i32::from_le_bytes([
            code[call + 1],
            code[call + 2],
            code[call + 3],
            code[call + 4],
        ]);
        let box_trace = (trace_ray + call + 5).wrapping_add_signed(rel as isize);
        let body = image.code_upto(box_trace, 0x400).ok_or("no code")?;
        let reads = |disp: usize| {
            body.windows(4).any(|w| {
                w[0] == 0x0F && w[1] == 0xB6 && w[2] & 0xC0 == 0x40 && w[3] as usize == disp
            })
        };
        let [is_ray, is_swept, _] = offsets(&Ray::line([0.0; 3], [1.0, 0.0, 0.0]));
        assert!(reads(is_ray), "m_IsRay at {is_ray}");
        assert!(reads(is_swept), "m_IsSwept at {is_swept}");
        Ok(())
    }

    #[test]
    fn test_ray_line_of_no_length_is_not_swept() {
        let ray = Ray::line([5.0, 5.0, 5.0], [5.0, 5.0, 5.0]);
        assert!(ray.is_ray && !ray.is_swept);
    }

    #[test]
    fn test_ray_is_the_sdks_size_and_alignment() {
        assert_eq!(std::mem::size_of::<Ray>(), 80);
        assert_eq!(std::mem::align_of::<Ray>(), 16);
        assert_eq!(std::mem::align_of::<Trace>(), 16);
    }

    fn trace(fraction: f32, entity: usize) -> Trace {
        let mut t = Trace::default();
        t.0[FRACTION..FRACTION + 4].copy_from_slice(&fraction.to_le_bytes());
        t.0[ENTITY..ENTITY + 8].copy_from_slice(&entity.to_le_bytes());
        t
    }

    #[test]
    fn test_trace_reads_what_the_engine_filled() {
        let mut t = trace(0.25, 0xABCD);
        t.0[START_SOLID] = 1;
        assert_eq!(t.fraction(), 0.25);
        assert_eq!(t.entity(), 0xABCD);
        assert!(t.start_solid() && !t.all_solid());
        t.0[ALL_SOLID] = 1;
        assert!(t.all_solid());
    }

    #[test]
    fn test_trace_reached_a_clear_line_reaches_whatever_the_target() {
        assert!(trace(1.0, 0).reached(0));
        assert!(trace(1.0, 0).reached(0x10));
    }

    #[test]
    fn test_trace_reached_a_line_stopped_short_reached_only_what_stopped_it() {
        assert!(trace(0.5, 0x10).reached(0x10), "the target is what it hit");
        assert!(
            !trace(0.5, 0x20).reached(0x10),
            "something else is in the way"
        );
        assert!(!trace(0.5, 0).reached(0x10), "the world is in the way");
        assert!(!trace(0.5, 0).reached(0), "no target: stopped is not clear");
    }

    #[test]
    fn test_trace_an_unfilled_trace_is_not_a_clear_line() {
        assert!(!Trace::default().reached(0));
        assert!(!Trace::default().reached(0x10));
    }

    #[test]
    fn test_mask_shot_is_the_sdks() {
        let (solid, window, moveable, monster, debris, hitbox) = (
            0x1u32,
            0x2u32,
            0x4000u32,
            0x200_0000u32,
            0x400_0000u32,
            0x4000_0000u32,
        );
        assert_eq!(
            MASK_SHOT,
            solid | window | moveable | monster | debris | hitbox
        );
    }
}
