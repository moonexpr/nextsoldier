//! What a CLuaNextBot's components ask of what is outside them. Their rules are plain Rust;
//! everything that reaches the engine (a line traced, a PVS tested, the entities to look at,
//! a body's animation) is asked through these, so the binding makes one over the engine and a
//! test makes one over a table.

use crate::component::{Entity, Vector};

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

/// The world a bot looks at, read and traced.
pub trait World {
    /// Game time, in seconds.
    fn now(&self) -> f64;

    /// Everything a bot may look at: the players, NPCs and NextBots, and what a mode marks as
    /// fought. A world may keep the list a while (the sweep is every entity); it is the same
    /// list for every bot.
    fn combatants(&self) -> Vec<Entity>;

    /// Whether `who` is a valid entity with health left and not marked untargetable
    /// (`FL_NOTARGET`): what a look may find.
    fn targetable(&self, who: Entity) -> bool;

    /// Whether `who` is still there and alive: what a bot knows of is kept while it is.
    fn alive(&self, who: Entity) -> bool;

    /// The middle of `who`'s body.
    fn center(&self, who: Entity) -> Option<Vector>;

    /// Where `who` looks from.
    fn eyes(&self, who: Entity) -> Option<Vector>;

    /// The unit vector `who` faces.
    fn facing(&self, who: Entity) -> Option<Vector>;

    /// Whether the line from `from` to `to` reaches `target` or nothing, `viewer` itself not in
    /// the way.
    fn line_clear(&self, from: Vector, to: Vector, viewer: Entity, target: Option<Entity>) -> bool;

    /// Whether `other` is in the PVS `viewer` stands in.
    fn in_pvs(&self, viewer: Entity, other: Entity) -> bool;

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
    /// How it regards `other`, and how pressing that is (higher is more).
    fn disposition(&self, other: Entity) -> (Disposition, i32);

    /// Whether `a` is the more dangerous of two threats: its class's say, else the higher
    /// priority, else the nearer.
    fn more_dangerous(&self, a: Entity, b: Entity) -> bool;

    /// How urgent its looks are now.
    fn urgency(&self, now: f64) -> Urgency;

    /// It looked, at this interval: what that costs it.
    fn looked(&self, interval: f64);
}
