//! The soldier's acts, each a kind NextBot2's engine runs under a Behavior as it runs a Lua
//! one. Each is an `Act` (`act`, `nextbot2_api`'s), pure: its decisions over its own state and
//! its own port, with no vtable, pointer or Lua stack in it, so it compiles and is tested on
//! any platform. Each act's `Bind` is `crate::engine::act_bind`'s; the lifting is the interface
//! crate's.
//!
//! A file's name says where it stands: `main_X` is a behaviour stack of its own, and
//! `monitor_X_Y` the high-level controller Y within stack X. A soldier runs two stacks, as
//! L4D2's survivors run their behaviour and their legs:
//!
//! ```text
//! (a bot player's intention, NextBot2's main_nextbotplayer)
//!   TacticalMonitor (monitor_nextsoldier_tactical)
//!     ScenarioMonitor (monitor_nextsoldier_scenario) > ...   what it is doing
//! main_nextlegs      NextLegs, the stack beside it   who it is with, where it stands
//! ```

pub use nextbot2_api::nb_intention::act;
pub mod main_nextlegs;
pub mod monitor_nextsoldier_scenario;
pub mod monitor_nextsoldier_tactical;
