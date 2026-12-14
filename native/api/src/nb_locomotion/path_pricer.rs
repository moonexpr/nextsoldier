//! Path pricers: what prices a link of a NextBot's path in place of the base rule, written in
//! another binary. NextBot2's path cost (`nextbot2.locomotion.path_cost`, `engine.ComputePath`)
//! knows no strategy: a binary registers a pricer (a function, the state it prices by, and what
//! frees that state) and gets a handle back, a Lua value a path spec carries as `spec.pricer`.
//! The engine then calls the pricer once a link, native to native, with the step's facts
//! (`PathStep`), and no Lua runs.
//!
//! The registration is a table of its own (`PathPricers`, under `KEY` in Lua's registry), apart
//! from the engine's (`crate::engine::interface`): a path's cost needs no engine binding, so it
//! is there on every build, where the engine's interface is only on a server it binds. It is
//! versioned as that one is: `#[repr(C)]`, a later one may append (`size`), and what changes it
//! bumps `VERSION`.
//!
//! A registered pricer is released exactly once: when Lua collects its handle, when its binary
//! closes (`release_all`, before its code unloads), or when NextBot2 does, whichever is first. A
//! handle outliving its pricer prices nothing: every link under it is refused.

use crate::engine::interface::REGISTRY;
use foundation::lua::L;
use std::ffi::{c_void, CStr};

/// The table's version: a binary built against another does not register, saying both.
pub const VERSION: u32 = 1;

/// Where NextBot2 puts the table in Lua's registry: a userdata whose block holds the
/// `*const PathPricers` (foundation's Lua API has no light userdata).
pub const KEY: &CStr = c"NextBot2PathPricers001";

/// What a refused step costs, as NextBot's IPathCost has it.
pub const IMPASSABLE: f64 = -1.0;

/// The room of an area in no team's spawn room (TEAM_UNASSIGNED).
pub const NO_ROOM: i32 = 0;

/// One link as a pricer is asked of it: what the engine and the path spec know of the move.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PathStep {
    /// What the search has spent reaching the area moved from.
    pub so_far: f64,
    /// The length the move is priced by: a ladder's, the engine's step length, or the distance
    /// between the two areas' centres.
    pub distance: f64,
    /// The height the link changes by (0 up a ladder).
    pub rise: f64,
    /// The team whose spawn room the area entered lies in (`NO_ROOM`: none).
    pub room: i32,
    /// The NAV_MESH_* attributes of the area entered (0 for a pricer that reads none).
    pub attributes: u32,
    /// The id of the area entered.
    pub area_id: u32,
    /// Whether the move can be made at all, as far as the engine knows.
    pub traversable: bool,
    /// Whether the move climbs a nav ladder.
    pub ladder: bool,
}

/// A pricer's function: the total cost of the step (what was spent and the step), or
/// `IMPASSABLE`.
pub type PriceStep = unsafe extern "C-unwind" fn(*const c_void, *const PathStep) -> f64;

/// A pricer's destructor: frees its state.
pub type Release = unsafe extern "C-unwind" fn(*mut c_void);

/// A pricer as its binary registers it. NextBot2 copies it, and owns `state` from then until it
/// calls `release` with it, once.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct PathPricer {
    /// What `price` prices by; its binary's alone to read.
    pub state: *mut c_void,
    /// Prices a step.
    pub price: PriceStep,
    /// Frees `state`.
    pub release: Release,
    /// Whether `price` reads a step's attributes: where it does not, the engine asks none.
    pub attributes: bool,
}

impl PathPricer {
    /// The pricer's price of `step`.
    ///
    /// # Safety
    /// The pricer is registered and not yet released, its binary loaded.
    pub unsafe fn price(&self, step: &PathStep) -> f64 {
        (self.price)(self.state, step)
    }

