//! The engine's interface: the versioned #[repr(C)] table a binary finds in Lua's registry
//! (`interface`), and the lifting of every act over it (`lift`).

pub mod interface;
pub mod lift;
