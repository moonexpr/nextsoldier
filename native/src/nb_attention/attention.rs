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
//! `track`, `forget` and `focus` are its primitives. Valve's IAttention verbs stand on them:
//! `attend_to` is a request with no lifetime, pressing by its [`Significance`], and
//! `disregard` lets it go.
//!
//! It ranks; it does not turn the head. The head's one arbiter is `nb_body::look`, which
//! takes what `look_request` hands it: the focus's point with one of look's own priorities.
//!
//! nextbot2.body.attention's Lua twin (lua/nextbot2/body/attention.lua)
//! keeps this contract where the binary is not installed.

use crate::nb_body::look::Priority;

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

/// How much a thing draws the head, as IAttention's `SignificanceLevel` numbers them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Significance {
    Boring,
    Interesting,
    Compelling,
    Irresistible,
}

impl Significance {
    /// Every significance, least first: a level is its place here.
    pub const ALL: [Significance; 4] = [
        Significance::Boring,
        Significance::Interesting,
        Significance::Compelling,
        Significance::Irresistible,
    ];

    /// The significance numbered `level`, or None for a number that is none.
    pub fn new(level: f64) -> Option<Significance> {
        Significance::ALL
            .into_iter()
            .find(|significance| f64::from(significance.level()) == level)
    }

    /// The significance a request's priority comes to: below the least it is the least,
    /// above the most the most.
    pub fn of_priority(priority: i32) -> Significance {
        let last = Significance::ALL.len() - 1;
        Significance::ALL[usize::try_from(priority).map_or(0, |place| place.min(last))]
    }

    /// Its number, which is how pressing a request of it is.
    pub fn level(self) -> i32 {
        self as i32
    }

    /// Its name, as Valve's enum has it.
    pub fn name(self) -> &'static str {
        match self {
            Significance::Boring => "BORING",
            Significance::Interesting => "INTERESTING",
            Significance::Compelling => "COMPELLING",
            Significance::Irresistible => "IRRESISTIBLE",
        }
    }

    /// The priority `nb_body::look` takes for it. `Mandatory` is look's own: nothing
    /// attended to asks it.
    pub fn look_priority(self) -> Priority {
        match self {
            Significance::Boring => Priority::Boring,
            Significance::Interesting => Priority::Interesting,
            Significance::Compelling => Priority::Important,
            Significance::Irresistible => Priority::Critical,
        }
    }
}

/// What attention hands the head's arbiter: where its focus is, how pressing look is to
/// take it, and why it was attended to (none for a tracked request).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LookRequest<'a> {
    pub point: Point,
    pub priority: Priority,
    /// Its bytes as they were given: a Lua string, which need not be text.
    pub reason: Option<&'a [u8]>,
}

#[derive(Clone, Debug)]
struct Request {
    key: u32,
    point: Point,
    priority: i32,
    until: f64,
    since: f64,
    reason: Option<Box<[u8]>>,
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
    /// and lifetime, and keeps how long it has been waiting; one whose lifetime was over
    /// starts anew.
    pub fn track(&mut self, now: f64, key: u32, point: Point, priority: i32, lifetime: Lifetime) {
        self.ask(now, key, point, priority, now + lifetime.0, None);
    }

    /// Makes the head aware of what `key` is, at `point`, until it is disregarded: a request
    /// with no lifetime, as pressing as its `significance`. A key attended to again moves
    /// its point and keeps how long the head has been aware of it.
    pub fn attend_to(
        &mut self,
        now: f64,
        key: u32,
        point: Point,
        significance: Significance,
        reason: Option<&[u8]>,
    ) {
        self.ask(
            now,
            key,
            point,
            significance.level(),
            f64::INFINITY,
            reason.map(Box::from),
        );
    }

    /// The point `key` asks the head to look at, while its request lives at `now`.
    pub fn asked(&self, now: f64, key: u32) -> Option<Point> {
        self.requests
            .iter()
            .find(|request| request.key == key && now < request.until)
            .map(|request| request.point)
    }

    /// Lets go of what `key` is, at once.
    pub fn disregard(&mut self, key: u32) {
        self.forget(key);
    }

    /// Whether the head is aware of what `key` is at `now`: attended to and not
    /// disregarded, or tracked with its lifetime not over.
    pub fn is_aware_of(&self, now: f64, key: u32) -> bool {
        self.aware_for(now, key).is_some()
    }

    /// How long the head has been aware of what `key` is, since it was first attended to
    /// or tracked with no lapse since; None when unaware.
    pub fn aware_for(&self, now: f64, key: u32) -> Option<f64> {
        self.requests
            .iter()
            .find(|request| request.key == key && now < request.until)
            .map(|request| now - request.since)
    }

