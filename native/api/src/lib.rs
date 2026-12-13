//! `nextbot2_api`: what NextBot2's engine (`gmsv_nextbot2`) and a binary adding kinds of
//! action to it (`gmsv_nextsoldier`) share. It holds no engine state: its one static is the
//! pointer to the interface, one per binary that links it. Its modules, by what they are
//! about:
//!
//! ```text
//! nb_intention  the acts a kind is written as (`act`) and what they tell the engine (`outcome`)
//! memory        an Action's layout (`action`) and where each hook sits in its vtables (`action_layout`)
//! engine        the #[repr(C)] interface table (`interface`) and the lifting over it (`lift`)
//! utils         the values the engine passes (`types`)
//! ```

pub mod engine;
pub mod memory;
pub mod nb_intention;
pub mod utils;
