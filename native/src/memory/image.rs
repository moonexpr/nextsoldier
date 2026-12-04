//! A loaded binary's bytes, whatever its format: the parts it is mapped as (a PE's sections, an
//! ELF's segments or sections), each at its RVA, and what can be read from them without knowing
//! the compiler: words, vtables' slots, code, the pointers to an address, strings. `pe` and `elf`
//! make one from a file or a mapped module; `rtti` finds classes in it by their compiler's type
//! information. Reads stay inside a part: the gaps between them (an ELF's two `PT_LOAD`s) are
//! never touched.

use std::borrow::Cow;

/// One part of a loaded binary: where it sits (an RVA, from the image's base) and what it may hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Segment {
    /// Where it starts, from the image's base.
    pub rva: usize,
    /// How far it runs as loaded; its bytes may be fewer (a file's), never more.
    pub size: usize,
    /// It holds code: a vtable's slots point into such parts.
    pub executable: bool,
    /// It may be written once loaded: where statics (an entity list) live.
    pub writable: bool,
}

impl Segment {
    fn holds(&self, rva: usize) -> bool {
        (self.rva..self.rva + self.size).contains(&rva)
    }
}

/// A binary's parts as loaded: its own (`Borrowed`) or, where a reader had to resolve
/// relocations in a file, a copy (`Owned`).
pub struct Image<'a> {
    /// What its absolute pointers are relative to: the module's address once mapped, or the file's
    /// preferred base (0 for an ELF read from its file).
    pub base: u64,
    parts: Vec<(Segment, Cow<'a, [u8]>)>,
}

/// The little-endian word at `at` in `bytes`.
pub(crate) fn u64_at(bytes: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(bytes.get(at..at + 8)?.try_into().ok()?))
}

