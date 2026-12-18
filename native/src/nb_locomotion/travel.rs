//! A walk over the nav mesh that lays no path: the cheapest cost from an area to the areas around
//! it, each move priced by the price a path's search takes (`travel_bind` hands it
//! `path_compute_bind`'s), so a query answers as the body's own path would. NextBot's
//! `NavAreaTravelDistance`, over our cost: Dijkstra from the start, cut at a bound, stopped early
//! once a goal is settled.
//!
//! A price is cumulative, as the engine's IPathCost answers: what the walk has spent, then the
//! move; below zero (`IMPASSABLE`) refuses it, as does a price that is no number or spends less
//! than was spent.

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

/// The mesh as a walk reads it, each area by its id.
pub trait Walks {
    /// The areas `from` leads to, pushed onto `out` (cleared by the walk before each call).
    fn neighbors(&mut self, from: u32, out: &mut Vec<u32>);
    /// The cost of reaching `to` from `from`, reached at `so_far`: `so_far` and the move, or a
    /// number below zero where the move is refused.
    fn price(&mut self, so_far: f64, from: u32, to: u32) -> f64;
}

/// What a walk reached: each area with its cheapest cost, in the order settled (cheapest first).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Walk {
    pub reached: Vec<(u32, f64)>,
}

impl Walk {
    /// The cost of reaching `id`, or None where the walk did not.
    pub fn cost_of(&self, id: u32) -> Option<f64> {
        self.reached
            .iter()
            .find(|(at, _)| *at == id)
            .map(|(_, cost)| *cost)
    }

    /// The area reached nearest by `distance` (an area's id to how far it is from what is
    /// sought), the cheaper on a tie: its id, its cost and its distance; None where none was.
    pub fn nearest(&self, mut distance: impl FnMut(u32) -> f64) -> Option<(u32, f64, f64)> {
        let mut best: Option<(u32, f64, f64)> = None;
        for &(id, cost) in &self.reached {
            let away = distance(id);
            if away.is_nan() {
                continue;
            }
            if best.is_none_or(|(_, _, nearest)| away < nearest) {
                best = Some((id, cost, away));
            }
        }
        best
    }
}

/// An area waiting in the open set, cheapest first.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Open {
    cost: f64,
    id: u32,
}

impl Eq for Open {}

impl Ord for Open {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .cost
            .total_cmp(&self.cost)
            .then_with(|| other.id.cmp(&self.id))
    }
}

impl PartialOrd for Open {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// The cheapest walk from `start` to every area within `bound` of it (an area at exactly the
/// bound is reached), stopping once `goal` is settled where one is given. The start costs 0.
pub fn walk(mesh: &mut dyn Walks, start: u32, bound: f64, goal: Option<u32>) -> Walk {
    let mut best: HashMap<u32, f64> = HashMap::new();
    let mut settled: HashMap<u32, ()> = HashMap::new();
    let mut open = BinaryHeap::new();
    let mut reached = Vec::new();
    let mut around = Vec::new();
    best.insert(start, 0.0);
    open.push(Open {
        cost: 0.0,
        id: start,
    });
    while let Some(Open { cost, id }) = open.pop() {
        if settled.insert(id, ()).is_some() {
            continue;
        }
        reached.push((id, cost));
        if goal == Some(id) {
            break;
        }
        around.clear();
        mesh.neighbors(id, &mut around);
        for &to in &around {
            if settled.contains_key(&to) {
                continue;
            }
            let price = mesh.price(cost, id, to);
            if price.is_nan() || price < 0.0 || price < cost || price > bound {
                continue;
            }
            if best.get(&to).is_none_or(|&known| price < known) {
                best.insert(to, price);
                open.push(Open {
                    cost: price,
                    id: to,
                });
            }
        }
    }
    Walk { reached }
}

#[cfg(test)]
mod tests {
    use super::{walk, Walks};
    use std::collections::HashMap;

    /// A mesh of links, each one way with its step; a link absent refuses.
    struct Links {
        steps: HashMap<(u32, u32), f64>,
        asked: Vec<(u32, u32)>,
    }

    impl Links {
        fn new(links: &[(u32, u32, f64)]) -> Links {
            Links {
                steps: links.iter().map(|&(a, b, step)| ((a, b), step)).collect(),
                asked: Vec::new(),
            }
        }

        fn both(links: &[(u32, u32, f64)]) -> Links {
            let mut all = links.to_vec();
            all.extend(links.iter().map(|&(a, b, step)| (b, a, step)));
            Links::new(&all)
        }
    }

