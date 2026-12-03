//! A NextBot's path cost, natively: the one function `Path:Compute` calls for each link it
//! expands (IPathCost), in place of base_nextbot2's three Lua closures (the search's bound, the
//! hull's clearance, the base's rule or the mode's strategy). Published as
//! `nextbot2.locomotion.path_cost.New(spec)` (`path_cost_bind`), on every build: it needs no
//! engine binding, only Lua's C API, so the LuaJIT tests hold it to its Lua twin
//! (`ENT:GetPathGenerator`'s composition, which runs where the binary does not).
//!
//! What it decides is here, apart from Lua: each verdict the link's facts give.

/// What a refused move costs, as NextBot's IPathCost has it.
pub const IMPASSABLE: f64 = -1.0;

/// The heights a walker's links are held to: a rise it jumps, a drop it survives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    pub jump_height: f64,
    pub death_drop_height: f64,
}

impl Limits {
    /// Whether a link changing height by `rise` is walked: below the jump, above the deadly
    /// drop (wetsands.path's Walkable).
    pub fn walkable(&self, rise: f64) -> bool {
        rise < self.jump_height && rise >= -self.death_drop_height
    }
}

/// What a link's rise adds to its length: nothing for a rise it walks; for a rise past its jump
/// onto an obstacle's top it goes round instead (`beside`: the way round's length past the
/// link's, the spec's `passBeside[id]`), that; None where the rise refuses it. A drop past death
/// is never gone round: it is no top.
pub fn rise_extra(rise: f64, limits: &Limits, beside: Option<f64>) -> Option<f64> {
    if limits.walkable(rise) {
        return Some(0.0);
    }
    match beside {
        Some(detour) if rise > 0.0 => Some(detour),
        _ => None,
    }
}

/// Whether a move whose search has spent `so_far` is past the search's `bound`: the cost
/// refuses a route dearer than it (TF2's maxPathLength, made relative: Pursuit.SearchBound).
pub fn past_bound(so_far: f64, bound: f64) -> bool {
    so_far > bound
}

/// The base rule's price of a move it allows: what the search has spent, then the step (the
/// link's length and what the class adds, `OnComputePath`) times the annotations' factor on the
/// area it enters (1: none); IMPASSABLE when the class refuses it.
pub fn base_price(so_far: f64, link: f64, extra: Option<f64>, factor: f64) -> f64 {
    match extra {
        Some(extra) if extra < 0.0 => IMPASSABLE,
        Some(extra) => so_far + (link + extra) * factor,
        None => so_far + link * factor,
    }
}

/// The length a move is priced by: a ladder's, else the engine's step length when it gave one
/// above 0, else the distance between the two areas' centres.
pub fn link_length(ladder: Option<f64>, length: Option<f64>, centres: impl FnOnce() -> f64) -> f64 {
    match (ladder, length) {
        (Some(ladder), _) => ladder,
        (None, Some(length)) if length > 0.0 => length,
        _ => centres(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMITS: Limits = Limits {
        jump_height: 64.0,
        death_drop_height: 200.0,
    };

    #[test]
    fn test_walkable_holds_a_rise_below_the_jump_and_a_drop_short_of_death() {
        assert!(LIMITS.walkable(0.0));
        assert!(LIMITS.walkable(63.9));
        assert!(!LIMITS.walkable(64.0), "the jump itself is too high");
        assert!(
            LIMITS.walkable(-200.0),
            "the deadly drop exactly is survived"
        );
        assert!(!LIMITS.walkable(-200.1));
    }

    #[test]
    fn test_rise_extra_goes_round_a_named_top_and_nothing_else() {
        assert_eq!(rise_extra(10.0, &LIMITS, None), Some(0.0), "walked");
        assert_eq!(
            rise_extra(10.0, &LIMITS, Some(30.0)),
            Some(0.0),
            "walked: no way round"
        );
        assert_eq!(
            rise_extra(128.0, &LIMITS, None),
            None,
            "too high, no top named"
        );
        assert_eq!(
            rise_extra(128.0, &LIMITS, Some(30.0)),
            Some(30.0),
            "gone round"
        );
        assert_eq!(
            rise_extra(-250.0, &LIMITS, Some(30.0)),
            None,
            "a deadly drop is no top"
        );
    }

    #[test]
    fn test_past_bound_refuses_only_beyond_it() {
        assert!(!past_bound(4096.0, 4096.0));
        assert!(past_bound(4096.5, 4096.0));
        assert!(!past_bound(0.0, f64::INFINITY), "no bound");
    }

    #[test]
    fn test_base_price_adds_the_link_and_the_class_s_extra() {
        assert_eq!(base_price(100.0, 50.0, None, 1.0), 150.0);
        assert_eq!(base_price(100.0, 50.0, Some(25.0), 1.0), 175.0);
        assert_eq!(base_price(100.0, 50.0, Some(0.0), 1.0), 150.0);
        assert_eq!(base_price(100.0, 50.0, Some(-1.0), 1.0), IMPASSABLE);
    }

    #[test]
    fn test_base_price_scales_the_step_not_what_was_spent() {
        assert_eq!(base_price(100.0, 50.0, None, 2.0), 200.0, "avoided");
        assert_eq!(base_price(100.0, 50.0, None, 0.5), 125.0, "preferred");
        assert_eq!(
            base_price(100.0, 50.0, Some(25.0), 2.0),
            250.0,
            "the extra too"
        );
        assert_eq!(
            base_price(100.0, 50.0, Some(-1.0), 0.5),
            IMPASSABLE,
            "a refusal stays one"
        );
    }

    #[test]
    fn test_link_length_prefers_the_ladder_then_the_step_then_the_centres() {
        assert_eq!(link_length(Some(120.0), Some(30.0), || 9.0), 120.0);
        assert_eq!(link_length(None, Some(30.0), || 9.0), 30.0);
        assert_eq!(link_length(None, Some(0.0), || 9.0), 9.0, "0: none given");
        assert_eq!(link_length(None, None, || 9.0), 9.0);
    }
}
