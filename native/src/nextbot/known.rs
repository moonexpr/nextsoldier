//! What a bot knows of the enemies it sees, as TF2's bots know it (`IVision`, `CKnownEntity`):
//! an enemy in sight is seen at once and recognized only after the bot's reaction time; once
//! recognized it stays so, remembered where it was last seen, until it has been out of sight
//! for the memory. The most dangerous recognized enemy in sight is the contact, kept while
//! remembered when none is in sight; a bot that pursues takes the most dangerous it remembers
//! when none is in sight.
//!
//! Each look also reads where an enemy in sight is going, as an eye does: an alpha-beta-gamma
//! filter (a steady-state Kalman filter of position, velocity and acceleration) over its
//! looks, its gains the bot's. An enemy first seen, back in sight or heard is read afresh,
//! standing still.
//!
//! This is `nextsoldier.senses.vision` (lua/nextsoldier/senses/vision.lua) in Rust: the same
//! rules over entity handles, with no Lua in it. The urgency of a look is here too.

use crate::component::Entity;

/// A point or a velocity, in Source's units.
pub type V3 = [f64; 3];

/// Seconds between looks at ease, and at the most urgent (CTFBot rescans every 0.9 to 1.1 s).
pub const SCAN_MAX: f64 = 1.0;
/// See [`SCAN_MAX`].
pub const SCAN_MIN: f64 = 0.2;

fn unit(x: f64) -> f64 {
    x.clamp(0.0, 1.0)
}

/// Its urgency, from 0 to 1, of its factors: any one raises it, and together they raise it
/// more, as independent chances do; full adherence leaves it to the others. Each factor is
/// held to 0..=1.
pub fn urgency(hurry: f64, violence: f64, adherence: f64) -> f64 {
    1.0 - (1.0 - unit(hurry)) * (1.0 - unit(violence)) * unit(adherence)
}

/// Seconds until its next look, of its factors ([`urgency`]).
pub fn scan_interval(hurry: f64, violence: f64, adherence: f64) -> f64 {
    SCAN_MAX - (SCAN_MAX - SCAN_MIN) * urgency(hurry, violence, adherence)
}

/// The gains of the filter that reads where an enemy goes: lower is slower to read a change
/// of course; gamma 0 is blind to acceleration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Track {
    /// Position's gain.
    pub alpha: f64,
    /// Velocity's gain.
    pub beta: f64,
    /// Acceleration's gain.
    pub gamma: f64,
}

/// How a bot knows: its reaction time, its memory, whether it pursues the remembered, and how
/// it reads motion.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    /// Seconds in sight before an enemy is recognized.
    pub reaction: f64,
    /// Seconds out of sight before a recognized enemy is forgotten.
    pub memory: f64,
    /// Whether it pursues an enemy out of sight (the most dangerous it remembers).
    pub unseen: bool,
    /// How it reads where an enemy goes.
    pub track: Track,
}

/// What changed in what it knows, in the order it happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// An enemy came into sight.
    Sight(Entity),
    /// An enemy left sight.
    LostSight(Entity),
    /// An enemy became its contact.
    Contact(Entity),
    /// Its contact is no more: the enemy it was.
    ContactLost(Entity),
}

#[derive(Clone, Copy, Debug)]
struct Entry {
    /// Where it was last seen, and when.
    pos: V3,
    seen_at: f64,
    /// When it came into sight, none out of it.
    since: Option<f64>,
    recognized: bool,
    /// Its motion as read, at `seen_at`.
    at: V3,
    velocity: V3,
    acceleration: V3,
}

impl Entry {
    /// Read afresh at `pos`: there, standing still.
    fn fresh(pos: V3, now: f64) -> Entry {
        Entry {
            pos,
            seen_at: now,
            since: None,
            recognized: false,
            at: pos,
            velocity: [0.0; 3],
            acceleration: [0.0; 3],
        }
    }

    fn read_afresh(&mut self, pos: V3) {
        self.at = pos;
        self.velocity = [0.0; 3];
        self.acceleration = [0.0; 3];
    }
}