impl<'a> Image<'a> {
    /// The image whose parts are `parts`, each segment with its bytes, at `base`.
    pub fn new(base: u64, parts: Vec<(Segment, &'a [u8])>) -> Image<'a> {
        Image {
            base,
            parts: parts
                .into_iter()
                .map(|(segment, bytes)| (segment, Cow::Borrowed(bytes)))
                .collect(),
        }
    }

    /// As `new`, from parts some of which are copies a reader changed.
    pub(crate) fn from_parts(base: u64, parts: Vec<(Segment, Cow<'a, [u8]>)>) -> Image<'a> {
        Image { base, parts }
    }

    /// Its parts, in the order they were given.
    pub fn segments(&self) -> impl Iterator<Item = &Segment> {
        self.parts.iter().map(|(segment, _)| segment)
    }

    /// The parts that hold no code: where vtables, type information and statics are.
    pub(crate) fn data(&self) -> impl Iterator<Item = (&Segment, &[u8])> {
        self.parts
            .iter()
            .filter(|(segment, _)| !segment.executable)
            .map(|(segment, bytes)| (segment, bytes.as_ref()))
    }

    /// Every part, with its bytes.
    pub(crate) fn all(&self) -> impl Iterator<Item = (&Segment, &[u8])> {
        self.parts
            .iter()
            .map(|(segment, bytes)| (segment, bytes.as_ref()))
    }

    /// The bytes from `rva` to the end of the part holding it.
    fn from(&self, rva: usize) -> Option<&[u8]> {
        let (segment, bytes) = self.parts.iter().find(|(s, _)| s.holds(rva))?;
        bytes.get(rva - segment.rva..)
    }

    /// The little-endian word at `rva`.
    pub fn word(&self, rva: usize) -> Option<u64> {
        u64_at(self.from(rva)?, 0)
    }

    /// The slots of the vtable at `rva`, as RVAs, up to the first not in code.
    pub fn slots(&self, rva: usize) -> Vec<usize> {
        let mut found = Vec::new();
        while let Some(value) = self.word(rva + 8 * found.len()) {
            let target = value.wrapping_sub(self.base) as usize;
            if !self.is_code(target) {
                break;
            }
            found.push(target);
        }
        found
    }

    /// The `len` bytes at `rva`, for checking what a function does; None unless all are loaded.
    pub fn code(&self, rva: usize, len: usize) -> Option<&[u8]> {
        self.from(rva)?.get(..len)
    }

    /// At most `len` bytes at `rva`: as many as its part holds.
    pub fn code_upto(&self, rva: usize, len: usize) -> Option<&[u8]> {
        let bytes = self.from(rva)?;
        Some(&bytes[..len.min(bytes.len())])
    }

    /// Whether `rva` lies in a part holding code.
    pub fn is_code(&self, rva: usize) -> bool {
        self.parts.iter().any(|(s, _)| s.executable && s.holds(rva))
    }

    /// Every 8-aligned place in the image's data (only its writable parts when `writable_only`)
    /// holding a pointer to `rva`, in the parts' order.
    pub fn pointers_to(&self, rva: usize, writable_only: bool) -> Vec<usize> {
        let value = self.base.wrapping_add(rva as u64);
        let mut found = Vec::new();
        for (segment, bytes) in self.data() {
            if writable_only && !segment.writable {
                continue;
            }
            for at in (0..bytes.len().saturating_sub(7)).step_by(8) {
                if u64_at(bytes, at) == Some(value) {
                    found.push(segment.rva + at);
                }
            }
        }
        found
    }

    /// The first place in the image's data holding a pointer to `rva`.
    pub fn pointer_to(&self, rva: usize) -> Option<usize> {
        let value = self.base.wrapping_add(rva as u64);
        for (segment, bytes) in self.data() {
            for at in (0..bytes.len().saturating_sub(7)).step_by(8) {
                if u64_at(bytes, at) == Some(value) {
                    return Some(segment.rva + at);
                }
            }
        }
        None
    }

    /// The RVAs of the NUL-terminated string `text` wherever it stands whole (its byte before a
    /// NUL too), in any part.
    pub fn strings(&self, text: &str) -> Vec<usize> {
        let needle: Vec<u8> = text.bytes().chain(std::iter::once(0)).collect();
        let mut found = Vec::new();
        for (segment, bytes) in self.all() {
            for at in 1..bytes.len().saturating_sub(needle.len()) {
                if bytes[at - 1] == 0 && bytes[at..].starts_with(&needle) {
                    found.push(segment.rva + at);
                }
            }
        }
        found
    }

    /// The RVAs of `text` followed by a NUL wherever it stands, in any part: whole, or the tail
    /// of a longer string the linker merged it into (`P13CLuaBehaviour` holds `13CLuaBehaviour`).
    pub fn suffixes(&self, text: &str) -> Vec<usize> {
        self.suffixes_of(&[text])
            .into_iter()
            .map(|(_, at)| at)
            .collect()
    }

    /// `suffixes` for several texts in one pass: (which of `texts`, its RVA).
    pub(crate) fn suffixes_of(&self, texts: &[&str]) -> Vec<(usize, usize)> {
        let mut found = Vec::new();
        for (segment, bytes) in self.all() {
            for (end, _) in bytes.iter().enumerate().filter(|(_, b)| **b == 0) {
                for (which, text) in texts.iter().enumerate() {
                    let text = text.as_bytes();
                    if end >= text.len() && &bytes[end - text.len()..end] == text {
                        found.push((which, segment.rva + end - text.len()));
                    }
                }
            }
        }
        found
    }

    /// Whether the `len` bytes of code at `rva` load the address `target` (an RVA) with a
    /// RIP-relative `lea`, as a constructor loads its class's vtable.
    pub fn loads_address(&self, rva: usize, len: usize, target: usize) -> bool {
        self.code(rva, len)
            .is_some_and(|code| lea_targets(code, rva).contains(&target))
    }
}

/// The addresses (RVAs) the RIP-relative `lea`s in `code`, found at `rva`, load: `lea r64,
/// [rip + disp32]` is REX.W (0x48 or 0x4C), 0x8D, a ModRM with mod 00 and r/m 101, then the
/// displacement from the instruction's end. A scan, not a disassembly: bytes that merely look
/// like one count too, which only matters to a check that wants a target found.
pub fn lea_targets(code: &[u8], rva: usize) -> Vec<usize> {
    let mut found = Vec::new();
    for at in 0..code.len().saturating_sub(6) {
        if (code[at] == 0x48 || code[at] == 0x4C)
            && code[at + 1] == 0x8D
            && code[at + 2] & 0xC7 == 0x05
        {
            let disp = i32::from_le_bytes([code[at + 3], code[at + 4], code[at + 5], code[at + 6]]);
            let end = rva + at + 7;
            found.push((end as i64 + disp as i64) as usize);
        }
    }
    found
}

/// The server's win64 `server.dll`, for the tests that read the binary itself: the file
/// `NEXTSOLDIER_SERVER_DLL` names (a steamcmd download of app 4020), else the dev server's
/// under CrossOver; none on a machine with neither, and those tests pass without reading it.
#[cfg(test)]
pub(crate) fn server_dll() -> Option<Vec<u8>> {
    if let Ok(path) = std::env::var("NEXTSOLDIER_SERVER_DLL") {
        return Some(
            std::fs::read(&path).unwrap_or_else(|e| panic!("NEXTSOLDIER_SERVER_DLL {path}: {e}")),
        );
    }
    let home = std::env::var("HOME").ok()?;
    ["GarrysMod", "GarrysModServer"].iter().find_map(|folder| {
        std::fs::read(format!(
            "{home}/Library/Application Support/CrossOver/Bottles/GModServer/drive_c/Steam/steamapps/common/{folder}/garrysmod/bin/win64/server.dll"
        ))
        .ok()
    })
}

/// The server's linux64 `server.so`, for the tests that read it: the file
/// `NEXTSOLDIER_SERVER_SO` names; none without it, and those tests pass without reading it.
#[cfg(test)]
pub(crate) fn server_so() -> Option<Vec<u8>> {
    let path = std::env::var("NEXTSOLDIER_SERVER_SO").ok()?;
    Some(std::fs::read(&path).unwrap_or_else(|e| panic!("NEXTSOLDIER_SERVER_SO {path}: {e}")))
}

/// The server's linux64 `engine.so`, for the tests that read it: the file
/// `NEXTSOLDIER_ENGINE_SO` names; none without it, and those tests pass without reading it.
#[cfg(test)]
pub(crate) fn engine_so() -> Option<Vec<u8>> {
    let path = std::env::var("NEXTSOLDIER_ENGINE_SO").ok()?;
    Some(std::fs::read(&path).unwrap_or_else(|e| panic!("NEXTSOLDIER_ENGINE_SO {path}: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: u64 = 0x1_0000;

    /// Code at 0x1000 (16 bytes), data at 0x3000 after a gap: a vtable of two code slots then a
    /// pointer into the data, and two strings.
    fn image(data: &[u8]) -> Image<'_> {
        Image::new(
            BASE,
            vec![
                (
                    Segment {
                        rva: 0x1000,
                        size: 0x10,
                        executable: true,
                        writable: false,
                    },
                    &[0xC3; 0x10],
                ),
                (
                    Segment {
                        rva: 0x3000,
                        size: data.len(),
                        executable: false,
                        writable: true,
                    },
                    data,
                ),
            ],
        )
    }

    fn data() -> Vec<u8> {
        let mut bytes = vec![0u8; 0x40];
        for (at, value) in [(0x00, 0x1000u64), (0x08, 0x100F), (0x10, 0x3000)] {
            bytes[at..at + 8].copy_from_slice(&(BASE + value).to_le_bytes());
        }
        bytes[0x21..0x28].copy_from_slice(b"PWidget");
        bytes[0x29..0x2F].copy_from_slice(b"Widget");
        bytes
    }

    #[test]
    fn test_slots_stop_at_the_first_not_in_code() {
        let data = data();
        assert_eq!(image(&data).slots(0x3000), vec![0x1000, 0x100F]);
    }

    #[test]
    fn test_word_and_code_read_inside_a_part_only() {
        let data = data();
        let image = image(&data);
        assert_eq!(image.word(0x3008), Some(BASE + 0x100F));
        assert_eq!(image.word(0x2000), None, "the gap between the parts");
        assert_eq!(image.word(0x3039), None, "runs past its part");
        assert_eq!(image.code(0x100E, 2), Some(&[0xC3, 0xC3][..]));
        assert_eq!(image.code(0x100E, 3), None);
        assert_eq!(image.code_upto(0x100E, 3), Some(&[0xC3, 0xC3][..]));
        assert!(image.is_code(0x100F) && !image.is_code(0x1010) && !image.is_code(0x3000));
    }

    #[test]
    fn test_pointers_to_finds_every_aligned_pointer_in_data() {
        let mut data = data();
        data[0x30..0x38].copy_from_slice(&(BASE + 0x1000).to_le_bytes());
        let image = image(&data);
        assert_eq!(image.pointers_to(0x1000, false), vec![0x3000, 0x3030]);
        assert_eq!(image.pointer_to(0x1000), Some(0x3000));
        assert_eq!(image.pointers_to(0x1000, true), vec![0x3000, 0x3030]);
        assert!(image.pointers_to(0x4000, false).is_empty());
    }

    #[test]
    fn test_strings_are_whole_and_suffixes_are_tails_too() {
        let data = data();
        let image = image(&data);
        assert_eq!(image.strings("Widget"), vec![0x3029]);
        assert_eq!(image.suffixes("Widget"), vec![0x3022, 0x3029]);
    }

    #[test]
    fn test_lea_targets_reads_rip_relative_loads() {
        // lea rax, [rip + 0x10] at 0x1000: ends at 0x1007, loads 0x1017; then lea r8, [rip - 8]
        let code = [
            0x48, 0x8D, 0x05, 0x10, 0, 0, 0, 0x4C, 0x8D, 0x05, 0xF8, 0xFF, 0xFF, 0xFF, 0x90,
        ];
        assert_eq!(lea_targets(&code, 0x1000), vec![0x1017, 0x1006]);
    }

    #[test]
    fn test_lea_targets_skips_other_addressing() {
        // lea rax, [rcx + 0x10] (mod 01): not RIP-relative
        let code = [0x48, 0x8D, 0x41, 0x10, 0x90, 0x90, 0x90, 0x90];
        assert!(lea_targets(&code, 0x1000).is_empty());
        assert!(
            lea_targets(&[0x48, 0x8D], 0x1000).is_empty(),
            "too short to hold one"
        );
    }
}
