//! The kinds of action implemented natively, registered at runtime: the engine's own as it
//! opens, another binary's through the interface's `register_kind` (`nextbot2_api::engine::interface`).
//! Each kind gets its own copies of Action<CLuaNextBot>'s vtables, the base Action's slots but
//! for those it answers, and the engine makes an action of a kind for any config marked with
//! its name. Data only, so it is held by tests on every platform; the engine holds one, built
//! at bind and cleared at close.

use nextbot2_api::engine::interface::{Kind, SlotAnswer, BAD_SLOT, REGISTERED, TAKEN, UNBOUND};
use std::cell::RefCell;
use std::ffi::{c_int, CStr, CString};

/// A registered kind's name and vtables. The vtables are boxed, so they stay where they are
/// as more kinds register: a live action of the kind points at them.
pub struct NativeTables {
    pub name: CString,
    pub primary: Box<[usize]>,
    pub query: Box<[usize]>,
}

/// The registered kinds, and the vtables every kind's are copied from.
pub struct Kinds {
    primary: Box<[usize]>,
    query: Box<[usize]>,
    tables: Vec<NativeTables>,
}

impl Kinds {
    /// No kinds yet; each one registered starts from `primary` and `query` (Action's, with the
    /// engine's own destructor and GetName in them).
    pub fn new(primary: Box<[usize]>, query: Box<[usize]>) -> Self {
        Kinds {
            primary,
            query,
            tables: Vec::new(),
        }
    }

    /// Registers the kind `name`, answering `slots` itself: `REGISTERED`, or `TAKEN` (a kind
    /// has the name) or `BAD_SLOT` (a slot outside its vtable), registering nothing.
    pub fn register(&mut self, name: &CStr, slots: &[SlotAnswer]) -> c_int {
        if self.named(name.to_bytes()).is_some() {
            return TAKEN;
        }
        let (mut primary, mut query) = (self.primary.clone(), self.query.clone());
        for slot in slots {
            let table = if slot.query { &mut query } else { &mut primary };
            match table.get_mut(slot.at) {
                Some(entry) => *entry = slot.answer,
                None => return BAD_SLOT,
            }
        }
        self.tables.push(NativeTables {
            name: name.to_owned(),
            primary,
            query,
        });
        REGISTERED
    }

    /// The kind named `name`.
    pub fn named(&self, name: &[u8]) -> Option<&NativeTables> {
        self.tables.iter().find(|t| t.name.to_bytes() == name)
    }

    /// Whether `vtable` is a registered kind's primary vtable.
    pub fn owns(&self, vtable: *const usize) -> bool {
        self.tables.iter().any(|t| t.primary.as_ptr() == vtable)
    }

    /// How many kinds are registered.
    pub fn len(&self) -> usize {
        self.tables.len()
    }

    /// Whether none is.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Every kind gone, as the engine closes.
    pub fn clear(&mut self) {
        self.tables.clear();
    }
}