/// The enemies a bot knows, in the order it learned of them (so a tie between two as
/// dangerous goes the same way every time).
#[derive(Clone, Debug)]
pub struct Known {
    tuning: Tuning,
    entries: Vec<(Entity, Entry)>,
    contact: Option<Entity>,
}

impl Known {
    /// Nothing known, tuned as `tuning`.
    pub fn new(tuning: Tuning) -> Known {
        Known {
            tuning,
            entries: Vec::new(),
            contact: None,
        }
    }

    fn entry(&self, who: Entity) -> Option<&Entry> {
        self.entries.iter().find(|(e, _)| *e == who).map(|(_, e)| e)
    }

    fn slot(&mut self, who: Entity, now: f64, pos: V3) -> &mut Entry {
        let at = match self.entries.iter().position(|(e, _)| *e == who) {
            Some(at) => at,
            None => {
                self.entries.push((who, Entry::fresh(pos, now)));
                self.entries.len() - 1
            }
        };
        &mut self.entries[at].1
    }

    /// Whether `who` is in sight as of the last look.
    pub fn visible(&self, who: Entity) -> bool {
        self.entry(who).is_some_and(|e| e.since.is_some())
    }

    /// Whether `who` is recognized as of `now`: it was, or it has been in sight for the
    /// reaction time.
    pub fn recognized(&self, who: Entity, now: f64) -> bool {
        self.entry(who).is_some_and(|e| {
            e.recognized
                || e.since
                    .is_some_and(|since| now - since >= self.tuning.reaction)
        })
    }

    /// Where `who` was last seen, and when; none once forgotten.
    pub fn last_known(&self, who: Entity) -> Option<(V3, f64)> {
        self.entry(who).map(|e| (e.pos, e.seen_at))
    }

    /// How many it knows.
    pub fn count(&self) -> usize {
        self.entries.len()
    }

