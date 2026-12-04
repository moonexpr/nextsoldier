//! Why the binary could not be read: the errors of `image`, `pe`, `elf` and `rtti`, and of the
//! readers of what it lays out (`datamap`).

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

/// Why a class's field could not be read from the server's datamaps (`datamap`).
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum LayoutError {
    /// No datamap names the class.
    #[error("no datamap names {0}")]
    NoDatamap(String),
    /// A datamap names the class, but no code read fills in its fields (or more than one does,
    /// differently).
    #[error("{0}'s datamap is filled by no code read")]
    Unfilled(String),
    /// The class's datamap does not start with the empty entry its declaration begins with: its
    /// entries are not where, or not as large as, the reader takes them to be.
    #[error("{0}'s datamap does not begin as a datamap does")]
    NotEntries(String),
    /// The class's datamap has no entry of the name.
    #[error("{class}'s datamap has no {name}")]
    NoField {
        /// The class.
        class: String,
        /// The field.
        name: String,
    },
    /// The class's entry of the name is of another type than the reader expects.
    #[error("{class}'s {name} is of field type {found}, not {wanted}")]
    WrongType {
        /// The class.
        class: String,
        /// The field.
        name: String,
        /// The type its entry has (a `fieldtype_t`).
        found: i32,
        /// The type expected.
        wanted: i32,
    },
    /// The class's datamap names the field more than once, at different offsets.
    #[error("{class}'s datamap names {name} at {offsets:x?}")]
    Ambiguous {
        /// The class.
        class: String,
        /// The field.
        name: String,
        /// Every offset an entry of the name gives.
        offsets: Vec<i32>,
    },
}
