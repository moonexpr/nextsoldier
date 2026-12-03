//! Linux's module calls: `dl_iterate_phdr` for a loaded object's `PT_LOAD` segments as the loader
//! mapped them. Declared by hand (`dl_phdr_info`'s leading fields, `Elf64_Phdr`), as glibc lays
//! them out on x86-64: no `libc` crate for three declarations.

use crate::memory::image::Segment;
use crate::sys::ModuleError;
use std::ffi::{c_char, c_int, c_void, CStr};

/// `PT_LOAD`: a segment the loader maps.
const PT_LOAD: u32 = 1;
/// `PF_X`, `PF_W`: a segment's flags for code and for writable data.
const PF_X: u32 = 1;
const PF_W: u32 = 2;

/// `Elf64_Phdr`.
#[repr(C)]
struct ProgramHeader {
    kind: u32,
    flags: u32,
    offset: u64,
    address: u64,
    physical: u64,
    file_size: u64,
    memory_size: u64,
    align: u64,
}

/// `struct dl_phdr_info`'s leading fields, all `dl_iterate_phdr` is asked for here.
#[repr(C)]
struct ObjectInfo {
    base: u64,
    name: *const c_char,
    headers: *const ProgramHeader,
    count: u16,
}

type Visit = unsafe extern "C" fn(*mut ObjectInfo, usize, *mut c_void) -> c_int;

extern "C" {
    fn dl_iterate_phdr(visit: Visit, data: *mut c_void) -> c_int;
}

/// A loaded object as the loader mapped it: its base, and each `PT_LOAD` segment with its bytes.
pub struct Module {
    /// Where it is mapped: what its program headers' addresses are relative to.
    pub base: u64,
    /// Its `PT_LOAD` segments, each with its mapped bytes (`p_memsz` of them: `.bss` too).
    pub parts: Vec<(Segment, &'static [u8])>,
}

/// What a walk of the loaded objects found: every object whose path is the wanted file's.
struct Walk<'a> {
    file_name: &'a [u8],
    found: Vec<(String, Module)>,
}

/// Whether `path` names the file `file_name`: the whole path, or its last component.
fn names(path: &[u8], file_name: &[u8]) -> bool {
    path == file_name
        || (path.len() > file_name.len()
            && path.ends_with(file_name)
            && path[path.len() - file_name.len() - 1] == b'/')
}

unsafe extern "C" fn visit(info: *mut ObjectInfo, _size: usize, data: *mut c_void) -> c_int {
    // SAFETY: `data` is the `Walk` `loaded` passed, alive for the walk; `info` the loader's,
    // alive for this call, its name a C string (empty for the program) and its headers `count`
    // program headers.
    let (walk, info) = (&mut *data.cast::<Walk>(), &*info);
    let path = if info.name.is_null() {
        &[][..]
    } else {
        CStr::from_ptr(info.name).to_bytes()
    };
    if !names(path, walk.file_name) {
        return 0;
    }
    let headers = std::slice::from_raw_parts(info.headers, info.count as usize);
    let parts = headers
        .iter()
        .filter(|header| header.kind == PT_LOAD)
        .map(|header| {
            let segment = Segment {
                rva: header.address as usize,
                size: header.memory_size as usize,
                executable: header.flags & PF_X != 0,
                writable: header.flags & PF_W != 0,
            };
            // SAFETY: the loader maps each PT_LOAD's `p_memsz` bytes from `base + p_vaddr`,
            // readable (its file bytes, then zeroes), for as long as the object stays loaded.
            let bytes = std::slice::from_raw_parts(
                (info.base + header.address) as *const u8,
                header.memory_size as usize,
            );
            (segment, bytes)
        })
        .collect();
    walk.found.push((
        String::from_utf8_lossy(path).into_owned(),
        Module {
            base: info.base,
            parts,
        },
    ));
    0
}

/// The object `file_name` (`server.so`) as mapped in this process: the one whose path ends in it.
/// None loaded, or more than one, is refused, naming them.
///
/// # Safety
/// The object must stay loaded while its bytes are read: the server's binary is, for as long as
/// the process runs a map.
pub unsafe fn loaded(file_name: &CStr) -> Result<Module, ModuleError> {
    let mut walk = Walk {
        file_name: file_name.to_bytes(),
        found: Vec::new(),
    };
    // SAFETY: `visit` reads only what the loader hands it and writes only `walk`, which outlives
    // the call.
    dl_iterate_phdr(visit, std::ptr::addr_of_mut!(walk).cast());
    let name = file_name.to_string_lossy().into_owned();
    match walk.found.len() {
        0 => Err(ModuleError::NotLoaded(name)),
        1 => Ok(walk.found.remove(0).1),
        _ => Err(ModuleError::Ambiguous(
            name,
            walk.found.into_iter().map(|(path, _)| path).collect(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::error::Error;

    #[test]
    fn test_names_takes_a_whole_last_component() {
        assert!(names(b"/srv/garrysmod/bin/linux64/server.so", b"server.so"));
        assert!(names(b"server.so", b"server.so"));
        assert!(!names(b"/srv/bin/dedicated_server.so", b"server.so"));
        assert!(!names(b"", b"server.so"));
    }

    /// No server here: refused, naming it, as the LuaJIT test sees it.
    #[test]
    fn test_loaded_refuses_an_object_not_loaded() {
        // SAFETY: nothing is read when nothing is found.
        let refused = unsafe { loaded(c"server.so") }.err();
        assert_eq!(
            refused.map(|e| e.to_string()),
            Some("server.so is not loaded".to_owned())
        );
    }

    /// The C library this test runs on: its segments as mapped, one of them code, and its ELF
    /// header at its base.
    #[test]
    fn test_loaded_reads_a_loaded_objects_segments() -> Result<(), Box<dyn Error>> {
        // SAFETY: libc stays loaded for the process's life.
        let module = unsafe { loaded(c"libc.so.6") }?;
        assert!(module.base != 0);
        assert!(module
            .parts
            .iter()
            .any(|(s, _)| s.executable && !s.writable));
        assert!(module.parts.iter().any(|(s, _)| s.writable));
        let first = module
            .parts
            .iter()
            .min_by_key(|(s, _)| s.rva)
            .ok_or("no parts")?;
        assert_eq!(first.0.rva, 0, "the ELF header is mapped at the base");
        assert_eq!(&first.1[..4], b"\x7fELF");
        for (segment, bytes) in &module.parts {
            assert_eq!(segment.size, bytes.len());
        }
        Ok(())
    }
}
