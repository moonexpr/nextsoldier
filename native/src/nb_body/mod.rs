//! IBody: where a bot's head looks (`look`, `attention`), what that head reaches in the
//! engine with no Lua in between (`reach`), and a CLuaNextBot's own body in Rust
//! (`nextbot_body`).

pub mod attention;
pub mod attention_bind;
pub mod look;
pub mod nextbot_body;
pub mod reach;
