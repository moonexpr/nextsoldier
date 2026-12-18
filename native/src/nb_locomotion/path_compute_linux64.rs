//! What `engine.ComputePath` needs of GMod's `Path:Compute` in the linux64 build, read from
//! that method's own code. GCC inlined `Path::Compute` into it, so no function takes a cost of
//! ours: the method builds its own `IPathCost` on its stack and hands that to the search
//! (`NavAreaBuildPath`), which asks the cost through its vtable. That vtable has one slot, its
//! `operator()`, and one class uses it whether Lua gave a generator or not (a reference below
//! zero is the engine's own default). So the binding writes an operator of ours into that one
//! slot and calls GMod's method itself: the cost asked during its call is priced in Rust, and
//! every other caller's goes on to GMod's operator as before.
//!
//! GMod's method (its entry `jmp`s to the body):
//!
//!   mov esi, 1; lea rdi, [rip + path_type]; call get_userdata   the PathFollower at 1
//!   comiss xmm2, [rax + computing]                               refused while it computes
//!   ...; mov edi, 3; call get_vector                             the goal at 3
//!   lea rax, [rip + cost_vtable]; mov [rbp - cost], rax          its IPathCost, no generator:
//!   mov dword [rbp - cost + 0x10], -1                            the reference below zero
//!   mov dword [rbx + computing], 1.0
//!   ...; lea rcx, [rbp - cost]; ...; call search                 NavAreaBuildPath
//!
//! and its IPathCost's `operator()`, which reads the reference first and a ladder's length at
//! `ladder_length`.
//!
//! A GMod update that moves any of these moves what is read, or refuses the binding of
//! ComputePath alone; it never writes a slot it did not find as described.

use crate::memory::image::{lea_targets, Image};
use crate::memory::x86;

/// GMod's Path:Compute as the linux64 build has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComputeLayout {
    /// GMod's `void* (const TypeInfo*, int stack_index)`: a typed userdata's object.
    pub get_userdata: usize,
    /// The PathFollower's type, as get_userdata takes it.
    pub path_type: usize,
    /// GMod's `Vector* (int stack_index)`.
    pub get_vector: usize,
    /// The path's float set to 1 while it computes.
    pub computing: usize,
    /// GMod's `Path:Compute`, the C function Lua calls.
    pub method: usize,
    /// The vtable of the IPathCost the method builds: one slot.
    pub cost_vtable: usize,
    /// That slot's function, the cost's `operator()`.
    pub operator: usize,
    /// `float CNavLadder::m_length`.
    pub ladder_length: usize,
}

