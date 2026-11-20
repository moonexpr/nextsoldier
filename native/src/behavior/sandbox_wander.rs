//! A sandbox player's wander mission: from hiding spot to hiding spot about the map, hiding a
//! while at each. `SandboxGoToHidingSpot` draws a spot (`pick`: not the one it left, nor one
//! it could not reach) and has its locomotion take it there; at it, `SandboxHide` crouches still
//! for a drawn time, then it goes on to another. A spot with no route there, or a walk that
//! stalls, is given up for another; with no spot at all, it looks again `RETRY` seconds later.
//! Each changes to the other, so the mission never ends.
//!
//! Its spots are the world's, by their place in its list (from 0); walking a route there is
//! the bot's locomotion's, which reports how it goes (`Movement`).
//!
//! Pure `Act`s: the binding (`crate::act_bind`) builds their port over the bot's Lua methods
//! and makes each from its config's `hide` and `go`.

use super::act::{Act, Decision, Hook, Pack, Why};
use std::ffi::CStr;

/// With nowhere to go, how long it stands before it looks again, in seconds.
pub const RETRY: f32 = 3.0;

/// How the walk its locomotion was given goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Movement {
    /// Under way.
    Moving,
    /// There.
    Arrived,
    /// No nearer its waypoint for a while: given up.
    Stalled,
    /// Walking nowhere (its walk dropped: a new life).
    Idle,
}

/// What wandering reads of the bot and the world, and what it has its body do.
pub trait WanderPort {
    /// How many hiding spots the map has.
    fn spot_count(&mut self) -> u32;
    /// The spot it last hid at, if any.
    fn last_spot(&mut self) -> Option<u32>;
    fn set_last_spot(&mut self, spot: u32);
    /// Whether it gave `spot` up, this life: no route there, or a walk there stalled.
    fn avoided(&mut self, spot: u32) -> bool;
    fn avoid(&mut self, spot: u32);
    /// Gives every spot another chance.
    fn forget_avoided(&mut self);
    /// A whole number drawn from `low` to `high`, both included.
    fn random(&mut self, low: u32, high: u32) -> u32;
    /// Has its locomotion walk to `spot`: false when no route goes there.
    fn move_to_spot(&mut self, spot: u32) -> bool;
    fn movement(&mut self) -> Movement;
    fn stop(&mut self);
    fn crouch(&mut self, on: bool);
    /// The least and most seconds it hides at a spot (its profile's).
    fn hide_range(&mut self) -> (u32, u32);
}

/// What wandering asks to have made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WanderMake {
    /// Its config's `hide(me)`: hiding at the spot it reached.
    Hide,
    /// Its config's `go(me)`: on to another spot.
    GoTo,
}

/// One of the spots `keep` keeps, drawn: none for none.
fn draw(port: &mut dyn WanderPort, keep: impl Fn(&mut dyn WanderPort, u32) -> bool) -> Option<u32> {
    let count = port.spot_count();
    let kept: Vec<u32> = (0..count).filter(|&spot| keep(port, spot)).collect();
    if kept.is_empty() {
        return None;
    }
    let at = port.random(1, kept.len() as u32) as usize;
    kept.get(at.clamp(1, kept.len()) - 1).copied()
}

/// The spot it goes to next: one it did not just leave and has not given up; else the one it
/// left, if no other; else, every spot given up, any (each gets another chance).
pub fn pick(port: &mut dyn WanderPort) -> Option<u32> {
    let last = port.last_spot();
    if let Some(spot) = draw(port, |p, s| Some(s) != last && !p.avoided(s)) {
        return Some(spot);
    }
    if let Some(spot) = draw(port, |p, s| !p.avoided(s)) {
        return Some(spot);
    }
    let any_avoided = (0..port.spot_count()).any(|spot| port.avoided(spot));
    if !any_avoided {
        return None;
    }
    port.forget_avoided();
    draw(port, |_, _| true)
}

/// Where SandboxGoToHidingSpot is: the spot it is walking to, if any, and else the seconds
/// before it looks for one (0: at its next update).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Going {
    pub spot: Option<u32>,
    pub wait: f32,
}

