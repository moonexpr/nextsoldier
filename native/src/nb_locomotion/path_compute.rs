//! What `engine.ComputePath` needs of GMod's `Path:Compute` (a PathFollower's Lua method), read
//! from that method's own code: the engine computes a path with any `IPathCost` object, whose
//! cost it asks through the object's vtable (slot 0, `operator()`), so the binding hands it one
//! of ours and the engine's own search prices each link in Rust, with no Lua between.
//!
//! GMod's method (its entry `jmp`s to the body):
//!
//!   lea rcx, [rip + path_type]; mov edx, 1; call get_userdata   the PathFollower at 1
//!   ucomiss xmm6, [rax + computing]                               refused while it computes
//!   ...; mov ecx, 3; call get_vector                              the goal at 3
//!   lea r14, [rip + cost_vtable]                                  its IPathCost (Lua's)
//!   mov dword [rdi + computing], 1.0; ...; call compute           Path::Compute(path, bot,
//!                                                                 &goal, &cost, 0, true)
//!   ...; call [rdx + after]                                       the path's own, after
//!   ucomiss xmm6, [rdi + doomed]                                  deleted then, if Lua asked
//!
//! and its IPathCost's `operator()`, which reads a ladder's length at `ladder_length`.
//! A GMod update that moves any of these moves what is read, or refuses the binding of
//! ComputePath alone; it never calls a stale address.

use crate::memory::image::Image;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComputeLayout {
    /// GMod's `void* (const TypeInfo*, int stack_index)`: a typed userdata's object.
    pub get_userdata: usize,
    /// The PathFollower's type, as get_userdata takes it.
    pub path_type: usize,
    /// GMod's `Vector* (int stack_index)`.
    pub get_vector: usize,
    /// `bool Path::Compute(INextBot*, const Vector&, IPathCost&, float, bool)` as GMod
    /// instantiated it (its `this` the path).
    pub compute: usize,
    /// The path's float set to 1 while it computes.
    pub computing: usize,
    /// The path's float set when Lua deleted it mid-compute: deleted once done.
    pub doomed: usize,
    /// The vtable offset of the path's method GMod calls once computed.
    pub after: usize,
    /// `float CNavLadder::m_length`.
    pub ladder_length: usize,
}

fn rel32_target(code: &[u8], rva: usize, at: usize, end: usize) -> Option<usize> {
    let rel = i32::from_le_bytes(code.get(at..at + 4)?.try_into().ok()?);
    Some((rva + end).wrapping_add_signed(rel as isize))
}

fn disp32(code: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(code.get(at..at + 4)?.try_into().ok()?) as usize)
}

fn find(code: &[u8], from: usize, pattern: &[u8]) -> Option<usize> {
    code.get(from..)?
        .windows(pattern.len())
        .position(|w| w == pattern)
        .map(|at| from + at)
}

/// The body of GMod's `Path:Compute`: its entry jumps there.
fn body<'a>(image: &'a Image) -> Result<(usize, &'a [u8]), String> {
    let entry = image.lua_method("Compute").ok_or("no Lua method Compute")?;
    let code = image.code(entry, 0x40).ok_or("Compute is not code")?;
    let jmp = find(code, 0, &[0xE9]).ok_or("Compute's entry jumps nowhere")?;
    let target = rel32_target(code, entry, jmp + 1, jmp + 5).ok_or("its jump is cut short")?;
    let code = image
        .code(target, 0x270)
        .ok_or("Compute's body is not code")?;
    Ok((target, code))
}

/// The register (0 to 7) `operator()` keeps its fourth argument in, the ladder: `mov r64, r9`
/// as `49 8B /r` or `4C 89 /r`, in its prologue.
fn ladder_register(code: &[u8]) -> Option<u8> {
    code.get(..PROLOGUE.min(code.len()))?
        .windows(3)
        .find_map(|w| match w {
            [0x49, 0x8B, modrm] if modrm & 0xC7 == 0xC1 => Some((modrm >> 3) & 7),
            [0x4C, 0x89, modrm] if modrm & 0xF8 == 0xC8 => Some(modrm & 7),
            _ => None,
        })
}

/// How far into `operator()` its ladder register is looked for.
const PROLOGUE: usize = 0x40;

/// The ladder's length as `operator()` reads it: `movss xmm6, [ladder + disp8]`.
fn ladder_length_read(code: &[u8]) -> Option<usize> {
    let reg = ladder_register(code)?;
    if reg == 4 {
        return None; // rsp takes a SIB byte: never the ladder
    }
    let at = find(code, 0, &[0xF3, 0x0F, 0x10, 0x70 | reg])?;
    code.get(at + 4).map(|&disp| disp as usize)
}

