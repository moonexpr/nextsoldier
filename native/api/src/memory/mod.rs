//! An Action<CLuaNextBot> as server.dll lays it out (`action`), and where each hook an act may
//! answer sits in its vtables (`act_layout`); the engine's two builds, side by side (`platform`).

pub mod act_layout;
pub mod action;
pub mod platform;
