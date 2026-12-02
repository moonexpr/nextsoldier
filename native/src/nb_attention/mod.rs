//! IAttention: which of the things a bot notices it looks at, between `nb_vision` (what it sees
//! and notices) and `nb_body` (the head that turns). Valve's NextBot defines the interface
//! (`NextBotAttentionInterface.h`: `AttendTo`, `Disregard`, `IsAwareOf`, `GetAwareDuration`,
//! significance from BORING to IRRESISTIBLE, and the events it hears) but never wired it in:
//! `INextBot` has no attention component, and GMod's server.dll none to bind. This is ours,
//! not a binding to the engine's: requests with lifetimes arbitrated into one focus
//! (`attention`), published to Lua at `nextbot2.body.attention` (`attention_bind`).

pub mod attention;
pub mod attention_bind;
