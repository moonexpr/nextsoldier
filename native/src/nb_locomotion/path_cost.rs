//! A NextBot's path cost, natively: the one function `Path:Compute` calls for each link it
//! expands (IPathCost), in place of base_nextbot2's three Lua closures (the search's bound, the
//! hull's clearance, the base's rule or the mode's strategy). Published as
//! `nextbot2.locomotion.path_cost.New(spec)` (`path_cost_bind`), on every build: it needs no
//! engine binding, only Lua's C API, so the LuaJIT tests hold it to its Lua twin
//! (`ENT:GetPathGenerator`'s composition, which runs where the binary does not).
//!
//! What it decides is here, apart from Lua: each verdict the link's facts give.

use nextbot2_api::nb_locomotion::path_pricer::PathStep;

/// What a refused move costs, as NextBot's IPathCost has it.
pub use nextbot2_api::nb_locomotion::path_pricer::IMPASSABLE;

/// The heights a walker's links are held to: a rise it jumps, a drop it survives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    pub jump_height: f64,
    pub death_drop_height: f64,
}

impl Limits {
    /// Whether a link changing height by `rise` is walked: below the jump, above the deadly
    /// drop (wetsands.navsearch's IsWalkable).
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

/// What a link's price under a registered pricer reads, each fact asked only where the price
/// needs it: each binding answers from its own areas (the engine's read directly, or their Lua
/// methods) and the spec's tables (`annotations`, `uncrossable`, `rooms`, the clearance).
pub trait LinkFacts {
    /// The ids of the area moved from and the one moved into.
    fn ids(&mut self) -> (u32, u32);
    /// Whether the move climbs a nav ladder.
    fn ladder(&mut self) -> bool;
    /// Whether the annotations close the area `to`.
    fn closed(&mut self, to: u32) -> bool;
    /// Whether the spec refuses the floor link from `from` into `to`.
    fn uncrossable(&mut self, from: u32, to: u32) -> bool;
    /// Whether the hull fits the area `to`, and, off a ladder, the opening into it (true where
    /// the spec gives no clearance).
    fn fits(&mut self, from: u32, to: u32, ladder: bool) -> bool;
    /// The team whose spawn room the area `to` lies in (`NO_ROOM`: none).
    fn room(&mut self, to: u32) -> i32;
    /// The NAV_MESH_* attributes of the area moved into.
    fn attributes(&mut self) -> u32;
    /// The height the link changes by, as the engine computes it.
    fn rise(&mut self) -> f64;
    /// The length the move is priced by (`link_length`).
    fn length(&mut self) -> f64;
    /// The annotations' factor on the area `to`, None where they give none.
    fn factor(&mut self, to: u32) -> Option<f64>;
}

/// A link's price under a pricer another binary registered (`spec.pricer`): an area the annotations close, a floor link the spec refuses, or a move the hull
/// does not fit, is refused; else `price` prices the step (its room, its attributes where
/// `reads_attributes`, its length, its rise, a ladder's none), and the annotations' factor on the
/// area scales the step, never what was spent. `path_cost`'s function and `engine.ComputePath`'s
/// cost both price by it.
pub fn price_link(
    reads_attributes: bool,
    price: impl FnOnce(&PathStep) -> f64,
    so_far: f64,
    facts: &mut impl LinkFacts,
) -> f64 {
    let (from, to) = facts.ids();
    let ladder = facts.ladder();
    if facts.closed(to) || (!ladder && facts.uncrossable(from, to)) || !facts.fits(from, to, ladder)
    {
        return IMPASSABLE;
    }
    let room = facts.room(to);
    let attributes = if reads_attributes {
        facts.attributes()
    } else {
        0
    };
    let distance = facts.length();
    let rise = if ladder { 0.0 } else { facts.rise() };
    let step = PathStep {
        so_far,
        distance,
        rise,
        room,
        attributes,
        area_id: to,
        traversable: true,
        ladder,
    };
    let price = price(&step);
    match facts.factor(to) {
        Some(factor) if price != IMPASSABLE => so_far + (price - so_far) * factor,
        _ => price,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nextbot2_api::nb_locomotion::path_pricer::NO_ROOM;

    /// A link's facts as a test sets them, counting what the price asked.
    struct Facts {
        ladder: bool,
        closed: bool,
        uncrossable: bool,
        fits: bool,
        room: i32,
        attributes: u32,
        rise: f64,
        length: f64,
        factor: Option<f64>,
        asked_fits: u32,
        asked_attributes: u32,
    }

    impl Default for Facts {
        fn default() -> Self {
            Facts {
                ladder: false,
                closed: false,
                uncrossable: false,
                fits: true,
                room: NO_ROOM,
                attributes: 0,
                rise: 0.0,
                length: 100.0,
                factor: None,
                asked_fits: 0,
                asked_attributes: 0,
            }
        }
    }

    impl LinkFacts for Facts {
        fn ids(&mut self) -> (u32, u32) {
            (1, 7)
        }
        fn ladder(&mut self) -> bool {
            self.ladder
        }
        fn closed(&mut self, _to: u32) -> bool {
            self.closed
        }
        fn uncrossable(&mut self, _from: u32, _to: u32) -> bool {
            self.uncrossable
        }
        fn fits(&mut self, _from: u32, _to: u32, _ladder: bool) -> bool {
            self.asked_fits += 1;
            self.fits
        }
        fn room(&mut self, _to: u32) -> i32 {
            self.room
        }
        fn attributes(&mut self) -> u32 {
            self.asked_attributes += 1;
            self.attributes
        }
        fn rise(&mut self) -> f64 {
            self.rise
        }
        fn length(&mut self) -> f64 {
            self.length
        }
        fn factor(&mut self, _to: u32) -> Option<f64> {
            self.factor
        }
    }

    /// A pricer as a test writes one: a step's length on what was spent, doubled where it rises
    /// a step, refused into room 3 or past a jump.
    fn toll(step: &PathStep) -> f64 {
        if step.room == 3 || step.rise >= 72.0 {
            return IMPASSABLE;
        }
        let jump = if step.rise >= 18.0 { 2.0 } else { 1.0 };
        step.so_far + step.distance * jump
    }

    /// `price_link` under the test's pricer, which reads attributes.
    fn priced(so_far: f64, facts: &mut Facts) -> f64 {
        price_link(true, toll, so_far, facts)
    }

    #[test]
    fn test_price_link_hands_the_pricer_the_links_facts_as_a_step() {
        let mut facts = Facts {
            room: 2,
            attributes: 3,
            rise: 5.25,
            length: 80.0,
            ..Facts::default()
        };
        let mut seen = None;
        let price = price_link(
            true,
            |step| {
                seen = Some(*step);
                1234.0
            },
            50.0,
            &mut facts,
        );
        assert_eq!(price, 1234.0, "the pricer's own answer");
        assert_eq!(
            seen,
            Some(PathStep {
                so_far: 50.0,
                distance: 80.0,
                rise: 5.25,
                room: 2,
                attributes: 3,
                area_id: 7,
                traversable: true,
                ladder: false,
            })
        );
    }

    #[test]
    fn test_price_link_is_the_pricers_price_of_the_step() {
        assert_eq!(priced(50.0, &mut Facts::default()), 150.0);
        let mut up = Facts {
            rise: 18.0,
            ..Facts::default()
        };
        assert_eq!(priced(50.0, &mut up), 250.0, "a jump up");
        let mut enemy = Facts {
            room: 3,
            ..Facts::default()
        };
        assert_eq!(priced(50.0, &mut enemy), IMPASSABLE, "their room");
    }

    #[test]
    fn test_price_link_refuses_a_closed_area_before_asking_the_hull() {
        let mut facts = Facts {
            closed: true,
            ..Facts::default()
        };
        assert_eq!(priced(50.0, &mut facts), IMPASSABLE);
        assert_eq!(facts.asked_fits, 0);
    }

    #[test]
    fn test_price_link_refuses_an_uncrossable_floor_link_but_climbs_a_ladder() {
        let mut floor = Facts {
            uncrossable: true,
            ..Facts::default()
        };
        assert_eq!(priced(50.0, &mut floor), IMPASSABLE);
        let mut ladder = Facts {
            uncrossable: true,
            ladder: true,
            rise: 500.0,
            length: 120.0,
            ..Facts::default()
        };
        assert_eq!(
            priced(50.0, &mut ladder),
            170.0,
            "a ladder's rise left out, its length priced"
        );
    }

    #[test]
    fn test_price_link_refuses_where_the_hull_does_not_fit() {
        let mut facts = Facts {
            fits: false,
            ..Facts::default()
        };
        assert_eq!(priced(50.0, &mut facts), IMPASSABLE);
    }

    #[test]
    fn test_price_link_scales_the_step_by_the_factor_not_what_was_spent() {
        let mut facts = Facts {
            factor: Some(8.0),
            ..Facts::default()
        };
        assert_eq!(priced(50.0, &mut facts), 50.0 + 100.0 * 8.0);
        let mut refused = Facts {
            factor: Some(8.0),
            rise: 100.0,
            ..Facts::default()
        };
        assert_eq!(priced(50.0, &mut refused), IMPASSABLE);
    }

    #[test]
    fn test_price_link_reads_the_attributes_only_for_a_pricer_that_reads_them() {
        let mut facts = Facts {
            attributes: 3,
            ..Facts::default()
        };
        price_link(true, toll, 50.0, &mut facts);
        assert_eq!(facts.asked_attributes, 1);
        let mut facts = Facts {
            attributes: 3,
            ..Facts::default()
        };
        let mut seen = None;
        price_link(
            false,
            |step| {
                seen = Some(step.attributes);
                0.0
            },
            50.0,
            &mut facts,
        );
        assert_eq!(facts.asked_attributes, 0);
        assert_eq!(seen, Some(0), "none handed it");
    }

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
