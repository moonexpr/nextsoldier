//! The platform's own calls, the only unsafe code that reaches outside the process's Lua and the
//! engine's objects: a loaded module's mapped bytes and its exported symbols. One module a
//! platform; the binding calls them by what they answer, never by the system's names.

#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(windows)]
pub mod windows;

use thiserror::Error;

/// Why a module could not be read or a symbol found in it.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum ModuleError {
    /// The process has no module by this file name.
    #[error("{0} is not loaded")]
    NotLoaded(String),
    /// More than one loaded object goes by this file name: their paths.
    #[error("{name} is loaded more than once: {paths}", name = .0, paths = .1.join(", "))]
    Ambiguous(String, Vec<String>),
    /// The module exports no symbol by this name.
    #[error("{0} has no {1}")]
    NoSymbol(String, String),
}
