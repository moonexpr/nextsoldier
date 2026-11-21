//! What a CLuaNextBot's components ask of what is outside them. Their rules are plain Rust;
//! everything that reaches the engine (a line traced, a PVS tested, the bodies to look at,
//! a body's animation) is asked through these, so the binding makes one over the engine and a
//! test makes one over a table.

use crate::component::{Entity, Vector};
use std::rc::Rc;

/// How a bot regards another: only the hostile are looked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Disposition {
    /// D_HT: it hates them.
    Hate,
    /// D_FR: it fears them.
    Fear,
    /// D_NU: it does not care.
    Neutral,
    /// D_LI: it likes them.
    Like,
}

impl Disposition {
    /// Whether it is on the lookout for them (D_HT, D_FR).
    pub fn hostile(self) -> bool {
        matches!(self, Disposition::Hate | Disposition::Fear)
    }

    /// The disposition Source's `Disposition_t` number names; none for one that is not.
    /// (D_ER 0 is an error, D_HT 1, D_FR 2, D_LI 3, D_NU 4.)
    pub fn from_engine(number: i32) -> Option<Disposition> {
        match number {
            1 => Some(Disposition::Hate),
            2 => Some(Disposition::Fear),
            3 => Some(Disposition::Like),
            4 => Some(Disposition::Neutral),
            _ => None,
        }
    }
}

/// What a bot sees of another body, as of one game time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    /// Whose it is.
    pub who: Entity,
    /// The middle of it.
    pub center: Vector,
    /// Where it looks from.
    pub eyes: Vector,
    /// The unit vector it faces.
    pub facing: Vector,
    /// The team it fights for, as `CBaseEntity::GetTeamNumber` (its mode's answer).
    pub team: i32,
}

/// How many numbers a body is in the flat array Lua hands over: its entity's index, its centre,
/// its eyes, the way it faces and its team.
pub const BODY_NUMBERS: usize = 11;

/// Source's teams that play no game: none chosen, and watching (`shareddefs.h`).
pub const TEAM_UNASSIGNED: i32 = 0;
/// See [`TEAM_UNASSIGNED`].
pub const TEAM_SPECTATOR: i32 = 1;
/// The first team that plays (`FIRST_GAME_TEAM`); TF2's RED and BLU, and its Halloween team,
/// which fights both.
pub const FIRST_GAME_TEAM: i32 = 2;

/// How one on team `mine` regards one on `theirs`, as TF2's bots do (`CTFBot::IsEnemy`): game
/// teams apart are enemies, one game team friends, and a team that plays no game neither.
pub fn by_teams(mine: i32, theirs: i32) -> Disposition {
    if mine < FIRST_GAME_TEAM || theirs < FIRST_GAME_TEAM {
        Disposition::Neutral
    } else if mine == theirs {
        Disposition::Like
    } else {
        Disposition::Hate
    }
}

/// The bodies a flat array of numbers says (`BODY_NUMBERS` each), as `entity_of` finds their
/// entities; one it cannot find, or a last one that does not say all its numbers, is left out.
pub fn bodies_of(numbers: &[f64], entity_of: impl Fn(usize) -> Option<Entity>) -> Vec<Body> {
    numbers
        .chunks_exact(BODY_NUMBERS)
        .filter_map(|n| {
            let who = entity_of(usize::try_from(n[0] as i64).ok()?)?;
            let v = |at: usize| Vector([n[at] as f32, n[at + 1] as f32, n[at + 2] as f32]);
            Some(Body {
                who,
                center: v(1),
                eyes: v(4),
                facing: v(7),
                team: n[10] as i32,
            })
        })
        .collect()
}

/// The cells of the map a bot's eyes can see into, as the engine lays them out: one bit a
/// cluster, a set bit one it can see. Made by [`World::pvs_from`], asked by [`World::in_pvs`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pvs(pub Vec<u8>);

impl Pvs {
    /// Whether the bit of `cluster` is set; a cluster outside the map (negative) or past the
    /// bytes is not seen.
    pub fn sees(&self, cluster: i32) -> bool {
        usize::try_from(cluster)
            .ok()
            .and_then(|c| self.0.get(c >> 3).map(|byte| byte & (1 << (c & 7)) != 0))
            .unwrap_or(false)
    }
}

/// The world a bot looks at, read and traced.
pub trait World {
    /// Game time, in seconds.
    fn now(&self) -> f64;

    /// Every body a bot may look at as of this game time: those of the players, NPCs and
    /// NextBots (and what a mode marks as fought) that are alive and may be targeted. The same
    /// list for every bot, built once a tick however many look, so reading it costs a bot no
    /// call into the engine.
    fn bodies(&self) -> Rc<[Body]>;

    /// The body of `who`, when it is in [`World::bodies`]: alive and targetable.
    fn body_of(&self, who: Entity) -> Option<Body> {
        self.bodies().iter().find(|body| body.who == who).copied()
    }

    /// Whether the line from `from` to `to` reaches `target` or nothing, `viewer` itself not in
    /// the way.
    fn line_clear(&self, from: Vector, to: Vector, viewer: Entity, target: Option<Entity>) -> bool;

    /// The PVS `eye` stands in; none where it stands outside the map.
    fn pvs_from(&self, eye: Vector) -> Option<Pvs>;

    /// Whether `point` is in `pvs`.
    fn in_pvs(&self, pvs: &Pvs, point: Vector) -> bool;

    /// Whether looks skip tracing for what the PVS leaves out at all (a convar's say).
    fn culls_by_pvs(&self) -> bool;
}

