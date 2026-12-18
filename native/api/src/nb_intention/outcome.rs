//! What an action tells the engine, as a value: a result can only hand the engine an
//! action that exists and a reason that lives as long as the engine holds it. The
//! engine's own ActionResult and EventResult are made from it, in one place.

use crate::memory::action::{Action, ActionResult, EventResult, CHANGE_TO, CONTINUE, SUSPEND_FOR};
use std::ffi::{c_char, CStr};
use std::ptr::{null_mut, NonNull};

/// ActionResultType's DONE, which no native kind answers yet.
const DONE: i32 = 3;

/// Why an action answered as it did: text the engine keeps by pointer, for good.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(transparent)]
pub struct Reason(*const c_char);

impl Reason {
    /// No reason.
    pub const NONE: Reason = Reason(std::ptr::null());

    /// The reason `text` gives.
    pub const fn of(text: &'static CStr) -> Self {
        Reason(text.as_ptr())
    }

    /// The reason at `text`, which the engine keeps for good (an interned one), or none for null.
    ///
    /// # Safety
    /// `text` is null or a NUL-terminated string that lives as long as the program.
    pub const unsafe fn from_raw(text: *const c_char) -> Self {
        Reason(text)
    }

    /// Its text, or None for no reason.
    pub fn text(self) -> Option<&'static CStr> {
        // SAFETY: a Reason is made only from a 'static CStr, or is null.
        (!self.0.is_null()).then(|| unsafe { CStr::from_ptr(self.0) })
    }
}

/// An action made for the engine to run: never null.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Made(NonNull<Action>);

impl Made {
    /// None for a null action: nothing was made.
    pub fn new(action: *mut Action) -> Option<Self> {
        NonNull::new(action).map(Made)
    }

    /// The action, for an engine slot that answers with one.
    pub fn as_ptr(self) -> *mut Action {
        self.0.as_ptr()
    }
}

/// NextBotBehavior.h's ActionResultType, each with what it needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Continue,
    ChangeTo(Made, Reason),
    SuspendFor(Made, Reason),
    Done(Reason),
}

impl Outcome {
    /// A result as Lua or a hook spells it: a kind needing an action it lacks, or a
    /// kind the engine has no meaning for, continues.
    pub fn decode(kind: i32, action: Option<Made>, reason: Reason) -> Self {
        match (kind, action) {
            (CHANGE_TO, Some(made)) => Outcome::ChangeTo(made, reason),
            (SUSPEND_FOR, Some(made)) => Outcome::SuspendFor(made, reason),
            (DONE, _) => Outcome::Done(reason),
            _ => Outcome::Continue,
        }
    }

    /// The action this result has the engine start, and why: a change's or a suspension's.
    pub fn entering(self) -> Option<(Made, Reason)> {
        match self {
            Outcome::ChangeTo(made, reason) | Outcome::SuspendFor(made, reason) => {
                Some((made, reason))
            }
            Outcome::Done(_) | Outcome::Continue => None,
        }
    }

    /// Why the action answering this leaves (ends, or is suspended), when it does.
    pub fn leaving(self) -> Option<Reason> {
        match self {
            Outcome::ChangeTo(_, reason)
            | Outcome::SuspendFor(_, reason)
            | Outcome::Done(reason) => Some(reason),
            Outcome::Continue => None,
        }
    }

    /// Whether a result of `kind` hands the engine an action: only then is one made.
    pub fn needs_action(kind: i32) -> bool {
        kind == CHANGE_TO || kind == SUSPEND_FOR
    }

    fn parts(self) -> (i32, *mut Action, *const c_char) {
        match self {
            Outcome::Continue => (CONTINUE, null_mut(), Reason::NONE.0),
            Outcome::ChangeTo(made, reason) => (CHANGE_TO, made.0.as_ptr(), reason.0),
            Outcome::SuspendFor(made, reason) => (SUSPEND_FOR, made.0.as_ptr(), reason.0),
            Outcome::Done(reason) => (DONE, null_mut(), reason.0),
        }
    }

    pub fn action_result(self) -> ActionResult {
        let (kind, action, reason) = self.parts();
        ActionResult {
            kind,
            action,
            reason,
        }
    }

    /// As an event's answer, at `priority` (RESULT_TRY and up).
    pub fn event_result(self, priority: i32) -> EventResult {
        let (kind, action, reason) = self.parts();
        EventResult {
            kind,
            action,
            reason,
            priority,
        }
    }
}

