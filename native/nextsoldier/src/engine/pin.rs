//! The engine's binary held loaded while this one is: the engine's hooks and vtables point into
//! both, and GMod may unload `gmsv_nextbot2` before closing this, so this binary takes its own
//! reference on the engine's module (found by an address in it, never by a name of ours) and lets it
//! go only after closing the engine (`open::gmod13_close`).

use nextbot2_api::engine::interface::Engine;
use std::ffi::c_void;
use std::ptr::null_mut;

/// A reference on the module an address lies in, as each system's loader counts them.
#[cfg(windows)]
mod os {
    use std::ffi::c_void;
    use std::ptr::null_mut;

    /// GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS: the module is named by an address inside it.
    const FROM_ADDRESS: u32 = 0x4;

    extern "system" {
        fn GetModuleHandleExW(flags: u32, name: *const u16, module: *mut *mut c_void) -> i32;
        fn FreeLibrary(module: *mut c_void) -> i32;
    }

    /// What could not be done, for the refusal.
    pub(super) const CALL: &str = "GetModuleHandleExW";

    /// A reference on the module `address` lies in; null when it is in none.
    pub(super) unsafe fn hold(address: *const c_void) -> *mut c_void {
        let mut module = null_mut();
        // SAFETY: with FROM_ADDRESS, `name` is read as an address inside a module, not a
        // string, and without GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT the call takes a
        // reference.
        if GetModuleHandleExW(FROM_ADDRESS, address.cast(), &mut module) == 0 {
            return null_mut();
        }
        module
    }

    /// Gives back a reference `hold` took.
    pub(super) unsafe fn release(module: *mut c_void) {
        FreeLibrary(module);
    }
}

#[cfg(unix)]
mod os {
    use std::ffi::{c_char, c_int, c_void};
    use std::ptr::null_mut;

    /// glibc's Dl_info.
    #[repr(C)]
    struct Info {
        file: *const c_char,
        base: *mut c_void,
        symbol: *const c_char,
        address: *mut c_void,
    }

    const RTLD_LAZY: c_int = 0x1;
    /// Only a library already loaded: its count goes up, nothing is loaded.
    const RTLD_NOLOAD: c_int = 0x4;

    extern "C" {
        fn dladdr(address: *const c_void, info: *mut Info) -> c_int;
        fn dlopen(file: *const c_char, flags: c_int) -> *mut c_void;
        fn dlclose(handle: *mut c_void) -> c_int;
    }

    /// What could not be done, for the refusal.
    pub(super) const CALL: &str = "dladdr, dlopen";

    /// A reference on the module `address` lies in; null when it is in none.
    pub(super) unsafe fn hold(address: *const c_void) -> *mut c_void {
        let mut info = Info {
            file: null_mut(),
            base: null_mut(),
            symbol: null_mut(),
            address: null_mut(),
        };
        // SAFETY: dladdr fills `info` for an address in a loaded object and reads nothing
        // through it; the path it gives is the loader's own, of an object that is loaded, so
        // RTLD_NOLOAD finds that object and counts a reference on it.
        if dladdr(address, &mut info) == 0 || info.file.is_null() {
            return null_mut();
        }
        dlopen(info.file, RTLD_LAZY | RTLD_NOLOAD)
    }

    /// Gives back a reference `hold` took.
    pub(super) unsafe fn release(module: *mut c_void) {
        dlclose(module);
    }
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
    // SAFETY: the interface lies in the engine's binary, which is loaded (it published it).
    let module = os::hold((engine as *const Engine).cast());
    if module.is_null() {
        return Err(format!(
            "could not hold NextBot2's engine binary loaded ({})",
            os::CALL
        ));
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
        os::release(module);
    }
}
