//! Linux's object references: `dladdr` names the object an address lies in, `dlopen` with
//! `RTLD_NOLOAD` takes a reference on it (never loading anything), `dlclose` lets it go. Declared
//! by hand (`Dl_info`, the flags), as glibc lays them out on x86-64: no `libc` crate for three
//! calls.

use std::ffi::{c_char, c_int, c_void, CStr};
use thiserror::Error;

/// `RTLD_NOW`: a mode `dlopen` needs one of; nothing is bound by it, as nothing is loaded.
const RTLD_NOW: c_int = 0x2;
/// `RTLD_NOLOAD`: a reference on an object already loaded, or nothing.
const RTLD_NOLOAD: c_int = 0x4;
/// What `pin` asks `dlopen` for: a reference, as Windows' `GetModuleHandleExW` takes one. Not
/// `RTLD_NODELETE` (slice 2 of `addons/nextsoldier/docs/nextbot2-linux-plan.md` named it): glibc
/// would then keep the engine's binary for the process's life, `dlclose` or not, and every map
/// change would reuse it, never a rebuilt one.
const PIN_MODE: c_int = RTLD_NOW | RTLD_NOLOAD;

/// `Dl_info`.
#[repr(C)]
struct ObjectInfo {
    path: *const c_char,
    base: *mut c_void,
    symbol: *const c_char,
    address: *mut c_void,
}

extern "C" {
    fn dladdr(address: *const c_void, info: *mut ObjectInfo) -> c_int;
    fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
    fn dlclose(handle: *mut c_void) -> c_int;
}

/// Why an object could not be held.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum NotPinned {
    /// The address lies in no loaded object.
    #[error("no loaded object holds the address (dladdr)")]
    NoObject,
    /// The object was found, but no reference could be taken on it.
    #[error("{0} is not loaded (dlopen RTLD_NOLOAD)")]
    NotLoaded(String),
}

/// A reference on an object, taken by `pin` and given back once by `unpin`.
#[derive(Debug)]
pub struct PinnedModule {
    handle: *mut c_void,
    /// The object's path, as the loader named it.
    pub path: String,
}

/// Takes a reference on the object `address` lies in, so it stays loaded until `unpin`.
///
/// # Safety
/// `address` lies in a loaded object, or in none.
pub unsafe fn pin(address: usize) -> Result<PinnedModule, NotPinned> {
    let mut info = ObjectInfo {
        path: std::ptr::null(),
        base: std::ptr::null_mut(),
        symbol: std::ptr::null(),
        address: std::ptr::null_mut(),
    };
    // SAFETY: `dladdr` only reads the loader's tables for `address` and writes `info`, which
    // outlives the call.
    if dladdr(address as *const c_void, &mut info) == 0 || info.path.is_null() {
        return Err(NotPinned::NoObject);
    }
    // SAFETY: `info.path` is the loader's C string for an object it holds, alive while it is
    // loaded, which it is: the address lies in it.
    let path = CStr::from_ptr(info.path);
    // SAFETY: with RTLD_NOLOAD nothing is loaded and no constructor runs: an object already
    // loaded under `path` gains a reference, which `unpin` gives back.
    let handle = dlopen(path.as_ptr(), PIN_MODE);
    let path = path.to_string_lossy().into_owned();
    if handle.is_null() {
        return Err(NotPinned::NotLoaded(path));
    }
    Ok(PinnedModule { handle, path })
}

/// Gives back the reference `pin` took.
///
/// # Safety
/// Nothing still runs in or points into the object unless another reference holds it.
pub unsafe fn unpin(module: PinnedModule) {
    // SAFETY: `module.handle` is the reference `pin` took; `PinnedModule` is moved in, so it
    // is released once.
    dlclose(module.handle);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::error::Error;

    /// An address in the C library: `dladdr`'s own.
    fn in_libc() -> usize {
        dladdr as *const () as usize
    }

    #[test]
    fn test_pin_holds_the_object_an_address_lies_in() -> Result<(), Box<dyn Error>> {
        // SAFETY: the C library is loaded for the process's life; the reference is given back.
        let module = unsafe { pin(in_libc()) }?;
        assert!(module.path.ends_with("libc.so.6"), "{}", module.path);
        assert!(!module.handle.is_null());
        // SAFETY: the reference `pin` took, given back once.
        unsafe { unpin(module) };
        Ok(())
    }

    /// Whether `path` is loaded in this process, taking no reference.
    fn is_loaded(path: &CStr) -> bool {
        // SAFETY: with RTLD_NOLOAD nothing is loaded; a reference taken is given straight back.
        unsafe {
            let handle = dlopen(path.as_ptr(), RTLD_NOW | RTLD_NOLOAD);
            if !handle.is_null() {
                dlclose(handle);
            }
            !handle.is_null()
        }
    }

    /// The pin is a reference, as Windows' is: an object loaded by someone else stays while it is
    /// held after they let it go, and goes once it is let go too, so GMod's next load of a rebuilt
    /// engine binary (a map change) finds the new file, not the old one kept for the process's
    /// life. zlib stands for the engine's binary: no test here loads it otherwise.
    #[test]
    fn test_pin_holds_an_object_until_unpinned_then_lets_it_unload() -> Result<(), Box<dyn Error>> {
        let path = c"libz.so.1";
        if is_loaded(path) {
            return Err("libz.so.1 is loaded already: it cannot stand for the engine here".into());
        }
        // SAFETY: zlib's loading runs no code of ours; the reference is given back below.
        let theirs = unsafe { dlopen(path.as_ptr(), RTLD_NOW) };
        if theirs.is_null() {
            return Ok(()); // no zlib on this machine
        }
        extern "C" {
            fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
        }
        // SAFETY: a symbol zlib exports, looked up in the object just loaded.
        let address = unsafe { dlsym(theirs, c"zlibVersion".as_ptr()) } as usize;
        // SAFETY: the address lies in zlib, loaded.
        let pinned = unsafe { pin(address) };
        // SAFETY: the reference `dlopen` took above, given back once.
        unsafe { dlclose(theirs) };
        let pinned = pinned?;
        assert!(is_loaded(path), "held while pinned");
        // SAFETY: nothing of this test runs in or points into zlib.
        unsafe { unpin(pinned) };
        assert!(!is_loaded(path), "unloaded once let go");
        Ok(())
    }

    #[test]
    fn test_pin_refuses_an_address_in_no_object() {
        // SAFETY: the address lies in no object; nothing is read there.
        let refused = unsafe { pin(0x10) }.err();
        assert_eq!(refused, Some(NotPinned::NoObject));
    }
}
