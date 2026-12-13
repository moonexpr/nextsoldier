//! Where `Action<CLuaNextBot>`'s fields are, which RTTI cannot check: a GMod update could move
//! them and nothing at bind would say so (ARCHITECTURE §6.3 #6, §2.1). The binding reads and
//! writes them through this layout rather than a compiled struct, so a moved field is fixed by a
//! gamedata file (`data/nextsoldier/action_layout.json`, read as the module opens), not a
//! rebuild, as sourcemod's actions.ext reads its offsets from gamedata.
//!
//! The file is a flat JSON object of byte offsets, any of the keys below; what it leaves out
//! keeps its compiled value (`layout::Action`'s, which the layout records and tests hold):
//!
//!   {"query": 8, "behavior": 16, "parent": 24, "child": 32, "buried": 40, "covering": 48,
//!    "actor": 56, "event": 64, "started": 96, "suspended": 97, "size": 104}

use crate::memory::layout::{Action, EventResult};
use std::mem::{offset_of, size_of};

/// The offsets of an Action's fields, and its size (where the binding's own fields begin).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionLayout {
    /// IContextualQuery's vtable pointer.
    pub query: usize,
    pub behavior: usize,
    pub parent: usize,
    pub child: usize,
    pub buried: usize,
    pub covering: usize,
    pub actor: usize,
    /// The pending EventDesiredResult.
    pub event: usize,
    pub started: usize,
    pub suspended: usize,
    /// sizeof(Action): what CLuaNextBotIntention::Reset allocates.
    pub size: usize,
}

/// The keys a gamedata file may give, with what each sets.
const KEYS: [&str; 11] = [
    "query",
    "behavior",
    "parent",
    "child",
    "buried",
    "covering",
    "actor",
    "event",
    "started",
    "suspended",
    "size",
];

impl ActionLayout {
    /// The compiled layout: `layout::Action`'s own.
    pub const COMPILED: ActionLayout = ActionLayout {
        query: offset_of!(Action, query_vtable),
        behavior: offset_of!(Action, behavior),
        parent: offset_of!(Action, parent),
        child: offset_of!(Action, child),
        buried: offset_of!(Action, buried),
        covering: offset_of!(Action, covering),
        actor: offset_of!(Action, actor),
        event: offset_of!(Action, event),
        started: offset_of!(Action, started),
        suspended: offset_of!(Action, suspended),
        size: size_of::<Action>(),
    };

    fn set(&mut self, key: &str, value: usize) -> bool {
        let field = match key {
            "query" => &mut self.query,
            "behavior" => &mut self.behavior,
            "parent" => &mut self.parent,
            "child" => &mut self.child,
            "buried" => &mut self.buried,
            "covering" => &mut self.covering,
            "actor" => &mut self.actor,
            "event" => &mut self.event,
            "started" => &mut self.started,
            "suspended" => &mut self.suspended,
            "size" => &mut self.size,
            _ => return false,
        };
        *field = value;
        true
    }

    /// The compiled layout with what `text`, a gamedata file, gives over it; or why it is refused.
    pub fn with_gamedata(text: &str) -> Result<ActionLayout, String> {
        let mut layout = Self::COMPILED;
        for (key, value) in flat_object(text)? {
            if !layout.set(&key, value) {
                return Err(format!("unknown key {key:?}: one of {}", KEYS.join(", ")));
            }
        }
        layout.check()?;
        Ok(layout)
    }

    /// Refuses a layout whose fields do not fit: pointers aligned, every field inside `size`,
    /// none over the vtable pointer, none overlapping.
    pub fn check(&self) -> Result<(), String> {
        let pointer = size_of::<usize>();
        let fields = [
            ("query", self.query, pointer),
            ("behavior", self.behavior, pointer),
            ("parent", self.parent, pointer),
            ("child", self.child, pointer),
            ("buried", self.buried, pointer),
            ("covering", self.covering, pointer),
            ("actor", self.actor, pointer),
            ("event", self.event, size_of::<EventResult>()),
            ("started", self.started, 1),
            ("suspended", self.suspended, 1),
        ];
        for (name, at, width) in fields {
            if at < pointer {
                return Err(format!("{name} at {at} lies over the vtable pointer"));
            }
            if width > 1 && at % pointer != 0 {
                return Err(format!("{name} at {at} is not aligned to {pointer}"));
            }
            if at + width > self.size {
                return Err(format!("{name} at {at} runs past the size {}", self.size));
            }
        }
        for (i, (a, at_a, width_a)) in fields.iter().enumerate() {
            for (b, at_b, width_b) in &fields[i + 1..] {
                if at_a < &(at_b + width_b) && at_b < &(at_a + width_a) {
                    return Err(format!("{a} and {b} overlap"));
                }
            }
        }
        Ok(())
    }

