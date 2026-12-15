//! What a live run checks the engine by: EventProbe, an act noting every hook it hears (the
//! `probe` feature, never shipped), and its `Bind`; and the path timers, off until a run turns
//! them on.

#[cfg(feature = "probe")]
pub mod probe;
#[cfg(all(engine_bound, feature = "probe"))]
pub(crate) mod probe_bind;
pub mod timers;
#[cfg(engine_bound)]
pub(crate) mod timers_bind;