impl Pack for Going {
    /// The spot plus one in the low half (0: none), the wait's bits in the high half.
    fn pack(self) -> u64 {
        self.spot.map_or(0, |spot| spot as u64 + 1) | (self.wait.to_bits() as u64) << 32
    }
    fn unpack(bits: u64) -> Self {
        Going {
            spot: (bits & 0xFFFF_FFFF).checked_sub(1).map(|spot| spot as u32),
            wait: f32::from_bits((bits >> 32) as u32),
        }
    }
}

/// Draws a spot and has its locomotion take it there: none, and it looks again in RETRY
/// seconds; one with no route, given up, and another looked for at once.
fn seek(port: &mut dyn WanderPort) -> Going {
    match pick(port) {
        None => Going {
            spot: None,
            wait: RETRY,
        },
        Some(spot) if port.move_to_spot(spot) => Going {
            spot: Some(spot),
            wait: 0.0,
        },
        Some(spot) => {
            port.avoid(spot);
            Going {
                spot: None,
                wait: 0.0,
            }
        }
    }
}

/// SandboxGoToHidingSpot.
pub struct GoToHidingSpot;

impl Act for GoToHidingSpot {
    const NAME: &'static CStr = c"SandboxGoToHidingSpot";
    const HOOKS: &'static [Hook] = &[Hook::OnStart, Hook::Update];
    type Port = dyn WanderPort;
    type State = Going;
    type Make = WanderMake;

    fn on_start(
        _: Going,
        port: &mut Self::Port,
        _prior: Option<crate::types::ActionRef>,
    ) -> (Going, Decision<WanderMake>) {
        port.crouch(false);
        (seek(port), Decision::Continue)
    }

    fn update(going: Going, port: &mut Self::Port, interval: f32) -> (Going, Decision<WanderMake>) {
        let Some(spot) = going.spot else {
            let wait = going.wait - interval;
            if wait > 0.0 {
                return (Going { spot: None, wait }, Decision::Continue);
            }
            return (seek(port), Decision::Continue);
        };
        match port.movement() {
            Movement::Moving => (going, Decision::Continue),
            Movement::Arrived => {
                port.set_last_spot(spot);
                (
                    going,
                    Decision::ChangeTo(WanderMake::Hide, Why::Text(c"At a hiding spot")),
                )
            }
            Movement::Stalled => {
                port.avoid(spot);
                port.stop();
                (
                    Going {
                        spot: None,
                        wait: 0.0,
                    },
                    Decision::Continue,
                )
            }
            Movement::Idle => (
                Going {
                    spot: None,
                    wait: 0.0,
                },
                Decision::Continue,
            ),
        }
    }
}

/// SandboxHide: its state, the seconds it still hides.
pub struct Hide;

/// Seconds left, as an f32's bits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Left(pub f32);

impl Pack for Left {
    fn pack(self) -> u64 {
        self.0.to_bits() as u64
    }
    fn unpack(bits: u64) -> Self {
        Left(f32::from_bits(bits as u32))
    }
}

impl Act for Hide {
    const NAME: &'static CStr = c"SandboxHide";
    const HOOKS: &'static [Hook] = &[Hook::OnStart, Hook::Update, Hook::OnEnd];
    type Port = dyn WanderPort;
    type State = Left;
    type Make = WanderMake;

    /// Still and crouched, for a time drawn from its profile's range.
    fn on_start(
        _: Left,
        port: &mut Self::Port,
        _prior: Option<crate::types::ActionRef>,
    ) -> (Left, Decision<WanderMake>) {
        port.stop();
        port.crouch(true);
        let (least, most) = port.hide_range();
        (
            Left(port.random(least, most.max(least)) as f32),
            Decision::Continue,
        )
    }

    fn update(left: Left, _port: &mut Self::Port, interval: f32) -> (Left, Decision<WanderMake>) {
        let left = left.0 - interval;
        if left > 0.0 {
            (Left(left), Decision::Continue)
        } else {
            (
                Left(0.0),
                Decision::ChangeTo(WanderMake::GoTo, Why::Text(c"Time to move")),
            )
        }
    }

