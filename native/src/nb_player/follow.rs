//! Whose path a driven bot player follows, and how it is kept. The path is Lua's object (a
//! PathFollower its mode computed), which Lua's collector deletes once nothing in Lua holds it;
//! the engine's follower is run on it by its address each tick. So an address is held here only
//! while a [`Keeper`] keeps its object alive, and is let go of in the same step that stops
//! keeping it: there is no moment a [`Leash`] names a path nothing keeps.
//!
//! The keeper is the binding's (`follow_bind`: the object in Lua's registry); here it is a
//! trait, so the rule is tested with no Lua.

/// What stops keeping a path's object alive.
pub trait Release {
    /// Keeps nothing from now on.
    fn release(&mut self);
}

/// What keeps a path's object alive while it is followed.
pub trait Keeper: Release {
    /// Keeps the object of the path at `path` from now on, in place of any it kept before.
    fn keep(&mut self, path: usize);
}

/// The path a bot follows, by its address: one at most, kept for as long as it is named.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Leash {
    path: Option<usize>,
    /// How often the engine's follower was run on a path of this leash.
    updates: u64,
}

impl Leash {
    /// A leash on nothing.
    pub fn new() -> Leash {
        Leash::default()
    }

    /// The path followed, or none.
    pub fn path(&self) -> Option<usize> {
        self.path
    }

    /// Follows `path` from now on (none: nothing), kept by `keeper`. The same path again changes
    /// nothing; another is kept before the last is let go of, in one step of the keeper's.
    pub fn hold(&mut self, path: Option<usize>, keeper: &mut dyn Keeper) {
        if self.path == path {
            return;
        }
        match path {
            Some(path) => keeper.keep(path),
            None => keeper.release(),
        }
        self.path = path;
    }

    /// Follows nothing from now on, as its owner goes: what was kept for it is released.
    pub fn let_go(&mut self, keeper: &mut dyn Release) {
        if self.path.take().is_some() {
            keeper.release();
        }
    }

    /// The follower was run once more.
    pub fn count_update(&mut self) {
        self.updates += 1;
    }

    /// How often the follower was run.
    pub fn updates(&self) -> u64 {
        self.updates
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A keeper that notes what it was told, in order.
    #[derive(Default)]
    struct Noted {
        kept: Option<usize>,
        told: Vec<String>,
    }

    impl Keeper for Noted {
        fn keep(&mut self, path: usize) {
            self.kept = Some(path);
            self.told.push(format!("keep {path:#x}"));
        }
    }

    impl Release for Noted {
        fn release(&mut self) {
            self.kept = None;
            self.told.push("release".to_owned());
        }
    }

    #[test]
    fn test_hold_names_a_path_only_while_it_is_kept() {
        let (mut leash, mut keeper) = (Leash::new(), Noted::default());
        assert_eq!(leash.path(), None);
        leash.hold(Some(0x1000), &mut keeper);
        assert_eq!((leash.path(), keeper.kept), (Some(0x1000), Some(0x1000)));
        leash.hold(None, &mut keeper);
        assert_eq!((leash.path(), keeper.kept), (None, None));
    }

    #[test]
    fn test_hold_the_same_path_again_asks_nothing_of_the_keeper() {
        let (mut leash, mut keeper) = (Leash::new(), Noted::default());
        leash.hold(Some(0x1000), &mut keeper);
        leash.hold(Some(0x1000), &mut keeper);
        leash.hold(Some(0x1000), &mut keeper);
        assert_eq!(keeper.told, ["keep 0x1000"]);
    }

    #[test]
    fn test_hold_another_path_is_kept_in_place_of_the_last() {
        let (mut leash, mut keeper) = (Leash::new(), Noted::default());
        leash.hold(Some(0x1000), &mut keeper);
        leash.hold(Some(0x2000), &mut keeper);
        assert_eq!((leash.path(), keeper.kept), (Some(0x2000), Some(0x2000)));
        assert_eq!(
            keeper.told,
            ["keep 0x1000", "keep 0x2000"],
            "one step: never a release with the new one not yet kept"
        );
    }

    #[test]
    fn test_hold_none_on_a_leash_on_nothing_asks_nothing() {
        let (mut leash, mut keeper) = (Leash::new(), Noted::default());
        leash.hold(None, &mut keeper);
        assert!(keeper.told.is_empty());
    }

    #[test]
    fn test_let_go_releases_what_was_kept_and_names_nothing() {
        let (mut leash, mut keeper) = (Leash::new(), Noted::default());
        leash.hold(Some(0x1000), &mut keeper);
        leash.let_go(&mut keeper);
        assert_eq!((leash.path(), keeper.kept), (None, None));
        leash.let_go(&mut keeper);
        assert_eq!(keeper.told, ["keep 0x1000", "release"], "once");
    }

    #[test]
    fn test_count_update_counts_each_run_of_the_follower() {
        let mut leash = Leash::new();
        leash.count_update();
        leash.count_update();
        assert_eq!(leash.updates(), 2);
    }
}
