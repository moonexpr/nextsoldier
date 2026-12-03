//! Why the binary could not be read: the errors of `image`, `pe`, `elf` and `rtti`.

use thiserror::Error;

/// Why an image, or a class in it, could not be read.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum ImageError {
    /// The bytes are not a PE image: no `PE\0\0` where the DOS header points, or headers cut short.
    #[error("not a PE32+ image")]
    NotPe,
    /// A PE image, but not a PE32+ one.
    #[error("not win64")]
    NotWin64,
    /// The bytes are not a little-endian x86-64 ELF, or its headers are cut short.
    #[error("not a 64-bit ELF")]
    NotElf,
    /// No type information names the class (its decorated or mangled name).
    #[error("{0} is not in the binary")]
    NoClass(&'static str),
    /// More than one type information object names the class: which one is meant is not known.
    #[error("{0} is named by {1} typeinfo objects")]
    AmbiguousClass(&'static str, usize),
}
