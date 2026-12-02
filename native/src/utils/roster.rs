//! Who stands on which team this tick: the live players of the engine's entity list, read once a
//! tick for every soldier (PERFORMANCE §3.1 #2) in place of one walk of its 128 slots, with up to
//! three virtual calls each, per soldier per upkeep and per update.
//!
//! The engine runs every bot's Upkeep once a tick, before any Update, so a tick is told without
//! the game's clock: the first soldier whose upkeep comes round again begins the next one. The
//! members are read the first time a tick asks for them, and every soldier that tick shares them.

/// A point: x, y, z.
pub type Point = [f32; 3];

/// A live player as the roster read it: its address, its team, and where its eyes are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Member {
    /// The player's address, which tells a soldier from its teammates.
    pub entity: usize,
    /// Its team (`m_iTeamNum`).
    pub team: i32,
    /// Its eye position.
    pub eye: Point,
}

/// The players of the current tick, and when they were read.
#[derive(Debug, Default)]
pub struct Roster {
    /// The soldiers whose upkeep has run this tick.
    seen: Vec<usize>,
    /// The current tick, counted from the first upkeep.
    tick: u64,
    /// The tick the members were read for, if any.
    read: Option<u64>,
    members: Vec<Member>,
}

impl Roster {
    /// A soldier's upkeep: the first time one is seen again, the next tick has begun. Returns
    /// the current tick.
    pub fn upkeep(&mut self, soldier: usize) -> u64 {
        if self.seen.contains(&soldier) {
            self.seen.clear();
            self.tick += 1;
        }
        self.seen.push(soldier);
        self.tick
    }

    /// The current tick, counted from the first upkeep.
    pub fn tick(&self) -> u64 {
        self.tick
    }

    /// Whether the members must be read for this tick.
    pub fn stale(&self) -> bool {
        self.read != Some(self.tick)
    }

    /// The members read for this tick.
    pub fn fill(&mut self, members: impl IntoIterator<Item = Member>) {
        self.members.clear();
        self.members.extend(members);
        self.read = Some(self.tick);
    }

    /// The eyes of the members on `team` but `me`.
    pub fn teammates(&self, me: usize, team: i32) -> Vec<Point> {
        self.members
            .iter()
            .filter(|m| m.team == team && m.entity != me)
            .map(|m| m.eye)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn member(entity: usize, team: i32) -> Member {
        Member {
            entity,
            team,
            eye: [entity as f32, 0.0, 64.0],
        }
    }

    #[test]
    fn test_upkeep_begins_a_tick_when_a_soldier_comes_round_again() {
        let mut roster = Roster::default();
        assert_eq!(roster.upkeep(1), 0);
        assert_eq!(roster.upkeep(2), 0, "the same tick: another soldier");
        assert_eq!(roster.upkeep(1), 1, "the first one again: the next tick");
        assert_eq!(roster.upkeep(2), 1);
        assert_eq!(
            roster.upkeep(2),
            2,
            "a lone soldier's upkeep still counts ticks"
        );
    }

    #[test]
    fn test_stale_reads_once_a_tick() {
        let mut roster = Roster::default();
        roster.upkeep(1);
        assert!(roster.stale(), "nothing read yet");
        roster.fill([member(1, 2)]);
        assert!(!roster.stale(), "read for this tick");
        roster.upkeep(2);
        assert!(!roster.stale(), "still this tick");
        roster.upkeep(1);
        assert!(roster.stale(), "the next tick reads again");
    }

    #[test]
    fn test_teammates_are_the_team_but_itself() {
        let mut roster = Roster::default();
        roster.upkeep(1);
        roster.fill([member(1, 2), member(2, 2), member(3, 3), member(4, 2)]);
        assert_eq!(
            roster.teammates(1, 2),
            vec![member(2, 2).eye, member(4, 2).eye]
        );
        assert_eq!(
            roster.teammates(3, 3),
            Vec::<Point>::new(),
            "alone on its team"
        );
        assert_eq!(
            roster.teammates(9, 5),
            Vec::<Point>::new(),
            "a team with no one"
        );
    }

    #[test]
    fn test_fill_replaces_the_last_ticks_members() {
        let mut roster = Roster::default();
        roster.upkeep(1);
        roster.fill([member(1, 2), member(2, 2)]);
        roster.upkeep(1);
        roster.fill([member(1, 2)]);
        assert!(
            roster.teammates(1, 2).is_empty(),
            "the one who died is gone"
        );
    }
}
