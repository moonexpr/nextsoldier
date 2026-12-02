//! Whom a bot is hostile to, as its class sets it: its relation toward entities and factions,
//! and the factions each entity is in. Lua sets these (`vision:SetRelation`, `engine.SetFactions`,
//! ...) and the vision reads them as it looks, with no call into Lua: `nextsoldier.behavior`'s
//! `Dispositions` in Rust, by the same rules.

use crate::engine::component_world::Disposition;
use crate::nb_player::component::Entity;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

/// A faction's name, never empty.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Faction(Rc<str>);

impl Faction {
    /// The faction `name` names; none for no name.
    pub fn new(name: &str) -> Option<Faction> {
        (!name.is_empty()).then(|| Faction(Rc::from(name)))
    }

    /// Its name.
    pub fn name(&self) -> &str {
        &self.0
    }
}

/// How it regards one, and how much that matters against others (GMod's
/// `AddEntityRelationship` priority; 0 when none is given).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Relation {
    pub disposition: Disposition,
    pub priority: i32,
}

/// Its relations toward entities and factions, and how it regards anyone they do not name.
#[derive(Clone, Debug, PartialEq)]
pub struct Relations {
    /// Toward anyone nothing else names.
    default: Disposition,
    /// Toward one sharing a faction with it.
    ally: Disposition,
    entities: HashMap<Entity, Relation>,
    factions: HashMap<Faction, Relation>,
}

impl Relations {
    /// None set: `default` toward anyone, `ally` toward one sharing a faction with it.
    pub fn new(default: Disposition, ally: Disposition) -> Relations {
        Relations {
            default,
            ally,
            entities: HashMap::new(),
            factions: HashMap::new(),
        }
    }

    /// Its relation toward `other`, or none to clear it.
    pub fn set_entity(&mut self, other: Entity, relation: Option<Relation>) {
        match relation {
            Some(relation) => self.entities.insert(other, relation),
            None => self.entities.remove(&other),
        };
    }

    /// Its relation toward everyone in `faction`, or none to clear it.
    pub fn set_faction(&mut self, faction: Faction, relation: Option<Relation>) {
        match relation {
            Some(relation) => self.factions.insert(faction, relation),
            None => self.factions.remove(&faction),
        };
    }

    /// Forgets its relation toward `other` (the entity is gone).
    pub fn forget(&mut self, other: Entity) {
        self.entities.remove(&other);
    }

    /// How it regards `other`, in `theirs`, it being in `mine`: its relation toward `other`
    /// when set; else, of their factions, the one it relates to with the highest priority, a
    /// tie to the first by name; else `ally` when it shares one of them; else `default`.
    pub fn regard(
        &self,
        other: Entity,
        mine: &BTreeSet<Faction>,
        theirs: &BTreeSet<Faction>,
    ) -> Relation {
        if let Some(own) = self.entities.get(&other) {
            return *own;
        }
        let by_faction = theirs.iter().filter_map(|f| self.factions.get(f)).fold(
            None,
            |best: Option<Relation>, r| match best {
                Some(b) if b.priority >= r.priority => Some(b),
                _ => Some(*r),
            },
        );
        if let Some(relation) = by_faction {
            return relation;
        }
        let disposition = if theirs.iter().any(|f| mine.contains(f)) {
            self.ally
        } else {
            self.default
        };
        Relation {
            disposition,
            priority: 0,
        }
    }
}

/// The factions each entity is in: a soldier's by its joining, anyone else's as its mode says
/// (`engine.SetFactions`). Every vision reads the one book.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Factions {
    of: HashMap<Entity, BTreeSet<Faction>>,
    /// What [`Factions::of`] answers for one in none.
    none: BTreeSet<Faction>,
}

impl Factions {
    /// The factions `who` is in, by name.
    pub fn of(&self, who: Entity) -> &BTreeSet<Faction> {
        self.of.get(&who).unwrap_or(&self.none)
    }

    /// `who` is in `faction` too.
    pub fn join(&mut self, who: Entity, faction: Faction) {
        self.of.entry(who).or_default().insert(faction);
    }

