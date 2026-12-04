//! The binary as it is laid out, and the FFI over it: the engine's objects' fields and slots
//! (`layout`, `action_layout`, `area_layout`, `actor_layout`, `datamap`, the engine binary's
//! interfaces (`engine_layout`), and the interface's `action`,
//! `act_layout`), what differs by C++ ABI (`abi`), a loaded binary's bytes whatever its format
//! (`image`) as a PE (`pe`) or an ELF (`elf`) makes them, its classes by their type information
//! (`rtti`), GMod's Lua methods in linux64's server.so (`lua_itanium`), why it could not be read
//! (`error`), the instructions looked for (`x86`), and the hook kit every vtable of ours goes
//! through (`hook`).

pub mod abi;
#[cfg(test)]
mod act_layout_binary;
pub mod action_layout;
pub mod actor_layout;
pub mod area_layout;
pub mod datamap;
pub mod elf;
pub mod engine_layout;
pub mod error;
// only the bound builds (win64, linux64) hook the engine; others compile it for its tests
#[cfg_attr(
    not(any(
        all(windows, target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "x86_64")
    )),
    allow(dead_code)
)]
pub(crate) mod hook;
pub mod image;
pub mod layout;
pub mod lua_itanium;
pub mod pe;
pub mod rtti;
pub mod x86;

pub use nextbot2_api::memory::{act_layout, action};
