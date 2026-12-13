//! ILocomotion, the soldier's part: the walker a path strategy's model describes (`walker`: the
//! strategies' one formula, its rooms, attributes and lanes' penalty), and that walker as a
//! pricer of NextBot2's paths and of foundation's route search (`path_walker`), pure; its
//! binding is `crate::engine::path_walker_bind`.

pub mod path_walker;
pub mod walker;