    /// `who` is no longer in `faction`.
    pub fn leave(&mut self, who: Entity, faction: &Faction) {
        if let Some(factions) = self.of.get_mut(&who) {
            factions.remove(faction);
        }
    }

    /// `who` is in `factions`, and no other.
    pub fn set(&mut self, who: Entity, factions: BTreeSet<Faction>) {
        self.of.insert(who, factions);
    }

    /// `who` is gone: in none.
    pub fn remove(&mut self, who: Entity) {
        self.of.remove(&who);
    }

    /// Whether it says anyone is in any faction.
    pub fn is_empty(&self) -> bool {
        self.of.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn who(n: usize) -> Entity {
        Entity::from_raw(n).expect("a nonzero handle")
    }

    fn faction(name: &str) -> Faction {
        Faction::new(name).expect("a name")
    }

    fn set(names: &[&str]) -> BTreeSet<Faction> {
        names.iter().map(|n| faction(n)).collect()
    }

    fn base() -> Relations {
        Relations::new(Disposition::Neutral, Disposition::Like)
    }

    fn relation(disposition: Disposition, priority: i32) -> Relation {
        Relation {
            disposition,
            priority,
        }
    }

    #[test]
    fn test_faction_is_a_name_never_empty() {
        assert_eq!(
            Faction::new("rebels").map(|f| f.name().to_owned()),
            Some("rebels".into())
        );
        assert_eq!(Faction::new(""), None);
    }

    #[test]
    fn test_regard_one_named_by_nothing_is_the_default() {
        let relations = base();
        assert_eq!(
            relations.regard(who(2), &set(&["us"]), &set(&["them"])),
            relation(Disposition::Neutral, 0)
        );
    }

    #[test]
    fn test_regard_its_own_entity_relation_comes_first() {
        let mut relations = base();
        relations.set_faction(faction("them"), Some(relation(Disposition::Hate, 5)));
        relations.set_entity(who(2), Some(relation(Disposition::Like, 1)));
        assert_eq!(
            relations.regard(who(2), &set(&[]), &set(&["them"])),
            relation(Disposition::Like, 1)
        );
        relations.set_entity(who(2), None);
        assert_eq!(
            relations.regard(who(2), &set(&[]), &set(&["them"])),
            relation(Disposition::Hate, 5),
            "cleared: its faction's"
        );
    }

    #[test]
    fn test_regard_the_highest_priority_faction_a_tie_to_the_first_name() {
        let mut relations = base();
        relations.set_faction(faction("b"), Some(relation(Disposition::Hate, 2)));
        relations.set_faction(faction("a"), Some(relation(Disposition::Fear, 2)));
        relations.set_faction(faction("c"), Some(relation(Disposition::Like, 1)));
        assert_eq!(
            relations.regard(who(2), &set(&[]), &set(&["c", "b", "a"])),
            relation(Disposition::Fear, 2)
        );
    }

    #[test]
    fn test_regard_sharing_a_faction_is_the_ally_disposition() {
        let relations = base();
        assert_eq!(
            relations.regard(who(2), &set(&["us", "x"]), &set(&["us"])),
            relation(Disposition::Like, 0)
        );
    }

    #[test]
    fn test_regard_a_faction_relation_outranks_sharing() {
        let mut relations = base();
        relations.set_faction(faction("us"), Some(relation(Disposition::Hate, 0)));
        assert_eq!(
            relations.regard(who(2), &set(&["us"]), &set(&["us"])),
            relation(Disposition::Hate, 0)
        );
    }

    #[test]
    fn test_factions_book_keeps_each_ones_sorted_and_forgets_the_removed() {
        let mut book = Factions::default();
        book.join(who(1), faction("b"));
        book.join(who(1), faction("a"));
        book.leave(who(1), &faction("b"));
        assert_eq!(book.of(who(1)), &set(&["a"]));
        book.set(who(2), set(&["z", "y"]));
        assert_eq!(
            book.of(who(2))
                .iter()
                .map(Faction::name)
                .collect::<Vec<_>>(),
            ["y", "z"]
        );
        book.remove(who(2));
        assert!(book.of(who(2)).is_empty());
        assert!(!book.is_empty(), "1 is in a");
        book.remove(who(1));
        assert!(book.is_empty());
    }
}
