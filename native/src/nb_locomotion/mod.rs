//! ILocomotion: a path's cost (`path_cost`) and computing (`path_compute`, and linux64's parts of
//! it, `path_compute_itanium`) natively, and how a group keeps apart (`group`).

pub mod group;
pub mod path_compute;
#[cfg(any(
    all(windows, target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "x86_64")
))]
pub(crate) mod path_compute_bind;
pub mod path_compute_itanium;
pub mod path_cost;
pub(crate) mod path_cost_bind;
