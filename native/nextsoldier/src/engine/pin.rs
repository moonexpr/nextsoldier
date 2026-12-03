//! The engine's binary held loaded while this one is: the engine's hooks and vtables point into
//! both, and GMod may unload `gmsv_nextbot2` before closing this, so this binary takes its own
//! reference on the engine's module (by an address in it, never by its file name) and lets it
//! go only after closing the engine (`open::gmod13_close`).

use crate::sys::windows::{self, PinnedModule};
use nextbot2_api::engine::interface::Engine;

/// The engine's module, while this binary holds it.
static mut PINNED: Option<PinnedModule> = None;

/// Holds the module `engine` lies in loaded until `unpin`; or why it could not.
///
/// # Safety
/// Lua's one thread; `engine` is the interface the engine's binary published.
pub(crate) unsafe fn pin(engine: &Engine) -> Result<(), String> {
    if (*std::ptr::addr_of!(PINNED)).is_some() {
        return Ok(());
    }
    // the interface lies in the engine's binary, which is loaded: it published it
    let module = windows::pin(engine as *const Engine as usize)
        .map_err(|e| format!("could not hold NextBot2's engine binary loaded: {e}"))?;
    *std::ptr::addr_of_mut!(PINNED) = Some(module);
    Ok(())
}

/// Lets the engine's module go, once this binary has closed the engine.
///
/// # Safety
/// Lua's one thread, after the engine's `close`.
pub(crate) unsafe fn unpin() {
    if let Some(module) = (*std::ptr::addr_of_mut!(PINNED)).take() {
        windows::unpin(module);
    }
}
