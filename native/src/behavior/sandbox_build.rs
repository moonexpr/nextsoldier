//! A sandbox player's build mission, blocked out: it finds a site, builds a base there a block
//! at a time, then holds it, rebuilding what goes missing. Kept simple on purpose: the base is
//! its class's blockout (`sandbox/blockout.lua`), and holding it is standing inside facing its
//! doorway, no fight of its own.
//!
//! - `SandboxGoToSite` has its class claim a site (open ground, a base planned on it) and walk
//!   there. None, or no route, and it looks again `RETRY` seconds later; a walk that stalls
//!   gives the site up.
//! - `SandboxBuild` places each block not standing, one every `BuildInterval` seconds (its
//!   profile's), then holds the base.
//! - `SandboxDefend` holds it, looking out of its doorway, and looks its blocks over every
//!   `CHECK` seconds: one missing, it builds again.
//!
//! With no base planned (a new life lost it, say), building or holding goes to find a site.
//! Pure `Act`s: the binding (`crate::act_bind`) builds their port over the bot's Lua methods
//! and makes each from its config's `go`, `build` and `defend`.

use super::act::{Act, Decision, Hook, Pack, Why};
use super::sandbox_wander::{Movement, RETRY};
use std::ffi::CStr;

/// How often a held base is looked over, in seconds.
pub const CHECK: f32 = 2.0;

/// What building reads of the bot and its base, and what it has its body do. Blocks are by
/// their place in the base's plan, from 0.
pub trait BuildPort {
    /// Claims a site, plans a base on it and has its locomotion walk there: false when there
    /// is none it can reach (one with no route is given up by the class).
    fn claim_site(&mut self) -> bool;
    /// Gives the site it claimed up, and its base with it.
    fn forget_site(&mut self);
    fn movement(&mut self) -> Movement;
    fn stop(&mut self);
    fn crouch(&mut self, on: bool);
    /// How many blocks its base has: 0 for no base.
    fn block_count(&mut self) -> u32;
    fn block_standing(&mut self, block: u32) -> bool;
    /// Places `block`: false when it could not.
    fn place_block(&mut self, block: u32) -> bool;
    /// Seconds between blocks (its profile's).
    fn build_interval(&mut self) -> f32;
    /// Stands inside its base, looking out of its doorway a while (again at each check).
    fn hold(&mut self);
}

/// What building asks to have made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildMake {
    /// Its config's `go(me)`: on to a site.
    GoTo,
    /// Its config's `build(me)`: building its base.
    Build,
    /// Its config's `defend(me)`: holding it.
    Defend,
}

/// A countdown and a flag, as most of these acts keep: the f32's bits low, the flag above.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timed {
    /// Walking to its site (SandboxGoToSite); unused elsewhere.
    pub walking: bool,
    /// Seconds before it next acts.
    pub wait: f32,
    /// The block it looks at next (SandboxBuild).
    pub next: u32,
}

impl Pack for Timed {
    /// The wait's bits in the low half, the next block in the next 31 bits, the flag on top.
    fn pack(self) -> u64 {
        self.wait.to_bits() as u64
            | ((self.next as u64 & 0x7FFF_FFFF) << 32)
            | (self.walking as u64) << 63
    }
    fn unpack(bits: u64) -> Self {
        Timed {
            walking: bits >> 63 == 1,
            wait: f32::from_bits(bits as u32),
            next: ((bits >> 32) & 0x7FFF_FFFF) as u32,
        }
    }
}

fn waiting(wait: f32) -> Timed {
    Timed {
        walking: false,
        wait,
        next: 0,
    }
}

/// Claims a site and walks to it, or looks again in RETRY seconds.
fn seek(port: &mut dyn BuildPort) -> Timed {
    if port.claim_site() {
        Timed {
            walking: true,
            wait: 0.0,
            next: 0,
        }
    } else {
        waiting(RETRY)
    }
}

