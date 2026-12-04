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
#[cfg(test)]
const SHT_NOBITS: u32 = 8;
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

/// The file as `parse_file` reads it, with what its static initialisers write replayed (the
/// tests'): the words each `.init_array` function stores (`static_stores`) written into the
/// writable parts, `.bss` (zero in the file) made one of them. GMod's Lua method tables are such
/// words, so a reader of them can be held to the file (`lua_itanium`).
#[cfg(test)]
pub(crate) fn parse_file_initialized(bytes: &[u8]) -> Result<Image<'static>, ImageError> {
    let image = parse_file(bytes)?;
    let (headers, strings) = sections(bytes).ok_or(ImageError::NotElf)?;
    let named = |wanted: &[u8]| headers.iter().find(|s| name(bytes, strings, s) == wanted);
    let mut parts: Vec<(Segment, Cow<'static, [u8]>)> = image
        .all()
        .map(|(segment, bytes)| (*segment, Cow::Owned(bytes.to_vec())))
        .collect();
    if let Some(bss) = named(b".bss").filter(|s| s.kind == SHT_NOBITS) {
        parts.push((
            Segment {
                rva: bss.address as usize,
                size: bss.size,
                executable: false,
                writable: true,
            },
            Cow::Owned(vec![0; bss.size]),
        ));
    }
    let initialisers: Vec<usize> = named(b".init_array")
        .map(|array| {
            (0..array.size / 8)
                .filter_map(|i| image.word(array.address as usize + 8 * i))
                .map(|word| word as usize)
                .collect()
        })
        .unwrap_or_default();
    for function in initialisers {
        for (at, value) in static_stores(&image, function) {
            let Some((segment, held)) = parts
                .iter_mut()
                .find(|(s, _)| s.writable && (s.rva..s.rva + s.size).contains(&at))
            else {
                continue;
            };
            let into = at - segment.rva;
            if let Some(word) = held.to_mut().get_mut(into..into + 8) {
                word.copy_from_slice(&value.to_le_bytes());
            }
        }
    }
    Ok(Image::from_parts(image.base, parts))
}

/// How much of a static initialiser is decoded: GMod's longest are a few kilobytes.
#[cfg(test)]
const INITIALISER: usize = 0x2_0000;

/// The registers a call may change (SysV): rax, rcx, rdx, rsi, rdi, r8 to r11.
#[cfg(test)]
const CALLER_SAVED: [u8; 9] = [0, 1, 2, 6, 7, 8, 9, 10, 11];

/// The 64-bit words the static initialiser at `function` stores at fixed addresses, in order: a
/// `mov qword [rip+x], r64` whose register holds an address a `lea r64, [rip+y]` loaded (and no
/// call or other write took since), or a `mov qword [rip+x], imm32`. Its body is decoded to its
/// first return or jump (`x86::decode`), straight through, its branches not followed: GCC's
/// initialisers of method tables run straight. Nothing where it does not decode.
#[cfg(test)]
fn static_stores(image: &Image, function: usize) -> Vec<(usize, u64)> {
    use crate::memory::x86;
    let Some(body) = image
        .code_upto(function, INITIALISER)
        .and_then(|code| x86::decode(code, function))
    else {
        return Vec::new();
    };
    let mut held: [Option<u64>; 16] = [None; 16];
    let mut stores = Vec::new();
    for instruction in &body {
        match effect(instruction) {
            Effect::Load(register, value) => held[register as usize] = Some(value),
            Effect::Store(at, register) => {
                if let Some(value) = held[register as usize] {
                    stores.push((at, value));
                }
            }
            Effect::Constant(at, value) => stores.push((at, value)),
            Effect::Call => CALLER_SAVED.iter().for_each(|&r| held[r as usize] = None),
            Effect::Writes(registers) => registers.iter().for_each(|&r| held[r as usize] = None),
        }
    }
    stores
}

/// What one instruction does to the registers and words `static_stores` follows.
#[cfg(test)]
enum Effect {
    /// `lea r64, [rip+x]`: the register holds x.
    Load(u8, u64),
    /// `mov qword [rip+x], r64`.
    Store(usize, u8),
    /// `mov qword [rip+x], imm32`, sign-extended.
    Constant(usize, u64),
    /// A call: the caller-saved registers are the callee's.
    Call,
    /// The general registers it may write (more than it does, never fewer).
    Writes(Vec<u8>),
}

