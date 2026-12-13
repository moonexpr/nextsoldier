//! A server image's C++ classes from its RTTI, and what the binding reads of its code and data.
//! The server exports no symbols for them, but each class names itself: in win64's `server.dll`
//! (MSVC) a type descriptor, each vtable preceded by a pointer to its complete object locator;
//! in linux64's `server.so` (Itanium) a typeinfo object naming the class, each vtable preceded
//! by its offset-to-top and a pointer to that typeinfo. Works on a file's bytes (the tests) and
//! a mapped module's (the server): an image is its sections, each the bytes it holds.

use std::collections::{HashMap, HashSet};

/// A run of an image's bytes at an address relative to its base.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Section<'a> {
    pub rva: usize,
    pub executable: bool,
    pub bytes: &'a [u8],
}

impl Section<'_> {
    fn contains(&self, rva: usize) -> bool {
        (self.rva..self.rva + self.bytes.len()).contains(&rva)
    }
}

/// Whose C++ ABI laid the image's classes out: how a class is found by name and where its
/// vtables are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Abi {
    /// win64's: classes named as `.?AVCLuaNextBot@@`.
    Msvc,
    /// linux64's: classes named as `11CLuaNextBot`.
    Itanium,
}

/// Why an image could not be read.
#[derive(Debug, PartialEq)]
pub enum ImageError {
    NotPe,
    NotWin64,
    NotElf(&'static str),
    NoClass(String),
}

pub struct Image<'a> {
    /// What its absolute pointers are relative to.
    pub base: u64,
    pub abi: Abi,
    sections: Vec<Section<'a>>,
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn u64_at(b: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(at..at + 8)?.try_into().ok()?))
}

/// An Itanium vtable's offset-to-top is zero or a small negative number: the object its
/// subobject sits in begins that far before it.
const FARTHEST_SUBOBJECT: i64 = 0x10_0000;

impl<'a> Image<'a> {
    /// An image of `sections` laid out by `abi`, its pointers relative to `base`.
    pub fn new(base: u64, abi: Abi, sections: Vec<Section<'a>>) -> Self {
        Self {
            base,
            abi,
            sections,
        }
    }

    /// Parses the headers of a PE32+ file (`mapped` None, its preferred base) or
    /// of a module mapped at `mapped`, whose sections sit at their RVAs.
    pub fn parse(bytes: &'a [u8], mapped: Option<u64>) -> Result<Self, ImageError> {
        let pe = u32_at(bytes, 0x3C).ok_or(ImageError::NotPe)? as usize;
        if bytes.get(pe..pe + 4) != Some(b"PE\0\0") {
            return Err(ImageError::NotPe);
        }
        if u16_at(bytes, pe + 24) != Some(0x20B) {
            return Err(ImageError::NotWin64);
        }
        let count = u16_at(bytes, pe + 6).ok_or(ImageError::NotPe)? as usize;
        let optional = u16_at(bytes, pe + 20).ok_or(ImageError::NotPe)? as usize;
        let preferred = u64_at(bytes, pe + 48).ok_or(ImageError::NotPe)?;
        let mut sections = Vec::with_capacity(count);
        for i in 0..count {
            let at = pe + 24 + optional + i * 40;
            let virtual_size = u32_at(bytes, at + 8).ok_or(ImageError::NotPe)? as usize;
            let rva = u32_at(bytes, at + 12).ok_or(ImageError::NotPe)? as usize;
            let raw_size = u32_at(bytes, at + 16).ok_or(ImageError::NotPe)? as usize;
            let raw = u32_at(bytes, at + 20).ok_or(ImageError::NotPe)? as usize;
            let flags = u32_at(bytes, at + 36).ok_or(ImageError::NotPe)?;
            // a mapped section runs its whole virtual size from its RVA; a file's only what it
            // stores, from its raw offset
            let (start, size) = match mapped {
                Some(_) => (rva, virtual_size),
                None => (raw, virtual_size.min(raw_size)),
            };
            let end = (start + size).min(bytes.len());
            sections.push(Section {
                rva,
                executable: flags & 0x2000_0000 != 0,
                bytes: bytes.get(start..end).unwrap_or(&[]),
            });
        }
        Ok(Self::new(mapped.unwrap_or(preferred), Abi::Msvc, sections))
    }