    /// Frees the pricer's state.
    ///
    /// # Safety
    /// Called once, by what owns the pricer, its binary loaded; no copy of it is priced by
    /// after.
    pub unsafe fn release(self) {
        (self.release)(self.state);
    }
}

/// The registration NextBot2 hands every binary that prices paths.
#[repr(C)]
pub struct PathPricers {
    /// `VERSION` as NextBot2 was built.
    pub version: u32,
    /// The table's size as NextBot2 was built: a later one may append.
    pub size: u32,
    /// Registers the pricer and pushes its handle, the value a path spec carries as
    /// `spec.pricer`.
    pub push_pricer: unsafe extern "C-unwind" fn(L, *const PathPricer),
    /// Releases, now, every registered pricer freed by this destructor: what a binary calls as
    /// it closes, while its code is loaded. Their handles price nothing after.
    pub release_pricers: unsafe extern "C-unwind" fn(Release),
}

/// Why a table found in the registry cannot be used: absent, or another version.
pub fn check(found: Option<&PathPricers>) -> Result<(), String> {
    let pricers = found.ok_or_else(|| {
        format!(
            "no NextBot2 path pricers in the registry ({}): require gmsv_nextbot2 first",
            KEY.to_string_lossy()
        )
    })?;
    if pricers.version != VERSION || (pricers.size as usize) < std::mem::size_of::<PathPricers>() {
        return Err(format!(
            "NextBot2's path pricers are version {} ({} bytes), this binary needs {VERSION} ({} bytes)",
            pricers.version,
            pricers.size,
            std::mem::size_of::<PathPricers>()
        ));
    }
    Ok(())
}

/// Finds NextBot2's registration in the registry; or why it cannot be used.
///
/// # Safety
/// `l` is a live state, after `foundation::lua::open`. The table is NextBot2's, live until it
/// closes (it takes the key out then): find it again rather than keep it across calls.
pub unsafe fn find<'a>(l: L) -> Result<&'a PathPricers, String> {
    l.getfield(REGISTRY, KEY);
    // the block holds the table's address; none when the key is absent
    let block = l.touserdata(-1).cast::<*const PathPricers>();
    let found = if block.is_null() {
        std::ptr::null()
    } else {
        *block
    };
    l.settop(-2);
    check(found.as_ref())?;
    Ok(&*found)
}

/// What a binary writes a pricer as: a value that prices steps. The lifting below makes it a
/// `PathPricer`, boxed, freed by its own drop.
pub trait Price: 'static {
    /// Whether its price reads a step's attributes.
    fn reads_attributes(&self) -> bool;
    /// The total cost of the step, or `IMPASSABLE`.
    fn price(&self, step: &PathStep) -> f64;
}

unsafe extern "C-unwind" fn price_of<P: Price>(state: *const c_void, step: *const PathStep) -> f64 {
    // SAFETY: `state` is the Box<P> `lifted` leaked, not yet released; `step` the caller's.
    (*state.cast::<P>()).price(&*step)
}

unsafe extern "C-unwind" fn release_of<P: Price>(state: *mut c_void) {
    // SAFETY: `state` is the Box<P> `lifted` leaked, released once by what owns the pricer.
    drop(Box::from_raw(state.cast::<P>()));
}

/// `pricer` as the C interface carries it: boxed, its state freed when the `PathPricer` is
/// released (which whoever it is handed to must do, once).
pub fn lifted<P: Price>(pricer: P) -> PathPricer {
    let attributes = pricer.reads_attributes();
    PathPricer {
        state: Box::into_raw(Box::new(pricer)).cast(),
        price: price_of::<P>,
        release: release_of::<P>,
        attributes,
    }
}

/// Registers `pricer` with NextBot2 and pushes its handle.
///
/// # Safety
/// `l` is a live state; `pricers` as `find` gave it, in this call.
pub unsafe fn push<P: Price>(l: L, pricers: &PathPricers, pricer: P) {
    let lifted = lifted(pricer);
    (pricers.push_pricer)(l, &lifted);
}

