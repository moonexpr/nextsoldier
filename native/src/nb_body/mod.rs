//! IBody: where a bot's head looks (`look`), what that head reaches in the engine with no Lua
//! in between (`reach`; linux64's reader `reach_itanium`), and a CLuaNextBot's own body in Rust
//! (`nextbot_body`). Which of the things it notices a bot looks at is `nb_attention`'s.

pub mod look;
pub mod nextbot_body;
pub mod reach;
pub mod reach_itanium;
