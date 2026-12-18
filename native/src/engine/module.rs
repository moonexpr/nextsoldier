//! The engine's libraries as the process has them loaded: where one is mapped, its image for
//! the reader (`memory::image`), and a function it exports. The one place the binding asks
//! the operating system: Windows' loader for a `.dll` and its PE headers, glibc's for a `.so`
//! and its program headers.

use crate::memory::image::Image;
use std::ffi::{c_char, c_void, CStr};

/// One of the engine's libraries, by its file's name on the engine this build is for.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Name(&'static CStr);

impl std::fmt::Display for Name {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0.to_string_lossy())
    }
}

/// The game: the entities, NextBot, GMod's Lua bindings.
#[cfg(engine = "win64")]
pub(crate) const SERVER: Name = Name(c"server.dll");
/// The engine: traces, the PVS.
#[cfg(engine = "win64")]
pub(crate) const ENGINE: Name = Name(c"engine.dll");
/// Physics objects.
#[cfg(engine = "win64")]
pub(crate) const VPHYSICS: Name = Name(c"vphysics.dll");
/// The console: `ConColorMsg`.
#[cfg(engine = "win64")]
pub(crate) const TIER0: Name = Name(c"tier0.dll");

/// The game: the entities, NextBot, GMod's Lua bindings.
#[cfg(engine = "linux64")]
pub(crate) const SERVER: Name = Name(c"server.so");
/// The engine: traces, the PVS.
#[cfg(engine = "linux64")]
pub(crate) const ENGINE: Name = Name(c"engine.so");
/// Physics objects.
#[cfg(engine = "linux64")]
pub(crate) const VPHYSICS: Name = Name(c"vphysics.so");
/// The console: `ConColorMsg`.
#[cfg(engine = "linux64")]
pub(crate) const TIER0: Name = Name(c"libtier0.so");

/// A library where it is mapped.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Library {
    name: Name,
    /// What its addresses are from: an RVA's zero.
    pub(crate) base: usize,
    /// Its mapped span: everything of it lies in `base..end`.
    pub(crate) end: usize,
    // what the system's loader knows it by; Windows finds everything from `base` alone
    #[cfg_attr(not(engine = "linux64"), allow(dead_code))]
    os: os::Handle,
}

impl Library {
    /// The library if the process has it loaded; the reason when it has not.
    ///
    /// # Safety
    /// No library is unloaded while this runs (Lua's one thread, in a hook of the game's).
    pub(crate) unsafe fn find(name: Name) -> Result<Library, String> {
        let (base, end, os) = os::find(name.0).ok_or_else(|| format!("{name} is not loaded"))?;
        Ok(Library {
            name,
            base,
            end,
            os,
        })
    }

    /// Its image, as it lies in memory now: what its own start-up wrote is in it.
    ///
    /// # Safety
    /// The library stays loaded for `'a`, and nothing writes its sections while the image is
    /// read (the game's one thread: the reader runs inside one of its calls).
    pub(crate) unsafe fn image<'a>(&self) -> Result<Image<'a>, String> {
        os::image(self).map_err(|why| format!("{}: {why}", self.name))
    }

    /// The address of the function it exports as `symbol`.
    ///
    /// # Safety
    /// As `find`.
    pub(crate) unsafe fn export(&self, symbol: &CStr) -> Result<usize, String> {
        match os::export(self, symbol) {
            0 => Err(format!("{} has no {}", self.name, symbol.to_string_lossy())),
            address => Ok(address),
        }
    }
}

#[cfg(engine = "win64")]
mod os {
    use super::{c_char, c_void, CStr, Image, Library};

    extern "system" {
        fn GetModuleHandleA(name: *const c_char) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
    }

    /// Nothing more than the base: a module's handle is where it is mapped.
    pub(super) type Handle = ();

    pub(super) unsafe fn find(name: &CStr) -> Option<(usize, usize, Handle)> {
        let base = GetModuleHandleA(name.as_ptr()).cast::<u8>();
        if base.is_null() {
            return None;
        }
        // IMAGE_DOS_HEADER.e_lfanew, then IMAGE_OPTIONAL_HEADER64.SizeOfImage
        let pe = *base.add(0x3C).cast::<u32>() as usize;
        let size = *base.add(pe + 24 + 56).cast::<u32>() as usize;
        Some((base as usize, base as usize + size, ()))
    }

    pub(super) unsafe fn image<'a>(library: &Library) -> Result<Image<'a>, String> {
        let bytes =
            std::slice::from_raw_parts(library.base as *const u8, library.end - library.base);
        Image::parse(bytes, Some(library.base as u64)).map_err(|e| format!("{e:?}"))
    }

