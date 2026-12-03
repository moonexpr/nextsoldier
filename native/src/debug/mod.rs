//! What a live run checks the engine by: EventProbe, an act noting every hook it hears (the
//! `probe` feature, never shipped), and its `Bind`.

#[cfg(feature = "probe")]
pub mod probe;
#[cfg(all(
    any(
        all(windows, target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "x86_64")
    ),
    feature = "probe"
))]
pub(crate) mod probe_bind;
