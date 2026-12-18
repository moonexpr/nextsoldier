//! Whose path a bot player whose VInputs are dispatched follows, and how it is kept. The path is
//! Lua's object (a PathFollower its mode computed), which Lua's collector deletes once nothing in
//! Lua holds it; the engine's follower is run on it by its address each tick. So an address is held
//! here only while a [`Keeper`] keeps its object alive, and is let go of in the same step that
//! stops keeping it: there is no moment a [`Leash`] names a path nothing keeps.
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

/// How a followed path ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// At its end.
    Arrived,
    /// Short of it.
    Failed,
    /// Given up where its bot was stuck on the way ([`StuckJudge`]).
    Stuck,
}

/// How long a bot's locomotion may say it is stuck (the engine's `ILocomotion::IsStuck`) before
/// the path it follows is given up, in seconds: TF2's bots do something drastic once
/// `GetStuckDuration` passes 3 (`CTFBotMainAction::OnStuck`). The engine's follower gives a bot
/// player's path no failure for being stuck, so its VInputs judge it.
pub const STUCK_LIMIT: f64 = 3.0;

/// Whether a followed path is to be given up for being stuck: the locomotion's word held for
/// [`STUCK_LIMIT`] seconds, counted afresh each time it stops saying so.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StuckJudge {
    since: Option<f64>,
}

impl StuckJudge {
    /// The locomotion says `stuck` at `now`: whether it has said so for the limit.
    pub fn judge(&mut self, now: f64, stuck: bool) -> bool {
        if !stuck {
            self.since = None;
            return false;
        }
        now - *self.since.get_or_insert(now) >= STUCK_LIMIT
    }
}

/// How near a path's end, across the ground, its follower lets it go as reached: the engine's
/// `PathFollower` arrives within its goal tolerance (25), measured before the tick's move.
pub const ARRIVED_RANGE: f32 = 32.0;

/// How a path its follower has just let go of ended, for a bot whose eyes are at `eye` and whose
/// body stands `stand_height` tall, the path's last point at `last`. The follower lets a path go
/// at its end (within its goal tolerance across the ground, at any height its body spans: the
/// mesh's height is not the floor's) and where it fails on the way (fallen beneath a point it
/// cannot reach, no way to face its goal): so at its end it arrived, anywhere else it failed.
/// Judged in the tick the path was let go, before the bot is moved again.
pub fn judge_outcome(eye: [f32; 3], last: [f32; 3], stand_height: f32) -> Outcome {
    let across = (eye[0] - last[0]).hypot(eye[1] - last[1]);
    // its eyes are somewhere up its body, so its feet are within its height of the end only if
    // its eyes are no lower than that below it and no higher than twice that above
    let above = eye[2] - last[2];
    if across <= ARRIVED_RANGE && above > -stand_height && above < 2.0 * stand_height {
        Outcome::Arrived
    } else {
        Outcome::Failed
    }
}

