//! The engine's binary held loaded while this one is: the engine's hooks and vtables point into
//! both, and GMod may unload `gmsv_nextbot2` before closing this, so this binary takes its own
//! reference on the engine's module (by an address in it, never by its file name) and lets it
//! go only after closing the engine (`open::gmod13_close`).

use nextbot2_api::engine::interface::Engine;
use std::ffi::c_void;
use std::ptr::null_mut;

/// GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS: the module is named by an address inside it.
const FROM_ADDRESS: u32 = 0x4;

extern "system" {
    fn GetModuleHandleExW(flags: u32, name: *const u16, module: *mut *mut c_void) -> i32;
    fn FreeLibrary(module: *mut c_void) -> i32;
}

/// The engine's module, while this binary holds it.
static mut PINNED: *mut c_void = null_mut();

/// Holds the module `engine` lies in loaded until `unpin`; or why it could not.
///
/// # Safety
/// Lua's one thread; `engine` is the interface the engine's binary published.
pub(crate) unsafe fn pin(engine: &Engine) -> Result<(), String> {
    if !(*std::ptr::addr_of!(PINNED)).is_null() {
        return Ok(());
    }
    let mut module = null_mut();
    // SAFETY: with FROM_ADDRESS, `name` is read as an address inside a module, not a string;
    // the interface lies in the engine's binary, which is loaded (it published it), and
    // without GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT the call takes a reference.
    let address = (engine as *const Engine).cast::<u16>();
    if GetModuleHandleExW(FROM_ADDRESS, address, &mut module) == 0 || module.is_null() {
        return Err("could not hold NextBot2's engine binary loaded (GetModuleHandleExW)".into());
    }
    *std::ptr::addr_of_mut!(PINNED) = module;
    Ok(())
}

/// Lets the engine's module go, once this binary has closed the engine.
///
/// # Safety
/// Lua's one thread, after the engine's `close`.
pub(crate) unsafe fn unpin() {
    let module = std::mem::replace(&mut *std::ptr::addr_of_mut!(PINNED), null_mut());
    if !module.is_null() {
        // SAFETY: `module` is the reference `pin` took, released once.
        FreeLibrary(module);
    }
}