/// The layout as the binary has it, or what it no longer holds.
pub fn read(image: &Image) -> Result<ComputeLayout, String> {
    let (rva, code) = body(image)?;
    // mov edx, 1; lea rcx, [rip + path_type]; call get_userdata
    let lea = find(code, 0, &[0x48, 0x8D, 0x0D]).ok_or("no path type")?;
    let path_type = rel32_target(code, rva, lea + 3, lea + 7).ok_or("cut short")?;
    if lea < 5
        || code.get(lea - 5..lea) != Some(&[0xBA, 0x01, 0x00, 0x00, 0x00][..])
        || code.get(lea + 7) != Some(&0xE8)
    {
        return Err("the path is not asked of the first argument".into());
    }
    let get_userdata = rel32_target(code, rva, lea + 8, lea + 12).ok_or("cut short")?;
    // ucomiss xmm6, [rax + disp32]
    let at = find(code, lea, &[0x0F, 0x2E, 0xB0]).ok_or("no computing check")?;
    let computing = disp32(code, at + 3).ok_or("cut short")?;
    // mov ecx, 3; then, within a register's save, call get_vector
    let at = find(code, at, &[0xB9, 0x03, 0x00, 0x00, 0x00]).ok_or("no goal asked")?;
    let call = (at + 5..(at + 16).min(code.len()))
        .find(|&i| code[i] == 0xE8)
        .ok_or("the goal's getter is not called")?;
    let get_vector = rel32_target(code, rva, call + 1, call + 5).ok_or("cut short")?;
    let at = call;
    // lea r14, [rip + cost_vtable]
    let at = find(code, at, &[0x4C, 0x8D, 0x35]).ok_or("no IPathCost")?;
    let cost_vtable = rel32_target(code, rva, at + 3, at + 7).ok_or("cut short")?;
    // mov dword [rdi + computing], 1.0
    let mut set = vec![0xC7, 0x87];
    set.extend_from_slice(&(computing as u32).to_le_bytes());
    set.extend_from_slice(&[0x00, 0x00, 0x80, 0x3F]);
    let at = find(code, 0, &set).ok_or("the computing flag is not set to 1")?;
    // the first call after: Path::Compute
    let call = find(code, at + set.len(), &[0xE8]).ok_or("no compute")?;
    let compute = rel32_target(code, rva, call + 1, call + 5).ok_or("cut short")?;
    // call [rdx + after]
    let at = find(code, call, &[0xFF, 0x92]).ok_or("no call after")?;
    let after = disp32(code, at + 2).ok_or("cut short")?;
    // ucomiss xmm6, [rdi + doomed]
    let at = find(code, at, &[0x0F, 0x2E, 0xB7]).ok_or("no deferred delete")?;
    let doomed = disp32(code, at + 3).ok_or("cut short")?;
    // the IPathCost's operator(): movss xmm6, [ladder + ladder_length], the ladder its fourth
    // argument kept in a register (rbp in 2026.04.29's build, rsi in 2026.12.03's)
    let operator = *image
        .slots(cost_vtable)
        .first()
        .ok_or("the IPathCost has no operator()")?;
    let code = image
        .code(operator, 0x180)
        .ok_or("its operator() is not code")?;
    let ladder_length = ladder_length_read(code).ok_or("no ladder length read")?;
    for (name, address) in [
        ("get_userdata", get_userdata),
        ("get_vector", get_vector),
        ("compute", compute),
    ] {
        if !image.is_code(address) {
            return Err(format!("{name} is not code"));
        }
    }
    if computing % 4 != 0 || doomed != computing + 4 || after % 8 != 0 {
        return Err("the path's fields are not as read".into());
    }
    Ok(ComputeLayout {
        get_userdata,
        path_type,
        get_vector,
        compute,
        computing,
        doomed,
        after,
        ladder_length,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rel32_target_is_relative_to_the_instruction_s_end() {
        let code = [0xE8, 0x10, 0x00, 0x00, 0x00];
        assert_eq!(rel32_target(&code, 0x1000, 1, 5), Some(0x1015));
        let back = [0xE8, 0xF0, 0xFF, 0xFF, 0xFF];
        assert_eq!(rel32_target(&back, 0x1000, 1, 5), Some(0xFF5));
    }

    #[test]
    fn test_ladder_length_read_follows_the_register_the_ladder_is_kept_in() {
        // 2026.04.29: mov rbp, r9; ...; movss xmm6, [rbp + 0x18]
        let old = [0x49, 0x8B, 0xE9, 0x90, 0xF3, 0x0F, 0x10, 0x75, 0x18];
        assert_eq!(ladder_length_read(&old), Some(0x18));
        // 2026.12.03: mov rsi, r9; ...; movss xmm6, [rsi + 0x18]
        let new = [0x49, 0x8B, 0xF1, 0x90, 0xF3, 0x0F, 0x10, 0x76, 0x18];
        assert_eq!(ladder_length_read(&new), Some(0x18));
        // the same, written mov rsi, r9 as 4C 89 CE
        let other = [0x4C, 0x89, 0xCE, 0x90, 0xF3, 0x0F, 0x10, 0x76, 0x18];
        assert_eq!(ladder_length_read(&other), Some(0x18));
        // a read through another register is not the ladder's
        let wrong = [0x49, 0x8B, 0xF1, 0x90, 0xF3, 0x0F, 0x10, 0x75, 0x18];
        assert_eq!(ladder_length_read(&wrong), None);
        // no ladder kept at all
        assert_eq!(ladder_length_read(&[0xF3, 0x0F, 0x10, 0x76, 0x18]), None);
    }

    #[test]
    fn test_read_holds_the_running_binary() {
        let Some(bytes) = crate::memory::image::server_dll() else {
            return;
        };
        let image = Image::parse(&bytes, None).unwrap();
        let layout = read(&image).unwrap();
        assert_eq!(layout.get_userdata, 0x13D220);
        assert_eq!(layout.path_type, 0xDD3DE0);
        assert_eq!(layout.get_vector, 0x1D4C40);
        assert_eq!(layout.compute, 0x1BA0D0);
        assert_eq!((layout.computing, layout.doomed), (0x5664, 0x5668));
        assert_eq!(layout.after, 0xD8);
        assert_eq!(layout.ladder_length, 0x18);
    }
}