/// The path a bot follows, by its address: one at most, kept for as long as it is named.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Leash {
    path: Option<usize>,
    /// How often the engine's follower was run on a path of this leash.
    updates: u64,
    /// How the path named ended, once the follower let it go.
    outcome: Option<Outcome>,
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
        self.outcome = None;
    }

    /// Follows nothing from now on, as its owner goes: what was kept for it is released.
    pub fn let_go(&mut self, keeper: &mut dyn Release) {
        if self.path.take().is_some() {
            keeper.release();
        }
        self.outcome = None;
    }

    /// The follower was run once more, and left its path under way (none) or let it go, `ended`
    /// saying how.
    pub fn count_update(&mut self, ended: Option<Outcome>) {
        self.updates += 1;
        self.outcome = ended;
    }

    /// The follower was run once more on a path already let go of, which it left as it was: how
    /// that path ended is kept until it is laid again.
    pub fn count_idle(&mut self) {
        self.updates += 1;
    }

    /// Its path is given up, its bot stuck on the way: it ended [`Outcome::Stuck`].
    pub fn give_up(&mut self) {
        self.outcome = Some(Outcome::Stuck);
    }

    /// How the path it names ended, once its follower has let it go; none while it is under way,
    /// and for a leash on nothing.
    pub fn outcome(&self) -> Option<Outcome> {
        self.outcome
    }

    /// How often the follower was run.
    pub fn updates(&self) -> u64 {
        self.updates
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stuck_judge_gives_up_once_stuck_is_held_past_the_limit() {
        let mut judge = StuckJudge::default();
        assert!(!judge.judge(10.0, true), "stuck only now");
        assert!(!judge.judge(10.0 + STUCK_LIMIT - 0.1, true));
        assert!(judge.judge(10.0 + STUCK_LIMIT, true), "held past the limit");
    }

    #[test]
    fn test_stuck_judge_counts_again_once_unstuck() {
        let mut judge = StuckJudge::default();
        judge.judge(0.0, true);
        assert!(!judge.judge(STUCK_LIMIT - 0.5, false), "unstuck");
        assert!(!judge.judge(STUCK_LIMIT, true), "stuck anew");
        assert!(judge.judge(2.0 * STUCK_LIMIT, true));
    }

    #[test]
    fn test_give_up_is_stuck_until_its_path_is_laid_again() {
        let (mut leash, mut keeper) = (Leash::new(), Noted::default());
        leash.hold(Some(0x1000), &mut keeper);
        leash.give_up();
        assert_eq!(leash.outcome(), Some(Outcome::Stuck));
        leash.count_idle();
        assert_eq!(
            leash.outcome(),
            Some(Outcome::Stuck),
            "let go: the word kept"
        );
        leash.count_update(None);
        assert_eq!(leash.outcome(), None, "laid again and under way");
    }

    #[test]
    fn test_count_idle_keeps_how_the_path_ended() {
        let (mut leash, mut keeper) = (Leash::new(), Noted::default());
        leash.hold(Some(0x1000), &mut keeper);
        leash.count_update(Some(Outcome::Arrived));
        leash.count_idle();
        leash.count_idle();
        assert_eq!(leash.outcome(), Some(Outcome::Arrived));
        assert_eq!(leash.updates(), 3);
    }

    #[test]
    fn test_hold_another_path_forgets_how_the_last_ended() {
        let (mut leash, mut keeper) = (Leash::new(), Noted::default());
        leash.hold(Some(0x1000), &mut keeper);
        leash.give_up();
        leash.hold(Some(0x2000), &mut keeper);
        assert_eq!(leash.outcome(), None);
    }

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
        leash.count_update(None);
        leash.count_update(None);
        assert_eq!(leash.updates(), 2);
    }

    const STAND: f32 = 82.0;

    #[test]
    fn test_judge_outcome_at_the_paths_end_across_the_ground_it_arrived() {
        // its eyes 64 over feet that stand 20 from the end, the mesh's height 30 under the floor's
        let eye = [100.0, 20.0, 64.0];
        assert_eq!(
            judge_outcome(eye, [100.0, 0.0, -30.0], STAND),
            Outcome::Arrived
        );
        // ducked at the end, its eyes 28 up
        assert_eq!(
            judge_outcome([100.0, 0.0, 28.0], [100.0, 0.0, 0.0], STAND),
            Outcome::Arrived
        );
    }

    #[test]
    fn test_judge_outcome_let_go_short_of_its_end_it_failed() {
        let eye = [100.0, 60.0, 64.0];
        assert_eq!(
            judge_outcome(eye, [100.0, 0.0, 0.0], STAND),
            Outcome::Failed
        );
    }

    #[test]
    fn test_judge_outcome_under_or_over_its_end_by_its_own_height_it_failed() {
        // fallen beneath the ledge its path ends on, and standing on one above its end
        assert_eq!(
            judge_outcome([0.0, 0.0, 64.0], [0.0, 0.0, 150.0], STAND),
            Outcome::Failed
        );
        assert_eq!(
            judge_outcome([0.0, 0.0, 264.0], [0.0, 0.0, 100.0], STAND),
            Outcome::Failed
        );
    }

    #[test]
    fn test_outcome_is_how_the_last_update_left_its_path() {
        let (mut leash, mut keeper) = (Leash::new(), Noted::default());
        leash.hold(Some(0x1000), &mut keeper);
        assert_eq!(leash.outcome(), None, "followed, not ended");
        leash.count_update(None);
        assert_eq!(leash.outcome(), None);
        leash.count_update(Some(Outcome::Arrived));
        assert_eq!(leash.outcome(), Some(Outcome::Arrived));
        // the same object computed anew and followed again
        leash.count_update(None);
        assert_eq!(leash.outcome(), None, "under way again");
    }

    #[test]
    fn test_outcome_is_forgotten_with_its_path() {
        let (mut leash, mut keeper) = (Leash::new(), Noted::default());
        leash.hold(Some(0x1000), &mut keeper);
        leash.count_update(Some(Outcome::Failed));
        leash.hold(Some(0x2000), &mut keeper);
        assert_eq!(leash.outcome(), None, "another path's");
        leash.count_update(Some(Outcome::Failed));
        leash.let_go(&mut keeper);
        assert_eq!(leash.outcome(), None);
    }
}