    /// The `len` bytes at `rva`, where one section holds them all.
    fn read(&self, rva: usize, len: usize) -> Option<&'a [u8]> {
        let s = self.sections.iter().find(|s| s.contains(rva))?;
        s.bytes.get(rva - s.rva..rva - s.rva + len)
    }

    /// The pointer-sized word at `rva`.
    fn word(&self, rva: usize) -> Option<u64> {
        u64_at(self.read(rva, 8)?, 0)
    }

    /// The RVA `address` is at, when it is at or past the base.
    fn rva_of(&self, address: u64) -> Option<usize> {
        address.checked_sub(self.base).map(|rva| rva as usize)
    }

    fn data(&self) -> impl Iterator<Item = &Section<'a>> {
        self.sections.iter().filter(|s| !s.executable)
    }

    pub fn is_code(&self, rva: usize) -> bool {
        self.sections
            .iter()
            .any(|s| s.executable && s.contains(rva))
    }

    /// The vtables of the class whose name in the image's ABI is `name` (`.?AVCLuaNextBot@@`,
    /// `11CLuaNextBot`): (RVA of its first slot, the offset in the object it sits at).
    pub fn vtables(&self, name: &str) -> Result<Vec<(usize, usize)>, ImageError> {
        self.classes(&[name])
            .remove(name)
            .ok_or_else(|| ImageError::NoClass(name.to_string()))
    }

    /// The vtables of each of `names` found, in one pass over the image for each of
    /// its three layers (descriptors, locators, the pointers to them), whatever
    /// their number: a server reads this as a map loads.
    pub fn classes(&self, names: &[&str]) -> HashMap<String, Vec<(usize, usize)>> {
        match self.abi {
            Abi::Msvc => self.msvc_classes(names),
            Abi::Itanium => self.itanium_classes(names),
        }
    }

    /// MSVC's: a type descriptor holds the name, a complete object locator points at the
    /// descriptor and names itself, and the word before a vtable points at its locator.
    fn msvc_classes(&self, names: &[&str]) -> HashMap<String, Vec<(usize, usize)>> {
        let data: Vec<&Section> = self.data().collect();
        let wanted: HashSet<&[u8]> = names.iter().map(|n| n.as_bytes()).collect();
        let mut named: HashMap<u32, &str> = HashMap::new();
        for s in &data {
            let bytes = s.bytes;
            for at in 0..bytes.len().saturating_sub(4) {
                if &bytes[at..at + 3] != b".?A" {
                    continue;
                }
                let Some(end) = bytes[at..].iter().take(512).position(|b| *b == 0) else {
                    continue;
                };
                let name = &bytes[at..at + end];
                if wanted.contains(name) && at >= 16 {
                    if let Ok(text) = std::str::from_utf8(name) {
                        named.entry((s.rva + at - 16) as u32).or_insert(text);
                    }
                }
            }
        }
        // locator -> (its class, the offset of its vtable in the object)
        let mut located: HashMap<u64, (&str, usize)> = HashMap::new();
        for s in &data {
            let bytes = s.bytes;
            for at in (0..bytes.len().saturating_sub(24)).step_by(4) {
                if u32_at(bytes, at) != Some(1) {
                    continue;
                }
                let Some(class) = u32_at(bytes, at + 12).and_then(|d| named.get(&d)) else {
                    continue;
                };
                // a locator names itself last: what tells it from any other data
                let own = s.rva + at;
                if u32_at(bytes, at + 20) == Some(own as u32) {
                    let offset = u32_at(bytes, at + 4).unwrap_or(0) as usize;
                    located.insert(self.base + own as u64, (class, offset));
                }
            }
        }
        let mut found: HashMap<String, Vec<(usize, usize)>> = HashMap::new();
        for s in &data {
            let bytes = s.bytes;
            for at in (0..bytes.len().saturating_sub(8)).step_by(8) {
                if let Some(&(class, offset)) = u64_at(bytes, at).and_then(|v| located.get(&v)) {
                    let tables = found.entry(class.to_string()).or_default();
                    if !tables.iter().any(|t| t.1 == offset) {
                        tables.push((s.rva + at + 8, offset));
                    }
                }
            }
        }
        for tables in found.values_mut() {
            tables.sort_by_key(|&(_, offset)| offset);
        }
        found
    }

    /// Itanium's: a typeinfo object's second word points at the class's name, and a vtable is
    /// preceded by its offset-to-top and a pointer to that typeinfo. A typeinfo's base list
    /// points at a typeinfo too, but what comes before such a pointer is a name's address or a
    /// base's flags, never an offset-to-top followed by a function.
    fn itanium_classes(&self, names: &[&str]) -> HashMap<String, Vec<(usize, usize)>> {
        let data: Vec<&Section> = self.data().collect();
        // the address of each name wherever it stands (the linker may keep one as a longer
        // name's tail), then of each typeinfo naming one
        let mut named: HashMap<u64, &str> = HashMap::new();
        for name in names {
            let needle: Vec<u8> = name.bytes().chain(std::iter::once(0)).collect();
            for s in &data {
                for at in 0..s.bytes.len().saturating_sub(needle.len() - 1) {
                    if s.bytes[at..].starts_with(&needle) {
                        named.insert(self.base + (s.rva + at) as u64, name);
                    }
                }
            }
        }
        let mut typeinfos: HashMap<u64, &str> = HashMap::new();
        for s in &data {
            for at in (8..s.bytes.len().saturating_sub(7)).step_by(8) {
                if let Some(class) = u64_at(s.bytes, at).and_then(|v| named.get(&v)) {
                    typeinfos.insert(self.base + (s.rva + at - 8) as u64, class);
                }
            }
        }
        let mut found: HashMap<String, Vec<(usize, usize)>> = HashMap::new();
        for s in &data {
            for at in (8..s.bytes.len().saturating_sub(15)).step_by(8) {
                let Some(class) = u64_at(s.bytes, at).and_then(|v| typeinfos.get(&v)) else {
                    continue;
                };
                let top = u64_at(s.bytes, at - 8).map_or(1, |v| v as i64);
                let first = u64_at(s.bytes, at + 8).and_then(|v| self.rva_of(v));
                if !(-FARTHEST_SUBOBJECT < top && top <= 0)
                    || !first.is_some_and(|rva| self.is_code(rva))
                {
                    continue;
                }
                let tables = found.entry(class.to_string()).or_default();
                let offset = -top as usize;
                if !tables.iter().any(|t| t.1 == offset) {
                    tables.push((s.rva + at + 8, offset));
                }
            }
        }
        for tables in found.values_mut() {
            tables.sort_by_key(|&(_, offset)| offset);
        }
        found
    }

    /// The first place in the image's data holding a pointer to `rva`.
    pub fn pointer_to(&self, rva: usize) -> Option<usize> {
        let value = self.base + rva as u64;
        for s in self.data() {
            let bytes = s.bytes;
            for at in (0..bytes.len().saturating_sub(8)).step_by(8) {
                if u64_at(bytes, at) == Some(value) {
                    return Some(s.rva + at);
                }
            }
        }
        None
    }

    /// The C function of the Lua method `name`, as an RVA: its entry in a class's static
    /// table holds a pointer to its name, an empty string, then the function. MSVC stores the
    /// tables in the image; GCC fills them as the library loads, so only a loaded server.so's
    /// image has them.
    pub fn lua_method(&self, name: &str) -> Option<usize> {
        const FUNCTION_AFTER_NAME: usize = 16;
        if self.abi == Abi::Itanium {
            return self.lua_methods(name).into_iter().next();
        }
        let wanted = [b"\0", name.as_bytes(), b"\0"].concat();
        for s in self.data() {
            let bytes = s.bytes;
            let Some(at) = bytes.windows(wanted.len()).position(|w| w == wanted) else {
                continue;
            };
            let entry = self.pointer_to(s.rva + at + 1)?;
            let function = self.word(entry + FUNCTION_AFTER_NAME)?;
            return Some(function.wrapping_sub(self.base) as usize);
        }
        None
    }

    /// The C functions of every class's Lua method `name`, as RVAs: each entry of every class's
    /// static table that points at the name (`lua_method` gives the first alone; a name such as
    /// GetID is several classes').
    pub fn lua_methods(&self, name: &str) -> Vec<usize> {
        const FUNCTION_AFTER_NAME: usize = 16;
        let mut found = Vec::new();
        for string in self.strings(name) {
            let value = self.base + string as u64;
            for s in self.data() {
                let bytes = s.bytes;
                for at in (0..bytes.len().saturating_sub(8)).step_by(8) {
                    if u64_at(bytes, at) != Some(value) {
                        continue;
                    }
                    let Some(function) = u64_at(bytes, at + FUNCTION_AFTER_NAME) else {
                        continue;
                    };
                    let function = function.wrapping_sub(self.base) as usize;
                    if self.is_code(function) {
                        found.push(function);
                    }
                }
            }
        }
        found
    }

    /// The slots of the vtable at `rva`, as RVAs, up to the first not in code.
    pub fn slots(&self, rva: usize) -> Vec<usize> {
        let mut found = Vec::new();
        while let Some(value) = self.word(rva + 8 * found.len()) {
            let Some(target) = self.rva_of(value).filter(|rva| self.is_code(*rva)) else {
                break;
            };
            found.push(target);
        }
        found
    }

    /// Whether the function at `rva` is nothing but `instructions` and a return, as the
    /// engine's compiler writes one (`x86::is_only`): a getter, a setter, a stub.
    pub fn is_only(&self, rva: usize, instructions: &[&[u8]]) -> bool {
        // a function near the image's end is shorter than the span: read what there is
        (1..=crate::memory::x86::ONLY_SPAN)
            .rev()
            .find_map(|len| self.code(rva, len))
            .is_some_and(|code| crate::memory::x86::is_only(code, instructions))
    }

    /// The bytes at `rva`, for checking what a function does.
    pub fn code(&self, rva: usize, len: usize) -> Option<&[u8]> {
        self.read(rva, len)
    }

    /// The RVAs of the NUL-terminated string `text` wherever it stands whole (its byte before a
    /// NUL too), in any section.
    pub fn strings(&self, text: &str) -> Vec<usize> {
        let needle: Vec<u8> = text.bytes().chain(std::iter::once(0)).collect();
        // GNU ld keeps a string that ends another as that one's tail, so in an ELF nothing
        // need come before it
        let tails = self.abi == Abi::Itanium;
        let mut found = Vec::new();
        for s in &self.sections {
            let bytes = s.bytes;
            for at in 1..bytes.len().saturating_sub(needle.len()) {
                if (tails || bytes[at - 1] == 0) && bytes[at..].starts_with(&needle) {
                    found.push(s.rva + at);
                }
            }
        }
        found
    }

    /// The offsets the server's SendProps of the field `name` are made with: a `lea rdx, [rip +
    /// name]` and, within the next 16 bytes, the `mov r8d, imm32` that is SendPropInt's offset
    /// argument. A field each send table names apart, read with no Lua and no symbol.
    pub fn send_prop_offsets(&self, name: &str) -> Vec<u32> {
        let targets = self.strings(name);
        let mut offsets = Vec::new();
        for s in self.sections.iter().filter(|s| s.executable) {
            let code = s.bytes;
            for at in 0..code.len().saturating_sub(23) {
                if code[at..at + 3] != [0x48, 0x8D, 0x15] {
                    continue;
                }
                let disp =
                    i32::from_le_bytes([code[at + 3], code[at + 4], code[at + 5], code[at + 6]]);
                let target = (s.rva as i64 + at as i64 + 7 + disp as i64) as usize;
                if !targets.contains(&target) {
                    continue;
                }
                let after = &code[at + 7..at + 23];
                if let Some(mov) = after.windows(6).find(|w| w[0] == 0x41 && w[1] == 0xB8) {
                    offsets.push(u32::from_le_bytes([mov[2], mov[3], mov[4], mov[5]]));
                }
            }
        }
        offsets
    }

    /// Whether the `len` bytes of code at `rva` load the address `target` (an RVA) with a
    /// RIP-relative `lea`, as a constructor loads its class's vtable.
    pub fn loads_address(&self, rva: usize, len: usize, target: usize) -> bool {
        self.code(rva, len)
            .is_some_and(|code| lea_targets(code, rva).contains(&target))
    }

    /// Whether the `len` bytes of code at `rva` call or jump to `target` (an RVA), as a
    /// derived class's destructor passes on to its base's.
    pub fn passes_on_to(&self, rva: usize, len: usize, target: usize) -> bool {
        self.code(rva, len)
            .is_some_and(|code| relative_targets(code, rva).contains(&target))
    }
}