/// How urgent its looks are, each from 0 to 1, and whether it can afford to look often.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Urgency {
    /// What its behaviour says of hurry (`ShouldHurry`).
    pub hurry: f64,
    /// The violence its mode reckons about it, apart from its own.
    pub violence: f64,
    /// How well its commander meets its director's commands; 1 for one with none.
    pub adherence: f64,
    /// Its battery is spent: it looks at its slowest.
    pub exhausted: bool,
}

impl Urgency {
    /// No hurry, no violence about it, full adherence, rested.
    pub const AT_EASE: Urgency = Urgency {
        hurry: 0.0,
        violence: 0.0,
        adherence: 1.0,
        exhausted: false,
    };
}

/// What a bot's class makes of others and of itself: the parts of looking that a class has
/// its say over.
pub trait Opinion {
    /// How it regards `other`.
    fn disposition(&self, other: Entity) -> Disposition;

    /// Whether `a` is the more dangerous of two threats: its class's say, else the higher
    /// priority of how it regards them, else the nearer.
    fn more_dangerous(&self, a: Entity, b: Entity) -> bool;

    /// How urgent its looks are now.
    fn urgency(&self, now: f64) -> Urgency;

    /// It looked, at this interval: what that costs it.
    fn looked(&self, interval: f64);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pvs_sees_the_set_bits_of_the_clusters() {
        let pvs = Pvs(vec![0b0000_0101, 0b1000_0000]);
        assert!(pvs.sees(0) && pvs.sees(2));
        assert!(!pvs.sees(1) && !pvs.sees(7));
        assert!(pvs.sees(15), "the last bit of the second byte");
        assert!(!pvs.sees(8));
    }

    #[test]
    fn test_pvs_a_cluster_outside_the_map_or_the_bytes_is_not_seen() {
        let pvs = Pvs(vec![0xFF]);
        assert!(!pvs.sees(-1), "outside the map");
        assert!(!pvs.sees(8), "past the bytes");
        assert!(!pvs.sees(i32::MAX));
        assert!(!Pvs(Vec::new()).sees(0));
    }

    #[test]
    fn test_disposition_from_engine_names_the_four_and_refuses_the_rest() {
        assert_eq!(Disposition::from_engine(1), Some(Disposition::Hate));
        assert_eq!(Disposition::from_engine(2), Some(Disposition::Fear));
        assert_eq!(Disposition::from_engine(3), Some(Disposition::Like));
        assert_eq!(Disposition::from_engine(4), Some(Disposition::Neutral));
        assert_eq!(Disposition::from_engine(0), None, "D_ER is an error");
        assert_eq!(Disposition::from_engine(9), None);
        assert!(Disposition::Hate.hostile() && Disposition::Fear.hostile());
        assert!(!Disposition::Like.hostile() && !Disposition::Neutral.hostile());
    }

    fn found(index: usize) -> Option<Entity> {
        (index != 0).then(|| Entity::from_raw(index * 16)).flatten()
    }

    #[test]
    fn test_bodies_of_reads_each_bodys_numbers() {
        let numbers = [
            5.0, 1.0, 2.0, 3.0, 1.0, 2.0, 67.0, 1.0, 0.0, 0.0, 2.0, //
            9.0, 4.0, 5.0, 6.0, 4.0, 5.0, 70.0, 0.0, 1.0, 0.0, 3.0,
        ];
        let bodies = bodies_of(&numbers, found);
        assert_eq!(bodies.len(), 2);
        assert_eq!(bodies[0].who, Entity::from_raw(80).expect("a handle"));
        assert_eq!(bodies[0].center, Vector([1.0, 2.0, 3.0]));
        assert_eq!(bodies[0].eyes, Vector([1.0, 2.0, 67.0]));
        assert_eq!(bodies[1].facing, Vector([0.0, 1.0, 0.0]));
        assert_eq!(
            (bodies[0].team, bodies[1].team),
            (2, 3),
            "the team each fights for"
        );
    }

    #[test]
    fn test_bodies_of_leaves_out_what_has_no_entity_or_numbers() {
        let mut numbers = vec![0.0, 1.0, 2.0, 3.0, 1.0, 2.0, 67.0, 1.0, 0.0, 0.0, 2.0];
        numbers.extend([-4.0, 1.0, 2.0, 3.0, 1.0, 2.0, 67.0, 1.0, 0.0, 0.0, 2.0]);
        numbers.extend([3.0; 4]);
        assert!(bodies_of(&numbers, found).is_empty());
    }

    #[test]
    fn test_by_teams_two_game_teams_apart_are_enemies_and_one_is_friends() {
        assert_eq!(by_teams(2, 3), Disposition::Hate);
        assert_eq!(
            by_teams(3, 5),
            Disposition::Hate,
            "a third game team fights both"
        );
        assert_eq!(by_teams(2, 2), Disposition::Like);
    }

    #[test]
    fn test_by_teams_no_game_team_is_neither_friend_nor_enemy() {
        for (mine, theirs) in [
            (2, TEAM_UNASSIGNED),
            (2, TEAM_SPECTATOR),
            (TEAM_UNASSIGNED, 3),
            (0, 0),
            (2, -1),
        ] {
            assert_eq!(
                by_teams(mine, theirs),
                Disposition::Neutral,
                "{mine} and {theirs}"
            );
        }
    }

    #[test]
    fn test_bodies_of_nothing_is_no_bodies() {
        assert!(bodies_of(&[], found).is_empty());
    }
}