    impl Walks for Links {
        fn neighbors(&mut self, from: u32, out: &mut Vec<u32>) {
            let mut to: Vec<u32> = self
                .steps
                .keys()
                .filter(|(a, _)| *a == from)
                .map(|(_, b)| *b)
                .collect();
            to.sort_unstable();
            out.extend(to);
        }

        fn price(&mut self, so_far: f64, from: u32, to: u32) -> f64 {
            self.asked.push((from, to));
            match self.steps.get(&(from, to)) {
                Some(&step) if step >= 0.0 => so_far + step,
                Some(&step) => step,
                None => -1.0,
            }
        }
    }

    #[test]
    fn test_walk_reaches_the_cheapest_cost_of_each_area() {
        // 1 - 2 - 3 costs 20 the long way round, 1 - 3 straight costs 50
        let mut mesh = Links::both(&[(1, 2, 10.0), (2, 3, 10.0), (1, 3, 50.0)]);
        let reached = walk(&mut mesh, 1, f64::INFINITY, None);
        assert_eq!(reached.cost_of(1), Some(0.0));
        assert_eq!(reached.cost_of(2), Some(10.0));
        assert_eq!(reached.cost_of(3), Some(20.0));
        assert_eq!(
            reached.reached.iter().map(|r| r.0).collect::<Vec<_>>(),
            [1, 2, 3]
        );
    }

    #[test]
    fn test_walk_takes_no_refused_move() {
        let mut mesh = Links::new(&[(1, 2, -1.0), (1, 3, 5.0), (3, 2, f64::NAN)]);
        let reached = walk(&mut mesh, 1, f64::INFINITY, None);
        assert_eq!(reached.cost_of(2), None);
        assert_eq!(reached.cost_of(3), Some(5.0));
    }

    #[test]
    fn test_walk_refuses_a_price_spending_less_than_was_spent() {
        /// 1 to 2 costs 5; 2 to 3 answers 1 whatever was spent: less than reaching 2 cost.
        struct Cheat;
        impl Walks for Cheat {
            fn neighbors(&mut self, from: u32, out: &mut Vec<u32>) {
                out.push(from + 1);
            }
            fn price(&mut self, so_far: f64, from: u32, _to: u32) -> f64 {
                if from == 1 {
                    so_far + 5.0
                } else {
                    1.0
                }
            }
        }
        let reached = walk(&mut Cheat, 1, 100.0, None);
        assert_eq!(reached.cost_of(2), Some(5.0));
        assert_eq!(reached.cost_of(3), None);
    }

    #[test]
    fn test_walk_is_cut_at_its_bound_and_keeps_an_area_at_it() {
        let mut mesh = Links::new(&[(1, 2, 10.0), (2, 3, 10.0), (3, 4, 0.5)]);
        let reached = walk(&mut mesh, 1, 20.0, None);
        assert_eq!(reached.cost_of(3), Some(20.0));
        assert_eq!(reached.cost_of(4), None);
    }

    #[test]
    fn test_walk_stops_once_its_goal_is_settled() {
        let mut mesh = Links::new(&[(1, 2, 1.0), (1, 3, 9.0), (2, 4, 1.0)]);
        let reached = walk(&mut mesh, 1, f64::INFINITY, Some(2));
        assert_eq!(reached.cost_of(2), Some(1.0));
        assert_eq!(reached.cost_of(4), None);
        assert!(
            !mesh.asked.contains(&(2, 4)),
            "settled the goal, it looked no further"
        );
    }

    #[test]
    fn test_walk_from_an_island_reaches_only_its_start() {
        let mut mesh = Links::new(&[(2, 3, 1.0)]);
        let reached = walk(&mut mesh, 1, f64::INFINITY, Some(3));
        assert_eq!(reached.reached, [(1, 0.0)]);
    }

    #[test]
    fn test_nearest_is_the_reached_area_least_away_the_cheaper_on_a_tie() {
        let mut mesh = Links::both(&[(1, 2, 10.0), (1, 3, 4.0)]);
        let reached = walk(&mut mesh, 1, f64::INFINITY, None);
        let away = |id: u32| match id {
            1 => 30.0,
            2 | 3 => 5.0,
            _ => f64::NAN,
        };
        assert_eq!(reached.nearest(away), Some((3, 4.0, 5.0)));
        assert_eq!(super::Walk::default().nearest(away), None);
    }
}