/// SandboxGoToSite.
pub struct GoToSite;

impl Act for GoToSite {
    const NAME: &'static CStr = c"SandboxGoToSite";
    const HOOKS: &'static [Hook] = &[Hook::OnStart, Hook::Update];
    type Port = dyn BuildPort;
    type State = Timed;
    type Make = BuildMake;

    fn on_start(
        _: Timed,
        port: &mut Self::Port,
        _prior: Option<crate::types::ActionRef>,
    ) -> (Timed, Decision<BuildMake>) {
        port.crouch(false);
        (seek(port), Decision::Continue)
    }

    fn update(state: Timed, port: &mut Self::Port, interval: f32) -> (Timed, Decision<BuildMake>) {
        if !state.walking {
            let wait = state.wait - interval;
            if wait > 0.0 {
                return (waiting(wait), Decision::Continue);
            }
            return (seek(port), Decision::Continue);
        }
        match port.movement() {
            Movement::Moving => (state, Decision::Continue),
            Movement::Arrived => (
                state,
                Decision::ChangeTo(BuildMake::Build, Why::Text(c"At the site")),
            ),
            Movement::Stalled => {
                port.forget_site();
                port.stop();
                (waiting(0.0), Decision::Continue)
            }
            Movement::Idle => (waiting(0.0), Decision::Continue),
        }
    }
}

/// SandboxBuild.
pub struct Build;

impl Act for Build {
    const NAME: &'static CStr = c"SandboxBuild";
    const HOOKS: &'static [Hook] = &[Hook::OnStart, Hook::Update];
    type Port = dyn BuildPort;
    type State = Timed;
    type Make = BuildMake;

    /// Still, its first block at its next update.
    fn on_start(
        _: Timed,
        port: &mut Self::Port,
        _prior: Option<crate::types::ActionRef>,
    ) -> (Timed, Decision<BuildMake>) {
        port.stop();
        (waiting(0.0), Decision::Continue)
    }

    fn update(state: Timed, port: &mut Self::Port, interval: f32) -> (Timed, Decision<BuildMake>) {
        let count = port.block_count();
        if count == 0 {
            return (
                state,
                Decision::ChangeTo(BuildMake::GoTo, Why::Text(c"No base")),
            );
        }
        let wait = state.wait - interval;
        if wait > 0.0 {
            return (Timed { wait, ..state }, Decision::Continue);
        }
        let Some(block) = (state.next..count).find(|&block| !port.block_standing(block)) else {
            return (
                state,
                Decision::ChangeTo(BuildMake::Defend, Why::Text(c"Base built")),
            );
        };
        port.place_block(block);
        (
            Timed {
                walking: false,
                wait: port.build_interval(),
                next: block + 1,
            },
            Decision::Continue,
        )
    }
}

/// SandboxDefend: its state, the seconds before it looks its base over.
pub struct Defend;

impl Act for Defend {
    const NAME: &'static CStr = c"SandboxDefend";
    const HOOKS: &'static [Hook] = &[Hook::OnStart, Hook::Update];
    type Port = dyn BuildPort;
    type State = Timed;
    type Make = BuildMake;

    fn on_start(
        _: Timed,
        port: &mut Self::Port,
        _prior: Option<crate::types::ActionRef>,
    ) -> (Timed, Decision<BuildMake>) {
        port.hold();
        (waiting(CHECK), Decision::Continue)
    }

