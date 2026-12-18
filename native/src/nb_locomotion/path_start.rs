//! The area a bot player's search starts from. The engine's search starts from the bot's last
//! known area (`CBaseCombatCharacter::m_lastNavArea`), which it updates only while the bot stands
//! on the ground within reach of an area: a bot swimming, or carried off the mesh, keeps the one
//! it left, however far behind. A search from there lays a path that starts where the bot is not.
//! So where the bot stands in no area, or the last one is further from its feet than
//! `START_AREA_RANGE`, the search starts from the area nearest it (`navmesh.GetNearestNavArea`
//! within `NEAREST_AREA_REACH`); `path_compute_bind` sets it for the search alone, through a
//! [`Substituted`] that puts the last known area back however the search ends.

use crate::nb_locomotion::clearance::Area;

/// How far a bot's feet may be from its last known area and still start a search there.
pub const START_AREA_RANGE: f64 = 100.0;
/// How far the area nearest a bot is looked for, when its last known area is not the start.
pub const NEAREST_AREA_REACH: f64 = 500.0;

/// How far `feet` are from `area`'s floor: to its closest point, height included.
pub fn distance(area: &Area, feet: [f64; 3]) -> f64 {
    let at = area.closest_point(feet);
    ((at[0] - feet[0]).powi(2) + (at[1] - feet[1]).powi(2) + (at[2] - feet[2]).powi(2)).sqrt()
}

/// Whether a search from `feet` must not start from `last` (the bot's last known area, if any).
pub fn stale(last: Option<&Area>, feet: [f64; 3]) -> bool {
    last.is_none_or(|area| distance(area, feet) > START_AREA_RANGE)
}

/// The area the search starts from in place of the last known one: `nearest` where the last is
/// stale, nothing where it holds (or where no area is near either).
pub fn start<A>(
    last: Option<&Area>,
    feet: [f64; 3],
    nearest: impl FnOnce() -> Option<A>,
) -> Option<A> {
    if stale(last, feet) {
        nearest()
    } else {
        None
    }
}

/// A place written over for a while, what it held put back as this is dropped, however the
/// frame holding it ends: a Lua error unwinds through the Rust frames between it and the `pcall`
/// catching it and drops what they hold (foundation's `lua`), as a panic does.
pub struct Substituted<T: Copy> {
    place: *mut T,
    held: T,
}

impl<T: Copy> Substituted<T> {
    /// `value` written at `place`, what it held kept to put back.
    ///
    /// # Safety
    /// `place` is valid for reads and writes of a `T`, aligned, until this is dropped, and on the
    /// thread that drops it.
    pub unsafe fn write(place: *mut T, value: T) -> Substituted<T> {
        // SAFETY: the caller holds `place` valid and aligned for a `T`, for reads and writes
        let held = unsafe { place.read() };
        // SAFETY: as the read above: `place` is valid and aligned for a write of a `T`
        unsafe { place.write(value) };
        Substituted { place, held }
    }
}

impl<T: Copy> Drop for Substituted<T> {
    fn drop(&mut self) {
        // SAFETY: `write`'s caller holds `place` valid until this is dropped
        unsafe { self.place.write(self.held) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_substituted_puts_back_what_the_place_held_once_dropped() {
        let mut place = 7_u64;
        // SAFETY: `place` is a live local `u64`, valid and aligned, and outlives the guard
        let substituted = unsafe { Substituted::write(&mut place, 9) };
        // SAFETY: `place` is a live, initialised local `u64`
        assert_eq!(unsafe { std::ptr::read(&place) }, 9);
        drop(substituted);
        assert_eq!(place, 7);
    }

    #[test]
    fn test_substituted_puts_back_what_the_place_held_as_an_unwind_passes() {
        let mut place = 7_u64;
        let at: *mut u64 = &mut place;
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            // SAFETY: `at` points at the live local `place`, which outlives the guard
            let _substituted = unsafe { Substituted::write(at, 9) };
            panic!("the search raised");
        }));
        assert!(unwound.is_err());
        assert_eq!(place, 7);
    }

    /// A flat area 100 across, its floor at `z`.
    fn floor(id: u32, x: f32, z: f32) -> Area {
        Area {
            id,
            attributes: 0,
            nw: [x, 0.0, z],
            se: [x + 100.0, 100.0, z],
            ne_z: z,
            sw_z: z,
            center: [x + 50.0, 50.0, z],
        }
    }

    #[test]
    fn test_start_keeps_the_last_area_the_bot_stands_on() {
        let last = floor(1, 0.0, 0.0);
        let asked = std::cell::Cell::new(false);
        let start = start(Some(&last), [50.0, 50.0, 0.0], || {
            asked.set(true);
            Some(2)
        });
        assert_eq!(start, None);
        assert!(
            !asked.get(),
            "the nearest area is looked for only when the last is stale"
        );
    }

    #[test]
    fn test_start_keeps_the_last_area_within_the_range() {
        let last = floor(1, 0.0, 0.0);
        let feet = [100.0 + START_AREA_RANGE - 1.0, 50.0, 0.0];
        assert_eq!(start(Some(&last), feet, || Some(2)), None);
    }

    #[test]
    fn test_start_takes_the_nearest_area_with_no_last_area() {
        assert_eq!(start(None, [0.0, 0.0, 0.0], || Some(2)), Some(2));
    }

    #[test]
    fn test_start_takes_the_nearest_area_when_the_last_is_far_across() {
        // left on the pool's edge, swum across it
        let last = floor(1, 0.0, 0.0);
        let feet = [100.0 + START_AREA_RANGE + 1.0, 50.0, 0.0];
        assert_eq!(start(Some(&last), feet, || Some(2)), Some(2));
    }

    #[test]
    fn test_start_takes_the_nearest_area_when_the_last_is_far_above() {
        // sunk to the pool's floor, under the area it walked in from
        let last = floor(1, 0.0, 0.0);
        let feet = [50.0, 50.0, -(START_AREA_RANGE + 1.0)];
        assert_eq!(start(Some(&last), feet, || Some(2)), Some(2));
    }

    #[test]
    fn test_start_keeps_the_last_area_when_none_is_near() {
        let last = floor(1, 0.0, 0.0);
        let feet = [5000.0, 50.0, 0.0];
        assert_eq!(start::<u32>(Some(&last), feet, || None), None);
    }
}
