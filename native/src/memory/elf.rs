//! A linux64 ELF shared object as an `Image`. In the server, the loader has mapped its
//! `PT_LOAD` segments and applied its relocations, so the parts are taken as they lie
//! (`from_segments`, given them by `sys`). Read from its file (the tests), its sections are the
//! parts, at their addresses (the RVAs, base 0), and its `R_X86_64_RELATIVE` relocations are
//! applied as the loader would with base 0, so a pointer reads as its RVA, as a mapped module's
//! reads as its address. Words bound by symbol (a typeinfo's vptr into libstdc++) are left as the
//! file has them: nothing the readers follow.

use crate::memory::error::ImageError;
use crate::memory::image::{u64_at, Image, Segment};
use std::borrow::Cow;

const SHT_RELA: u32 = 4;
/// The section types holding the program's own code and data: PROGBITS and the init, fini and
/// preinit arrays. Not the linker's tables (relocations, symbols, hashes, `.dynamic`), whose
/// words restate addresses the program holds.
const PROGRAM: [u32; 4] = [1, 14, 15, 16];
const SHF_WRITE: u64 = 1;
const SHF_ALLOC: u64 = 2;
const R_X86_64_RELATIVE: u64 = 8;
const EM_X86_64: u16 = 62;
const SECTION_HEADER: usize = 64;
const RELA: usize = 24;

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// A section header's fields this reader uses.
struct Section {
    name: usize,
    kind: u32,
    flags: u64,
    address: u64,
    offset: usize,
    size: usize,
}

fn sections(bytes: &[u8]) -> Option<(Vec<Section>, usize)> {
    let table = usize::try_from(u64_at(bytes, 0x28)?).ok()?;
    let count = u16_at(bytes, 0x3C)? as usize;
    let names = u16_at(bytes, 0x3E)? as usize;
    let mut found = Vec::with_capacity(count);
    for i in 0..count {
        let at = table + i * SECTION_HEADER;
        found.push(Section {
            name: u32_at(bytes, at)? as usize,
            kind: u32_at(bytes, at + 4)?,
            flags: u64_at(bytes, at + 8)?,
            address: u64_at(bytes, at + 16)?,
            offset: usize::try_from(u64_at(bytes, at + 24)?).ok()?,
            size: usize::try_from(u64_at(bytes, at + 32)?).ok()?,
        });
    }
    let strings = found.get(names)?.offset;
    Some((found, strings))
}

fn name<'b>(bytes: &'b [u8], strings: usize, section: &Section) -> &'b [u8] {
    let from = &bytes[(strings + section.name).min(bytes.len())..];
    &from[..from.iter().position(|b| *b == 0).unwrap_or(from.len())]
}

/// Reads a 64-bit little-endian x86-64 ELF file: each loaded section of the program's code or data
/// a part at its address (`.text` alone executable, the reading the offline checks hold the loaded one to),
/// its `R_X86_64_RELATIVE` relocations applied with base 0.
pub fn parse_file(bytes: &[u8]) -> Result<Image<'_>, ImageError> {
    if bytes.get(..6) != Some(b"\x7fELF\x02\x01") || u16_at(bytes, 18) != Some(EM_X86_64) {
        return Err(ImageError::NotElf);
    }
    let (headers, strings) = sections(bytes).ok_or(ImageError::NotElf)?;
    let mut parts: Vec<(Segment, Cow<'_, [u8]>)> = Vec::new();
    for section in &headers {
        if section.flags & SHF_ALLOC == 0
            || !PROGRAM.contains(&section.kind)
            || section.address == 0
            || section.size == 0
        {
            continue;
        }
        let held = bytes
            .get(section.offset..section.offset + section.size)
            .ok_or(ImageError::NotElf)?;
        parts.push((
            Segment {
                rva: section.address as usize,
                size: section.size,
                executable: name(bytes, strings, section) == b".text",
                writable: section.flags & SHF_WRITE != 0,
            },
            Cow::Borrowed(held),
        ));
    }
    for section in headers.iter().filter(|s| s.kind == SHT_RELA) {
        let table = bytes
            .get(section.offset..section.offset + section.size)
            .ok_or(ImageError::NotElf)?;
        for entry in table.chunks_exact(RELA) {
            let (Some(at), Some(info), Some(addend)) =
                (u64_at(entry, 0), u64_at(entry, 8), u64_at(entry, 16))
            else {
                continue;
            };
            if info & 0xFFFF_FFFF != R_X86_64_RELATIVE {
                continue;
            }
            let at = at as usize;
            let Some((segment, held)) = parts
                .iter_mut()
                .find(|(s, _)| (s.rva..s.rva + s.size).contains(&at))
            else {
                continue;
            };
            let into = at - segment.rva;
            if let Some(word) = held.to_mut().get_mut(into..into + 8) {
                word.copy_from_slice(&addend.to_le_bytes());
            }
        }
    }
    Ok(Image::from_parts(0, parts))
}

