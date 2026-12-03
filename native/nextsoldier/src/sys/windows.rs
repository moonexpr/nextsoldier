//! Windows' module references: `GetModuleHandleExW` takes one on the module an address lies in,
//! `FreeLibrary` lets it go.

use std::ffi::c_void;
use thiserror::Error;

/// GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS: the module is named by an address inside it.
const FROM_ADDRESS: u32 = 0x4;

extern "system" {
    fn GetModuleHandleExW(flags: u32, name: *const u16, module: *mut *mut c_void) -> i32;
    fn FreeLibrary(module: *mut c_void) -> i32;
}

/// Why a module could not be held.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
#[error("no module could be held at the address (GetModuleHandleExW)")]
pub struct NotPinned;

/// A reference on a module, taken by `pin` and given back once by `unpin`.
#[derive(Debug)]
pub struct PinnedModule(*mut c_void);

/// Takes a reference on the module `address` lies in, so it stays loaded until `unpin`.
///
/// # Safety
/// `address` lies in a loaded module.
pub unsafe fn pin(address: usize) -> Result<PinnedModule, NotPinned> {
    let mut module = std::ptr::null_mut();
    // SAFETY: with FROM_ADDRESS, `name` is read as an address inside a module, not a string;
    // the caller says it lies in a loaded one, and without
    // GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT the call takes a reference.
    if GetModuleHandleExW(FROM_ADDRESS, address as *const u16, &mut module) == 0 || module.is_null()
    {
        return Err(NotPinned);
    }
    Ok(PinnedModule(module))
}

/// Gives back the reference `pin` took.
///
/// # Safety
/// Nothing still runs in or points into the module unless another reference holds it.
pub unsafe fn unpin(module: PinnedModule) {
    // SAFETY: `module.0` is the reference `pin` took; `PinnedModule` is moved in, so it is
    // released once.
    FreeLibrary(module.0);
}
