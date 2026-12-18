//! A component another binary installs through `NextBot2Components001` (`nextbot2_api`'s
//! `engine::components`), as the binding's implementations take one: a `component::Implementation`
//! whose every slot asks the component, native to native, by the slot's index in
//! `component_slots::SLOTS`. What `install` takes is checked here, once, before the binding touches
//! a player: a kind that is none of `KINDS`, or a null table, is refused naming it. The binding
//! (`components_bind`) does the rest as `engine.OverrideComponent` does for a Lua table.
//!
//! The implementation owns the component: dropping it (the binding letting its entry go) releases
//! it, once.

use crate::nb_player::component::{self, Call, Implementation, Reply, Want};
use crate::nb_player::component_slots::{self, Kind, Slot};
use crate::utils::types::Vector;
use nextbot2_api::engine::components::{
    Component, SlotCall, SlotReply, NO_COMPONENT, UNKNOWN_KIND,
};
use std::ffi::{c_char, c_int, CStr, CString};
use std::rc::Rc;

/// Why `install` refused a component before the binding was asked: its code and its reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    /// `UNKNOWN_KIND` or `NO_COMPONENT`.
    pub code: c_int,
    /// What was wrong, naming it.
    pub reason: String,
}

/// A component accepted: its kind, the implementation answering from it, and who installed it (its
/// destructor's address, which `release_components` names it by).
pub struct Accepted {
    /// The kind it answers as.
    pub kind: Kind,
    /// Its answering half, owning the component.
    pub implementation: Implementation,
    /// Its destructor's address.
    pub owner: usize,
}

/// A component as an implementation of `kind`: it answers the slots it said it does as it was
/// accepted, each by its index; it is asked of no other.
pub struct NativeComponent {
    kind: Kind,
    component: Component,
    /// The slots it answers, asked once of the component.
    answered: Vec<&'static Slot>,
}

impl NativeComponent {
    /// An implementation of `kind` owning `component`, which is asked which slots it answers.
    ///
    /// # Safety
    /// `component` is live, its binary loaded, and owned by the implementation from now on.
    unsafe fn new(kind: Kind, component: Component) -> NativeComponent {
        let answered = component_slots::plan(kind, |name| {
            // a slot's name has no nul in it
            CString::new(name).is_ok_and(|name| component.answers(&name))
        });
        NativeComponent {
            kind,
            component,
            answered,
        }
    }

    fn answers(&self, name: &str) -> bool {
        self.answered.iter().any(|slot| slot.name == name)
    }

    fn any(&self, name: &'static str, call: Call<'_>, want: Want) -> Option<Reply> {
        let slot = self
            .answered
            .iter()
            .find(|slot| slot.kind == self.kind && slot.name == name)?;
        let call = slot_call(slot.index, call);
        // SAFETY: the implementation owns the component, not yet released; its binary is loaded
        // while anything of it is installed (it releases its components as it closes). A reply's
        // fixed vector outlives the component's binary, by `SlotReply`'s contract.
        unsafe { reply_of(self.component.answer(&call)?, want) }
    }
}

impl Drop for NativeComponent {
    fn drop(&mut self) {
        // SAFETY: the implementation alone owns the component (`accept` took it), and drops once;
        // its binary is loaded, having not yet released it itself.
        unsafe { self.component.release() };
    }
}

macro_rules! native_component {
    ($($trait:ident)*) => {$(
        impl component::$trait for NativeComponent {
            fn answers(&self, name: &str) -> bool {
                NativeComponent::answers(self, name)
            }
            fn any(&self, name: &'static str, call: Call<'_>, want: Want) -> Option<Reply> {
                NativeComponent::any(self, name, call, want)
            }
        }
    )*};
}
native_component!(Locomotion Body Vision);

