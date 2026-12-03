//! A win64 PE image as an `Image`: its sections, read from the headers of a file's bytes (the
//! tests) or a mapped module's (the server), which differ only in where a section starts. And
//! the readers that lean on how MSVC builds GMod's server.dll: the Lua methods' static tables
//! (their entries are in the file), and SendProp offsets passed in MSVC's argument registers.

use crate::memory::error::ImageError;
use crate::memory::image::{u64_at, Image, Segment};

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// IMAGE_SCN_MEM_EXECUTE and IMAGE_SCN_MEM_WRITE.
const EXECUTE: u32 = 0x2000_0000;
const WRITE: u32 = 0x8000_0000;

/// Parses the headers of a PE32+ file (`mapped` None, its preferred base) or of a module mapped
/// at `mapped`, whose sections sit at their RVAs.
pub fn parse(bytes: &[u8], mapped: Option<u64>) -> Result<Image<'_>, ImageError> {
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
    let mut parts = Vec::with_capacity(count);
    for i in 0..count {
        let at = pe + 24 + optional + i * 40;
        let virtual_size = u32_at(bytes, at + 8).ok_or(ImageError::NotPe)? as usize;
        let rva = u32_at(bytes, at + 12).ok_or(ImageError::NotPe)? as usize;
        let raw_size = u32_at(bytes, at + 16).ok_or(ImageError::NotPe)? as usize;
        let raw = u32_at(bytes, at + 20).ok_or(ImageError::NotPe)? as usize;
        let flags = u32_at(bytes, at + 36).ok_or(ImageError::NotPe)?;
        let (size, start) = match mapped {
            Some(_) => (virtual_size, rva),
            None => (virtual_size.min(raw_size), raw),
        };
        let held = bytes
            .get(start.min(bytes.len())..(start + size).min(bytes.len()))
            .unwrap_or(&[]);
        parts.push((
            Segment {
                rva,
                size,
                executable: flags & EXECUTE != 0,
                writable: flags & WRITE != 0,
            },
            held,
        ));
    }
    Ok(Image::new(mapped.unwrap_or(preferred), parts))
}

/// The readers built on how MSVC lays GMod's server.dll out.
impl Image<'_> {
    /// The C function of the Lua method `name`, as an RVA: its entry in a class's static
    /// table holds a pointer to its name, an empty string, then the function.
    pub fn lua_method(&self, name: &str) -> Option<usize> {
        const FUNCTION_AFTER_NAME: usize = 16;
        let wanted = [b"\0", name.as_bytes(), b"\0"].concat();
        for (segment, bytes) in self.data() {
            let Some(at) = bytes.windows(wanted.len()).position(|w| w == wanted) else {
                continue;
            };
            let entry = self.pointer_to(segment.rva + at + 1)?;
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
            for (_, bytes) in self.data() {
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

    /// The offsets the server's SendProps of the field `name` are made with: a `lea rdx, [rip +
    /// name]` and, within the next 16 bytes, the `mov r8d, imm32` that is SendPropInt's offset
    /// argument. A field each send table names apart, read with no Lua and no symbol.
    pub fn send_prop_offsets(&self, name: &str) -> Vec<u32> {
        let targets = self.strings(name);
        let mut offsets = Vec::new();
        for (segment, code) in self.all().filter(|(s, _)| s.executable) {
            for at in 0..code.len().saturating_sub(23) {
                if code[at..at + 3] != [0x48, 0x8D, 0x15] {
                    continue;
                }
                let disp =
                    i32::from_le_bytes([code[at + 3], code[at + 4], code[at + 5], code[at + 6]]);
                let target = (segment.rva as i64 + at as i64 + 7 + disp as i64) as usize;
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
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: u64 = 0x1_8000_0000;

    #[test]
    fn what_is_not_a_win64_pe_is_refused() {
        assert_eq!(parse(&[0u8; 0x100], None).err(), Some(ImageError::NotPe));
    }

    /// A section's zero-filled tail (a static like gEntList) exists only once mapped.
    #[test]
    fn a_mapped_section_runs_its_whole_virtual_size_and_a_files_only_what_it_stores(
    ) -> Result<(), ImageError> {
        let mut header = vec![0u8; 0x4000];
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
        header[section + 36..section + 40].copy_from_slice(&(WRITE | 0x40).to_le_bytes());
        header[0x400] = 0xAA; // the file's first byte of it
        header[0x1000] = 0xBB; // the mapped module's
        let file = parse(&header, None)?;
        let segment = file.segments().next().copied();
        assert_eq!(segment.map(|s| (s.size, s.writable)), Some((0x200, true)));
        assert_eq!(file.code(0x1000, 1), Some(&[0xAA][..]));
        assert_eq!(file.code(0x1200, 1), None, "past what the file stores");
        let mapped = parse(&header, Some(BASE))?;
        assert_eq!(mapped.segments().next().map(|s| s.size), Some(0x3000));
        assert_eq!(mapped.code(0x1000, 1), Some(&[0xBB][..]));
        assert_eq!(mapped.base, BASE);
        Ok(())
    }
}
