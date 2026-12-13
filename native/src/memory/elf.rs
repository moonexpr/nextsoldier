//! A linux64 `server.so` as the loader lays it out: where its segments sit and which of its
//! bytes are code, read from its program headers and dynamic section alone, which a file and
//! a mapped module both hold. `image` reads the classes; this says what bytes it reads them
//! from, and (`map`, for the tests and the tools) lays a file out as the loader would, its
//! relocations applied, so the same reader runs over a file as over the running server.

use crate::memory::image::{Abi, Image, ImageError, Section};
use std::ops::Range;

const PT_LOAD: u32 = 1;
const PT_DYNAMIC: u32 = 2;
const DT_PLTRELSZ: u64 = 2;
const DT_SYMTAB: u64 = 6;
const DT_RELA: u64 = 7;
const DT_RELASZ: u64 = 8;
const DT_INIT: u64 = 12;
const DT_FINI: u64 = 13;
const DT_JMPREL: u64 = 23;
const R_X86_64_64: u32 = 1;
const R_X86_64_GLOB_DAT: u32 = 6;
const R_X86_64_JUMP_SLOT: u32 = 7;
const R_X86_64_RELATIVE: u32 = 8;

// The ELF header (Elf64_Ehdr): its identification, then where the program headers are.
const MAGIC: &[u8; 4] = b"\x7fELF";
/// `e_ident`'s EI_CLASS and EI_DATA, after the magic: ELFCLASS64 and ELFDATA2LSB.
const IDENT_64_BIT_LITTLE_ENDIAN: [u8; 2] = [2, 1];
const IDENT_CLASS: Range<usize> = 4..6;
const E_MACHINE: usize = 0x12;
const EM_X86_64: u16 = 62;
const E_PHOFF: usize = 0x20;
const E_PHENTSIZE: usize = 0x36;
const E_PHNUM: usize = 0x38;

// A program header (Elf64_Phdr); its type is first.
const P_OFFSET: usize = 0x08;
const P_VADDR: usize = 0x10;
const P_FILESZ: usize = 0x20;
const P_MEMSZ: usize = 0x28;

// A dynamic entry (Elf64_Dyn): a tag and its value, DT_NULL the last.
const DYN_SIZE: usize = 16;
const D_VAL: usize = 8;
const DT_NULL: u64 = 0;

// A relocation with its addend (Elf64_Rela), whose info is a symbol above a type.
const RELA_SIZE: usize = 24;
const R_INFO: usize = 8;
const R_ADDEND: usize = 16;
const R_INFO_SYMBOL_SHIFT: u32 = 32;

// A symbol (Elf64_Sym); its value is zero for one another library defines.
const SYMBOL_SIZE: usize = 24;
const ST_VALUE: usize = 8;

/// How far apart `map` puts the stand-ins for two foreign symbols.
const FOREIGN_STRIDE: u64 = 16;

/// Where `map` puts a file: any address a real pointer into it could not be mistaken for a
/// small number at.
pub const FILE_BASE: u64 = 0x7F00_0000_0000;
/// What `map` leaves where the loader would bind another library's symbol: outside the image,
/// and no two alike.
const FOREIGN: u64 = 0xF000_0000_0000_0000;

/// One loadable segment: where it sits from the base, how much of it the file stores.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Segment {
    pub address: usize,
    pub size: usize,
    pub file_offset: usize,
    pub file_size: usize,
}