/// Where the relative calls and jumps in `code`, found at `rva`, land (RVAs): `call rel32`
/// (0xE8) and `jmp rel32` (0xE9), the displacement from the instruction's end. A scan, as
/// `lea_targets` is.
pub fn relative_targets(code: &[u8], rva: usize) -> Vec<usize> {
    code.windows(5)
        .enumerate()
        .filter(|(_, w)| w[0] == 0xE8 || w[0] == 0xE9)
        .map(|(at, w)| {
            let relative = i32::from_le_bytes([w[1], w[2], w[3], w[4]]);
            (rva as i64 + at as i64 + 5 + relative as i64) as usize
        })
        .collect()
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
    if cfg!(engine = "linux64") {
        return None;
    }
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

/// The server binary of the engine this build is for, when this machine has it: win64's
/// server.dll (`server_dll`) or linux64's server.so (`elf::server_so`), for the tests that
/// hold what was read to the binary itself. They pass without it.
#[cfg(test)]
pub(crate) enum ServerBinary {
    Pe(Vec<u8>),
    Elf(crate::memory::elf::Elf, Vec<u8>),
}

#[cfg(test)]
impl ServerBinary {
    pub(crate) fn find() -> Option<Self> {
        if let Some(file) = crate::memory::elf::server_so() {
            let (elf, loaded) = crate::memory::elf::map(&file).expect("server.so is an ELF");
            return Some(Self::Elf(elf, loaded));
        }
        server_dll().map(Self::Pe)
    }

    /// The binary laid out as loaded. An ELF's is the file's alone: what its static
    /// constructors write at load (GMod's Lua method tables) is not in it.
    pub(crate) fn image(&self) -> Image<'_> {
        match self {
            Self::Pe(bytes) => Image::parse(bytes, None).expect("server.dll is a PE"),
            Self::Elf(elf, loaded) => elf.image(loaded, crate::memory::elf::FILE_BASE),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: u64 = 0x1_8000_0000;
    const NAME: &str = ".?AVWidget@@";

    /// .text at 0x1000, .rdata at 0x2000 holding a class: its descriptor, a
    /// locator at 0x2100, and a vtable of two code slots at 0x2208.
    fn widget() -> Vec<u8> {
        let mut b = vec![0u8; 0x3000];
        b[0x2010..0x2010 + NAME.len()].copy_from_slice(NAME.as_bytes());
        let locator = [1u32, 0x40, 0, 0x2000, 0, 0x2100];
        for (i, v) in locator.iter().enumerate() {
            b[0x2100 + 4 * i..0x2100 + 4 * i + 4].copy_from_slice(&v.to_le_bytes());
        }
        for (at, v) in [
            (0x2200, BASE + 0x2100),
            (0x2208, BASE + 0x1010),
            (0x2210, BASE + 0x1020),
        ] {
            b[at..at + 8].copy_from_slice(&v.to_le_bytes());
        }
        b
    }

    fn image(bytes: &[u8]) -> Image<'_> {
        let sections = vec![
            Section {
                rva: 0x1000,
                executable: true,
                bytes: &bytes[0x1000..0x2000],
            },
            Section {
                rva: 0x2000,
                executable: false,
                bytes: &bytes[0x2000..0x3000],
            },
        ];
        Image::new(BASE, Abi::Msvc, sections)
    }

    #[test]
    fn a_class_is_found_by_its_name_with_its_vtable_and_slots() {
        let bytes = widget();
        let image = image(&bytes);
        assert_eq!(image.vtables(NAME).unwrap(), vec![(0x2208, 0x40)]);
        assert_eq!(
            image.slots(0x2208),
            vec![0x1010, 0x1020],
            "stops at the first not in code"
        );
    }

    #[test]
    fn several_classes_come_from_one_pass_and_a_missing_one_is_left_out() {
        let bytes = widget();
        let image = image(&bytes);
        let found = image.classes(&[NAME, ".?AVGadget@@"]);
        assert_eq!(found[NAME], vec![(0x2208, 0x40)]);
        assert!(!found.contains_key(".?AVGadget@@"));
    }

    #[test]
    fn a_class_it_does_not_hold_is_refused_by_name() {
        let bytes = widget();
        let image = image(&bytes);
        assert_eq!(
            image.vtables(".?AVGadget@@"),
            Err(ImageError::NoClass(".?AVGadget@@".into()))
        );
    }

    #[test]
    fn a_locator_must_name_itself() {
        let mut bytes = widget();
        bytes[0x2114..0x2118].copy_from_slice(&0x9999u32.to_le_bytes());
        let image = image(&bytes);
        assert!(image.vtables(NAME).is_err());
    }

    #[test]
    fn what_is_not_a_win64_pe_is_refused() {
        assert_eq!(
            Image::parse(&[0u8; 0x100], None).err(),
            Some(ImageError::NotPe)
        );
    }

    /// A section's zero-filled tail (a static like gEntList) exists only once mapped.
    #[test]
    fn a_mapped_section_runs_its_whole_virtual_size_and_a_files_only_what_it_stores() {
        let mut header = vec![0u8; 0x400];
        header[0x3C] = 0x80;
        header[0x80..0x84].copy_from_slice(b"PE\0\0");
        header[0x86] = 1; // one section
        header[0x94] = 0xF0; // the optional header's size
        header[0x98..0x9A].copy_from_slice(&0x20Bu16.to_le_bytes());
        let section = 0x80 + 24 + 0xF0;
        header[section + 8..section + 12].copy_from_slice(&0x3000u32.to_le_bytes()); // virtual size
        header[section + 12..section + 16].copy_from_slice(&0x1000u32.to_le_bytes()); // RVA
        header[section + 16..section + 20].copy_from_slice(&0x200u32.to_le_bytes()); // raw size
        header[section + 20..section + 24].copy_from_slice(&0x400u32.to_le_bytes()); // raw offset
        header.resize(0x4000, 0);
        header[0x400] = 0xAA; // the first byte the file stores of it
        header[0x1000] = 0xBB; // its first byte once mapped
        let file = Image::parse(&header, None).unwrap();
        assert_eq!(file.sections[0].bytes.len(), 0x200);
        assert_eq!(file.sections[0].bytes[0], 0xAA);
        let mapped = Image::parse(&header, Some(BASE)).unwrap();
        assert_eq!(mapped.sections[0].bytes.len(), 0x3000);
        assert_eq!(mapped.sections[0].bytes[0], 0xBB);
    }

    /// The server's own binary, when this machine has it: what the layout was read from.
    #[test]
    fn the_servers_binary_has_the_classes_the_engine_binding_needs() {
        let Some(binary) = ServerBinary::find() else {
            return;
        };
        let image = binary.image();
        let action = image.vtables(crate::memory::layout::ACTION_CLASS).unwrap();
        assert_eq!(
            image.slots(action[0].0).len(),
            crate::memory::layout::ACTION_SLOTS
        );
        assert_eq!(
            image.slots(action[1].0).len(),
            crate::memory::layout::QUERY_SLOTS
        );
        let intention = image
            .vtables(crate::memory::layout::INTENTION_CLASS)
            .unwrap();
        let first = image.slots(intention[0].0)[crate::memory::layout::FIRST_CONTAINED];
        assert!(image.is_only(
            first,
            &[&crate::memory::x86::load_qword(
                crate::memory::layout::INTENTION_BEHAVIOR
            )]
        ));
        let bot = image.vtables(crate::memory::layout::BOT_CLASS).unwrap();
        assert_eq!(bot[1].1, crate::memory::layout::INEXTBOT_OFFSET);
        assert!(image
            .vtables(crate::memory::layout::ENTITY_LIST_CLASS)
            .is_ok());
        assert!(image.vtables(crate::memory::layout::ROOT_CLASS).is_ok());
        let player = image.vtables(crate::memory::layout::PLAYER_CLASS).unwrap();
        assert!(player
            .iter()
            .any(|t| t.1 == crate::memory::layout::PLAYER_INEXTBOT_OFFSET));
        let base = image
            .vtables(crate::memory::layout::BASE_INTENTION_CLASS)
            .unwrap();
        let slots = image.slots(base[0].0);
        assert_eq!(slots.len(), crate::memory::layout::INTENTION_SLOTS);
        assert!(image.is_only(
            slots[crate::memory::layout::COMPONENT_GET_BOT],
            &[&crate::memory::x86::load_qword(
                crate::memory::layout::COMPONENT_BOT
            )]
        ));
        assert_eq!(base[1].1, crate::memory::layout::INTENTION_QUERY);
        assert_eq!(
            image
                .vtables(crate::memory::layout::BEHAVIOR_CLASS)
                .unwrap()
                .len(),
            2
        );
    }

    #[test]
    fn test_relative_targets_reads_calls_and_jumps_from_their_ends() {
        // call +0x10 at 0x1000, then jmp -0x20 at 0x1005
        let code = [0xE8, 0x10, 0, 0, 0, 0xE9, 0xE0, 0xFF, 0xFF, 0xFF];
        assert_eq!(relative_targets(&code, 0x1000), [0x1015, 0xFEA]);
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