    /// Everyone it knows, in the order it learned of them.
    pub fn each(&self) -> impl Iterator<Item = Entity> + '_ {
        self.entries.iter().map(|(who, _)| *who)
    }

    /// Where it believes `who` is at `at`, and its velocity then: its motion as last read,
    /// carried on from its last look. None when it does not know `who`.
    #[allow(clippy::needless_range_loop)] // four arrays read by the same axis
    pub fn estimate(&self, who: Entity, at: f64) -> Option<(V3, V3)> {
        let e = self.entry(who)?;
        let t = at - e.seen_at;
        let half = 0.5 * t * t;
        let mut position = [0.0; 3];
        let mut velocity = [0.0; 3];
        for k in 0..3 {
            position[k] = e.at[k] + e.velocity[k] * t + e.acceleration[k] * half;
            velocity[k] = e.velocity[k] + e.acceleration[k] * t;
        }
        Some((position, velocity))
    }

    /// Its contact: the enemy it settled on.
    pub fn contact(&self) -> Option<Entity> {
        self.contact
    }

    /// The most dangerous (`better(a, b)`: a is) of the recognized enemies, in sight or (not
    /// `in_sight`) any remembered.
    fn best(&self, better: &dyn Fn(Entity, Entity) -> bool, in_sight: bool) -> Option<Entity> {
        let mut best: Option<Entity> = None;
        for (who, e) in &self.entries {
            if e.recognized
                && (e.since.is_some() || !in_sight)
                && best.is_none_or(|b| better(*who, b))
            {
                best = Some(*who);
            }
        }
        best
    }

    /// The contact after this look: the most dangerous in sight; with none in sight, the most
    /// dangerous remembered when pursuing, else the contact as it was while it is remembered.
    fn pick_contact(&self, better: &dyn Fn(Entity, Entity) -> bool) -> Option<Entity> {
        if let Some(best) = self.best(better, true) {
            return Some(best);
        }
        if self.tuning.unseen {
            return self.best(better, false);
        }
        self.contact.filter(|c| self.entry(*c).is_some())
    }

    fn set_contact(&mut self, contact: Option<Entity>, events: &mut Vec<Event>) {
        if contact == self.contact {
            return;
        }
        let old = self.contact;
        self.contact = contact;
        match (contact, old) {
            (Some(now), _) => events.push(Event::Contact(now)),
            (None, Some(old)) => events.push(Event::ContactLost(old)),
            (None, None) => {}
        }
    }

    /// One look at `now`, `dt` after the last: the motion as read carried on to now, then
    /// corrected by the gains' shares of the surprise.
    #[allow(clippy::needless_range_loop)] // four arrays read by the same axis
    fn read_motion(track: Track, e: &mut Entry, pos: V3, dt: f64) {
        let half = 0.5 * dt * dt;
        let gains = [track.alpha, track.beta, track.gamma];
        for k in 0..3 {
            let predicted = e.at[k] + e.velocity[k] * dt + e.acceleration[k] * half;
            let surprise = pos[k] - predicted;
            e.at[k] = predicted + gains[0] * surprise;
            e.velocity[k] += e.acceleration[k] * dt + gains[1] * surprise / dt;
            e.acceleration[k] += gains[2] * surprise / half;
        }
    }

    /// A look at `now`: `seen` is every enemy in sight and where. The events, in the order
    /// they happened.
    pub fn update(
        &mut self,
        now: f64,
        seen: &[(Entity, V3)],
        better: &dyn Fn(Entity, Entity) -> bool,
    ) -> Vec<Event> {
        let mut events = Vec::new();
        let tuning = self.tuning;
        for &(who, pos) in seen {
            let e = self.slot(who, now, pos);
            match e.since {
                None => {
                    e.since = Some(now);
                    events.push(Event::Sight(who));
                    e.read_afresh(pos);
                }
                // two looks at once tell nothing of its motion
                Some(_) if now > e.seen_at => {
                    let dt = now - e.seen_at;
                    Known::read_motion(tuning.track, e, pos, dt);
                }
                Some(_) => {}
            }
            e.pos = pos;
            e.seen_at = now;
            if !e.recognized && e.since.is_some_and(|since| now - since >= tuning.reaction) {
                e.recognized = true;
            }
        }
        let mut gone = Vec::new();
        for (who, e) in &mut self.entries {
            if seen.iter().any(|(s, _)| s == who) {
                continue;
            }
            if e.since.take().is_some() {
                events.push(Event::LostSight(*who));
            }
            // a glimpse not recognized is not remembered: seen again, it waits the reaction
            // time again
            if !e.recognized || now - e.seen_at >= tuning.memory {
                gone.push(*who);
            }
        }
        self.entries.retain(|(who, _)| !gone.contains(who));
        let contact = self.pick_contact(better);
        self.set_contact(contact, &mut events);
        events
    }

    /// An enemy heard at `now`, at `pos` (TF2's OnSound adding a known entity): known to be
    /// an enemy, remembered from now where it was heard, not in sight; the events, as
    /// `update`'s.
    pub fn hear(
        &mut self,
        now: f64,
        who: Entity,
        pos: V3,
        better: &dyn Fn(Entity, Entity) -> bool,
    ) -> Vec<Event> {
        let mut events = Vec::new();
        let e = self.slot(who, now, pos);
        e.pos = pos;
        e.seen_at = now;
        e.recognized = true;
        e.read_afresh(pos);
        let contact = self.pick_contact(better);
        self.set_contact(contact, &mut events);
        events
    }

    /// Forgets every known enemy `alive` says is no more (removed, dead), the contact
    /// picked again at once; the events, as `update`'s.
    pub fn prune(
        &mut self,
        alive: &dyn Fn(Entity) -> bool,
        better: &dyn Fn(Entity, Entity) -> bool,
    ) -> Vec<Event> {
        let mut events = Vec::new();
        let before = self.entries.len();
        let contact = self.contact;
        self.entries.retain(|(who, _)| alive(*who));
        let lost = contact.is_some_and(|c| self.entry(c).is_none());
        if lost || (before != self.entries.len() && contact.is_none()) {
            let picked = self.pick_contact(better);
            self.set_contact(picked, &mut events);
        }
        events
    }

    /// Forgets an enemy at once (it died or left); the events, as `update`'s. Given `better`,
    /// the contact it was is picked again at once, else at the next look (none until then).
    pub fn forget(
        &mut self,
        who: Entity,
        better: Option<&dyn Fn(Entity, Entity) -> bool>,
    ) -> Vec<Event> {
        let mut events = Vec::new();
        let before = self.entries.len();
        self.entries.retain(|(e, _)| *e != who);
        if before != self.entries.len() && self.contact == Some(who) {
            let picked = better.and_then(|b| self.pick_contact(b));
            self.set_contact(picked, &mut events);
        }
        events
    }

    /// Forgets everyone it knows, its contact lost with them.
    pub fn forget_all(&mut self) -> Vec<Event> {
        let mut events = Vec::new();
        self.entries.clear();
        self.set_contact(None, &mut events);
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TUNING: Tuning = Tuning {
        reaction: 0.5,
        memory: 10.0,
        unseen: false,
        track: Track {
            alpha: 0.5,
            beta: 0.4,
            gamma: 0.0,
        },
    };

    /// One that pursues what it remembers, so a noise it heard can be its contact.
    const PURSUING: Tuning = Tuning {
        unseen: true,
        ..TUNING
    };

    fn who(n: usize) -> Entity {
        Entity::from_raw(n).expect("a nonzero handle")
    }

    /// The nearer handle is the more dangerous: a total order for the tests.
    fn lower(a: Entity, b: Entity) -> bool {
        a.raw() < b.raw()
    }

    fn at(x: f64) -> V3 {
        [x, 0.0, 0.0]
    }

    #[test]
    fn test_scan_interval_runs_from_slowest_at_ease_to_fastest_when_urgent() {
        assert_eq!(scan_interval(0.0, 0.0, 1.0), SCAN_MAX);
        assert!((scan_interval(1.0, 0.0, 1.0) - SCAN_MIN).abs() < 1e-12);
        assert!((scan_interval(0.0, 1.0, 1.0) - SCAN_MIN).abs() < 1e-12);
    }

    #[test]
    fn test_urgency_factors_together_raise_it_more_than_either() {
        let both = urgency(0.5, 0.5, 1.0);
        assert!(both > urgency(0.5, 0.0, 1.0));
        assert!((both - 0.75).abs() < 1e-12);
    }

    #[test]
    fn test_urgency_holds_each_factor_to_the_unit_range() {
        assert_eq!(urgency(5.0, -3.0, 1.0), 1.0);
        assert_eq!(urgency(0.0, 0.0, 7.0), 0.0);
        assert_eq!(urgency(0.0, 0.0, 0.0), 1.0, "no adherence: urgent");
    }

    #[test]
    fn test_update_sight_is_told_once_and_is_not_yet_recognized() {
        let mut known = Known::new(TUNING);
        let events = known.update(1.0, &[(who(1), at(100.0))], &lower);
        assert_eq!(events, [Event::Sight(who(1))]);
        assert!(known.visible(who(1)));
        assert!(!known.recognized(who(1), 1.2));
        assert!(known.recognized(who(1), 1.5), "after the reaction time");
        assert!(known.update(1.1, &[(who(1), at(100.0))], &lower).is_empty());
    }

    #[test]
    fn test_update_recognized_enemy_in_sight_becomes_the_contact() {
        let mut known = Known::new(TUNING);
        known.update(1.0, &[(who(1), at(0.0))], &lower);
        let events = known.update(1.5, &[(who(1), at(0.0))], &lower);
        assert_eq!(events, [Event::Contact(who(1))]);
        assert_eq!(known.contact(), Some(who(1)));
    }

    #[test]
    fn test_update_the_most_dangerous_in_sight_is_the_contact() {
        let mut known = Known::new(TUNING);
        let both = [(who(5), at(0.0)), (who(2), at(0.0))];
        known.update(1.0, &both, &lower);
        known.update(1.6, &both, &lower);
        assert_eq!(known.contact(), Some(who(2)));
    }

    #[test]
    fn test_update_a_glimpse_not_recognized_is_not_remembered() {
        let mut known = Known::new(TUNING);
        known.update(1.0, &[(who(1), at(0.0))], &lower);
        let events = known.update(1.2, &[], &lower);
        assert_eq!(events, [Event::LostSight(who(1))]);
        assert_eq!(known.last_known(who(1)), None);
        known.update(1.3, &[(who(1), at(0.0))], &lower);
        assert!(
            !known.recognized(who(1), 1.7),
            "it waits the reaction time again"
        );
    }

    #[test]
    fn test_update_a_recognized_enemy_out_of_sight_is_remembered_until_the_memory_runs_out() {
        let mut known = Known::new(TUNING);
        known.update(1.0, &[(who(1), at(40.0))], &lower);
        known.update(1.6, &[(who(1), at(40.0))], &lower);
        let events = known.update(5.0, &[], &lower);
        assert_eq!(events, [Event::LostSight(who(1))]);
        assert_eq!(known.last_known(who(1)), Some((at(40.0), 1.6)));
        assert_eq!(known.contact(), Some(who(1)), "kept while remembered");
        let events = known.update(11.6, &[], &lower);
        assert_eq!(events, [Event::ContactLost(who(1))]);
        assert_eq!(known.count(), 0);
    }

    #[test]
    fn test_update_pursuing_takes_the_most_dangerous_remembered_when_none_is_in_sight() {
        let mut known = Known::new(PURSUING);
        let both = [(who(4), at(0.0)), (who(3), at(0.0))];
        known.update(1.0, &both, &lower);
        known.update(1.6, &both, &lower);
        assert_eq!(known.contact(), Some(who(3)));
        known.update(2.0, &[(who(4), at(0.0))], &lower);
        assert_eq!(
            known.contact(),
            Some(who(4)),
            "the one in sight, while one is"
        );
        known.update(3.0, &[], &lower);
        assert_eq!(
            known.contact(),
            Some(who(3)),
            "none in sight: the most dangerous remembered"
        );
    }

    #[test]
    fn test_estimate_carries_the_motion_as_read_on_from_the_last_look() {
        let mut known = Known::new(Tuning {
            track: Track {
                alpha: 1.0,
                beta: 1.0,
                gamma: 0.0,
            },
            ..TUNING
        });
        known.update(0.0, &[(who(1), at(0.0))], &lower);
        known.update(1.0, &[(who(1), at(100.0))], &lower);
        let (position, velocity) = known.estimate(who(1), 2.0).expect("known");
        assert!((velocity[0] - 100.0).abs() < 1e-9);
        assert!((position[0] - 200.0).abs() < 1e-9);
    }

    /// How far off eyes reading with `track` are about an enemy that runs at 250 u/s and turns
    /// back at 3 s, summed over the two seconds after it turned (units by seconds), looking
    /// every 0.2 s; and how far off its speed once it has run on steadily until 12 s.
    fn read_a_turn(track: Track) -> (f64, f64) {
        const LOOK: f64 = 0.2;
        let path = |t: f64| {
            if t < 3.0 {
                250.0 * t
            } else {
                250.0 * (6.0 - t)
            }
        };
        let mut known = Known::new(Tuning {
            reaction: 0.0,
            memory: 30.0,
            track,
            ..TUNING
        });
        let (mut turned, mut look) = (0.0, 0);
        loop {
            let t = look as f64 * LOOK;
            if t >= 12.0 {
                let (_, velocity) = known.estimate(who(1), t).expect("known");
                return (turned, (velocity[0] + 250.0).abs());
            }
            known.update(t, &[(who(1), at(path(t)))], &lower);
            if t > 3.0 && t < 5.0 {
                let (position, _) = known.estimate(who(1), t).expect("known");
                turned += (position[0] - path(t)).abs() * LOOK;
            }
            look += 1;
        }
    }

    #[test]
    fn test_estimate_higher_gains_read_a_turn_sooner_and_every_gain_settles_on_a_steady_speed() {
        let slow = Track {
            alpha: 0.4,
            beta: 0.1,
            gamma: 0.0,
        };
        let quick = Track {
            alpha: 0.8,
            beta: 0.5,
            gamma: 0.1,
        };
        let (slow_off, slow_speed) = read_a_turn(slow);
        let (quick_off, quick_speed) = read_a_turn(quick);
        assert!(
            slow_off > quick_off,
            "{slow_off} after a turn, against {quick_off}"
        );
        assert!(
            slow_speed < 1.0,
            "slow gains off a steady speed by {slow_speed}"
        );
        assert!(
            quick_speed < 1.0,
            "quick gains off a steady speed by {quick_speed}"
        );
    }

    #[test]
    fn test_estimate_unknown_is_none() {
        assert_eq!(Known::new(TUNING).estimate(who(1), 1.0), None);
    }

    #[test]
    fn test_update_two_looks_at_once_tell_nothing_of_its_motion() {
        let mut known = Known::new(TUNING);
        known.update(1.0, &[(who(1), at(0.0))], &lower);
        known.update(1.0, &[(who(1), at(500.0))], &lower);
        let (_, velocity) = known.estimate(who(1), 1.0).expect("known");
        assert_eq!(velocity, [0.0; 3]);
    }

    #[test]
    fn test_hear_a_bot_that_does_not_pursue_remembers_the_noise_but_makes_it_no_contact() {
        let mut known = Known::new(TUNING);
        assert!(known.hear(2.0, who(7), at(30.0), &lower).is_empty());
        assert!(known.recognized(who(7), 2.0));
    }

    #[test]
    fn test_hear_remembers_an_enemy_heard_as_recognized_and_not_in_sight() {
        let mut known = Known::new(PURSUING);
        let events = known.hear(2.0, who(7), at(30.0), &lower);
        assert_eq!(events, [Event::Contact(who(7))]);
        assert!(!known.visible(who(7)));
        assert!(known.recognized(who(7), 2.0));
        assert_eq!(known.last_known(who(7)), Some((at(30.0), 2.0)));
    }

    #[test]
    fn test_prune_forgets_the_dead_and_picks_the_contact_again() {
        let mut known = Known::new(TUNING);
        let both = [(who(1), at(0.0)), (who(2), at(0.0))];
        known.update(1.0, &both, &lower);
        known.update(1.6, &both, &lower);
        assert_eq!(known.contact(), Some(who(1)));
        let events = known.prune(&|e| e != who(1), &lower);
        assert_eq!(events, [Event::Contact(who(2))]);
        assert_eq!(known.count(), 1);
    }

    #[test]
    fn test_prune_losing_the_only_contact_says_so() {
        let mut known = Known::new(TUNING);
        known.update(1.0, &[(who(1), at(0.0))], &lower);
        known.update(1.6, &[(who(1), at(0.0))], &lower);
        assert_eq!(
            known.prune(&|_| false, &lower),
            [Event::ContactLost(who(1))]
        );
    }

    #[test]
    fn test_prune_everyone_alive_changes_nothing() {
        let mut known = Known::new(TUNING);
        known.update(1.0, &[(who(1), at(0.0))], &lower);
        assert!(known.prune(&|_| true, &lower).is_empty());
        assert_eq!(known.count(), 1);
    }

    #[test]
    fn test_forget_the_contact_is_none_until_the_next_look_unless_told_to_pick() {
        let mut known = Known::new(TUNING);
        let both = [(who(1), at(0.0)), (who(2), at(0.0))];
        known.update(1.0, &both, &lower);
        known.update(1.6, &both, &lower);
        assert_eq!(known.forget(who(1), None), [Event::ContactLost(who(1))]);
        assert_eq!(known.contact(), None);
        known.update(1.7, &[(who(2), at(0.0))], &lower);
        known.forget(who(2), Some(&lower));
        assert_eq!(known.contact(), None, "no one left to pick");
    }

    #[test]
    fn test_forget_someone_not_known_changes_nothing() {
        let mut known = Known::new(TUNING);
        assert!(known.forget(who(9), None).is_empty());
    }

    #[test]
    fn test_forget_all_loses_the_contact_too() {
        let mut known = Known::new(PURSUING);
        known.hear(1.0, who(3), at(0.0), &lower);
        assert_eq!(known.forget_all(), [Event::ContactLost(who(3))]);
        assert_eq!(known.count(), 0);
    }
}
