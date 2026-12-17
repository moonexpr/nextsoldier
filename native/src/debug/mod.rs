//! What a live run checks the engine by: EventProbe, an act noting every hook it hears (the
//! `probe` feature, never shipped), and its `Bind`; and the path timers, off until a run turns
//! them on; ComponentProbe, a component in Rust a live run installs through
//! `NextBot2Components001` (`engine.ProbeComponent`, the `probe` feature).

pub mod component_probe;
#[cfg(feature = "probe")]
pub mod probe;
#[cfg(all(engine_bound, feature = "probe"))]
pub(crate) mod probe_bind;
pub mod timers;
#[cfg(engine_bound)]
pub(crate) mod timers_bind;