    /// Where the binding's own fields begin: its size, rounded up to eight.
    pub fn tail(&self) -> usize {
        self.size.div_ceil(8) * 8
    }
}

/// A flat JSON object of whole numbers, `{"key": 1, ...}`: its pairs, in order; or why not.
fn flat_object(text: &str) -> Result<Vec<(String, usize)>, String> {
    let body = text
        .trim()
        .strip_prefix('{')
        .and_then(|rest| rest.strip_suffix('}'))
        .ok_or("not a JSON object")?;
    let mut pairs = Vec::new();
    for entry in body
        .split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
    {
        let (key, value) = entry
            .split_once(':')
            .ok_or_else(|| format!("{entry:?} is not key: value"))?;
        let key = key
            .trim()
            .strip_prefix('"')
            .and_then(|key| key.strip_suffix('"'))
            .ok_or_else(|| format!("{key:?} is not a quoted key"))?;
        let value = value
            .trim()
            .parse::<usize>()
            .map_err(|_| format!("{key}'s {value:?} is not a whole number"))?;
        pairs.push((key.to_owned(), value));
    }
    Ok(pairs)
}

#[cfg(test)]
mod tests {
    use super::*;

    // the engine's 64-bit layout: a 32-bit build binds no engine and lays these out otherwise
    #[cfg(target_pointer_width = "64")]
    #[test]
    fn test_compiled_is_the_engines_layout_and_holds() {
        let compiled = ActionLayout::COMPILED;
        assert_eq!(compiled.child, 0x20);
        assert_eq!(compiled.event, 0x40);
        assert_eq!(compiled.size, 0x68);
        assert_eq!(compiled.check(), Ok(()));
        assert_eq!(compiled.tail(), 0x68);
    }

    #[test]
    fn test_with_gamedata_overrides_only_what_it_gives() {
        let moved =
            ActionLayout::with_gamedata(r#"{ "started": 104, "suspended": 105, "size": 112 }"#)
                .unwrap();
        assert_eq!(moved.started, 104);
        assert_eq!(moved.suspended, 105);
        assert_eq!(moved.size, 112);
        assert_eq!(moved.child, ActionLayout::COMPILED.child, "kept");
        assert_eq!(moved.tail(), 112);
        assert_eq!(
            ActionLayout::with_gamedata("{}").unwrap(),
            ActionLayout::COMPILED
        );
    }

    // the engine's 64-bit layout: a 32-bit build binds no engine and lays these out otherwise
    #[cfg(target_pointer_width = "64")]
    #[test]
    fn test_with_gamedata_refuses_what_does_not_fit() {
        let refused = |text: &str| ActionLayout::with_gamedata(text).unwrap_err();
        assert!(refused(r#"{"child": 36}"#).contains("aligned"));
        assert!(refused(r#"{"child": 0}"#).contains("vtable"));
        assert!(refused(r#"{"started": 200}"#).contains("past the size"));
        assert!(refused(r#"{"buried": 32}"#).contains("overlap"));
        assert!(refused(r#"{"childs": 32}"#).contains("unknown key"));
        assert!(refused(r#"{"child": "x"}"#).contains("whole number"));
        assert!(refused("[1, 2]").contains("not a JSON object"));
    }

    #[test]
    fn test_tail_rounds_the_size_up_to_eight() {
        let layout = ActionLayout {
            size: 0x69,
            ..ActionLayout::COMPILED
        };
        assert_eq!(layout.tail(), 0x70);
    }
}
