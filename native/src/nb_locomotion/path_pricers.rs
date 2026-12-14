//! The path pricers other binaries register (`nextbot2_api`'s `path_pricer`): each kept in a
//! slot until it is released, and named by a handle (its slot and the slot's generation) that a
//! path spec carries as `spec.pricer`. A handle whose pricer has been released finds nothing,
//! and so does one whose slot another pricer has since taken: the search refuses every link
//! under it, and never calls into a binary that has let its pricers go.
//!
//! A pricer is released once, by whichever comes first: Lua collecting its handle, its binary
//! closing (`release_by` its destructor), or NextBot2 closing (`release_all`). The registry
//! only takes it out of its slot and hands it back; the binding calls its destructor.

use nextbot2_api::nb_locomotion::path_pricer::{PathPricer, Release};
use std::cell::RefCell;

/// A registered pricer's name: its slot, and the generation the slot had when it took it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Handle {
    slot: u32,
    generation: u32,
}

/// A slot: the pricer in it, and how many pricers have left it.
struct Slot {
    generation: u32,
    pricer: Option<PathPricer>,
}

/// The registered pricers, by slot.
#[derive(Default)]
pub struct Pricers {
    slots: Vec<Slot>,
    free: Vec<u32>,
}

impl Pricers {
    /// Keeps `pricer`, in a freed slot first; its handle.
    pub fn register(&mut self, pricer: PathPricer) -> Handle {
        match self.free.pop() {
            Some(slot) => {
                let held = &mut self.slots[slot as usize];
                held.pricer = Some(pricer);
                Handle {
                    slot,
                    generation: held.generation,
                }
            }
            None => {
                self.slots.push(Slot {
                    generation: 0,
                    pricer: Some(pricer),
                });
                Handle {
                    slot: (self.slots.len() - 1) as u32,
                    generation: 0,
                }
            }
        }
    }

    /// The pricer `handle` names, None once it has been released.
    pub fn get(&self, handle: Handle) -> Option<PathPricer> {
        let slot = self.slots.get(handle.slot as usize)?;
        if slot.generation != handle.generation {
            return None;
        }
        slot.pricer
    }

    /// Takes the pricer `handle` names out, for its owner to free; None where it has left
    /// already.
    pub fn release(&mut self, handle: Handle) -> Option<PathPricer> {
        self.get(handle)?;
        self.vacate(handle.slot)
    }

    /// Takes out every pricer `leaves` says goes, for their owner to free.
    pub fn release_where(&mut self, leaves: impl Fn(&PathPricer) -> bool) -> Vec<PathPricer> {
        let going: Vec<u32> = self
            .slots
            .iter()
            .enumerate()
            .filter(|(_, slot)| slot.pricer.as_ref().is_some_and(&leaves))
            .map(|(slot, _)| slot as u32)
            .collect();
        going
            .into_iter()
            .filter_map(|slot| self.vacate(slot))
            .collect()
    }

    /// How many pricers are registered.
    pub fn count(&self) -> usize {
        self.slots.len() - self.free.len()
    }

    fn vacate(&mut self, slot: u32) -> Option<PathPricer> {
        let held = self.slots.get_mut(slot as usize)?;
        let pricer = held.pricer.take()?;
        held.generation = held.generation.wrapping_add(1);
        self.free.push(slot);
        Some(pricer)
    }
}

thread_local! {
    /// This binary's registry, on Lua's one thread.
    static PRICERS: RefCell<Pricers> = RefCell::new(Pricers::default());
}

/// Registers `pricer`; its handle.
pub fn register(pricer: PathPricer) -> Handle {
    PRICERS.with(|pricers| pricers.borrow_mut().register(pricer))
}

/// The registered pricer `handle` names, None once released.
pub fn get(handle: Handle) -> Option<PathPricer> {
    PRICERS.with(|pricers| pricers.borrow().get(handle))
}

/// Takes the pricer `handle` names out of the registry, for the caller to free.
pub fn release(handle: Handle) -> Option<PathPricer> {
    PRICERS.with(|pricers| pricers.borrow_mut().release(handle))
}

/// Takes every pricer freed by `release` out of the registry, for the caller to free.
pub fn release_by(release: Release) -> Vec<PathPricer> {
    PRICERS.with(|pricers| {
        pricers
            .borrow_mut()
            .release_where(|pricer| pricer.release as usize == release as usize)
    })
}

/// Takes every pricer out of the registry, for the caller to free.
pub fn release_all() -> Vec<PathPricer> {
    PRICERS.with(|pricers| pricers.borrow_mut().release_where(|_| true))
}

#[cfg(test)]
mod tests {
    use super::*;
    use nextbot2_api::nb_locomotion::path_pricer::{lifted, PathStep, Price, NO_ROOM};
    use std::cell::Cell;
    use std::rc::Rc;

    /// A pricer adding its toll to a step's length, counting its drops.
    struct Toll(f64, Rc<Cell<u32>>);

