//! How a soldier moves among others, as ILocomotion leaves it to the bot: the push
//! that spaces it from its teammates, across the ground. It runs every update, so it
//! is Rust; the engine's own locomotion walks the path.

/// How near a teammate pushes, and how far above or below one no longer does.
pub const SPACING: f32 = 72.0;
pub const SPACING_HEIGHT: f32 = 64.0;
/// Nearer than this, no direction between them can be trusted.
const TOGETHER: f32 = 1.0;
/// Radians: successive whole numbers fall well apart around a circle.
const GOLDEN_ANGLE: f32 = 2.399_963;

/// How many ticks a soldier's separation is spread over: computed on one tick in this many, its
/// turn by its key, and held between (ARCHITECTURE §7.4 #1), so a wave does not all compute it
/// on one tick.
pub const SEPARATION_PHASES: u64 = 4;

/// Whether `key` (a soldier's) has its turn on `tick`, of `phases`.
pub fn phased(tick: u64, key: usize, phases: u64) -> bool {
    phases <= 1 || tick.wrapping_add(key as u64).is_multiple_of(phases)
}

/// Which way, and how hard from 0 to 1, a soldier at `me` is pushed by the teammates at
/// `others`, across the ground: boids' separation, harder the nearer. `tie` tells apart those
/// standing exactly together, whom no direction separates otherwise.
pub fn separation(me: [f32; 3], others: &[[f32; 3]], tie: u32) -> [f32; 2] {
    let (mut x, mut y) = (0.0, 0.0);
    for other in others {
        if (other[2] - me[2]).abs() > SPACING_HEIGHT {
            continue;
        }
        let (dx, dy) = (me[0] - other[0], me[1] - other[1]);
        let distance = (dx * dx + dy * dy).sqrt();
        if distance >= SPACING {
            continue;
        }
        let strength = 1.0 - distance / SPACING;
        let (away_x, away_y) = if distance < TOGETHER {
            let angle = tie as f32 * GOLDEN_ANGLE;
            (angle.cos(), angle.sin())
        } else {
            (dx / distance, dy / distance)
        };
        x += away_x * strength;
        y += away_y * strength;
    }
    let length = (x * x + y * y).sqrt();
    if length > 1.0 {
        [x / length, y / length]
    } else {
        [x, y]
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_phased_gives_each_key_one_tick_in_its_phases() {
        for key in 0..8usize {
            let turns = (0..8u64)
                .filter(|&tick| super::phased(tick, key, 4))
                .count();
            assert_eq!(turns, 2, "key {key}");
        }
        let together = (0..4usize).filter(|&key| super::phased(5, key, 4)).count();
        assert_eq!(together, 1, "one key of four a tick");
        assert!(super::phased(3, 7, 1), "one phase: every tick");
    }

    use super::*;

    const ME: [f32; 3] = [0.0, 0.0, 0.0];

    fn length(push: [f32; 2]) -> f32 {
        (push[0] * push[0] + push[1] * push[1]).sqrt()
    }

    #[test]
    fn nobody_near_pushes_nothing() {
        assert_eq!(separation(ME, &[], 1), [0.0, 0.0]);
        assert_eq!(separation(ME, &[[SPACING + 1.0, 0.0, 0.0]], 1), [0.0, 0.0]);
    }

    #[test]
    fn a_teammate_pushes_it_away() {
        let push = separation(ME, &[[10.0, 0.0, 0.0]], 1);
        assert!(push[0] < 0.0, "{push:?}");
        assert!(push[1].abs() < 0.001, "{push:?}");
    }

    #[test]
    fn the_nearer_the_harder() {
        let near = separation(ME, &[[10.0, 0.0, 0.0]], 1);
        let far = separation(ME, &[[60.0, 0.0, 0.0]], 1);
        assert!(length(near) > length(far), "{near:?} {far:?}");
    }

    #[test]
    fn it_never_pushes_harder_than_one() {
        let crowd = [
            [5.0, 0.0, 0.0],
            [6.0, 1.0, 0.0],
            [5.0, -1.0, 0.0],
            [7.0, 0.0, 0.0],
        ];
        assert!(length(separation(ME, &crowd, 1)) <= 1.0 + 0.001);
    }

    #[test]
    fn teammates_either_side_cancel() {
        let push = separation(ME, &[[20.0, 0.0, 0.0], [-20.0, 0.0, 0.0]], 1);
        assert!(length(push) < 0.001, "{push:?}");
    }

    #[test]
    fn one_on_another_floor_does_not_push() {
        assert_eq!(
            separation(ME, &[[0.0, 5.0, SPACING_HEIGHT + 1.0]], 1),
            [0.0, 0.0]
        );
    }

    #[test]
    fn two_on_the_same_spot_go_different_ways() {
        let a = separation(ME, &[ME], 1);
        let b = separation(ME, &[ME], 2);
        assert!(length(a) > 0.5, "pushed, not stuck together: {a:?}");
        assert!(
            a[0] * b[0] + a[1] * b[1] < length(a) * length(b) * 0.99,
            "{a:?} {b:?}"
        );
    }
}
