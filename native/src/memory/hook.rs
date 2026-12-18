//! The hook kit: what every function the engine calls through a vtable of ours, and every
//! vtable pointer we swap on one of its objects, goes through.
//!
//! - `guard`: a hook's body run under `catch_unwind`. A panic must not unwind out of an
//!   `extern "C"` function into the engine's frames (that aborts srcds), so a hook that
//!   panics answers its fallback instead, and its message is kept for `engine.DrainPanicPool()`.
//!   Lua's own errors never reach a hook's frames: every call a hook makes into Lua is a
//!   pcall (engine.rs's `call_*`), so only Rust panics are caught here.
//! - `Swap`: SourceHook's semantics for a vtable pointer: installed only over the vtable it
//!   expects, and put back only while it is still ours, so an object something else has
//!   hooked since, or one the engine has rebuilt, is left as it is.
//! - `Patch`: the same semantics for one word of the engine's own data, where no object of
//!   ours can carry the hook (a class whose objects the engine builds on its stack): the word
//!   is made writable only for the write (`page`).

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
pub(crate) struct Swap {
    /// The vtable it expects to find, and puts back.
    pub(crate) original: usize,
    /// Ours.
    pub(crate) ours: usize,
}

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

/// Makes the word at an address writable (true) or read-only again (false): whether it changed
/// anything, so a word that was writable all along is not made read-only after.
#[cfg(any(test, engine = "linux64"))]
pub(crate) type Protect = unsafe fn(address: usize, writable: bool) -> Result<bool, String>;

/// A word of ours over one of the engine's (a slot of a vtable in its read-only data):
/// `install` puts it there, `restore` puts the original back.
#[cfg(any(test, engine = "linux64"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Patch {
    /// Where the word is.
    pub(crate) at: usize,
    /// The word it expects to find, and puts back.
    pub(crate) original: usize,
    /// Ours.
    pub(crate) ours: usize,
}

#[cfg(any(test, engine = "linux64"))]
impl Patch {
    unsafe fn write(self, from: usize, to: usize, protect: Protect) -> Result<bool, String> {
        let word = self.at as *mut usize;
        if *word != from {
            return Ok(false);
        }
        let opened = protect(self.at, true)?;
        word.write_volatile(to);
        if opened {
            protect(self.at, false)?;
        }
        Ok(true)
    }

    /// Writes ours over the word when it is the original; whether it did.
    ///
    /// # Safety
    /// `at` is a readable, aligned word, and `protect` makes it writable.
    pub(crate) unsafe fn install(self, protect: Protect) -> Result<bool, String> {
        self.write(self.original, self.ours, protect)
    }

    /// Puts the original back when ours is still there; whether it did.
    ///
    /// # Safety
    /// As `install`.
    pub(crate) unsafe fn restore(self, protect: Protect) -> Result<bool, String> {
        self.write(self.ours, self.original, protect)
    }
}

/// Whether the mapping holding `address` is writable, by a process's map as Linux prints it
/// (`/proc/self/maps`: `low-high perms ...` a line); None where no mapping holds it.
#[cfg(any(test, engine = "linux64"))]
fn writable_in(maps: &str, address: usize) -> Option<bool> {
    maps.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let (low, high) = parts.next()?.split_once('-')?;
        let perms = parts.next()?;
        let low = usize::from_str_radix(low, 16).ok()?;
        let high = usize::from_str_radix(high, 16).ok()?;
        (low..high)
            .contains(&address)
            .then(|| perms.as_bytes().get(1) == Some(&b'w'))
    })
}

