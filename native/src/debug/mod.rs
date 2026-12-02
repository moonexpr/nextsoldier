//! What a live run checks the engine by: EventProbe, an act noting every hook it hears (the
//! `probe` feature, never shipped), and its `Bind`.

#[cfg(feature = "probe")]
pub mod probe;
#[cfg(all(windows, target_arch = "x86_64", feature = "probe"))]
pub(crate) mod probe_bind;