/// `call` as the C interface carries it, for the slot at `index`.
pub fn slot_call(index: usize, call: Call<'_>) -> SlotCall {
    let entity = |e: Option<component::Entity>| e.map_or(0, component::Entity::raw);
    let reason = |r: Option<&CStr>| r.map_or(std::ptr::null(), CStr::as_ptr);
    let mut c = SlotCall::at(index as u32);
    match call {
        Call::Nothing => {}
        Call::Float(value) => c.float = value,
        Call::Int(value) => c.int = value,
        Call::Vector(at) => c.vectors[0] = at.0,
        Call::VectorFloat(at, value) => (c.vectors[0], c.float) = (at.0, value),
        Call::Entity(e) => c.entity = entity(e),
        Call::EntityInt(e, value) => (c.entity, c.int) = (entity(e), value),
        Call::IntUint(value, flags) => (c.int, c.flags) = (value, flags),
        Call::AimEntity(e, priority, duration, why) => {
            (c.entity, c.int, c.float, c.reason) = (entity(e), priority, duration, reason(why));
        }
        Call::AimVector(at, priority, duration, why) => {
            (c.vectors[0], c.int, c.float, c.reason) = (at.0, priority, duration, reason(why));
        }
        Call::VectorVector(a, b) => c.vectors = [a.0, b.0],
        Call::VectorVectorEntity(a, b, e) => (c.vectors, c.entity) = ([a.0, b.0], entity(e)),
        // the interface carries no ladder or area: told nothing of which, as a Lua component is
        Call::Ladder(_, _) => {}
    }
    c
}

/// What a component's `reply` answers as the slot wanting `want`; None where it gave no vector
/// for a slot answering one.
///
/// # Safety
/// `reply.fixed`, where not null, points at a vector that outlives the component's binary.
pub unsafe fn reply_of(reply: SlotReply, want: Want) -> Option<Reply> {
    Some(match want {
        Want::Handled => Reply::Handled,
        Want::Bool => Reply::Bool(reply.boolean),
        Want::Float => Reply::Float(reply.float),
        Want::Int => Reply::Int(reply.int),
        // SAFETY: Vector is its three floats (repr(transparent)); the caller's contract makes
        // the vector outlive every call
        Want::Fixed => Reply::Fixed(reply.fixed.cast::<Vector>().as_ref()?),
    })
}

