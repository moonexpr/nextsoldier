//! What a soldier knows of the others about it, as IVision keeps it. The engine is asked
//! where they are (`crate::engine`); which of them matters is decided here.

use crate::nb_body::look::Point;

/// IVision::GetClosestKnown: the nearest of `known` to `eye`, nearer than `range`. Of
/// those exactly as near, the first.
pub fn closest_known(eye: Point, known: &[Point], range: f32) -> Option<Point> {
    let mut best = None;
    let mut nearest = range;
    for &at in known {
        let far =
            ((at[0] - eye[0]).powi(2) + (at[1] - eye[1]).powi(2) + (at[2] - eye[2]).powi(2)).sqrt();
        if far < nearest {
            nearest = far;
            best = Some(at);
        }
    }
    best
}

/// How near a threat is before the head's turn to it counts for more than its danger: L4D2's
/// `sb_close_threat_range` (SurvivorAttack's ThreatSelector).
pub const CLOSE_THREAT_RANGE: f32 = 200.0;

/// How far round from `view` (a unit vector) a threat at `threat` lies from `eye`, across the
/// ground: 0 dead ahead, 0.5 beside, 1 behind (L4D2's aim error). One standing on the eye is
/// dead ahead.
pub fn aim_error(eye: Point, view: Point, threat: Point) -> f32 {
    let (dx, dy) = (threat[0] - eye[0], threat[1] - eye[1]);
    let flat = (dx * dx + dy * dy).sqrt();
    if flat == 0.0 {
        return 0.0;
    }
    let (vx, vy) = (view[0], view[1]);
    let view_flat = (vx * vx + vy * vy).sqrt();
    if view_flat == 0.0 {
        return 0.0;
    }
    let along = (dx * vx + dy * vy) / (flat * view_flat);
    1.0 - 0.5 * (along + 1.0)
}

fn range_between(a: Point, b: Point) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// Whether threat `a` outranks threat `b` for being close (L4D2's ThreatSelector): one within
/// [`CLOSE_THREAT_RANGE`] of `eye` outranks one that is not; of two within it, the one needing
/// the smaller turn of the head from `view` ([`aim_error`]). `None` where neither is close, or
/// both need the same turn: the ranking's other rules decide then.
pub fn near_threat_rank(eye: Point, view: Point, a: Point, b: Point) -> Option<bool> {
    let (near_a, near_b) = (
        range_between(eye, a) < CLOSE_THREAT_RANGE,
        range_between(eye, b) < CLOSE_THREAT_RANGE,
    );
    match (near_a, near_b) {
        (false, false) => None,
        (true, false) => Some(true),
        (false, true) => Some(false),
        (true, true) => {
            let (ea, eb) = (aim_error(eye, view, a), aim_error(eye, view, b));
            if ea == eb {
                None
            } else {
                Some(ea < eb)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EYE: Point = [0.0, 0.0, 64.0];
    const AHEAD: Point = [1.0, 0.0, 0.0];

    #[test]
    fn test_aim_error_is_0_ahead_half_beside_1_behind() {
        assert_eq!(aim_error(EYE, AHEAD, [100.0, 0.0, 64.0]), 0.0);
        assert_eq!(aim_error(EYE, AHEAD, [0.0, 100.0, 64.0]), 0.5);
        assert_eq!(aim_error(EYE, AHEAD, [-100.0, 0.0, 64.0]), 1.0);
    }

    #[test]
    fn test_aim_error_leaves_height_out() {
        assert_eq!(aim_error(EYE, AHEAD, [100.0, 0.0, 500.0]), 0.0);
        assert_eq!(aim_error(EYE, [0.6, 0.0, 0.8], [100.0, 0.0, 64.0]), 0.0);
    }

    #[test]
    fn test_aim_error_of_one_on_the_eye_is_ahead() {
        assert_eq!(aim_error(EYE, AHEAD, EYE), 0.0);
    }

    #[test]
    fn test_near_threat_rank_has_no_say_when_neither_is_close() {
        assert_eq!(
            near_threat_rank(EYE, AHEAD, [300.0, 0.0, 64.0], [-300.0, 0.0, 64.0]),
            None
        );
    }

    #[test]
    fn test_near_threat_rank_puts_a_close_threat_over_a_far_one() {
        let (near, far) = ([-150.0, 0.0, 64.0], [300.0, 0.0, 64.0]);
        assert_eq!(
            near_threat_rank(EYE, AHEAD, near, far),
            Some(true),
            "behind, but close"
        );
        assert_eq!(near_threat_rank(EYE, AHEAD, far, near), Some(false));
    }

    #[test]
    fn test_near_threat_rank_of_two_close_prefers_the_smaller_turn_over_the_nearer() {
        let (beside, behind) = ([0.0, 150.0, 64.0], [-100.0, 0.0, 64.0]);
        assert_eq!(near_threat_rank(EYE, AHEAD, beside, behind), Some(true));
        assert_eq!(near_threat_rank(EYE, AHEAD, behind, beside), Some(false));
    }

    #[test]
    fn test_near_threat_rank_of_two_close_needing_the_same_turn_has_no_say() {
        assert_eq!(
            near_threat_rank(EYE, AHEAD, [0.0, 150.0, 64.0], [0.0, -100.0, 64.0]),
            None
        );
    }

    #[test]
    fn test_close_threat_range_is_l4d2s() {
        assert_eq!(CLOSE_THREAT_RANGE, 200.0);
    }

    #[test]
    fn test_closest_known_none_when_nobody_is_known() {
        assert_eq!(closest_known(EYE, &[], 500.0), None);
    }

    #[test]
    fn test_closest_known_picks_the_nearest() {
        let known = [[300.0, 0.0, 64.0], [0.0, 100.0, 64.0], [0.0, 0.0, 400.0]];
        assert_eq!(closest_known(EYE, &known, 500.0), Some([0.0, 100.0, 64.0]));
    }

    #[test]
    fn test_closest_known_measures_height_too() {
        let known = [[0.0, 0.0, 264.0], [150.0, 0.0, 64.0]];
        assert_eq!(closest_known(EYE, &known, 500.0), Some([150.0, 0.0, 64.0]));
    }

    #[test]
    fn test_closest_known_ignores_one_at_or_beyond_range() {
        assert_eq!(closest_known(EYE, &[[100.0, 0.0, 64.0]], 100.0), None);
        assert_eq!(
            closest_known(EYE, &[[99.0, 0.0, 64.0]], 100.0),
            Some([99.0, 0.0, 64.0])
        );
    }

    #[test]
    fn test_closest_known_ties_go_to_the_first() {
        let known = [[0.0, 50.0, 64.0], [50.0, 0.0, 64.0]];
        assert_eq!(closest_known(EYE, &known, 500.0), Some([0.0, 50.0, 64.0]));
    }
}
