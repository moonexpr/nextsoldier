//! ComponentProbe: a component written in Rust as another binary writes one for
//! `NextBot2Components001` (`nextbot2_api`'s `engine::components::Answer`), answering only its
//! kind's `Update` and tallying each call and its release. What a live run installs through the
//! registry (the `probe` feature's `engine.ProbeComponent`) to show the interface end to end.

use crate::nb_player::component_slots::{Kind, KINDS};
use nextbot2_api::engine::components::{Answer, SlotCall, SlotReply};
use std::cell::Cell;
use std::rc::Rc;

/// What the probes installed have heard: each kind's `Update`s answered, and how many probes
/// were released.
#[derive(Default)]
pub struct Tally {
    updates: [Cell<u32>; KINDS.len()],
    released: Cell<u32>,
}

impl Tally {
    /// How many `Update`s a probe of `kind` answered.
    pub fn updates(&self, kind: Kind) -> u32 {
        self.updates[kind.index()].get()
    }

    /// How many probes were released.
    pub fn released(&self) -> u32 {
        self.released.get()
    }
}

/// A component of `kind` answering its `Update` alone, counted in its tally; its release
/// counted there too.
pub struct ComponentProbe {
    kind: Kind,
    tally: Rc<Tally>,
}

impl ComponentProbe {
    /// A probe of `kind` counting in `tally`.
    pub fn new(kind: Kind, tally: Rc<Tally>) -> ComponentProbe {
        ComponentProbe { kind, tally }
    }
}

impl Answer for ComponentProbe {
    fn answers(&self, name: &str) -> bool {
        name == "Update"
    }

    fn answer(&self, _: &SlotCall, _: &mut SlotReply) -> bool {
        let updates = &self.tally.updates[self.kind.index()];
        updates.set(updates.get() + 1);
        true
    }
}

impl Drop for ComponentProbe {
    fn drop(&mut self) {
        self.tally.released.set(self.tally.released.get() + 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::components::accept;
    use crate::nb_player::component::{Call, Reply};
    use crate::nb_player::component_slots::plan;
    use nextbot2_api::engine::components::lifted;

    #[test]
    fn test_component_probe_answers_only_update_and_counts_it_by_kind() {
        let tally = Rc::new(Tally::default());
        for (name, kind) in [
            (c"locomotion", Kind::Locomotion),
            (c"body", Kind::Body),
            (c"vision", Kind::Vision),
        ] {
            let component = lifted(ComponentProbe::new(kind, Rc::clone(&tally)));
            // SAFETY: a nul-terminated name and a component lifted just now
            let accepted = match unsafe { accept(name.as_ptr(), &component) } {
                Ok(accepted) => accepted,
                Err(refusal) => panic!("refused: {refusal:?}"),
            };
            let taken: Vec<_> = plan(kind, |n| accepted.implementation.answers(n))
                .iter()
                .map(|s| (s.name, s.index))
                .collect();
            assert_eq!(taken.len(), 1, "{taken:?}");
            assert_eq!(taken[0].0, "Update");
            assert_eq!(
                accepted
                    .implementation
                    .dispatch(taken[0].1, Call::Float(0.1)),
                Some(Reply::Handled)
            );
            assert_eq!(tally.updates(kind), 1);
        }
        assert_eq!(
            tally.released(),
            3,
            "each released with its implementation, once"
        );
    }

    #[test]
    fn test_component_probe_refused_is_released_once() {
        let tally = Rc::new(Tally::default());
        let component = lifted(ComponentProbe::new(Kind::Body, Rc::clone(&tally)));
        // SAFETY: a nul-terminated name and a component lifted just now
        assert!(unsafe { accept(c"intention".as_ptr(), &component) }.is_err());
        assert_eq!(tally.released(), 1);
        assert_eq!(tally.updates(Kind::Body), 0);
    }
}