/// The action `this` started from, as engine.SetActionObserver tells it: the engine's `prior`, or null
/// for a first start, where the engine hands an action itself as its prior.
pub fn started_from(this: *mut Action, prior: *mut Action) -> *mut Action {
    if prior == this {
        null_mut()
    } else {
        prior
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::action::RESULT_TRY;

    fn made() -> Made {
        Made::new(NonNull::<Action>::dangling().as_ptr()).expect("not null")
    }

    #[test]
    fn test_made_new_refuses_null() {
        assert_eq!(Made::new(null_mut()), None);
    }

    #[test]
    fn test_decode_suspend_without_an_action_continues() {
        let reason = Reason::of(c"cover");
        assert_eq!(
            Outcome::decode(SUSPEND_FOR, None, reason),
            Outcome::Continue
        );
        assert_eq!(Outcome::decode(CHANGE_TO, None, reason), Outcome::Continue);
    }

    #[test]
    fn test_decode_keeps_each_kind_with_what_it_needs() {
        let (m, r) = (made(), Reason::of(c"next"));
        assert_eq!(Outcome::decode(CONTINUE, Some(m), r), Outcome::Continue);
        assert_eq!(
            Outcome::decode(CHANGE_TO, Some(m), r),
            Outcome::ChangeTo(m, r)
        );
        assert_eq!(
            Outcome::decode(SUSPEND_FOR, Some(m), r),
            Outcome::SuspendFor(m, r)
        );
        assert_eq!(Outcome::decode(DONE, None, r), Outcome::Done(r));
    }

    #[test]
    fn test_decode_done_drops_an_action_it_was_given() {
        let r = Reason::of(c"uncovered");
        assert_eq!(Outcome::decode(DONE, Some(made()), r), Outcome::Done(r));
    }

    #[test]
    fn test_decode_an_unknown_kind_continues() {
        assert_eq!(
            Outcome::decode(7, Some(made()), Reason::NONE),
            Outcome::Continue
        );
        assert_eq!(Outcome::decode(-1, None, Reason::NONE), Outcome::Continue);
    }

    #[test]
    fn test_needs_action_only_for_change_and_suspend() {
        assert!(Outcome::needs_action(crate::memory::action::CHANGE_TO));
        assert!(Outcome::needs_action(crate::memory::action::SUSPEND_FOR));
        assert!(!Outcome::needs_action(crate::memory::action::CONTINUE));
        assert!(!Outcome::needs_action(3));
        assert!(!Outcome::needs_action(7));
    }

    #[test]
    fn test_action_result_spells_each_kind() {
        let (m, r) = (made(), Reason::of(c"cover"));
        let suspend = Outcome::SuspendFor(m, r).action_result();
        assert_eq!(suspend.kind, SUSPEND_FOR);
        assert_eq!(suspend.action, m.0.as_ptr());
        assert_eq!(suspend.reason, c"cover".as_ptr());
        let done = Outcome::Done(r).action_result();
        assert_eq!((done.kind, done.action), (DONE, null_mut()));
        let continuing = Outcome::Continue.action_result();
        assert_eq!((continuing.kind, continuing.action), (CONTINUE, null_mut()));
        assert!(continuing.reason.is_null());
    }

    #[test]
    fn test_entering_is_the_made_action_and_its_reason() {
        let (m, r) = (made(), Reason::of(c"hurt"));
        assert_eq!(Outcome::ChangeTo(m, r).entering(), Some((m, r)));
        assert_eq!(Outcome::SuspendFor(m, r).entering(), Some((m, r)));
        assert_eq!(Outcome::Done(r).entering(), None);
        assert_eq!(Outcome::Continue.entering(), None);
    }

    #[test]
    fn test_leaving_is_the_reason_of_any_result_but_continue() {
        let (m, r) = (made(), Reason::of(c"done here"));
        assert_eq!(Outcome::ChangeTo(m, r).leaving(), Some(r));
        assert_eq!(Outcome::SuspendFor(m, r).leaving(), Some(r));
        assert_eq!(Outcome::Done(r).leaving(), Some(r));
        assert_eq!(Outcome::Continue.leaving(), None);
    }

    #[test]
    fn test_reason_text_is_none_for_no_reason() {
        assert_eq!(Reason::NONE.text(), None);
        assert_eq!(Reason::of(c"cover").text(), Some(c"cover"));
    }

    #[test]
    fn test_event_result_carries_its_priority() {
        let (m, r) = (made(), Reason::of(c"ow"));
        let hurt = Outcome::ChangeTo(m, r).event_result(2);
        assert_eq!(
            (hurt.kind, hurt.action, hurt.priority),
            (CHANGE_TO, m.0.as_ptr(), 2)
        );
        assert_eq!(
            Outcome::Continue.event_result(RESULT_TRY).priority,
            RESULT_TRY
        );
    }

    #[test]
    fn test_started_from_is_none_for_a_first_start() {
        let this = NonNull::<Action>::dangling().as_ptr();
        assert!(
            started_from(this, this).is_null(),
            "the engine hands a first action itself"
        );
        assert!(started_from(this, null_mut()).is_null(), "or nothing");
    }

    #[test]
    fn test_started_from_is_the_action_before() {
        let mut actions = [0u8; 2];
        let this = actions.as_mut_ptr().cast::<Action>();
        let before = actions[1..].as_mut_ptr().cast::<Action>();
        assert_eq!(started_from(this, before), before);
    }
}