/// One instruction's effect, read from its bytes (`x86::Instruction`).
#[cfg(test)]
fn effect(instruction: &crate::memory::x86::Instruction) -> Effect {
    use crate::memory::x86::Flow;
    let bytes = &instruction.masked;
    let mut at = 0;
    while matches!(
        bytes.get(at),
        Some(0x66 | 0x67 | 0xF0 | 0xF2 | 0xF3 | 0x2E | 0x3E | 0x64 | 0x65)
    ) {
        at += 1;
    }
    let rex = match bytes.get(at) {
        Some(&b) if b & 0xF0 == 0x40 => {
            at += 1;
            b
        }
        _ => 0,
    };
    let wide = rex & 8 != 0;
    let Some(&opcode) = bytes.get(at) else {
        return Effect::Writes(Vec::new());
    };
    let modrm = bytes.get(at + 1).copied().unwrap_or(0);
    let reg = ((modrm >> 3) & 7) | ((rex & 4) << 1);
    let rm = (modrm & 7) | ((rex & 1) << 3);
    let direct = modrm >> 6 == 3;
    let rip = modrm & 0xC7 == 0x05;
    let target = instruction.target.map(|t| t as u64);
    if instruction.flow == Flow::Call {
        return Effect::Call;
    }
    match (opcode, target) {
        (0x8D, Some(address)) if wide && rip => Effect::Load(reg, address),
        (0x89, Some(address)) if wide && rip => Effect::Store(address as usize, reg),
        (0xC7, Some(address)) if wide && rip => {
            let imm = bytes
                .len()
                .checked_sub(4)
                .and_then(|from| bytes.get(from..));
            let value = imm
                .and_then(|imm| imm.try_into().ok())
                .map(|imm: [u8; 4]| i32::from_le_bytes(imm) as i64 as u64);
            match value {
                Some(value) => Effect::Constant(address as usize, value),
                None => Effect::Writes(Vec::new()),
            }
        }
        // stores, compares and tests write no register but where their r/m is one
        (0x88 | 0x89 | 0xC6 | 0xC7 | 0x01 | 0x09 | 0x11 | 0x19 | 0x21 | 0x29 | 0x31, _)
        | (0x80 | 0x81 | 0x83 | 0xC0 | 0xC1 | 0xD0..=0xD3 | 0xFE | 0xFF, _) => {
            Effect::Writes(if direct { vec![rm] } else { Vec::new() })
        }
        (0x38..=0x3D | 0x84 | 0x85 | 0xA8 | 0xA9 | 0x50..=0x57 | 0x68 | 0x6A | 0x90, _) => {
            Effect::Writes(Vec::new())
        }
        (0xB8..=0xBF | 0x58..=0x5F, _) => Effect::Writes(vec![(opcode & 7) | ((rex & 1) << 3)]),
        (0x0F, _) => {
            let second = bytes.get(at + 1).copied().unwrap_or(0);
            let modrm = bytes.get(at + 2).copied().unwrap_or(0);
            let reg = ((modrm >> 3) & 7) | ((rex & 4) << 1);
            let rm = (modrm & 7) | ((rex & 1) << 3);
            match second {
                // SSE moves and arithmetic, prefetches and nops: no general register written
                0x10..=0x1F | 0x28 | 0x29 | 0x2A | 0x2B | 0x2E | 0x2F | 0x51..=0x6F | 0xD6 => {
                    Effect::Writes(Vec::new())
                }
                0x80..=0x8F => Effect::Writes(Vec::new()),
                0x90..=0x9F => Effect::Writes(if modrm >> 6 == 3 {
                    vec![rm]
                } else {
                    Vec::new()
                }),
                _ => Effect::Writes(if modrm >> 6 == 3 {
                    vec![reg, rm]
                } else {
                    vec![reg]
                }),
            }
        }
        // whatever else has a ModRM may write its reg (and its r/m when that is a register);
        // without one, rax and rdx (cdq, the string operations' and the like)
        _ => Effect::Writes(match direct {
            true => vec![reg, rm, 0, 2],
            false => vec![reg, 0, 2],
        }),
    }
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
        /// (name, address, bytes, flags, type, size): a NOBITS section has no bytes, its size.
        sections: Vec<(String, u64, Vec<u8>, u64, u32, usize)>,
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
            let size = data.len();
            self.sections
                .push((name.to_owned(), address, data, flags, 1, size));
            self
        }

        /// A section of type `kind` (`.init_array`'s INIT_ARRAY, 14) `name` at `address`.
        pub(crate) fn typed(
            mut self,
            name: &str,
            address: u64,
            data: Vec<u8>,
            flags: u64,
            kind: u32,
        ) -> Elf {
            let size = data.len();
            self.sections
                .push((name.to_owned(), address, data, flags, kind, size));
            self
        }

        /// A NOBITS section (`.bss`) `name` at `address`, `size` bytes once loaded, none in the
        /// file.
        pub(crate) fn nobits(mut self, name: &str, address: u64, size: usize) -> Elf {
            self.sections
                .push((name.to_owned(), address, Vec::new(), WRITE, 8, size));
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
            for (name, address, data, flags, kind, size) in &self.sections {
                headers.push((names.len(), *kind, *flags, *address, file.len(), *size));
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
            let end = self.sections.iter().map(|s| s.1 + s.5 as u64).max();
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

    /// `bytes` then `target`'s displacement from the instruction's end (`rest` after it).
    fn rip(at: &mut usize, code: &mut Vec<u8>, bytes: &[u8], target: usize, rest: &[u8]) {
        let end = *at + bytes.len() + 4 + rest.len();
        code.extend_from_slice(bytes);
        code.extend_from_slice(&((target as i64 - end as i64) as i32).to_le_bytes());
        code.extend_from_slice(rest);
        *at = end;
    }

    /// A static initialiser as GCC writes GMod's Lua method entries: the empty string kept in
    /// rbx, a name and a function loaded by `lea` and stored, a constant stored; a value a call or
    /// a write took from its register is not stored.
    fn initialised_file() -> Vec<u8> {
        let (text, name, empty, function, entry) = (0x1000, 0x3001, 0x3006, 0x1100, 0x5000);
        let mut code = vec![0x55];
        let mut at = text + 1;
        rip(&mut at, &mut code, &[0x48, 0x8D, 0x1D], empty, &[]); // lea rbx, [rip+empty]
        rip(&mut at, &mut code, &[0x48, 0x8D, 0x05], name, &[]); // lea rax, [rip+name]
        rip(&mut at, &mut code, &[0x48, 0x89, 0x05], entry, &[]); // mov [rip+entry], rax
        rip(&mut at, &mut code, &[0x48, 0x89, 0x1D], entry + 8, &[]); // mov [rip+entry+8], rbx
        rip(&mut at, &mut code, &[0x48, 0x8D, 0x05], function, &[]); // lea rax, [rip+function]
        rip(&mut at, &mut code, &[0xE8], function, &[]); // call: rax is the callee's now
        rip(&mut at, &mut code, &[0x48, 0x89, 0x05], entry + 0x28, &[]); // not stored
        rip(&mut at, &mut code, &[0x48, 0x8D, 0x0D], function, &[]); // lea rcx, [rip+function]
        rip(&mut at, &mut code, &[0x48, 0x89, 0x0D], entry + 16, &[]); // mov [rip+entry+16], rcx
        rip(
            &mut at,
            &mut code,
            &[0x48, 0xC7, 0x05],
            entry + 24,
            &[7, 0, 0, 0],
        ); // mov qword, 7
        code.extend_from_slice(&[0x31, 0xDB]); // xor ebx, ebx
        at += 2;
        rip(&mut at, &mut code, &[0x48, 0x89, 0x1D], entry + 0x20, &[]); // rbx is 0: not stored
        code.extend_from_slice(&[0x5D, 0xE9, 0, 0, 0, 0]); // pop rbp; jmp
        code.resize(0x100, 0xCC);
        code.push(0xC3); // the function, at 0x1100
        Elf::new()
            .section(".text", text as u64, code, CODE)
            .typed(".init_array", 0x2000, vec![0; 8], WRITE, 14)
            .section(
                ".rodata",
                0x3000,
                b"\0Name\0\0".to_vec(),
                super::fixture::READ,
            )
            .nobits(".bss", entry as u64, 0x40)
            .relative(&[(0x2000, text as u64)])
            .build()
    }

    #[test]
    fn test_parse_file_initialized_writes_what_static_init_stores() -> Result<(), ImageError> {
        let file = initialised_file();
        let image = parse_file_initialized(&file)?;
        assert_eq!(image.word(0x5000), Some(0x3001), "the name");
        assert_eq!(
            image.word(0x5008),
            Some(0x3006),
            "rbx, kept across the call"
        );
        assert_eq!(image.word(0x5010), Some(0x1100), "the function");
        assert_eq!(image.word(0x5018), Some(7), "a constant");
        assert_eq!(image.word(0x5020), Some(0), "rbx written over");
        assert_eq!(image.word(0x5028), Some(0), "rax, the callee's");
        assert!(image.segments().any(|s| s.rva == 0x5000 && s.writable));
        assert_eq!(
            crate::memory::lua_itanium::methods(&image, "Name"),
            vec![0x1100]
        );
        assert_eq!(
            parse_file(&file)?.word(0x5000),
            None,
            ".bss is not in the file"
        );
        Ok(())
    }

    /// GMod's own: the Lua method tables rebuilt from server.so's static init hold the entries
    /// the running process holds (`live.py`, `bss.py` of the experiments).
    #[test]
    fn test_parse_file_initialized_rebuilds_gmods_lua_method_tables() -> Result<(), ImageError> {
        let Some(bytes) = crate::memory::image::server_so() else {
            return Ok(());
        };
        let image = parse_file_initialized(&bytes)?;
        let methods = |name| crate::memory::lua_itanium::methods(&image, name);
        assert_eq!(methods("GetCostSoFar"), vec![0xC5_BE50]);
        assert_eq!(methods("Compute"), vec![0x10D_82F0]);
        assert_eq!(
            methods("ComputeAdjacentConnectionHeightChange"),
            vec![0xC5_B530]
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