    fn on_end(_: Left, port: &mut Self::Port, _next: Option<crate::types::ActionRef>) {
        port.crouch(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashSet, VecDeque};

    /// A world of `count` spots whose draws are given in turn (else the lowest), routes going
    /// everywhere but `blocked`, and a walk going as `movement` says.
    struct Fake {
        count: u32,
        last: Option<u32>,
        avoided: HashSet<u32>,
        draws: VecDeque<u32>,
        asked: Vec<(u32, u32)>,
        blocked: HashSet<u32>,
        moving_to: Vec<u32>,
        movement: Movement,
        stopped: u32,
        crouched: bool,
        range: (u32, u32),
    }

    fn world(count: u32) -> Fake {
        Fake {
            count,
            last: None,
            avoided: HashSet::new(),
            draws: VecDeque::new(),
            asked: Vec::new(),
            blocked: HashSet::new(),
            moving_to: Vec::new(),
            movement: Movement::Moving,
            stopped: 0,
            crouched: false,
            range: (8, 25),
        }
    }

    impl WanderPort for Fake {
        fn spot_count(&mut self) -> u32 {
            self.count
        }
        fn last_spot(&mut self) -> Option<u32> {
            self.last
        }
        fn set_last_spot(&mut self, spot: u32) {
            self.last = Some(spot);
        }
        fn avoided(&mut self, spot: u32) -> bool {
            self.avoided.contains(&spot)
        }
        fn avoid(&mut self, spot: u32) {
            self.avoided.insert(spot);
        }
        fn forget_avoided(&mut self) {
            self.avoided.clear();
        }
        fn random(&mut self, low: u32, high: u32) -> u32 {
            self.asked.push((low, high));
            self.draws.pop_front().unwrap_or(low).clamp(low, high)
        }
        fn move_to_spot(&mut self, spot: u32) -> bool {
            if self.blocked.contains(&spot) {
                return false;
            }
            self.moving_to.push(spot);
            true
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
        fn hide_range(&mut self) -> (u32, u32) {
            self.range
        }
    }

    fn going(spot: Option<u32>, wait: f32) -> Going {
        Going { spot, wait }
    }

    #[test]
    fn test_states_survive_their_bits_and_a_fresh_one_is_nothing() {
        for state in [going(None, 0.0), going(Some(0), 2.5), going(Some(41), 0.0)] {
            assert_eq!(Going::unpack(state.pack()), state);
        }
        assert_eq!(Going::unpack(0), going(None, 0.0));
        assert_eq!(Left::unpack(Left(12.5).pack()), Left(12.5));
    }

    #[test]
    fn test_pick_draws_among_the_spots_not_left_nor_given_up() {
        let mut port = world(4);
        port.last = Some(0);
        port.avoided.insert(2);
        port.draws.push_back(2);
        assert_eq!(pick(&mut port), Some(3), "the second of 1 and 3");
        assert_eq!(port.asked, vec![(1, 2)]);
    }

    #[test]
    fn test_pick_goes_back_to_the_one_it_left_when_no_other() {
        let mut port = world(2);
        port.last = Some(0);
        port.avoided.insert(1);
        assert_eq!(pick(&mut port), Some(0));
    }

    #[test]
    fn test_pick_every_spot_given_up_gives_each_another_chance() {
        let mut port = world(2);
        port.avoided.extend([0, 1]);
        assert_eq!(pick(&mut port), Some(0));
        assert!(port.avoided.is_empty(), "forgotten");
    }

    #[test]
    fn test_pick_no_spots_is_none() {
        assert_eq!(pick(&mut world(0)), None);
    }

    #[test]
    fn test_go_starts_walking_to_a_drawn_spot_standing() {
        let mut port = world(3);
        port.crouched = true;
        port.draws.push_back(2);
        let (state, decision) = GoToHidingSpot::on_start(going(None, 0.0), &mut port, None);
        assert_eq!(state, going(Some(1), 0.0));
        assert_eq!(decision, Decision::Continue);
        assert_eq!(port.moving_to, vec![1]);
        assert!(!port.crouched);
    }

    #[test]
    fn test_go_arrived_it_hides_and_remembers_the_spot() {
        let mut port = world(3);
        port.movement = Movement::Arrived;
        let (_, decision) = GoToHidingSpot::update(going(Some(1), 0.0), &mut port, 0.1);
        assert_eq!(
            decision,
            Decision::ChangeTo(WanderMake::Hide, Why::Text(c"At a hiding spot"))
        );
        assert_eq!(port.last, Some(1));
    }

    #[test]
    fn test_go_a_spot_with_no_route_is_given_up_and_another_sought_next() {
        let mut port = world(3);
        port.blocked.insert(0);
        let (state, _) = GoToHidingSpot::on_start(going(None, 0.0), &mut port, None);
        assert_eq!(state, going(None, 0.0));
        assert!(port.avoided.contains(&0));
        let (state, _) = GoToHidingSpot::update(state, &mut port, 0.1);
        assert_eq!(state.spot, Some(1), "another, at its next update");
    }

    #[test]
    fn test_go_a_stalled_walk_gives_its_spot_up() {
        let mut port = world(3);
        port.movement = Movement::Stalled;
        let (state, decision) = GoToHidingSpot::update(going(Some(2), 0.0), &mut port, 0.1);
        assert_eq!(state, going(None, 0.0));
        assert_eq!(decision, Decision::Continue);
        assert!(port.avoided.contains(&2));
        assert_eq!(port.stopped, 1);
    }

    #[test]
    fn test_go_idle_seeks_again_giving_nothing_up() {
        let mut port = world(3);
        port.movement = Movement::Idle;
        let (state, _) = GoToHidingSpot::update(going(Some(2), 0.0), &mut port, 0.1);
        assert_eq!(state, going(None, 0.0));
        assert!(port.avoided.is_empty());
    }

    #[test]
    fn test_go_with_no_spots_waits_retry_seconds_then_looks_again() {
        let mut port = world(0);
        let (state, _) = GoToHidingSpot::on_start(going(None, 0.0), &mut port, None);
        assert_eq!(state, going(None, RETRY));
        port.count = 1;
        let (state, _) = GoToHidingSpot::update(state, &mut port, 1.0);
        assert_eq!(state, going(None, RETRY - 1.0), "not yet");
        let (state, _) = GoToHidingSpot::update(state, &mut port, RETRY);
        assert_eq!(state, going(Some(0), 0.0), "found");
    }

    #[test]
    fn test_hide_crouches_still_for_a_time_drawn_from_its_range() {
        let mut port = world(1);
        port.draws.push_back(12);
        let (left, decision) = Hide::on_start(Left(0.0), &mut port, None);
        assert_eq!(left, Left(12.0));
        assert_eq!(decision, Decision::Continue);
        assert_eq!(port.asked, vec![(8, 25)]);
        assert!(port.crouched);
        assert_eq!(port.stopped, 1);
    }

    #[test]
    fn test_hide_a_range_upside_down_is_its_least() {
        let mut port = world(1);
        port.range = (10, 4);
        assert_eq!(Hide::on_start(Left(0.0), &mut port, None).0, Left(10.0));
    }

    #[test]
    fn test_hide_goes_on_once_its_time_is_up_and_stands_as_it_ends() {
        let mut port = world(1);
        let (left, decision) = Hide::update(Left(2.0), &mut port, 1.5);
        assert_eq!((left, decision), (Left(0.5), Decision::Continue));
        let (_, decision) = Hide::update(left, &mut port, 1.0);
        assert_eq!(
            decision,
            Decision::ChangeTo(WanderMake::GoTo, Why::Text(c"Time to move"))
        );
        port.crouched = true;
        Hide::on_end(Left(0.0), &mut port, None);
        assert!(!port.crouched);
    }
}
