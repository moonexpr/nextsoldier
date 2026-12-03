//! The hook kit: what every function the engine calls through a vtable of ours, and every
//! vtable pointer we swap on one of its objects, goes through.
//!
//! - `guard`: a hook's body run under `catch_unwind`. A panic must not unwind out of an
//!   `extern "C"` function into the engine's frames (that aborts srcds), so a hook that
//!   panics answers its fallback instead, and its message is kept for `engine.Panics()`.
//!   Lua's own errors never reach a hook's frames: every call a hook makes into Lua is a
//!   pcall (engine.rs's `call_*`), so only Rust panics are caught here.
//! - `Swap`: SourceHook's semantics for a vtable pointer: installed only over the vtable it
//!   expects, and put back only while it is still ours, so an object something else has
//!   hooked since, or one the engine has rebuilt, is left as it is.

use std::any::Any;
use std::fmt::Display;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Mutex;

/// The panics hooks have caught since the last `take_panics`, at most `KEPT`, oldest first.
static PANICS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// How many caught panics are kept; past it, the newest are dropped and counted.
const KEPT: usize = 32;

/// How many panics were caught past `KEPT` and not kept.
static DROPPED: Mutex<usize> = Mutex::new(0);

/// A panic's message, as the standard hook would print it.
fn message(payload: &(dyn Any + Send)) -> String {
    if let Some(text) = payload.downcast_ref::<&str>() {
        (*text).to_owned()
    } else if let Some(text) = payload.downcast_ref::<String>() {
        text.clone()
    } else {
        "a panic with no message".to_owned()
    }
}

fn keep(site: &dyn Display, payload: &(dyn Any + Send)) {
    keep_line(format!("{site}: {}", message(payload)));
}

/// Keeps a caught panic's line as it is: another binary's hook, caught there and handed over
/// through the interface (`keep_panic`).
pub(crate) fn keep_line(line: String) {
    let mut kept = PANICS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if kept.len() < KEPT {
        kept.push(line);
    } else {
        *DROPPED
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) += 1;
    }
}

/// Runs a hook's body; a panic in it is kept (with `site`, the hook's name, formatted only
/// then) and what `fallback` makes answered in its place (it runs only then, so it may write
/// the result the engine reads, as the body would have).
pub(crate) fn guard<R>(
    site: impl Display,
    body: impl FnOnce() -> R,
    fallback: impl FnOnce() -> R,
) -> R {
    match catch_unwind(AssertUnwindSafe(body)) {
        Ok(value) => value,
        Err(payload) => {
            keep(&site, payload.as_ref());
            fallback()
        }
    }
}

/// The panics caught since the last call, oldest first, and how many more were dropped;
/// both cleared.
pub(crate) fn take_panics() -> (Vec<String>, usize) {
    let mut kept = PANICS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut dropped = DROPPED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    (std::mem::take(&mut *kept), std::mem::take(&mut *dropped))
}

/// A vtable pointer of ours over an object's: `install` puts it there, `restore` puts the
/// original back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// Only win64's bot players and legs swap a vtable yet; linux64 binds them in slices 2 and 5 of
// `docs/nextbot2-linux-plan.md`.
#[cfg_attr(target_os = "linux", allow(dead_code))]
pub(crate) struct Swap {
    /// The vtable it expects to find, and puts back.
    pub(crate) original: usize,
    /// Ours.
    pub(crate) ours: usize,
}

#[cfg_attr(target_os = "linux", allow(dead_code))]
impl Swap {
    /// Installs ours over `object`'s vtable when it is the original; whether it did.
    ///
    /// # Safety
    /// `object` is a live polymorphic object, its first word its vtable pointer.
    pub(crate) unsafe fn install(self, object: usize) -> bool {
        let slot = object as *mut usize;
        if *slot != self.original {
            return false;
        }
        *slot = self.ours;
        true
    }

    /// Puts the original back on `object` when ours is still there; whether it did.
    ///
    /// # Safety
    /// As `install`.
    pub(crate) unsafe fn restore(self, object: usize) -> bool {
        let slot = object as *mut usize;
        if *slot != self.ours {
            return false;
        }
        *slot = self.original;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_guard_answers_the_fallback_and_keeps_the_panic() {
        take_panics();
        let answer = guard(
            "test_hook",
            || -> i32 { panic!("an index out of range") },
            || 7,
        );
        assert_eq!(answer, 7);
        let (kept, dropped) = take_panics();
        assert_eq!(kept, vec!["test_hook: an index out of range".to_owned()]);
        assert_eq!(dropped, 0);
        assert_eq!(guard("test_hook", || 3, || 0), 3);
        assert!(take_panics().0.is_empty());
    }

    #[test]
    fn test_swap_installs_only_over_the_original_and_restores_only_its_own() {
        let mut object: [usize; 2] = [0x1000, 42];
        let address = object.as_mut_ptr() as usize;
        let swap = Swap {
            original: 0x1000,
            ours: 0x2000,
        };
        unsafe {
            assert!(swap.install(address));
            assert_eq!(object[0], 0x2000);
            assert!(!swap.install(address), "not over itself");
            assert!(swap.restore(address));
            assert_eq!(object[0], 0x1000);
            object[0] = 0x3000;
            assert!(
                !swap.restore(address),
                "something else's since: left as it is"
            );
            assert_eq!(object[0], 0x3000);
            assert!(
                !swap.install(address),
                "not over a vtable it does not expect"
            );
        }
        assert_eq!(object[1], 42);
    }
}
