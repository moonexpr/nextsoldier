//! `nextbot2_api`: what NextBot2's engine (`gmsv_nextbot2`) and a binary adding kinds of
//! action to it (`gmsv_nextsoldier`) share. The `#[repr(C)]` interface table the engine fills
//! and hands over (`interface`), an Action's layout (`action`), the `Act` trait a kind is
//! written as and the lifting that answers its hooks in the engine's vtables (`act`,
//! `act_layout`, `lift`), and the values they pass (`types`, `outcome`). It holds no engine
//! state: its one static is the pointer to the interface, one per binary that links it.

pub mod act;
pub mod act_layout;
pub mod action;
pub mod interface;
pub mod lift;
pub mod outcome;
pub mod types;