    fn update(state: Timed, port: &mut Self::Port, interval: f32) -> (Timed, Decision<BuildMake>) {
        let wait = state.wait - interval;
        if wait > 0.0 {
            return (waiting(wait), Decision::Continue);
        }
        let count = port.block_count();
        if count == 0 {
            return (
                state,
                Decision::ChangeTo(BuildMake::GoTo, Why::Text(c"No base")),
            );
        }
        if (0..count).all(|block| port.block_standing(block)) {
            port.hold();
            (waiting(CHECK), Decision::Continue)
        } else {
            (
                state,
                Decision::ChangeTo(BuildMake::Build, Why::Text(c"Repairs")),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// A bot whose sites are `sites` (claimed in turn, each true), its base `count` blocks of
    /// which `standing` stand, and a walk going as `movement` says.
    struct Fake {
        sites: u32,
        claimed: u32,
        forgotten: u32,
        movement: Movement,
        stopped: u32,
        crouched: bool,
        count: u32,
        standing: HashSet<u32>,
        unplaceable: HashSet<u32>,
        placed: Vec<u32>,
        interval: f32,
        held: u32,
    }

    fn bot(count: u32) -> Fake {
        Fake {
            sites: 1,
            claimed: 0,
            forgotten: 0,
            movement: Movement::Moving,
            stopped: 0,
            crouched: false,
            count,
            standing: HashSet::new(),
            unplaceable: HashSet::new(),
            placed: Vec::new(),
            interval: 0.5,
            held: 0,
        }
    }

    impl BuildPort for Fake {
        fn claim_site(&mut self) -> bool {
            if self.claimed >= self.sites {
                return false;
            }
            self.claimed += 1;
            true
        }
        fn forget_site(&mut self) {
            self.forgotten += 1;
        }
        fn movement(&mut self) -> Movement {
            self.movement
        }
        fn stop(&mut self) {
            self.stopped += 1;
        }
        fn crouch(&mut self, on: bool) {
            self.crouched = on;
        }
        fn block_count(&mut self) -> u32 {
            self.count
        }
        fn block_standing(&mut self, block: u32) -> bool {
            self.standing.contains(&block)
        }
        fn place_block(&mut self, block: u32) -> bool {
            self.placed.push(block);
            if self.unplaceable.contains(&block) {
                return false;
            }
            self.standing.insert(block);
            true
        }
        fn build_interval(&mut self) -> f32 {
            self.interval
        }
        fn hold(&mut self) {
            self.held += 1;
        }
    }

    fn walking() -> Timed {
        Timed {
            walking: true,
            wait: 0.0,
            next: 0,
        }
    }

    #[test]
    fn test_timed_survives_its_bits_and_a_fresh_one_is_nothing() {
        for state in [
            waiting(0.0),
            walking(),
            Timed {
                walking: false,
                wait: 1.5,
                next: 21,
            },
        ] {
            assert_eq!(Timed::unpack(state.pack()), state);
        }
        assert_eq!(Timed::unpack(0), waiting(0.0));
    }

    #[test]
    fn test_go_claims_a_site_and_walks_there_standing() {
        let mut port = bot(0);
        port.crouched = true;
        let (state, decision) = GoToSite::on_start(waiting(0.0), &mut port, None);
        assert_eq!((state, decision), (walking(), Decision::Continue));
        assert_eq!(port.claimed, 1);
        assert!(!port.crouched);
    }

    #[test]
    fn test_go_arrived_it_builds() {
        let mut port = bot(0);
        port.movement = Movement::Arrived;
        assert_eq!(
            GoToSite::update(walking(), &mut port, 0.1).1,
            Decision::ChangeTo(BuildMake::Build, Why::Text(c"At the site"))
        );
    }

    #[test]
    fn test_go_with_no_site_waits_retry_seconds_then_claims_again() {
        let mut port = bot(0);
        port.sites = 0;
        let (state, _) = GoToSite::on_start(waiting(0.0), &mut port, None);
        assert_eq!(state, waiting(RETRY));
        port.sites = 1;
        let (state, _) = GoToSite::update(state, &mut port, 1.0);
        assert_eq!(state, waiting(RETRY - 1.0), "not yet");
        let (state, _) = GoToSite::update(state, &mut port, RETRY);
        assert_eq!(state, walking(), "claimed");
    }

    #[test]
    fn test_go_a_stalled_walk_gives_the_site_up_and_claims_another_next() {
        let mut port = bot(0);
        port.sites = 2;
        port.claimed = 1;
        port.movement = Movement::Stalled;
        let (state, decision) = GoToSite::update(walking(), &mut port, 0.1);
        assert_eq!((state, decision), (waiting(0.0), Decision::Continue));
        assert_eq!((port.forgotten, port.stopped), (1, 1));
        let (state, _) = GoToSite::update(state, &mut port, 0.1);
        assert_eq!(state, walking());
    }

    #[test]
    fn test_go_idle_claims_again_giving_nothing_up() {
        let mut port = bot(0);
        port.movement = Movement::Idle;
        let (state, _) = GoToSite::update(walking(), &mut port, 0.1);
        assert_eq!(state, waiting(0.0));
        assert_eq!(port.forgotten, 0);
    }

    #[test]
    fn test_build_places_each_missing_block_one_an_interval_then_holds() {
        let mut port = bot(3);
        port.standing.insert(1);
        let (mut state, _) = Build::on_start(waiting(0.0), &mut port, None);
        assert_eq!(port.stopped, 1, "still");
        let mut decision = Decision::Continue;
        for _ in 0..10 {
            (state, decision) = Build::update(state, &mut port, 0.25);
            if decision != Decision::Continue {
                break;
            }
        }
        assert_eq!(port.placed, vec![0, 2], "only those missing, in order");
        assert_eq!(
            decision,
            Decision::ChangeTo(BuildMake::Defend, Why::Text(c"Base built"))
        );
    }

    #[test]
    fn test_build_waits_its_interval_between_blocks() {
        let mut port = bot(3);
        let (state, _) = Build::update(waiting(0.0), &mut port, 0.1);
        assert_eq!(port.placed, vec![0]);
        let (state, _) = Build::update(state, &mut port, 0.4);
        assert_eq!(port.placed, vec![0], "not yet");
        Build::update(state, &mut port, 0.2);
        assert_eq!(port.placed, vec![0, 1]);
    }

    #[test]
    fn test_build_a_block_it_could_not_place_is_passed_over_this_round() {
        let mut port = bot(2);
        port.unplaceable.insert(0);
        port.interval = 0.0;
        let (state, _) = Build::update(waiting(0.0), &mut port, 0.1);
        let (state, _) = Build::update(state, &mut port, 0.1);
        let (_, decision) = Build::update(state, &mut port, 0.1);
        assert_eq!(port.placed, vec![0, 1]);
        assert_eq!(
            decision,
            Decision::ChangeTo(BuildMake::Defend, Why::Text(c"Base built"))
        );
    }

    #[test]
    fn test_build_or_defend_with_no_base_finds_a_site() {
        let no_base = Decision::ChangeTo(BuildMake::GoTo, Why::Text(c"No base"));
        assert_eq!(Build::update(waiting(0.0), &mut bot(0), 0.1).1, no_base);
        assert_eq!(Defend::update(waiting(0.0), &mut bot(0), 0.1).1, no_base);
    }

    #[test]
    fn test_defend_holds_and_looks_its_base_over_every_check() {
        let mut port = bot(2);
        port.standing.extend([0, 1]);
        let (state, _) = Defend::on_start(waiting(0.0), &mut port, None);
        assert_eq!((state, port.held), (waiting(CHECK), 1));
        let (state, decision) = Defend::update(state, &mut port, CHECK);
        assert_eq!((state, decision), (waiting(CHECK), Decision::Continue));
        assert_eq!(port.held, 2, "held again");
        port.standing.remove(&1);
        let (state, decision) = Defend::update(state, &mut port, 1.0);
        assert_eq!(decision, Decision::Continue, "not looked over yet");
        assert_eq!(
            Defend::update(state, &mut port, 1.0).1,
            Decision::ChangeTo(BuildMake::Build, Why::Text(c"Repairs"))
        );
    }
}