/// A linux64 shared object's layout.
#[derive(Clone, Debug, PartialEq)]
pub struct Elf {
    pub segments: Vec<Segment>,
    /// Its functions' addresses from the base: from its `.init` up to its `.fini`, which the
    /// linker puts either side of `.plt` and `.text`.
    pub code: Range<usize>,
    dynamic: Vec<(u64, u64)>,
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

impl Elf {
    /// Reads the layout from an image's first bytes (its ELF header and program headers) and
    /// its dynamic section, which `read(address, len)` hands over by address from the base:
    /// a file's bytes by its segments' offsets, a mapped module's as they lie. `base` is where
    /// it is mapped: glibc rewrites some dynamic entries to absolute addresses in place.
    pub fn parse<'a>(
        header: &[u8],
        base: u64,
        read: impl Fn(&Segment, usize, usize) -> Option<&'a [u8]>,
    ) -> Result<Elf, ImageError> {
        if header.get(..MAGIC.len()) != Some(MAGIC) {
            return Err(ImageError::NotElf("no ELF magic"));
        }
        if header.get(IDENT_CLASS) != Some(&IDENT_64_BIT_LITTLE_ENDIAN)
            || u16_at(header, E_MACHINE) != Some(EM_X86_64)
        {
            return Err(ImageError::NotElf("not a little-endian x86-64 ELF"));
        }
        const CUT: ImageError = ImageError::NotElf("its headers are cut short");
        let table = u64_at(header, E_PHOFF).ok_or(CUT)? as usize;
        let entry = u16_at(header, E_PHENTSIZE).ok_or(CUT)? as usize;
        let count = u16_at(header, E_PHNUM).ok_or(CUT)? as usize;
        let mut segments = Vec::new();
        let mut dynamic_at = None;
        for i in 0..count {
            let at = table + i * entry;
            let field = |offset: usize| u64_at(header, at + offset).map(|v| v as usize).ok_or(CUT);
            let segment = Segment {
                file_offset: field(P_OFFSET)?,
                address: field(P_VADDR)?,
                file_size: field(P_FILESZ)?,
                size: field(P_MEMSZ)?,
            };
            match u32_at(header, at).ok_or(CUT)? {
                PT_LOAD => segments.push(segment),
                PT_DYNAMIC => dynamic_at = Some(segment),
                _ => {}
            }
        }
        let dynamic_at = dynamic_at.ok_or(ImageError::NotElf("no dynamic section"))?;
        let holder = segments
            .iter()
            .find(|s| (s.address..s.address + s.size).contains(&dynamic_at.address))
            .ok_or(ImageError::NotElf("its dynamic section is in no segment"))?;
        let bytes = read(holder, dynamic_at.address, dynamic_at.size)
            .ok_or(ImageError::NotElf("its dynamic section cannot be read"))?;
        let dynamic: Vec<(u64, u64)> = bytes
            .chunks_exact(DYN_SIZE)
            .filter_map(|pair| Some((u64_at(pair, 0)?, u64_at(pair, D_VAL)?)))
            .take_while(|(tag, _)| *tag != DT_NULL)
            .collect();
        let mut elf = Elf {
            segments,
            code: 0..0,
            dynamic,
        };
        // an address from the base, or (rewritten by the loader) an absolute one
        let from_base = |value: u64| match value.checked_sub(base) {
            Some(offset) if base != 0 => offset as usize,
            _ => value as usize,
        };
        let init = elf.entry(DT_INIT).ok_or(ImageError::NotElf("no DT_INIT"))?;
        let fini = elf.entry(DT_FINI).ok_or(ImageError::NotElf("no DT_FINI"))?;
        elf.code = from_base(init)..from_base(fini);
        if elf.code.is_empty() {
            return Err(ImageError::NotElf("its .fini is not after its .init"));
        }
        Ok(elf)
    }

    fn entry(&self, tag: u64) -> Option<u64> {
        self.dynamic
            .iter()
            .find(|(t, _)| *t == tag)
            .map(|(_, v)| *v)
    }

    /// The layout of a file's bytes.
    pub fn of_file(file: &[u8]) -> Result<Elf, ImageError> {
        Elf::parse(file, 0, |segment, address, len| {
            let at = segment.file_offset + (address - segment.address);
            file.get(at..at + len)
        })
    }

    /// The image's sections for `image`: each segment's bytes, which `bytes(segment)` hands
    /// over as they lie once loaded, split where its code begins and ends.
    pub fn sections<'a>(&self, bytes: impl Fn(&Segment) -> &'a [u8]) -> Vec<Section<'a>> {
        let mut sections = Vec::new();
        for segment in &self.segments {
            let whole = bytes(segment);
            let end = segment.address + whole.len();
            let cuts = [
                segment.address,
                self.code.start.clamp(segment.address, end),
                self.code.end.clamp(segment.address, end),
                end,
            ];
            for (i, pair) in cuts.windows(2).enumerate() {
                if pair[0] < pair[1] {
                    sections.push(Section {
                        rva: pair[0],
                        executable: i == 1,
                        bytes: &whole[pair[0] - segment.address..pair[1] - segment.address],
                    });
                }
            }
        }
        sections
    }

    /// The image of a module laid out at `base`, in `loaded`: every byte from its lowest
    /// segment's address to its highest's end (what `map` returns).
    pub fn image<'a>(&self, loaded: &'a [u8], base: u64) -> Image<'a> {
        let sections = self.sections(|segment| {
            let end = (segment.address + segment.size).min(loaded.len());
            loaded.get(segment.address..end).unwrap_or(&[])
        });
        Image::new(base, Abi::Itanium, sections)
    }
}

