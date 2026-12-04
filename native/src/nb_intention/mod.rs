//! IIntention > Behavior > Action: the engine's own stacks, the root a NextBot adopts
//! (`root`), the kinds of action registered natively (`kinds`), and the acts' interface
//! (`act`, `outcome`, the interface crate's). The acts are TF2's NextBot Actions, each a kind the
//! engine runs under a Behavior as it runs a Lua one. An act is pure (`act`): its decisions
//! over its own state and its own port, with no vtable, pointer or Lua stack in it, so it
//! compiles and is tested on any platform. The lifting (hooks in the vtable, the state in the
//! action, the port over Lua and the engine) is `nextbot2_api::engine::lift`'s, the same for an act of
//! this binary (the probe) as for another's (NextSoldier's monitors and NextLegs, in
//! `gmsv_nextsoldier`, registered through the interface).
//!
//! A file's name says where it stands: `main_X` is a behaviour stack of its own. A bot runs
//! two stacks, as L4D2's survivors run their behaviour and their legs, and the engine runs
//! whatever roots it is given in each:
//!
//! ```text
//! main_nextbotplayer  a bot player's intention, in place of its default one: the main tree,
//!                     the tree beside it, its head (`player.CreateNextBot2`)
//! main_nextbot        a CLuaNextBot's intention with legs: GMod's own, its legs after it
//! ```

pub use nextbot2_api::nb_intention::{act, outcome};
pub mod kinds;
#[cfg(any(
    all(windows, target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "x86_64")
))]
pub(crate) mod main_nextbot;
#[cfg(any(
    all(windows, target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "x86_64")
))]
pub(crate) mod main_nextbotplayer;
pub mod root;