/// Releases every pricer of type `P` this binary registered: what it calls as it closes.
///
/// # Safety
/// `pricers` as `find` gave it, in this call.
pub unsafe fn release_all<P: Price>(pricers: &PathPricers) {
    (pricers.release_pricers)(release_of::<P>);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    unsafe extern "C-unwind" fn push_pricer(_: L, _: *const PathPricer) {}
    unsafe extern "C-unwind" fn release_pricers(_: Release) {}

    fn table(version: u32, size: usize) -> PathPricers {
        PathPricers {
            version,
            size: size as u32,
            push_pricer,
            release_pricers,
        }
    }

    #[test]
    fn test_check_takes_this_version_and_a_larger_table_of_it() {
        let size = std::mem::size_of::<PathPricers>();
        assert_eq!(check(Some(&table(VERSION, size))), Ok(()));
        assert_eq!(
            check(Some(&table(VERSION, size + 8))),
            Ok(()),
            "a later one may append"
        );
    }

    #[test]
    fn test_check_refuses_an_absent_table_naming_the_key() {
        let why = check(None).expect_err("absent");
        assert!(why.contains("NextBot2PathPricers001"), "{why}");
        assert!(why.contains("gmsv_nextbot2"), "{why}");
    }

    #[test]
    fn test_check_refuses_another_version_and_a_smaller_table() {
        let size = std::mem::size_of::<PathPricers>();
        let why = check(Some(&table(VERSION + 1, size))).expect_err("another version");
        assert!(why.contains(&format!("version {}", VERSION + 1)), "{why}");
        assert!(why.contains(&format!("needs {VERSION}")), "{why}");
        let why = check(Some(&table(VERSION, 8))).expect_err("smaller");
        assert!(why.contains("8 bytes"), "{why}");
    }

    /// A pricer adding its toll to a step's length, counting its drops.
    struct Toll {
        toll: f64,
        attributes: bool,
        dropped: Rc<Cell<u32>>,
    }

    impl Price for Toll {
        fn reads_attributes(&self) -> bool {
            self.attributes
        }
        fn price(&self, step: &PathStep) -> f64 {
            if step.ladder {
                return IMPASSABLE;
            }
            step.so_far + step.distance + self.toll
        }
    }

    impl Drop for Toll {
        fn drop(&mut self) {
            self.dropped.set(self.dropped.get() + 1);
        }
    }

    fn step(ladder: bool) -> PathStep {
        PathStep {
            so_far: 50.0,
            distance: 100.0,
            rise: 0.0,
            room: NO_ROOM,
            attributes: 0,
            area_id: 7,
            traversable: true,
            ladder,
        }
    }

    #[test]
    fn test_lifted_prices_as_its_value_does_and_says_what_it_reads() {
        let dropped = Rc::new(Cell::new(0));
        let pricer = lifted(Toll {
            toll: 5.0,
            attributes: true,
            dropped: Rc::clone(&dropped),
        });
        assert!(pricer.attributes);
        // SAFETY: lifted just now, not released
        unsafe {
            assert_eq!(pricer.price(&step(false)), 155.0);
            assert_eq!(pricer.price(&step(true)), IMPASSABLE);
            pricer.release();
        }
        let plain = lifted(Toll {
            toll: 0.0,
            attributes: false,
            dropped: Rc::clone(&dropped),
        });
        assert!(!plain.attributes);
        // SAFETY: lifted just now, released once
        unsafe { plain.release() };
    }

    #[test]
    fn test_release_drops_the_value_once() {
        let dropped = Rc::new(Cell::new(0));
        let pricer = lifted(Toll {
            toll: 5.0,
            attributes: false,
            dropped: Rc::clone(&dropped),
        });
        assert_eq!(dropped.get(), 0, "held while registered");
        // SAFETY: lifted just now, released once
        unsafe { pricer.release() };
        assert_eq!(dropped.get(), 1);
    }
}