/// `Protect` for this process's own pages: a page already writable is left alone, a read-only
/// one (server.so's vtables, read-only once relocated) opened for the write and closed after.
///
/// # Safety
/// `address` is in a mapping of this process that nothing else is writing or re-protecting.
#[cfg(engine = "linux64")]
pub(crate) unsafe fn page(address: usize, writable: bool) -> Result<bool, String> {
    use std::ffi::{c_int, c_void};
    extern "C" {
        fn mprotect(addr: *mut c_void, len: usize, prot: c_int) -> c_int;
    }
    /// x86-64 Linux's page, and mprotect's PROT_READ and PROT_WRITE.
    const PAGE: usize = 4096;
    const READ: c_int = 1;
    const WRITE: c_int = 2;
    if writable {
        let maps = std::fs::read_to_string("/proc/self/maps")
            .map_err(|error| format!("this process's map does not read: {error}"))?;
        match writable_in(&maps, address) {
            Some(true) => return Ok(false),
            Some(false) => {}
            None => return Err(format!("no mapping holds {address:#x}")),
        }
    }
    let protection = if writable { READ | WRITE } else { READ };
    if mprotect((address & !(PAGE - 1)) as *mut c_void, PAGE, protection) != 0 {
        return Err(format!(
            "the page of {address:#x} would not be made {}",
            if writable { "writable" } else { "read-only" }
        ));
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    thread_local! {
        static PROTECTED: std::cell::RefCell<Vec<bool>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    unsafe fn read_only(_address: usize, writable: bool) -> Result<bool, String> {
        PROTECTED.with(|calls| calls.borrow_mut().push(writable));
        Ok(true)
    }

    unsafe fn writable_already(_address: usize, writable: bool) -> Result<bool, String> {
        PROTECTED.with(|calls| calls.borrow_mut().push(writable));
        Ok(false)
    }

    unsafe fn sealed(_address: usize, _writable: bool) -> Result<bool, String> {
        Err("sealed".to_owned())
    }

    fn protected() -> Vec<bool> {
        PROTECTED.with(|calls| std::mem::take(&mut *calls.borrow_mut()))
    }

    #[test]
    fn test_patch_install_writes_only_over_the_original() {
        let mut word = 0x10_usize;
        let patch = Patch {
            at: &mut word as *mut usize as usize,
            original: 0x10,
            ours: 0x20,
        };
        // SAFETY: `at` is the local above.
        unsafe {
            assert_eq!(patch.install(read_only), Ok(true));
            assert_eq!(word, 0x20);
            assert_eq!(protected(), vec![true, false]);
            assert_eq!(patch.install(read_only), Ok(false));
            assert_eq!(protected(), Vec::<bool>::new());
        }
    }

    #[test]
    fn test_patch_restore_leaves_a_word_written_since() {
        let mut word = 0x20_usize;
        let patch = Patch {
            at: &mut word as *mut usize as usize,
            original: 0x10,
            ours: 0x20,
        };
        // SAFETY: `at` is the local above.
        unsafe {
            word = 0x30;
            assert_eq!(patch.restore(read_only), Ok(false));
            assert_eq!(word, 0x30);
            word = 0x20;
            assert_eq!(patch.restore(read_only), Ok(true));
            assert_eq!(word, 0x10);
        }
        protected();
    }

    #[test]
    fn test_patch_write_does_not_close_a_word_it_did_not_open() {
        let mut word = 0x10_usize;
        let patch = Patch {
            at: &mut word as *mut usize as usize,
            original: 0x10,
            ours: 0x20,
        };
        // SAFETY: `at` is the local above.
        unsafe {
            assert_eq!(patch.install(writable_already), Ok(true));
        }
        assert_eq!(protected(), vec![true]);
    }

    #[test]
    fn test_patch_install_writes_nothing_where_the_word_stays_sealed() {
        let mut word = 0x10_usize;
        let patch = Patch {
            at: &mut word as *mut usize as usize,
            original: 0x10,
            ours: 0x20,
        };
        // SAFETY: `at` is the local above.
        unsafe {
            assert_eq!(patch.install(sealed), Err("sealed".to_owned()));
        }
        assert_eq!(word, 0x10);
    }

    #[test]
    fn test_writable_in_reads_the_mapping_holding_an_address() {
        let maps = "7f0000000000-7f000158f000 r-xp 00000000 08:01 1 /srv/server.so\n\
                    7f000178f000-7f00019ed000 r--p 0158f000 08:01 1 /srv/server.so\n\
                    7f00019ed000-7f0001cc3000 rw-p 017ed000 08:01 1 /srv/server.so\n";
        assert_eq!(writable_in(maps, 0x7f00_019e_1910), Some(false));
        assert_eq!(writable_in(maps, 0x7f00_019e_d000), Some(true));
        assert_eq!(writable_in(maps, 0x1000), None);
    }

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
