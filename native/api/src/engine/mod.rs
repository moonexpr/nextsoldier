//! The engine's interfaces: the versioned #[repr(C)] table a binary finds in Lua's registry
//! (`interface`), the lifting of every act over it (`lift`), and the table that installs a
//! component written in Rust as a bot player's locomotion, body or vision (`components`).

pub mod components;
pub mod interface;
pub mod lift;