    pub(super) unsafe fn export(library: &Library, symbol: &CStr) -> usize {
        GetProcAddress(library.base as *mut c_void, symbol.as_ptr()) as usize
    }
}

#[cfg(engine = "linux64")]
mod os {
    use super::{c_char, c_void, CStr, Image, Library};
    use crate::memory::elf::{Elf, Segment};
    use crate::memory::image::Abi;
    use std::ffi::c_int;

    /// glibc's `struct dl_phdr_info`, as far as it is read.
    #[repr(C)]
    struct Loaded {
        base: usize,
        path: *const c_char,
        headers: *const ProgramHeader,
        count: u16,
    }

    /// `Elf64_Phdr`.
    #[repr(C)]
    struct ProgramHeader {
        kind: u32,
        flags: u32,
        offset: u64,
        address: u64,
        physical: u64,
        file_size: u64,
        size: u64,
        align: u64,
    }

    const PT_LOAD: u32 = 1;
    const RTLD_LAZY: c_int = 1;
    /// Only a library already loaded: nothing new is brought in.
    const RTLD_NOLOAD: c_int = 4;

    extern "C" {
        fn dl_iterate_phdr(
            each: unsafe extern "C" fn(*mut Loaded, usize, *mut c_void) -> c_int,
            data: *mut c_void,
        ) -> c_int;
        fn dlopen(path: *const c_char, flags: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
        fn dlclose(handle: *mut c_void) -> c_int;
    }

    /// Where its program headers lie and how many, and its path, as the loader has them: all
    /// of it the loader's own memory, there while the library is loaded.
    #[derive(Clone, Copy, Debug)]
    pub(super) struct Handle {
        headers: usize,
        count: usize,
        path: *const c_char,
    }

    struct Search<'a> {
        file: &'a [u8],
        found: Option<(usize, usize, Handle)>,
    }

    /// `dl_iterate_phdr`'s callback: the library whose path ends in the file's name.
    unsafe extern "C" fn each(loaded: *mut Loaded, _size: usize, data: *mut c_void) -> c_int {
        let search = &mut *data.cast::<Search>();
        let loaded = &*loaded;
        if loaded.path.is_null() {
            return 0;
        }
        let path = CStr::from_ptr(loaded.path).to_bytes();
        let named = path
            .strip_suffix(search.file)
            .is_some_and(|folder| folder.is_empty() || folder.ends_with(b"/"));
        if !named {
            return 0;
        }
        let headers = std::slice::from_raw_parts(loaded.headers, loaded.count as usize);
        let end = headers
            .iter()
            .filter(|h| h.kind == PT_LOAD)
            .map(|h| (h.address + h.size) as usize)
            .max()
            .unwrap_or(0);
        search.found = Some((
            loaded.base,
            loaded.base + end,
            Handle {
                headers: loaded.headers as usize,
                count: loaded.count as usize,
                path: loaded.path,
            },
        ));
        1
    }

    pub(super) unsafe fn find(name: &CStr) -> Option<(usize, usize, Handle)> {
        let mut search = Search {
            file: name.to_bytes(),
            found: None,
        };
        dl_iterate_phdr(each, std::ptr::addr_of_mut!(search).cast());
        search.found
    }

    pub(super) unsafe fn image<'a>(library: &Library) -> Result<Image<'a>, String> {
        let base = library.base;
        // the ELF header and the program headers after it, which the first segment maps
        let headers_end =
            library.os.headers + library.os.count * std::mem::size_of::<ProgramHeader>();
        let header = std::slice::from_raw_parts(base as *const u8, headers_end - base);
        let bytes = |segment: &Segment| -> &'a [u8] {
            std::slice::from_raw_parts((base + segment.address) as *const u8, segment.size)
        };
        let elf = Elf::parse(header, base as u64, |segment, address, len| {
            let whole = bytes(segment);
            let at = address.checked_sub(segment.address)?;
            whole.get(at..at.checked_add(len)?)
        })
        .map_err(|e| format!("{e:?}"))?;
        Ok(Image::new(base as u64, Abi::Itanium, elf.sections(bytes)))
    }

    pub(super) unsafe fn export(library: &Library, symbol: &CStr) -> usize {
        let handle = dlopen(library.os.path, RTLD_LAZY | RTLD_NOLOAD);
        if handle.is_null() {
            return 0;
        }
        let address = dlsym(handle, symbol.as_ptr()) as usize;
        // the count dlopen took; the game holds its own
        dlclose(handle);
        address
    }
}