/// A file laid out as the loader would at `FILE_BASE`: its segments at their addresses, zero
/// where the file stores nothing, and its relocations applied (a pointer into the image made
/// absolute; one to another library's symbol left a value outside the image). With its layout.
pub fn map(file: &[u8]) -> Result<(Elf, Vec<u8>), ImageError> {
    let elf = Elf::of_file(file)?;
    let span = elf
        .segments
        .iter()
        .map(|s| s.address + s.size)
        .max()
        .ok_or(ImageError::NotElf("no loadable segment"))?;
    let mut loaded = vec![0u8; span];
    for s in &elf.segments {
        let stored = file
            .get(s.file_offset..s.file_offset + s.file_size)
            .ok_or(ImageError::NotElf("a segment runs past the file"))?;
        loaded[s.address..s.address + s.file_size].copy_from_slice(stored);
    }
    let symbols = elf.entry(DT_SYMTAB).unwrap_or(0) as usize;
    let tables = [
        (elf.entry(DT_RELA), elf.entry(DT_RELASZ)),
        (elf.entry(DT_JMPREL), elf.entry(DT_PLTRELSZ)),
    ];
    for (start, size) in tables {
        let (Some(start), Some(size)) = (start, size) else {
            continue;
        };
        for at in (start as usize..(start + size) as usize).step_by(RELA_SIZE) {
            const CUT: ImageError = ImageError::NotElf("its relocations are cut short");
            let place = u64_at(&loaded, at).ok_or(CUT)? as usize;
            let info = u64_at(&loaded, at + R_INFO).ok_or(CUT)?;
            let addend = u64_at(&loaded, at + R_ADDEND).ok_or(CUT)?;
            let symbol = (info >> R_INFO_SYMBOL_SHIFT) as usize;
            let value = match info as u32 {
                R_X86_64_RELATIVE => FILE_BASE.wrapping_add(addend),
                R_X86_64_64 | R_X86_64_GLOB_DAT | R_X86_64_JUMP_SLOT => {
                    match u64_at(&loaded, symbols + symbol * SYMBOL_SIZE + ST_VALUE) {
                        Some(defined) if defined != 0 => {
                            FILE_BASE.wrapping_add(defined).wrapping_add(addend)
                        }
                        _ => FOREIGN + (symbol as u64) * FOREIGN_STRIDE,
                    }
                }
                _ => continue,
            };
            if let Some(word) = loaded.get_mut(place..place + 8) {
                word.copy_from_slice(&value.to_le_bytes());
            }
        }
    }
    Ok((elf, loaded))
}

/// The server's linux64 `server.so`, for the tests that read the binary itself: the file
/// `NEXTSOLDIER_SERVER_SO` names (a steamcmd download of app 4020's x86-64 branch,
/// `bin/linux64/server.so`); none where it is not set, and those tests pass without reading it.
#[cfg(test)]
pub(crate) fn server_so() -> Option<Vec<u8>> {
    if !cfg!(engine = "linux64") {
        return None;
    }
    let path = std::env::var("NEXTSOLDIER_SERVER_SO").ok()?;
    Some(std::fs::read(&path).unwrap_or_else(|e| panic!("NEXTSOLDIER_SERVER_SO {path}: {e}")))
}

/// The engine's linux64 `engine.so`, beside `server_so`'s file in the same download; none
/// where that is not set.
#[cfg(test)]
pub(crate) fn engine_so() -> Option<Vec<u8>> {
    beside_server_so("engine.so")
}

/// The engine's linux64 `vphysics.so`, as `engine_so`.
#[cfg(test)]
pub(crate) fn vphysics_so() -> Option<Vec<u8>> {
    beside_server_so("vphysics.so")
}