    impl Price for Toll {
        fn reads_attributes(&self) -> bool {
            false
        }
        fn price(&self, step: &PathStep) -> f64 {
            step.so_far + step.distance + self.0
        }
    }

    impl Drop for Toll {
        fn drop(&mut self) {
            self.1.set(self.1.get() + 1);
        }
    }

    /// Another kind of pricer, with a destructor of its own.
    struct Free;

    impl Price for Free {
        fn reads_attributes(&self) -> bool {
            false
        }
        fn price(&self, step: &PathStep) -> f64 {
            step.so_far
        }
    }

    const STEP: PathStep = PathStep {
        so_far: 50.0,
        distance: 100.0,
        rise: 0.0,
        room: NO_ROOM,
        attributes: 0,
        area_id: 7,
        traversable: true,
        ladder: false,
    };

    fn toll(toll: f64, dropped: &Rc<Cell<u32>>) -> PathPricer {
        lifted(Toll(toll, Rc::clone(dropped)))
    }

    fn free_all(pricers: Vec<PathPricer>) {
        for pricer in pricers {
            // SAFETY: just taken out of the registry, which held it alone
            unsafe { pricer.release() };
        }
    }

    #[test]
    fn test_register_keeps_each_pricer_under_its_own_handle() {
        let dropped = Rc::new(Cell::new(0));
        let mut pricers = Pricers::default();
        let five = pricers.register(toll(5.0, &dropped));
        let nine = pricers.register(toll(9.0, &dropped));
        assert_ne!(five, nine);
        assert_eq!(pricers.count(), 2);
        let (Some(a), Some(b)) = (pricers.get(five), pricers.get(nine)) else {
            panic!("both registered");
        };
        // SAFETY: registered, not released
        unsafe {
            assert_eq!(a.price(&STEP), 155.0);
            assert_eq!(b.price(&STEP), 159.0);
        }
        assert_eq!(dropped.get(), 0, "held while registered");
        free_all(pricers.release_where(|_| true));
        assert_eq!(dropped.get(), 2);
    }

    #[test]
    fn test_release_hands_a_pricer_back_once() {
        let dropped = Rc::new(Cell::new(0));
        let mut pricers = Pricers::default();
        let handle = pricers.register(toll(5.0, &dropped));
        free_all(pricers.release(handle).into_iter().collect());
        assert_eq!(dropped.get(), 1);
        assert!(pricers.get(handle).is_none(), "its handle finds nothing");
        assert!(
            pricers.release(handle).is_none(),
            "nor is it handed back twice"
        );
        assert_eq!(pricers.count(), 0);
        assert_eq!(dropped.get(), 1);
    }

    #[test]
    fn test_a_freed_slot_is_reused_and_the_old_handle_does_not_name_the_new_pricer() {
        let dropped = Rc::new(Cell::new(0));
        let mut pricers = Pricers::default();
        let old = pricers.register(toll(5.0, &dropped));
        free_all(pricers.release(old).into_iter().collect());
        let new = pricers.register(toll(9.0, &dropped));
        assert_eq!(pricers.slots.len(), 1, "the slot is taken again");
        assert_ne!(old, new);
        assert!(
            pricers.get(old).is_none(),
            "the handle of the one that left"
        );
        assert!(pricers.release(old).is_none());
        assert!(pricers.get(new).is_some());
        free_all(pricers.release_where(|_| true));
        assert_eq!(dropped.get(), 2);
    }

    #[test]
    fn test_release_where_takes_one_destructors_pricers_and_leaves_the_rest() {
        let dropped = Rc::new(Cell::new(0));
        let mut pricers = Pricers::default();
        let tolls = [
            pricers.register(toll(1.0, &dropped)),
            pricers.register(toll(2.0, &dropped)),
        ];
        let other = pricers.register(lifted(Free));
        let tolls_release = toll(0.0, &dropped);
        let gone = pricers
            .release_where(|pricer| pricer.release as usize == tolls_release.release as usize);
        assert_eq!(gone.len(), 2);
        free_all(gone);
        // SAFETY: lifted above, never registered, released once
        unsafe { tolls_release.release() };
        assert_eq!(dropped.get(), 3);
        assert!(tolls.iter().all(|handle| pricers.get(*handle).is_none()));
        assert!(pricers.get(other).is_some(), "another binary's stays");
        assert_eq!(pricers.count(), 1);
        free_all(pricers.release_where(|_| true));
    }

    #[test]
    fn test_the_binarys_registry_releases_by_handle_by_destructor_and_whole() {
        let dropped = Rc::new(Cell::new(0));
        let first = register(toll(1.0, &dropped));
        let second = register(toll(2.0, &dropped));
        let other = register(lifted(Free));
        assert!(get(first).is_some());
        free_all(release(first).into_iter().collect());
        assert!(get(first).is_none());
        let Some(held) = get(second) else {
            panic!("the second is registered");
        };
        free_all(release_by(held.release));
        assert!(get(second).is_none());
        assert!(get(other).is_some());
        assert_eq!(dropped.get(), 2);
        free_all(release_all());
        assert!(get(other).is_none());
    }
}