/// What `install` was handed, as an implementation; or why not, naming it. A component refused is
/// released now: NextBot2 owns it from the call.
///
/// # Safety
/// `kind` is null or nul-terminated; `component` null or a live `Component`, its binary loaded.
pub unsafe fn accept(
    kind: *const c_char,
    component: *const Component,
) -> Result<Accepted, Refusal> {
    let component = component.as_ref().copied();
    let named = (!kind.is_null()).then(|| CStr::from_ptr(kind));
    let Some(parsed) = named.and_then(|name| Kind::parse(name.to_bytes())) else {
        if let Some(component) = component {
            component.release();
        }
        let named = named.map_or("null".to_string(), |name| {
            format!("\"{}\"", name.to_string_lossy())
        });
        return Err(Refusal {
            code: UNKNOWN_KIND,
            reason: format!(
                "a component is installed as \"locomotion\", \"body\" or \"vision\", not {named}"
            ),
        });
    };
    let Some(component) = component else {
        return Err(Refusal {
            code: NO_COMPONENT,
            reason: format!(
                "no component to install as the {}: its table is null",
                parsed.name()
            ),
        });
    };
    let owner = component.release as usize;
    let native = Rc::new(NativeComponent::new(parsed, component));
    let implementation = match parsed {
        Kind::Locomotion => Implementation::Locomotion(native),
        Kind::Body => Implementation::Body(native),
        Kind::Vision => Implementation::Vision(native),
    };
    Ok(Accepted {
        kind: parsed,
        implementation,
        owner,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use nextbot2_api::engine::components::{lifted, Answer};
    use std::cell::{Cell, RefCell};

    /// A test component: answers the slots named in `names`, each with `reply`, keeping every
    /// call it was asked; counts its drops.
    struct Probe {
        names: &'static [&'static str],
        reply: SlotReply,
        asked: Rc<RefCell<Vec<SlotCall>>>,
        dropped: Rc<Cell<u32>>,
    }

    impl Answer for Probe {
        fn answers(&self, name: &str) -> bool {
            self.names.contains(&name)
        }
        fn answer(&self, call: &SlotCall, reply: &mut SlotReply) -> bool {
            self.asked.borrow_mut().push(*call);
            *reply = self.reply;
            true
        }
    }

    impl Drop for Probe {
        fn drop(&mut self) {
            self.dropped.set(self.dropped.get() + 1);
        }
    }

    struct Seen {
        asked: Rc<RefCell<Vec<SlotCall>>>,
        dropped: Rc<Cell<u32>>,
    }

    fn probe(names: &'static [&'static str], reply: SlotReply) -> (Component, Seen) {
        let seen = Seen {
            asked: Rc::default(),
            dropped: Rc::default(),
        };
        let component = lifted(Probe {
            names,
            reply,
            asked: Rc::clone(&seen.asked),
            dropped: Rc::clone(&seen.dropped),
        });
        (component, seen)
    }

    fn reply(float: f32) -> SlotReply {
        SlotReply {
            float,
            ..SlotReply::EMPTY
        }
    }

    fn accepted(kind: &CStr, component: &Component) -> Accepted {
        // SAFETY: a nul-terminated name and a component lifted just now
        match unsafe { accept(kind.as_ptr(), component) } {
            Ok(accepted) => accepted,
            Err(refusal) => panic!("refused: {refusal:?}"),
        }
    }

    #[test]
    fn test_accept_a_component_installed_answers_its_slot() {
        let (component, seen) = probe(&["GetRunSpeed"], reply(300.0));
        let accepted = accepted(c"locomotion", &component);
        assert_eq!(accepted.kind, Kind::Locomotion);
        assert_eq!(accepted.implementation.kind(), Kind::Locomotion);
        assert_eq!(accepted.owner, component.release as usize);
        let taken: Vec<_> = component_slots::plan(Kind::Locomotion, |name| {
            accepted.implementation.answers(name)
        })
        .iter()
        .map(|s| s.name)
        .collect();
        assert_eq!(taken, ["GetRunSpeed"], "only the slot it answers is taken");
        assert_eq!(
            accepted.implementation.dispatch(82, Call::Nothing),
            Some(Reply::Float(300.0))
        );
        assert_eq!(seen.asked.borrow().len(), 1);
        assert_eq!(
            seen.asked.borrow()[0].index,
            82,
            "asked by its slot's index"
        );
        drop(accepted);
        assert_eq!(
            seen.dropped.get(),
            1,
            "released with its implementation, once"
        );
    }

    #[test]
    fn test_accept_each_kind_by_the_name_override_component_takes() {
        for (name, kind) in [
            (c"locomotion", Kind::Locomotion),
            (c"body", Kind::Body),
            (c"vision", Kind::Vision),
        ] {
            let (component, seen) = probe(&[], SlotReply::EMPTY);
            assert_eq!(accepted(name, &component).implementation.kind(), kind);
            assert_eq!(seen.dropped.get(), 1);
        }
    }

    #[test]
    fn test_accept_refuses_an_unknown_kind_by_name_and_releases_it() {
        let (component, seen) = probe(&["GetRunSpeed"], reply(1.0));
        // SAFETY: a nul-terminated name and a component lifted just now
        let refusal = unsafe { accept(c"intention".as_ptr(), &component) }
            .err()
            .expect("refused");
        assert_eq!(refusal.code, UNKNOWN_KIND);
        assert!(
            refusal.reason.contains("\"intention\""),
            "{}",
            refusal.reason
        );
        assert!(
            refusal.reason.contains("\"locomotion\""),
            "{}",
            refusal.reason
        );
        assert_eq!(seen.dropped.get(), 1, "owned from the call: released once");
        // SAFETY: a null name and a component lifted just now
        let refusal = unsafe { accept(std::ptr::null(), &probe(&[], SlotReply::EMPTY).0) }
            .err()
            .expect("refused");
        assert_eq!(refusal.code, UNKNOWN_KIND);
        assert!(refusal.reason.contains("null"), "{}", refusal.reason);
    }

    #[test]
    fn test_accept_refuses_a_null_table_by_name() {
        // SAFETY: a nul-terminated name and a null component
        let refusal = unsafe { accept(c"body".as_ptr(), std::ptr::null()) }
            .err()
            .expect("refused");
        assert_eq!(refusal.code, NO_COMPONENT);
        assert!(refusal.reason.contains("body"), "{}", refusal.reason);
        assert!(refusal.reason.contains("null"), "{}", refusal.reason);
    }

    #[test]
    fn test_dispatch_what_the_component_leaves_is_the_components_own() {
        let (component, seen) = probe(&["GetRunSpeed"], reply(300.0));
        let accepted = accepted(c"locomotion", &component);
        assert_eq!(
            accepted.implementation.dispatch(83, Call::Nothing),
            None,
            "GetWalkSpeed, a slot it does not answer"
        );
        assert!(seen.asked.borrow().is_empty(), "and is not asked");
    }

    #[test]
    fn test_dispatch_carries_a_calls_arguments_and_reads_its_shapes_reply() {
        let (component, seen) = probe(&["AimHeadTowards"], SlotReply::EMPTY);
        let body = accepted(c"body", &component);
        let at = Vector([1.0, 2.0, 3.0]);
        let call = Call::AimVector(at, 2, 0.5, Some(c"look"));
        assert_eq!(body.implementation.dispatch(50, call), Some(Reply::Handled));
        let asked = seen.asked.borrow()[0];
        assert_eq!(asked.index, 50);
        assert_eq!(asked.vectors[0], [1.0, 2.0, 3.0]);
        assert_eq!((asked.int, asked.float), (2, 0.5));
        // SAFETY: the reason the call carried, a static
        assert_eq!(unsafe { CStr::from_ptr(asked.reason) }, c"look");

        let (component, seen) = probe(
            &["IsLineOfSightClearToEntity"],
            SlotReply {
                boolean: true,
                ..SlotReply::EMPTY
            },
        );
        let vision = accepted(c"vision", &component);
        let entity = component::Entity::from_raw(0x1000);
        assert_eq!(
            vision.implementation.dispatch(70, Call::Entity(entity)),
            Some(Reply::Bool(true))
        );
        assert_eq!(seen.asked.borrow()[0].entity, 0x1000);
    }

    static UP: [f32; 3] = [0.0, 0.0, 1.0];

    #[test]
    fn test_reply_of_a_vector_slot_reads_its_fixed_vector_or_none() {
        let fixed = SlotReply {
            fixed: &UP,
            ..SlotReply::EMPTY
        };
        // SAFETY: a static vector, and a null one
        unsafe {
            assert_eq!(
                reply_of(fixed, Want::Fixed),
                Some(Reply::Fixed(&Vector([0.0, 0.0, 1.0])))
            );
            assert_eq!(reply_of(SlotReply::EMPTY, Want::Fixed), None);
            assert_eq!(
                reply_of(
                    SlotReply {
                        int: 7,
                        ..SlotReply::EMPTY
                    },
                    Want::Int
                ),
                Some(Reply::Int(7))
            );
        }
    }

    #[test]
    fn test_slot_call_puts_each_shape_in_its_fields() {
        let v = Vector([1.0, 2.0, 3.0]);
        let w = Vector([4.0, 5.0, 6.0]);
        let e = component::Entity::from_raw(0x20);
        let jump = slot_call(49, Call::VectorVector(v, w));
        assert_eq!(jump.vectors, [[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]]);
        let activity = slot_call(58, Call::IntUint(4, 5));
        assert_eq!((activity.int, activity.flags), (4, 5));
        let climb = slot_call(48, Call::VectorVectorEntity(v, w, e));
        assert_eq!((climb.vectors[1], climb.entity), ([4.0, 5.0, 6.0], 0x20));
        let traversable = slot_call(94, Call::EntityInt(None, 1));
        assert_eq!((traversable.entity, traversable.int), (0, 1));
        assert_eq!(slot_call(42, Call::Nothing), SlotCall::at(42));
    }
}
