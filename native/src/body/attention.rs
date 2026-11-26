//! What a head attends to: every caller that wants a bot to look at something
//! passes a point with a lifetime and a priority, keyed by what it is (an
//! entity's index); tracking an entity is passing its point again while it
//! is wanted. The head keeps its focus for that focus's lifetime, renewed or
//! not, and only something more pressing (a higher priority) takes it before
//! then: equals wait their turn, so the head never flickers between them. A
//! focus that lapses goes to the most pressing request left, the one waiting
//! longest first (then the lowest key). It decides only where to look; the
//! clients turn the head.
//!
//! nextsoldier.body.attention's Lua twin (lua/nextsoldier/body/attention.lua)
//! keeps this contract where the binary is not installed.

/// A point in the world, Source's units.
pub type Point = [f64; 3];

/// How long a request holds, in seconds: more than none, so a request that
/// exists is one that can be looked at.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Lifetime(f64);

impl Lifetime {
    /// A lifetime of `seconds`, or None for one that is not more than zero
    /// (or not a number).
    pub fn new(seconds: f64) -> Option<Lifetime> {
        (seconds > 0.0).then_some(Lifetime(seconds))
    }
}

#[derive(Clone, Copy, Debug)]
struct Request {
    key: u32,
    point: Point,
    priority: i32,
    until: f64,
    since: f64,
}

/// A bot's attention: its live requests and the one it looks at.
#[derive(Clone, Debug, Default)]
pub struct Attention {
    requests: Vec<Request>,
    focus: Option<u32>,
}

impl Attention {
    pub fn new() -> Attention {
        Attention::default()
    }

    /// Asks the head to look at `point` (what `key` is) for `lifetime` from
    /// `now`, at `priority`: a key asked again takes its new point, priority
    /// and lifetime, and keeps how long it has been waiting.
    pub fn track(&mut self, now: f64, key: u32, point: Point, priority: i32, lifetime: Lifetime) {
        let until = now + lifetime.0;
        match self.requests.iter_mut().find(|request| request.key == key) {
            Some(request) => {
                request.point = point;
                request.priority = priority;
                request.until = until;
            }
            None => self.requests.push(Request {
                key,
                point,
                priority,
                until,
                since: now,
            }),
        }
    }

    /// Drops what `key` asked, at once (it is gone).
    pub fn forget(&mut self, key: u32) {
        self.requests.retain(|request| request.key != key);
        if self.focus == Some(key) {
            self.focus = None;
        }
    }

    /// What the head looks at `now`, and where: its focus while that lives
    /// and nothing more pressing is asked; else the most pressing request,
    /// the longest waiting first; None with nothing asked.
    pub fn focus(&mut self, now: f64) -> Option<(u32, Point)> {
        self.focus_request(now).map(|(key, point, _)| (key, point))
    }

