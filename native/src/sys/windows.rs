//! Windows' module calls: `GetModuleHandleA` and the PE header's `SizeOfImage` for a loaded
//! module's mapped image, `GetProcAddress` for its exports.

use crate::sys::ModuleError;
use std::ffi::{c_char, c_void, CStr};

extern "system" {
    fn GetModuleHandleA(name: *const c_char) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
}

/// Where the PE header's offset is, in the DOS header.
const PE_OFFSET: usize = 0x3C;
/// Where `SizeOfImage` is, from the PE header: the signature and file header (24 bytes), then
/// the optional header's 56th byte.
const SIZE_OF_IMAGE: usize = 24 + 56;

/// A loaded module's image as the loader mapped it: one span from its base, `SizeOfImage` long,
/// its sections where its headers say (`memory::pe::parse` reads them).
#[derive(Clone, Copy, Debug)]
pub struct Module {
    /// Where it is mapped.
    pub base: u64,
    /// Its mapped image.
    pub bytes: &'static [u8],
}

fn handle(file_name: &CStr) -> Result<*mut c_void, ModuleError> {
    // SAFETY: `file_name` is a NUL-terminated string; GetModuleHandleA reads it and takes no
    // reference on the module.
    let module = unsafe { GetModuleHandleA(file_name.as_ptr()) };
    if module.is_null() {
        return Err(ModuleError::NotLoaded(
            file_name.to_string_lossy().into_owned(),
        ));
    }
    Ok(module)
}

/// The module `file_name` (`server.dll`) as mapped in this process.
///
/// # Safety
/// The module must stay loaded while the bytes are read: the server's and engine's binaries
/// are, for as long as the process runs a map.
pub unsafe fn loaded(file_name: &CStr) -> Result<Module, ModuleError> {
    let base = handle(file_name)?.cast::<u8>();
    // SAFETY: a module handle is its base, where the loader mapped its headers: the DOS
    // header's `e_lfanew`, then the PE header's `SizeOfImage`, both inside the mapped headers.
    let pe = *base.add(PE_OFFSET).cast::<u32>() as usize;
    // SAFETY: as above.
    let size = *base.add(pe + SIZE_OF_IMAGE).cast::<u32>() as usize;
    Ok(Module {
        base: base as u64,
        // SAFETY: the loader maps `SizeOfImage` bytes from the base, all readable or reserved
        // as the sections lie; `pe::parse` reads only inside the sections it finds there.
        bytes: std::slice::from_raw_parts(base, size),
    })
}

/// The address of the export `name` of the loaded module `file_name`.
pub fn symbol(file_name: &CStr, name: &CStr) -> Result<usize, ModuleError> {
    let module = handle(file_name)?;
    // SAFETY: `module` is a loaded module's handle and `name` a NUL-terminated string.
    let found = unsafe { GetProcAddress(module, name.as_ptr()) };
    if found.is_null() {
        return Err(ModuleError::NoSymbol(
            file_name.to_string_lossy().into_owned(),
            name.to_string_lossy().into_owned(),
        ));
    }
    Ok(found as usize)
}
