//! The platform's own calls: holding the engine's binary loaded while this one is. One module a
//! platform, each with `pin` (a reference on the module an address lies in), `unpin` and
//! `PinnedModule`, re-exported here as the host's.

#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(windows)]
pub mod windows;

#[cfg(target_os = "linux")]
pub use linux::{pin, unpin, PinnedModule};
#[cfg(windows)]
pub use windows::{pin, unpin, PinnedModule};