    /// [`Attention::focus`], with how pressing the focus was asked to be.
    pub fn focus_request(&mut self, now: f64) -> Option<(u32, Point, i32)> {
        self.requests.retain(|request| now < request.until);
        let held = self
            .focus
            .and_then(|key| self.requests.iter().find(|request| request.key == key))
            .copied();
        let pressing = self.requests.iter().copied().reduce(|best, request| {
            let more_pressing = (
                request.priority,
                -request.since,
                std::cmp::Reverse(request.key),
            ) > (best.priority, -best.since, std::cmp::Reverse(best.key));
            if more_pressing {
                request
            } else {
                best
            }
        });
        let chosen = match (held, pressing) {
            (Some(held), Some(pressing)) if pressing.priority <= held.priority => Some(held),
            (_, pressing) => pressing,
        };
        self.focus = chosen.map(|request| request.key);
        chosen.map(|request| (request.key, request.point, request.priority))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRIEND: u32 = 1;
    const STRANGER: u32 = 2;
    const THREAT: u32 = 3;
    const HERE: Point = [0.0, 0.0, 0.0];
    const THERE: Point = [100.0, 0.0, 0.0];
    const BORING: i32 = 0;
    const INTERESTING: i32 = 1;
    const CRITICAL: i32 = 3;

    fn seconds(s: f64) -> Lifetime {
        Lifetime::new(s).expect("a test's lifetime is positive")
    }

    fn key(attention: &mut Attention, now: f64) -> Option<u32> {
        attention.focus(now).map(|(key, _)| key)
    }

    #[test]
    fn test_focus_nothing_asked_looks_at_nothing() {
        assert_eq!(Attention::new().focus(0.0), None);
    }

    #[test]
    fn test_focus_a_request_is_looked_at_where_it_is() {
        let mut attention = Attention::new();
        attention.track(0.0, FRIEND, THERE, INTERESTING, seconds(3.0));
        assert_eq!(attention.focus(0.0), Some((FRIEND, THERE)));
    }

    #[test]
    fn test_focus_holds_for_its_lifetime_then_lapses() {
        let mut attention = Attention::new();
        attention.track(0.0, FRIEND, THERE, INTERESTING, seconds(3.0));
        assert_eq!(key(&mut attention, 2.9), Some(FRIEND));
        assert_eq!(key(&mut attention, 3.0), None);
    }

    #[test]
    fn test_focus_an_equal_never_takes_the_head_before_it_lapses() {
        let mut attention = Attention::new();
        attention.track(0.0, FRIEND, THERE, INTERESTING, seconds(3.0));
        assert_eq!(key(&mut attention, 0.0), Some(FRIEND));
        attention.track(1.0, STRANGER, HERE, INTERESTING, seconds(10.0));
        assert_eq!(key(&mut attention, 2.0), Some(FRIEND));
        assert_eq!(key(&mut attention, 3.0), Some(STRANGER));
    }

    #[test]
    fn test_focus_a_lesser_request_waits_its_turn() {
        let mut attention = Attention::new();
        attention.track(0.0, FRIEND, THERE, INTERESTING, seconds(3.0));
        attention.track(0.0, STRANGER, HERE, BORING, seconds(10.0));
        assert_eq!(key(&mut attention, 1.0), Some(FRIEND));
        assert_eq!(key(&mut attention, 4.0), Some(STRANGER));
    }

    #[test]
    fn test_focus_something_more_pressing_takes_the_head_at_once() {
        let mut attention = Attention::new();
        attention.track(0.0, FRIEND, THERE, INTERESTING, seconds(3.0));
        assert_eq!(key(&mut attention, 0.0), Some(FRIEND));
        attention.track(1.0, THREAT, HERE, CRITICAL, seconds(1.0));
        assert_eq!(key(&mut attention, 1.0), Some(THREAT));
        assert_eq!(
            key(&mut attention, 2.0),
            Some(FRIEND),
            "back once the threat lapses, the friend still asked"
        );
    }

    #[test]
    fn test_track_tracking_an_entity_follows_its_point_and_keeps_its_focus() {
        let mut attention = Attention::new();
        attention.track(0.0, FRIEND, HERE, INTERESTING, seconds(1.0));
        attention.track(0.5, STRANGER, HERE, INTERESTING, seconds(10.0));
        attention.track(0.9, FRIEND, THERE, INTERESTING, seconds(1.0));
        assert_eq!(
            attention.focus(1.5),
            Some((FRIEND, THERE)),
            "renewed and moved"
        );
    }

    #[test]
    fn test_focus_of_equals_the_longest_waiting_first() {
        let mut attention = Attention::new();
        attention.track(0.0, STRANGER, HERE, INTERESTING, seconds(10.0));
        attention.track(1.0, FRIEND, THERE, INTERESTING, seconds(10.0));
        attention.track(2.0, STRANGER, HERE, INTERESTING, seconds(10.0));
        assert_eq!(
            key(&mut attention, 2.0),
            Some(STRANGER),
            "waiting since 0, renewed at 2"
        );
    }

    #[test]
    fn test_focus_of_equals_asked_at_once_the_lowest_key_first() {
        let mut attention = Attention::new();
        attention.track(0.0, STRANGER, HERE, INTERESTING, seconds(10.0));
        attention.track(0.0, FRIEND, THERE, INTERESTING, seconds(10.0));
        assert_eq!(key(&mut attention, 0.0), Some(FRIEND));
    }

    #[test]
    fn test_forget_drops_the_focus_at_once() {
        let mut attention = Attention::new();
        attention.track(0.0, FRIEND, THERE, INTERESTING, seconds(3.0));
        attention.track(0.0, STRANGER, HERE, BORING, seconds(3.0));
        assert_eq!(key(&mut attention, 0.0), Some(FRIEND));
        attention.forget(FRIEND);
        assert_eq!(key(&mut attention, 0.1), Some(STRANGER));
    }

    #[test]
    fn test_lifetime_new_refuses_no_time() {
        assert_eq!(Lifetime::new(0.0), None);
        assert_eq!(Lifetime::new(-1.0), None);
        assert_eq!(Lifetime::new(f64::NAN), None);
        assert!(Lifetime::new(0.1).is_some());
    }
}