#[cfg(test)]
fn beside_server_so(name: &str) -> Option<Vec<u8>> {
    if !cfg!(engine = "linux64") {
        return None;
    }
    let server = std::env::var("NEXTSOLDIER_SERVER_SO").ok()?;
    let path = std::path::Path::new(&server).with_file_name(name);
    Some(std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    const NAME: &str = "6Widget";
    const INIT: usize = 0x400;
    const FINI: usize = 0x500;

    /// A shared object of two segments: the first its headers, its relocations at 0x200,
    /// code from 0x400 to 0x500 and the class's name at 0x520; the second, at 0x1000 and
    /// stored at 0x600, its dynamic section and, at 0x1100, the class: a typeinfo (a foreign
    /// vtable, its name) and a vtable of two slots at offset-to-top 0, then one of one slot
    /// for a subobject at +8. Every pointer is a relocation, as a linker leaves them.
    pub(crate) fn widget() -> Vec<u8> {
        let mut file = vec![0u8; 0x900];
        let put = |file: &mut Vec<u8>, at: usize, words: &[u64]| {
            for (i, word) in words.iter().enumerate() {
                file[at + 8 * i..at + 8 * i + 8].copy_from_slice(&word.to_le_bytes());
            }
        };
        file[..6].copy_from_slice(b"\x7fELF\x02\x01");
        file[18] = 62;
        put(&mut file, 0x20, &[0x40]);
        file[0x36] = 56;
        file[0x38] = 3;
        // type and flags, offset, address, physical address, file size, size
        put(&mut file, 0x40, &[1 | 5 << 32, 0, 0, 0, 0x600, 0x600]);
        put(
            &mut file,
            0x78,
            &[1 | 6 << 32, 0x600, 0x1000, 0x1000, 0x300, 0x400],
        );
        put(
            &mut file,
            0xB0,
            &[2 | 6 << 32, 0x600, 0x1000, 0x1000, 0x80, 0x80],
        );
        file[0x520..0x520 + NAME.len()].copy_from_slice(NAME.as_bytes());
        // the dynamic section, at 0x1000
        put(
            &mut file,
            0x600,
            &[
                DT_INIT,
                INIT as u64,
                DT_FINI,
                FINI as u64,
                DT_SYMTAB,
                0x300,
                DT_RELA,
                0x200,
                DT_RELASZ,
                7 * RELA_SIZE as u64,
                0,
                0,
            ],
        );
        let relative = |place: u64, addend: u64| [place, R_X86_64_RELATIVE as u64, addend];
        let relocations = [
            [0x1100, 1 << 32 | R_X86_64_64 as u64, 16], // the typeinfo's own vtable: foreign
            relative(0x1108, 0x520),                    // its name
            relative(0x1128, 0x1100),                   // the vtable's typeinfo
            relative(0x1130, 0x410),
            relative(0x1138, 0x420),
            relative(0x1148, 0x1100), // the second table's typeinfo
            relative(0x1150, 0x430),
        ];
        for (i, entry) in relocations.iter().enumerate() {
            put(&mut file, 0x200 + i * RELA_SIZE, entry);
        }
        // the second table's offset-to-top: -8
        put(&mut file, 0x600 + 0x140, &[(-8i64) as u64]);
        file
    }

    #[test]
    fn test_of_file_reads_the_segments_and_where_the_code_is() {
        let elf = Elf::of_file(&widget()).unwrap();
        assert_eq!(elf.segments.len(), 2);
        assert_eq!(elf.segments[1].address, 0x1000);
        assert_eq!(elf.segments[1].size, 0x400, "its zero-filled tail too");
        assert_eq!(elf.code, INIT..FINI);
    }

    #[test]
    fn test_of_file_refuses_what_is_not_a_linux64_shared_object() {
        assert_eq!(
            Elf::of_file(&[0u8; 0x100]).err(),
            Some(ImageError::NotElf("no ELF magic"))
        );
        let mut other = widget();
        other[4] = 1; // a 32-bit one
        assert!(matches!(Elf::of_file(&other), Err(ImageError::NotElf(_))));
        let mut bare = widget();
        bare[0x38] = 2; // no dynamic section among its program headers
        assert_eq!(
            Elf::of_file(&bare).err(),
            Some(ImageError::NotElf("no dynamic section"))
        );
    }

    #[test]
    fn test_map_lays_the_file_out_with_its_pointers_made_absolute() {
        let (_, loaded) = map(&widget()).unwrap();
        assert_eq!(loaded.len(), 0x1400);
        assert_eq!(u64_at(&loaded, 0x1108), Some(FILE_BASE + 0x520));
        assert_eq!(u64_at(&loaded, 0x1130), Some(FILE_BASE + 0x410));
        let foreign = u64_at(&loaded, 0x1100).unwrap();
        assert!(
            foreign >= FOREIGN,
            "another library's symbol is outside the image"
        );
    }

    #[test]
    fn test_sections_split_a_segment_at_its_code() {
        let (elf, loaded) = map(&widget()).unwrap();
        let sections = elf.sections(|s| &loaded[s.address..s.address + s.size]);
        let shape: Vec<(usize, usize, bool)> = sections
            .iter()
            .map(|s| (s.rva, s.bytes.len(), s.executable))
            .collect();
        assert_eq!(
            shape,
            vec![
                (0, 0x400, false),
                (0x400, 0x100, true),
                (0x500, 0x100, false),
                (0x1000, 0x400, false),
            ]
        );
    }

    #[test]
    fn test_image_finds_a_class_by_its_typeinfo_with_each_tables_offset() {
        let (elf, loaded) = map(&widget()).unwrap();
        let image = elf.image(&loaded, FILE_BASE);
        assert_eq!(image.vtables(NAME).unwrap(), vec![(0x1130, 0), (0x1150, 8)]);
        assert_eq!(
            image.slots(0x1130),
            vec![0x410, 0x420],
            "up to the next table"
        );
        assert_eq!(image.slots(0x1150), vec![0x430]);
        assert_eq!(
            image.vtables("6Gadget"),
            Err(ImageError::NoClass("6Gadget".into()))
        );
    }

    #[test]
    fn test_image_a_typeinfos_base_list_is_not_a_vtable() {
        // a derived class's typeinfo at 0x1200: its vtable, its name, then its base's typeinfo
        let mut file = widget();
        let at = 0x200 + 7 * RELA_SIZE;
        for (i, word) in [0x1210u64, R_X86_64_RELATIVE as u64, 0x1100]
            .iter()
            .enumerate()
        {
            file[at + 8 * i..at + 8 * i + 8].copy_from_slice(&word.to_le_bytes());
        }
        file[0x600 + 0x48..0x600 + 0x50].copy_from_slice(&(8 * RELA_SIZE as u64).to_le_bytes());
        let (elf, loaded) = map(&file).unwrap();
        let image = elf.image(&loaded, FILE_BASE);
        assert_eq!(image.vtables(NAME).unwrap().len(), 2);
    }

    /// The server's own binary, when this machine has it.
    #[test]
    fn test_the_servers_binary_has_the_classes_the_engine_binding_needs() {
        let Some(file) = server_so() else {
            return;
        };
        let (elf, loaded) = map(&file).unwrap();
        let image = elf.image(&loaded, FILE_BASE);
        let tables = |name: &str| -> Vec<(usize, usize)> {
            image
                .vtables(name)
                .unwrap()
                .iter()
                .map(|t| (t.1, image.slots(t.0).len()))
                .collect()
        };
        assert_eq!(tables("6ActionI11CLuaNextBotE"), vec![(0, 92), (8, 10)]);
        assert_eq!(tables("13CLuaBehaviour"), vec![(0, 92), (8, 10)]);
        assert_eq!(tables("7IVision"), vec![(0, 74)]);
        assert_eq!(tables("17CLuaNextBotVision"), vec![(0, 75)]);
        assert_eq!(tables("5IBody"), vec![(0, 83)]);
        assert_eq!(tables("12CKnownEntity"), vec![(0, 21)]);
        assert_eq!(
            tables("N11CLuaNextBot20CLuaNextBotIntentionE"),
            vec![(0, 55), (0x20, 10)]
        );
        assert_eq!(tables("11CLuaNextBot").len(), 2);
    }
}