/// The image of a module the loader mapped at `base`: its `PT_LOAD` segments as `sys` found them.
pub fn from_segments(base: u64, parts: Vec<(Segment, &'static [u8])>) -> Image<'static> {
    Image::new(base, parts)
}

/// A hand-built ELF file for the tests: named sections at addresses, and RELATIVE relocations.
#[cfg(test)]
pub(crate) mod fixture {
    /// A section's flags: SHF_ALLOC with SHF_EXECINSTR, alone, or with SHF_WRITE.
    pub(crate) const CODE: u64 = 2 | 4;
    pub(crate) const READ: u64 = 2;
    pub(crate) const WRITE: u64 = 2 | 1;

    /// The lowest address the fixture loads `.rela.dyn` at.
    pub(crate) const RELA_DYN: u64 = 0x10_0000;

    /// What the file will hold.
    #[derive(Default)]
    pub(crate) struct Elf {
        sections: Vec<(String, u64, Vec<u8>, u64)>,
        relative: Vec<(u64, u64)>,
    }

    impl Elf {
        pub(crate) fn new() -> Elf {
            Elf::default()
        }

        /// A PROGBITS section `name` at `address`, holding `data`, with `flags`.
        pub(crate) fn section(
            mut self,
            name: &str,
            address: u64,
            data: Vec<u8>,
            flags: u64,
        ) -> Elf {
            self.sections.push((name.to_owned(), address, data, flags));
            self
        }

        /// R_X86_64_RELATIVE relocations: (where, the addend written there).
        pub(crate) fn relative(mut self, pointers: &[(u64, u64)]) -> Elf {
            self.relative.extend_from_slice(pointers);
            self
        }

        /// The file: the ELF header, each section's bytes, `.rela.dyn`, `.shstrtab`, then the
        /// section headers (a null one first).
        pub(crate) fn build(self) -> Vec<u8> {
            let mut file = vec![0u8; 0x40];
            let mut names = vec![0u8];
            // (name, type, flags, address, offset, size)
            let mut headers = vec![(0usize, 0u32, 0u64, 0u64, 0usize, 0usize)];
            for (name, address, data, flags) in &self.sections {
                headers.push((names.len(), 1, *flags, *address, file.len(), data.len()));
                names.extend_from_slice(name.as_bytes());
                names.push(0);
                file.extend_from_slice(data);
            }
            let rela: Vec<u8> = self
                .relative
                .iter()
                .flat_map(|&(at, to)| [at, super::R_X86_64_RELATIVE, to])
                .flat_map(u64::to_le_bytes)
                .collect();
            // loaded, as a linker lays it: at an address past every section's
            let end = self.sections.iter().map(|s| s.1 + s.2.len() as u64).max();
            let at = end.map_or(RELA_DYN, |end| end.next_multiple_of(0x1000).max(RELA_DYN));
            headers.push((names.len(), super::SHT_RELA, 2, at, file.len(), rela.len()));
            names.extend_from_slice(b".rela.dyn\0");
            file.extend_from_slice(&rela);
            let strings = headers.len();
            headers.push((names.len(), 3, 0, 0, file.len(), 0));
            names.extend_from_slice(b".shstrtab\0");
            let last = headers.len() - 1;
            headers[last].5 = names.len();
            file.extend_from_slice(&names);
            let table = file.len();
            for (name, kind, flags, address, offset, size) in headers.iter().copied() {
                file.extend_from_slice(&(name as u32).to_le_bytes());
                file.extend_from_slice(&kind.to_le_bytes());
                file.extend_from_slice(&flags.to_le_bytes());
                file.extend_from_slice(&address.to_le_bytes());
                file.extend_from_slice(&(offset as u64).to_le_bytes());
                file.extend_from_slice(&(size as u64).to_le_bytes());
                file.extend_from_slice(&[0u8; 24]);
            }
            file[..6].copy_from_slice(b"\x7fELF\x02\x01");
            file[6] = 1;
            file[16..18].copy_from_slice(&3u16.to_le_bytes());
            file[18..20].copy_from_slice(&super::EM_X86_64.to_le_bytes());
            file[0x28..0x30].copy_from_slice(&(table as u64).to_le_bytes());
            file[0x3A..0x3C].copy_from_slice(&(super::SECTION_HEADER as u16).to_le_bytes());
            file[0x3C..0x3E].copy_from_slice(&(headers.len() as u16).to_le_bytes());
            file[0x3E..0x40].copy_from_slice(&(strings as u16).to_le_bytes());
            file
        }
    }

    /// Where the section `name` starts in `file`.
    pub(crate) fn file_offset(file: &[u8], name: &str) -> Option<usize> {
        let (headers, strings) = super::sections(file)?;
        headers
            .iter()
            .find(|s| super::name(file, strings, s) == name.as_bytes())
            .map(|s| s.offset)
    }
}

#[cfg(test)]
mod tests {
    use super::fixture::{Elf, CODE, WRITE};
    use super::*;

    #[test]
    fn test_elf_parse_file_applies_relative_relocations() -> Result<(), ImageError> {
        let mut data = vec![0u8; 0x20];
        data[0x18..0x20].copy_from_slice(&0x1234u64.to_le_bytes()); // a word no relocation names
        let file = Elf::new()
            .section(".text", 0x1000, vec![0xC3; 0x10], CODE)
            .section(".data.rel.ro", 0x3000, data, WRITE)
            .relative(&[(0x3000, 0x1008), (0x3010, 0x3018)])
            .build();
        let image = parse_file(&file)?;
        assert_eq!(image.base, 0);
        assert_eq!(image.word(0x3000), Some(0x1008));
        assert_eq!(image.word(0x3008), Some(0), "left as the file has it");
        assert_eq!(image.word(0x3010), Some(0x3018));
        assert_eq!(image.word(0x3018), Some(0x1234));
        assert!(image.is_code(0x1008) && !image.is_code(0x3000));
        assert_eq!(image.slots(0x3000), vec![0x1008]);
        assert!(image.segments().any(|s| s.rva == 0x3000 && s.writable));
        Ok(())
    }

    /// A relocation table is loaded too, and its addends equal the pointers they make: read as
    /// data, each would be a second pointer to what it relocates. Only the program's own
    /// sections are parts.
    #[test]
    fn test_elf_parse_file_leaves_the_relocation_tables_out() -> Result<(), ImageError> {
        let file = Elf::new()
            .section(".text", 0x1000, vec![0xC3; 0x10], CODE)
            .section(".data.rel.ro", 0x3000, vec![0u8; 0x10], WRITE)
            .relative(&[(0x3000, 0x1008)])
            .build();
        let image = parse_file(&file)?;
        assert_eq!(image.pointers_to(0x1008, false), vec![0x3000]);
        assert_eq!(
            image.word(super::fixture::RELA_DYN as usize + 16),
            None,
            "no part there"
        );
        Ok(())
    }

    #[test]
    fn test_elf_parse_file_refuses_what_is_not_an_x86_64_elf() {
        assert_eq!(parse_file(&[0u8; 0x40]).err(), Some(ImageError::NotElf));
        let mut file = Elf::new().build();
        file[18] = 3; // EM_386
        assert_eq!(parse_file(&file).err(), Some(ImageError::NotElf));
        let mut cut = Elf::new()
            .section(".text", 0x1000, vec![0xC3; 0x10], CODE)
            .build();
        cut.truncate(0x48);
        assert_eq!(parse_file(&cut).err(), Some(ImageError::NotElf));
    }

    #[test]
    fn test_elf_from_segments_reads_the_parts_at_the_base() {
        static CODE_BYTES: [u8; 4] = [0x55, 0x5D, 0xC3, 0x90];
        let image = from_segments(
            0x7F00_0000_0000,
            vec![(
                Segment {
                    rva: 0,
                    size: 4,
                    executable: true,
                    writable: false,
                },
                &CODE_BYTES,
            )],
        );
        assert_eq!(image.base, 0x7F00_0000_0000);
        assert_eq!(image.code(1, 2), Some(&[0x5D, 0xC3][..]));
    }
}