/// `register_kind`'s answer for `kind`, given the engine's kinds (none: it is not bound).
///
/// # Safety
/// `kind` points at a `Kind` whose `name` is a C string and whose `slots` hold `slot_count`
/// answers (or are null with none).
pub unsafe fn register_raw(kinds: Option<&RefCell<Kinds>>, kind: *const Kind) -> c_int {
    let Some(kinds) = kinds else {
        return UNBOUND;
    };
    let kind = &*kind;
    let slots = if kind.slot_count == 0 {
        &[][..]
    } else {
        std::slice::from_raw_parts(kind.slots, kind.slot_count)
    };
    kinds
        .borrow_mut()
        .register(CStr::from_ptr(kind.name), slots)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nextbot2_api::memory::action::{ACTION_SLOTS, QUERY_SLOTS, UPDATE};

    fn kinds() -> Kinds {
        Kinds::new(
            (0..ACTION_SLOTS).collect(),
            (0..QUERY_SLOTS).map(|at| 1000 + at).collect(),
        )
    }

    fn answer(query: bool, at: usize, answer: usize) -> SlotAnswer {
        SlotAnswer { query, at, answer }
    }

    #[test]
    fn test_register_copies_the_base_tables_with_the_kinds_own_answers() {
        let mut kinds = kinds();
        let slots = [answer(false, UPDATE, 7), answer(true, 2, 8)];
        assert_eq!(kinds.register(c"Watch", &slots), REGISTERED);
        let tables = kinds.named(b"Watch").expect("registered");
        assert_eq!(tables.name.as_c_str(), c"Watch");
        assert_eq!(tables.primary[UPDATE], 7);
        assert_eq!(
            tables.primary[UPDATE + 1],
            UPDATE + 1,
            "the rest is the base's"
        );
        assert_eq!(tables.primary.len(), ACTION_SLOTS);
        assert_eq!(tables.query[2], 8);
        assert_eq!(tables.query[3], 1003);
        assert!(kinds.owns(tables.primary.as_ptr()));
        assert_eq!(kinds.len(), 1);
    }

    #[test]
    fn test_register_refuses_a_taken_name_and_keeps_the_first() {
        let mut kinds = kinds();
        assert_eq!(
            kinds.register(c"Watch", &[answer(false, UPDATE, 7)]),
            REGISTERED
        );
        assert_eq!(kinds.register(c"Watch", &[answer(false, UPDATE, 9)]), TAKEN);
        assert_eq!(kinds.named(b"Watch").map(|t| t.primary[UPDATE]), Some(7));
        assert_eq!(kinds.len(), 1);
    }

    #[test]
    fn test_register_refuses_a_slot_outside_its_vtable_and_registers_nothing() {
        let mut kinds = kinds();
        assert_eq!(
            kinds.register(
                c"Far",
                &[answer(false, UPDATE, 7), answer(false, ACTION_SLOTS, 1)]
            ),
            BAD_SLOT
        );
        assert_eq!(
            kinds.register(c"FarQuery", &[answer(true, QUERY_SLOTS, 1)]),
            BAD_SLOT
        );
        assert!(kinds.is_empty());
        assert!(kinds.named(b"Far").is_none());
    }

    #[test]
    fn test_registered_tables_stay_where_they_are_as_more_register() {
        let mut kinds = kinds();
        assert_eq!(kinds.register(c"First", &[]), REGISTERED);
        let first = kinds.named(b"First").map(|t| t.primary.as_ptr());
        for at in 0..64 {
            let name = CString::new(format!("Kind{at}")).expect("no nul");
            assert_eq!(kinds.register(&name, &[]), REGISTERED);
        }
        assert_eq!(kinds.named(b"First").map(|t| t.primary.as_ptr()), first);
    }

    #[test]
    fn test_owns_only_a_registered_kinds_primary_vtable() {
        let mut kinds = kinds();
        assert_eq!(kinds.register(c"Watch", &[]), REGISTERED);
        let query = kinds.named(b"Watch").map(|t| t.query.as_ptr());
        assert!(!kinds.owns(query.expect("registered")));
        assert!(
            !kinds.owns(kinds.primary.as_ptr()),
            "the base's is no kind's"
        );
    }

    #[test]
    fn test_clear_forgets_every_kind() {
        let mut kinds = kinds();
        assert_eq!(kinds.register(c"Watch", &[]), REGISTERED);
        kinds.clear();
        assert!(kinds.is_empty());
        assert!(kinds.named(b"Watch").is_none());
        assert_eq!(
            kinds.register(c"Watch", &[]),
            REGISTERED,
            "its name free again"
        );
    }

    #[test]
    fn test_register_raw_reads_the_c_kind() {
        let kinds = RefCell::new(kinds());
        let slots = [answer(false, UPDATE, 7)];
        let kind = Kind {
            name: c"Watch".as_ptr(),
            slots: slots.as_ptr(),
            slot_count: slots.len(),
        };
        // SAFETY: `kind` names a C string and its one slot.
        assert_eq!(unsafe { register_raw(Some(&kinds), &kind) }, REGISTERED);
        assert_eq!(
            kinds.borrow().named(b"Watch").map(|t| t.primary[UPDATE]),
            Some(7)
        );
        // SAFETY: as above.
        assert_eq!(unsafe { register_raw(Some(&kinds), &kind) }, TAKEN);
    }

    #[test]
    fn test_register_raw_takes_null_slots_with_none() {
        let kinds = RefCell::new(kinds());
        let kind = Kind {
            name: c"Bare".as_ptr(),
            slots: std::ptr::null(),
            slot_count: 0,
        };
        // SAFETY: `kind` names a C string and no slots.
        assert_eq!(unsafe { register_raw(Some(&kinds), &kind) }, REGISTERED);
    }

    #[test]
    fn test_register_raw_refuses_while_the_engine_is_unbound() {
        let kind = Kind {
            name: c"Watch".as_ptr(),
            slots: std::ptr::null(),
            slot_count: 0,
        };
        // SAFETY: `kind` names a C string and no slots.
        assert_eq!(unsafe { register_raw(None, &kind) }, UNBOUND);
    }
}