fn rel32_target(code: &[u8], rva: usize, at: usize) -> Option<usize> {
    let rel = i32::from_le_bytes(code.get(at..at + 4)?.try_into().ok()?);
    Some((rva + at + 4).wrapping_add_signed(rel as isize))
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

/// The layout as the loaded server has it, or what it no longer holds.
pub fn read(image: &Image) -> Result<ComputeLayout, String> {
    read_from(image, &|name| image.lua_methods(name))
}

/// `read`, the Lua methods registered under a name given by `registered` (GCC fills those
/// tables as the library loads, so a file's image has none).
pub fn read_from(
    image: &Image,
    registered: &dyn Fn(&str) -> Vec<usize>,
) -> Result<ComputeLayout, String> {
    let mut why = "no Lua method Compute".to_owned();
    for method in registered("Compute") {
        match of(image, method) {
            Ok(layout) => return Ok(layout),
            Err(refused) => why = refused,
        }
    }
    Err(why)
}

/// The layout read from the Lua method at `method`.
fn of(image: &Image, method: usize) -> Result<ComputeLayout, String> {
    let entry = image.code(method, 0x40).ok_or("Compute is not code")?;
    let body = x86::jump_target(entry, method);
    if body == method {
        return Err("Compute's entry jumps nowhere".into());
    }
    let code = image
        .code(body, 0x400)
        .ok_or("Compute's body is not code")?;
    // mov esi, 1; ...; lea rdi, [rip + path_type]; ...; call get_userdata
    let lea = find(code, 0, &[0x48, 0x8D, 0x3D]).ok_or("no path type")?;
    let path_type = rel32_target(code, body, lea + 3).ok_or("cut short")?;
    if find(&code[..lea], 0, &[0xBE, 0x01, 0x00, 0x00, 0x00]).is_none() {
        return Err("the path is not asked of the first argument".into());
    }
    let call = find(code, lea, &[0xE8]).ok_or("the path's getter is not called")?;
    let get_userdata = rel32_target(code, body, call + 1).ok_or("cut short")?;
    // comiss xmm2, [rax + disp32]
    let at = find(code, call, &[0x0F, 0x2F, 0x90]).ok_or("no computing check")?;
    let computing = disp32(code, at + 3).ok_or("cut short")?;
    // mov edi, 3; call get_vector
    let at = find(code, at, &[0xBF, 0x03, 0x00, 0x00, 0x00, 0xE8]).ok_or("no goal asked")?;
    let get_vector = rel32_target(code, body, at + 6).ok_or("cut short")?;
    // mov dword [rbx + computing], 1.0
    let mut set = vec![0xC7, 0x83];
    set.extend_from_slice(&(computing as u32).to_le_bytes());
    set.extend_from_slice(&[0x00, 0x00, 0x80, 0x3F]);
    find(code, at, &set).ok_or("the computing flag is not set to 1")?;
    // the one address the body loads that is a vtable of a single slot, loaded once for a
    // generator and once for none
    let mut vtables: Vec<usize> = lea_targets(code, body)
        .into_iter()
        .filter(|&target| image.slots(target).len() == 1)
        .collect();
    let loads = vtables.len();
    vtables.dedup();
    let [cost_vtable] = vtables[..] else {
        return Err("its IPathCost is not one class of one slot".into());
    };
    if loads < 2 {
        return Err("a call with no generator builds no IPathCost of that class".into());
    }
    // lea rax, [rip + cost_vtable]; ...; mov [rbp + cost], rax; ...; mov dword [rbp + ref], -1
    let at = find(code, 0, &[0x48, 0x8D, 0x05])
        .filter(|&at| rel32_target(code, body, at + 3) == Some(cost_vtable))
        .ok_or("no IPathCost built without a generator")?;
    let store = find(code, at, &[0x48, 0x89, 0x45]).ok_or("that cost is not kept")?;
    let cost = *code.get(store + 3).ok_or("cut short")?;
    let reference = cost.wrapping_add(0x10);
    if store > at + 16
        || !find(code, at, &[0xC7, 0x45, reference, 0xFF, 0xFF, 0xFF, 0xFF])
            .is_some_and(|set| set <= at + 32)
    {
        return Err("no generator is not a reference below zero".into());
    }
    // lea rcx, [rbp + cost]: the search's cost
    find(code, 0, &[0x48, 0x8D, 0x4D, cost]).ok_or("the search is not handed that cost")?;
    let operator = image.slots(cost_vtable)[0];
    let code = image
        .code(operator, 0x180)
        .ok_or("its operator() is not code")?;
    // mov r14, rcx (the ladder); mov esi, [rdi + 0x10]; test esi, esi; js default
    let reads = find(code, 0, &[0x8B, 0x77, 0x10, 0x85, 0xF6, 0x0F, 0x88]);
    if !reads.is_some_and(|at| at <= 0x30) || find(code, 0, &[0x49, 0x89, 0xCE]).is_none() {
        return Err("its operator() does not read the reference first".into());
    }
    // movss xmm5, [r14 + ladder_length]
    let at = find(code, 0, &[0xF3, 0x41, 0x0F, 0x10, 0x6E]).ok_or("no ladder length read")?;
    let ladder_length = *code.get(at + 5).ok_or("cut short")? as usize;
    for (name, address) in [("get_userdata", get_userdata), ("get_vector", get_vector)] {
        if !image.is_code(address) {
            return Err(format!("{name} is not code"));
        }
    }
    if computing % 4 != 0 {
        return Err("the path's fields are not as read".into());
    }
    Ok(ComputeLayout {
        get_userdata,
        path_type,
        get_vector,
        computing,
        method,
        cost_vtable,
        operator,
        ladder_length,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::image::ServerBinary;

    /// What a loaded server.so (build 27328237) registers.
    fn registered(name: &str) -> Vec<usize> {
        match name {
            "Compute" => vec![0x10D_AB10],
            _ => vec![],
        }
    }

    #[test]
    fn test_read_from_holds_the_servers_binary() {
        let Some(binary) = ServerBinary::find() else {
            return;
        };
        assert_eq!(
            read_from(&binary.image(), &registered),
            Ok(ComputeLayout {
                get_userdata: 0xC4_B790,
                path_type: 0x1C8_10E0,
                get_vector: 0xCE_32F0,
                computing: 0x5664,
                method: 0x10D_AB10,
                cost_vtable: 0x19E_1910,
                operator: 0x10D_AC50,
                ladder_length: crate::nb_player::ladder::LADDER_LENGTH,
            })
        );
    }

    #[test]
    fn test_read_from_refuses_where_nothing_is_registered() {
        let Some(binary) = ServerBinary::find() else {
            return;
        };
        assert_eq!(
            read_from(&binary.image(), &|_| vec![]),
            Err("no Lua method Compute".to_owned())
        );
    }

    /// A method of another class under the name (a nav area's GetCostSoFar) is not it.
    #[test]
    fn test_read_from_refuses_another_method() {
        let Some(binary) = ServerBinary::find() else {
            return;
        };
        assert!(read_from(&binary.image(), &|_| vec![0xC5_DCF0]).is_err());
    }

    #[test]
    fn test_rel32_target_is_relative_to_the_displacements_end() {
        let code = [0xE8, 0x10, 0x00, 0x00, 0x00];
        assert_eq!(rel32_target(&code, 0x1000, 1), Some(0x1015));
    }
}
