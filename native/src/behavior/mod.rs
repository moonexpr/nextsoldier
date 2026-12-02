//! The behaviours implemented in Rust: TF2's NextBot Actions, each a kind the engine
//! runs under a Behavior as it runs a Lua one. Each is an `Act` (`act`), pure: its
//! decisions over its own state and its own port, with no vtable, pointer or Lua stack in
//! it, so it compiles and is tested on any platform. The lifting (hooks in the vtable, the
//! state in the action, the port over Lua and the engine) is `nextbot2_api::lift`'s, once for
//! every act, and each act's `Bind` is `crate::act_bind`'s.
//!
//! A file's name says where it stands: `main_X` is a behaviour stack of its own, and
//! `monitor_X_Y` the high-level controller Y within stack X. A soldier runs two stacks,
//! as L4D2's survivors run their behaviour and their legs:
//!
//! ```text
//! main_nextsoldier   NextSoldier's intention, in place of a bot player's default one
//!   TacticalMonitor (monitor_nextsoldier_tactical)
//!     ScenarioMonitor (monitor_nextsoldier_scenario) > ...   what it is doing
//! main_nextlegs      NextLegs, the stack beside it   who it is with, where it stands
//! main_nextbot       a CLuaNextBot's intention with legs: GMod's own, its legs after it
//! ```

pub use nextbot2_api::act;
#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) mod main_nextbot;
pub mod main_nextlegs;
#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) mod main_nextsoldier;
pub mod monitor_nextsoldier_scenario;
pub mod monitor_nextsoldier_tactical;
#[cfg(feature = "probe")]
pub mod probe;
