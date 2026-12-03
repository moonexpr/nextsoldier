//! An Action<CLuaNextBot> as the server lays it out (`action`), its slots by ABI (`abi`), and
//! where each hook an act may answer sits in its vtables (`act_layout`).

pub mod abi;
pub mod act_layout;
pub mod action;
