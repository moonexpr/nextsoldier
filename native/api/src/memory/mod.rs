//! An Action<CLuaNextBot> as server.dll lays it out (`action`), and where each hook an act may
//! answer sits in its vtables (`action_layout`); the engine's two builds, side by side (`platform`).

pub mod action;
pub mod action_layout;
pub mod platform;

/// The reader build.rs makes `layout.toml` the constants with, here for its tests.
#[cfg(test)]
#[path = "../../../layout/generate.rs"]
mod layout_file;