    /// The focus at `now` as the head's arbiter takes it: attention ranks as
    /// [`Attention::focus`] does and hands over a point with one of look's own priorities.
    pub fn look_request(&mut self, now: f64) -> Option<LookRequest<'_>> {
        let chosen = self.choose(now)?;
        let request = &self.requests[chosen];
        Some(LookRequest {
            point: request.point,
            priority: Significance::of_priority(request.priority).look_priority(),
            reason: request.reason.as_deref(),
        })
    }

    /// A request made or renewed: a key asked again takes all but how long it has waited.
    /// One whose lifetime was over is gone, looked at since or not: asked again it starts
    /// anew, its wait from `now` and the head no longer its own.
    fn ask(
        &mut self,
        now: f64,
        key: u32,
        point: Point,
        priority: i32,
        until: f64,
        reason: Option<Box<[u8]>>,
    ) {
        if self
            .requests
            .iter()
            .any(|request| request.key == key && now >= request.until)
        {
            self.forget(key);
        }
        match self.requests.iter_mut().find(|request| request.key == key) {
            Some(request) => {
                request.point = point;
                request.priority = priority;
                request.until = until;
                request.reason = reason;
            }
            None => self.requests.push(Request {
                key,
                point,
                priority,
                until,
                since: now,
                reason,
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
        let chosen = self.choose(now)?;
        let request = &self.requests[chosen];
        Some((request.key, request.point, request.priority))
    }

    /// The place among its requests of the one the head looks at `now`, which becomes
    /// its focus; the requests whose lifetimes are over go first.
    fn choose(&mut self, now: f64) -> Option<usize> {
        self.requests.retain(|request| now < request.until);
        let requests = &self.requests;
        let rank = |place: usize| {
            let request = &requests[place];
            (
                request.priority,
                -request.since,
                std::cmp::Reverse(request.key),
            )
        };
        let held = self
            .focus
            .and_then(|key| requests.iter().position(|request| request.key == key));
        let pressing = (0..requests.len()).reduce(|best, place| {
            if rank(place) > rank(best) {
                place
            } else {
                best
            }
        });
        let chosen = match (held, pressing) {
            (Some(held), Some(pressing))
                if requests[pressing].priority <= requests[held].priority =>
            {
                Some(held)
            }
            (_, pressing) => pressing,
        };
        self.focus = chosen.map(|place| requests[place].key);
        chosen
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
    fn test_attend_to_is_aware_from_then_until_disregarded() {
        let mut attention = Attention::new();
        assert!(!attention.is_aware_of(0.0, FRIEND));
        attention.attend_to(
            2.0,
            FRIEND,
            THERE,
            Significance::Interesting,
            Some(b"seen".as_slice()),
        );
        assert!(attention.is_aware_of(2.0, FRIEND));
        assert!(!attention.is_aware_of(2.0, STRANGER));
        assert_eq!(attention.aware_for(5.5, FRIEND), Some(3.5));
        assert!(attention.is_aware_of(1e9, FRIEND), "no lifetime");
        attention.disregard(FRIEND);
        assert_eq!(attention.aware_for(6.0, FRIEND), None);
    }

    #[test]
    fn test_attend_to_again_moves_its_point_and_keeps_its_awareness() {
        let mut attention = Attention::new();
        attention.attend_to(1.0, FRIEND, HERE, Significance::Interesting, None);
        attention.attend_to(4.0, FRIEND, THERE, Significance::Interesting, None);
        assert_eq!(attention.aware_for(5.0, FRIEND), Some(4.0));
        assert_eq!(attention.focus(5.0), Some((FRIEND, THERE)));
    }

    #[test]
    fn test_attend_to_the_most_significant_takes_the_head_until_disregarded() {
        let mut attention = Attention::new();
        attention.attend_to(0.0, FRIEND, THERE, Significance::Boring, None);
        assert_eq!(key(&mut attention, 0.0), Some(FRIEND));
        attention.attend_to(1.0, STRANGER, HERE, Significance::Boring, None);
        assert_eq!(key(&mut attention, 1.0), Some(FRIEND), "an equal waits");
        attention.attend_to(2.0, THREAT, HERE, Significance::Irresistible, None);
        assert_eq!(key(&mut attention, 2.0), Some(THREAT));
        attention.disregard(THREAT);
        assert_eq!(key(&mut attention, 3.0), Some(FRIEND));
    }

    #[test]
    fn test_aware_for_a_tracked_key_is_known_until_it_lapses() {
        let mut attention = Attention::new();
        attention.track(1.0, FRIEND, HERE, BORING, seconds(3.0));
        assert_eq!(attention.aware_for(3.0, FRIEND), Some(2.0));
        assert_eq!(
            attention.aware_for(4.0, FRIEND),
            None,
            "its lifetime over, looked at since or not"
        );
        attention.attend_to(
            6.0,
            THREAT,
            HERE,
            Significance::Compelling,
            Some(b"heard".as_slice()),
        );
        attention.track(7.0, THREAT, HERE, BORING, seconds(1.0));
        assert!(
            !attention.is_aware_of(8.0, THREAT),
            "tracked again, it takes track's lifetime"
        );
    }

    #[test]
    fn test_aware_for_awareness_that_lapsed_starts_again() {
        for focused_between in [false, true] {
            let mut attention = Attention::new();
            attention.track(0.0, FRIEND, HERE, BORING, seconds(1.0));
            if focused_between {
                attention.focus(3.0);
            }
            attention.attend_to(5.0, FRIEND, HERE, Significance::Boring, None);
            assert_eq!(attention.aware_for(6.0, FRIEND), Some(1.0));
        }
    }

    #[test]
    fn test_focus_a_lapsed_focus_asked_again_waits_its_turn() {
        for focused_between in [false, true] {
            let mut attention = Attention::new();
            attention.track(0.0, FRIEND, HERE, BORING, seconds(1.0));
            assert_eq!(key(&mut attention, 0.0), Some(FRIEND));
            attention.track(0.0, STRANGER, HERE, BORING, seconds(10.0));
            if focused_between {
                attention.focus(3.0);
            }
            attention.track(5.0, FRIEND, HERE, BORING, seconds(1.0));
            assert_eq!(key(&mut attention, 5.0), Some(STRANGER));
        }
    }

    #[test]
    fn test_look_request_a_reason_is_kept_byte_for_byte() {
        let reason: &[u8] = b"a\xffb\0c";
        let mut attention = Attention::new();
        attention.attend_to(0.0, FRIEND, HERE, Significance::Boring, Some(reason));
        let request = attention.look_request(0.0).expect("attended to");
        assert_eq!(request.reason, Some(reason));
    }

    #[test]
    fn test_look_request_hands_look_its_own_priority_for_each_significance() {
        let handed = [
            (Significance::Boring, Priority::Boring),
            (Significance::Interesting, Priority::Interesting),
            (Significance::Compelling, Priority::Important),
            (Significance::Irresistible, Priority::Critical),
        ];
        let mut attention = Attention::new();
        assert_eq!(attention.look_request(0.0), None);
        for (significance, priority) in handed {
            attention.attend_to(0.0, FRIEND, THERE, significance, Some(b"why".as_slice()));
            assert_eq!(
                attention.look_request(0.0),
                Some(LookRequest {
                    point: THERE,
                    priority,
                    reason: Some(b"why".as_slice()),
                })
            );
        }
    }

    #[test]
    fn test_look_request_ranks_as_focus_does() {
        let mut attention = Attention::new();
        attention.attend_to(
            0.0,
            FRIEND,
            HERE,
            Significance::Interesting,
            Some(b"friend".as_slice()),
        );
        attention.attend_to(
            0.0,
            THREAT,
            THERE,
            Significance::Irresistible,
            Some(b"threat".as_slice()),
        );
        let request = attention.look_request(0.0).expect("two things attended to");
        assert_eq!(request.reason, Some(b"threat".as_slice()));
        assert_eq!(key(&mut attention, 0.0), Some(THREAT), "one ranking");
        attention.disregard(THREAT);
        let request = attention
            .look_request(1.0)
            .expect("the friend still attended to");
        assert_eq!(
            (request.point, request.priority),
            (HERE, Priority::Interesting)
        );
    }

    #[test]
    fn test_look_request_a_tracked_priority_is_held_to_looks_range() {
        let mut attention = Attention::new();
        attention.track(0.0, FRIEND, THERE, 7, seconds(1.0));
        let request = attention.look_request(0.0).expect("a tracked request");
        assert_eq!(
            (request.priority, request.reason),
            (Priority::Critical, None)
        );
        attention.track(0.0, FRIEND, THERE, -4, seconds(1.0));
        let request = attention.look_request(0.0).expect("a tracked request");
        assert_eq!(request.priority, Priority::Boring);
    }

    #[test]
    fn test_look_request_never_asks_looks_own_mandatory() {
        for significance in Significance::ALL {
            assert!(significance.look_priority() < Priority::Mandatory);
        }
        assert!(
            Significance::ALL
                .windows(2)
                .all(|pair| pair[0].look_priority() < pair[1].look_priority()),
            "the more significant, the higher look's priority"
        );
    }

    #[test]
    fn test_significance_new_takes_only_its_levels() {
        assert_eq!(Significance::new(0.0), Some(Significance::Boring));
        assert_eq!(Significance::new(3.0), Some(Significance::Irresistible));
        assert_eq!(Significance::new(4.0), None);
        assert_eq!(Significance::new(0.5), None);
        assert_eq!(Significance::new(-1.0), None);
        assert_eq!(Significance::new(f64::NAN), None);
    }

    #[test]
    fn test_lifetime_new_refuses_no_time() {
        assert_eq!(Lifetime::new(0.0), None);
        assert_eq!(Lifetime::new(-1.0), None);
        assert_eq!(Lifetime::new(f64::NAN), None);
        assert!(Lifetime::new(0.1).is_some());
    }
}
