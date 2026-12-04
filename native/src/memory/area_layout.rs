//! Where a nav area's id, cost so far and centre are in GMod's `CNavArea`, and the two engine
//! functions a path's native cost calls: GMod's own getter of "the CNavArea at Lua stack index
//! n" (what every `NavArea` method calls, null for anything else) and
//! `CNavArea::ComputeAdjacentConnectionHeightChange`. Read from GMod's own Lua methods' code,
//! so a GMod update that moves a field moves what is read, or refuses it, never reads a stale
//! offset:
//!
//!   GetCostSoFar   mov ecx, 1; call get_area; ...; movss xmm1, [rax + cost_so_far]
//!   GetID          mov ecx, 1; call get_area; ...; mov edx, [rax + id]
//!   GetCenter      mov ecx, 1; call get_area; ...; lea rcx, [rax + center]
//!   ComputeAdjacentConnectionHeightChange
//!                  mov ecx, 1; call get_area; mov rsi, rax; ...; mov ecx, 2; call get_area;
//!                  ...; mov rcx, rsi; call height_change
//!
//! `GetID` and `GetCenter` are other classes' names too (a nav ladder's): the area's are the
//! ones calling the same getter as `GetCostSoFar`, which is the area's alone.

use crate::memory::image::Image;
use crate::memory::lua_itanium;
use crate::memory::x86::{self, Flow, Instruction};

/// The fields and functions, RVAs for the functions, byte offsets into a CNavArea for the
/// fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AreaLayout {
    /// GMod's getter: `CNavArea* (int stack_index)`.
    pub get_area: usize,
    /// `float CNavArea::ComputeAdjacentConnectionHeightChange(const CNavArea*) const`.
    pub height_change: usize,
    /// `unsigned int m_id`.
    pub id: usize,
    /// `float m_costSoFar`.
    pub cost_so_far: usize,
    /// `Vector m_center`.
    pub center: usize,
}

/// `mov ecx, imm32` then `call rel32`: the getter asked for the area at stack index `index`.
/// The call's target, and where the code after it begins.
fn getter_call(code: &[u8], rva: usize, index: u8) -> Option<(usize, usize)> {
    let wanted = [0xB9, index, 0, 0, 0, 0xE8];
    let at = code.windows(wanted.len()).position(|w| w == wanted)?;
    let call = at + 5;
    let rel = i32::from_le_bytes(code.get(call + 1..call + 5)?.try_into().ok()?);
    let after = call + 5;
    Some(((rva + after).wrapping_add_signed(rel as isize), after))
}

/// The displacement of a `[rax + disp]` operand whose ModRM byte is at `at` (mod 01: disp8, mod
/// 10: disp32), with the instruction's end.
fn rax_displacement(code: &[u8], at: usize) -> Option<(usize, usize)> {
    let modrm = *code.get(at)?;
    if modrm & 0x07 != 0 {
        return None;
    }
    match modrm >> 6 {
        0b01 => Some((*code.get(at + 1)? as usize, at + 2)),
        0b10 => {
            let disp = u32::from_le_bytes(code.get(at + 1..at + 5)?.try_into().ok()?);
            Some((disp as usize, at + 5))
        }
        _ => None,
    }
}

/// The first instruction from `from` opening with `opcode` (its bytes before the ModRM) whose
/// operand is `[rax + disp]`: the displacement.
fn first_rax_operand(code: &[u8], from: usize, opcode: &[u8]) -> Option<usize> {
    (from..code.len().saturating_sub(opcode.len())).find_map(|at| {
        if !code[at..].starts_with(opcode) {
            return None;
        }
        rax_displacement(code, at + opcode.len()).map(|(disp, _)| disp)
    })
}

/// How much of a method's code is read: these are all short.
const METHOD_BYTES: usize = 0x100;

/// The area's method `name`: the one of that name calling `get_area` for the area at index 1.
fn area_method<'a>(
    image: &'a Image,
    name: &str,
    get_area: usize,
) -> Result<(usize, &'a [u8]), String> {
    image
        .lua_methods(name)
        .into_iter()
        .find_map(|rva| {
            let code = image.code(rva, METHOD_BYTES)?;
            (getter_call(code, rva, 1)?.0 == get_area).then_some((rva, code))
        })
        .ok_or_else(|| format!("no NavArea:{name} calling the area getter"))
}

/// The layout as the binary has it, or what it no longer holds.
pub fn read(image: &Image) -> Result<AreaLayout, String> {
    let cost = image
        .lua_method("GetCostSoFar")
        .ok_or("no NavArea:GetCostSoFar")?;
    let code = image
        .code(cost, METHOD_BYTES)
        .ok_or("GetCostSoFar is not code")?;
    let (get_area, after) = getter_call(code, cost, 1).ok_or("GetCostSoFar asks no area getter")?;
    // movss xmm1, [rax + disp]
    let cost_so_far = first_rax_operand(code, after, &[0xF3, 0x0F, 0x10])
        .ok_or("GetCostSoFar reads no float from its area")?;

    let (id_rva, code) = area_method(image, "GetID", get_area)?;
    let (_, after) = getter_call(code, id_rva, 1).ok_or("GetID asks no area getter")?;
    // mov r32, [rax + disp]
    let id = first_rax_operand(code, after, &[0x8B]).ok_or("GetID reads no id from its area")?;

    let (center_rva, code) = area_method(image, "GetCenter", get_area)?;
    let (_, after) = getter_call(code, center_rva, 1).ok_or("GetCenter asks no area getter")?;
    // lea rcx, [rax + disp]
    let center = first_rax_operand(code, after, &[0x48, 0x8D])
        .ok_or("GetCenter takes no address in its area")?;

    let (rise_rva, code) = area_method(image, "ComputeAdjacentConnectionHeightChange", get_area)?;
    let (second, after) = getter_call(code, rise_rva, 2)
        .ok_or("ComputeAdjacentConnectionHeightChange asks no second area")?;
    if second != get_area {
        return Err(
            "ComputeAdjacentConnectionHeightChange's second area is another getter's".into(),
        );
    }
    // mov rcx, rsi (the first area as this), then within a few instructions call rel32
    let this = [0x48, 0x8B, 0xCE];
    let at = code[after..]
        .windows(this.len())
        .position(|w| w == this)
        .map(|at| after + at + this.len())
        .ok_or("ComputeAdjacentConnectionHeightChange sets no first area as this")?;
    let call = (at..(at + 16).min(code.len()))
        .find(|&i| code[i] == 0xE8)
        .ok_or("ComputeAdjacentConnectionHeightChange calls no member of its first area")?;
    let rel = i32::from_le_bytes(
        code.get(call + 1..call + 5)
            .ok_or("its call is cut short")?
            .try_into()
            .map_err(|_| "its call is cut short")?,
    );
    let height_change = (rise_rva + call + 5).wrapping_add_signed(rel as isize);
    if !image.is_code(height_change) {
        return Err("ComputeAdjacentConnectionHeightChange's callee is not code".into());
    }

    let layout = AreaLayout {
        get_area,
        height_change,
        id,
        cost_so_far,
        center,
    };
    layout.check()?;
    Ok(layout)
}

/// `mov edi, index` then, past anything but another call (GCC's frame), `call rel32`: the
/// getter asked for the area at stack index `index`. The call's target, and the place in `body`
/// after it.
fn asks_area(body: &[Instruction], index: u8) -> Option<(usize, usize)> {
    let set = body
        .iter()
        .position(|i| i.masked == [0xBF, index, 0, 0, 0])?;
    let call = set + 1 + body[set + 1..].iter().position(|i| i.flow == Flow::Call)?;
    Some((body[call].target?, call + 1))
}

/// The displacement of the first instruction in `body` opening with `opcode` (its bytes before
/// the ModRM, REX included) whose operand is `[rax + disp]`.
fn rax_field(body: &[Instruction], opcode: &[u8]) -> Option<usize> {
    body.iter().find_map(|i| {
        let rest = i.masked.strip_prefix(opcode)?;
        rax_displacement(rest, 0).map(|(disp, _)| disp)
    })
}

/// The register a `mov r64, rax` (REX.W 89 /r) copies rax into.
fn copied_from_rax(i: &Instruction) -> Option<u8> {
    match i.masked[..] {
        [rex @ (0x48 | 0x49), 0x89, modrm] if modrm & 0xF8 == 0xC0 => {
            Some((modrm & 7) | ((rex & 1) << 3))
        }
        _ => None,
    }
}

/// Whether `i` is `mov rdi, r` (REX.W 89 /r), `this` set from the register `r`.
fn sets_this_from(i: &Instruction, register: u8) -> bool {
    let rex = 0x48 | ((register >> 3) << 2);
    i.masked == [rex, 0x89, 0xC7 | ((register & 7) << 3)]
}

/// ComputeAdjacentConnectionHeightChange's callee as GCC built the Lua method: the first area
/// (`get_area`'s at 1) kept from rax in a register, the second asked, then the first call with
/// that register made `this`.
fn height_change_itanium(body: &[Instruction], get_area: usize) -> Result<usize, String> {
    let (first, after_first) =
        asks_area(body, 1).ok_or("ComputeAdjacentConnectionHeightChange asks no first area")?;
    let (second, after) =
        asks_area(body, 2).ok_or("ComputeAdjacentConnectionHeightChange asks no second area")?;
    if first != get_area || second != get_area {
        return Err(
            "ComputeAdjacentConnectionHeightChange asks its areas of another getter".into(),
        );
    }
    let kept = body[after_first..after]
        .iter()
        .find_map(copied_from_rax)
        .ok_or("ComputeAdjacentConnectionHeightChange keeps no first area")?;
    let this = after
        + body[after..]
            .iter()
            .position(|i| sets_this_from(i, kept))
            .ok_or("ComputeAdjacentConnectionHeightChange sets no first area as this")?;
    body[this..]
        .iter()
        .find(|i| i.flow == Flow::Call)
        .and_then(|i| i.target)
        .ok_or_else(|| {
            "ComputeAdjacentConnectionHeightChange calls no member of its first area".into()
        })
}

/// How much of a linux64 method's body is decoded: to its first return, within this.
const BODY_ITANIUM: usize = 0x200;

/// The body of the NavArea method `name`: the one calling `get_area` (any, where None) for the
/// area at index 1, decoded, with that getter.
fn area_body_itanium(
    image: &Image,
    name: &str,
    get_area: Option<usize>,
) -> Result<(Vec<Instruction>, usize), String> {
    lua_itanium::methods(image, name)
        .into_iter()
        .find_map(|rva| {
            let body = x86::decode(image.code_upto(rva, BODY_ITANIUM)?, rva)?;
            let (getter, _) = asks_area(&body, 1)?;
            (get_area.unwrap_or(getter) == getter).then_some((body, getter))
        })
        .ok_or_else(|| format!("no NavArea:{name} calling the area getter"))
}

/// The field a NavArea method's body reads from its area after asking it: the first `opcode`
/// with a `[rax + disp]` operand.
fn field_itanium(
    image: &Image,
    name: &str,
    get_area: usize,
    opcode: &[u8],
    what: &str,
) -> Result<usize, String> {
    let (body, _) = area_body_itanium(image, name, Some(get_area))?;
    let (_, after) = asks_area(&body, 1).ok_or(format!("{name} asks no area"))?;
    rax_field(&body[after..], opcode).ok_or(format!("{name} reads no {what} from its area"))
}

/// linux64's layout, from the bodies of GMod's Lua methods in server.so (`lua_itanium`): the
/// running process's, or a file's whose static init was replayed. GCC's bodies ask the getter
/// with `mov edi, index` (GCC's frame between it and the call), read the fields from rax as
/// win64's do (`movss xmm0`, `mov eax`, `lea rdi`), and ComputeAdjacentConnectionHeightChange
/// keeps the first area in a register it hands the callee as `this` (`mov rdi, r`).
pub fn read_itanium(image: &Image) -> Result<AreaLayout, String> {
    let (_, get_area) = area_body_itanium(image, "GetCostSoFar", None)?;
    let field = |name, opcode: &[u8], what| field_itanium(image, name, get_area, opcode, what);
    let cost_so_far = field("GetCostSoFar", &[0xF3, 0x0F, 0x10], "float")?;
    let id = field("GetID", &[0x8B], "id")?;
    let center = field("GetCenter", &[0x48, 0x8D], "address")?;
    let (body, _) = area_body_itanium(
        image,
        "ComputeAdjacentConnectionHeightChange",
        Some(get_area),
    )?;
    let height_change = height_change_itanium(&body, get_area)?;
    if !image.is_code(height_change) {
        return Err("ComputeAdjacentConnectionHeightChange's callee is not code".into());
    }
    let layout = AreaLayout {
        get_area,
        height_change,
        id,
        cost_so_far,
        center,
    };
    layout.check()?;
    Ok(layout)
}

impl AreaLayout {
    /// Refuses fields that do not fit a CNavArea as the SDK lays it: past its vtable pointer,
    /// 4-aligned, none overlapping (the centre is three floats).
    pub fn check(&self) -> Result<(), String> {
        let fields = [
            ("id", self.id, 4),
            ("cost so far", self.cost_so_far, 4),
            ("centre", self.center, 12),
        ];
        for (name, at, _) in fields {
            if at < 8 || at % 4 != 0 {
                return Err(format!("the area's {name} at {at:#x} is not a field"));
            }
        }
        for (i, (a, at_a, len_a)) in fields.iter().enumerate() {
            for (b, at_b, len_b) in &fields[i + 1..] {
                if at_a < &(at_b + len_b) && at_b < &(at_a + len_a) {
                    return Err(format!("the area's {a} and {b} overlap"));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// GetCostSoFar's bytes from server.dll (2026.04.29), at 0x158dd0.
    const COST_SO_FAR: [u8; 92] = [
        0x48, 0x83, 0xEC, 0x28, 0x48, 0x8B, 0xD1, 0x48, 0x8B, 0x49, 0x78, 0x48, 0x8B, 0x01, 0xFF,
        0x90, 0x90, 0x01, 0x00, 0x00, 0xFF, 0x05, 0x76, 0x26, 0xB2, 0x00, 0xB9, 0x01, 0x00, 0x00,
        0x00, 0xE8, 0x5C, 0x47, 0x00, 0x00, 0x48, 0x8B, 0x0D, 0xDD, 0xFD, 0xC3, 0x00, 0x48, 0x85,
        0xC0, 0x75, 0x17, 0x48, 0x8B, 0x01, 0x48, 0x8D, 0x15, 0xE6, 0xAC, 0x77, 0x00, 0xFF, 0x90,
        0xF0, 0x02, 0x00, 0x00, 0x33, 0xC0, 0x48, 0x83, 0xC4, 0x28, 0xC3, 0xF3, 0x0F, 0x10, 0x48,
        0x48, 0x48, 0x8B, 0x11, 0x0F, 0x5A, 0xC9, 0xFF, 0x92, 0xF0, 0x00, 0x00, 0x00, 0xB8, 0x01,
        0x00, 0x00,
    ];

    #[test]
    fn test_getter_call_reads_the_getter_and_its_end() {
        let (target, after) = getter_call(&COST_SO_FAR, 0x158DD0, 1).unwrap();
        assert_eq!(
            target, 0x15D550,
            "the area getter every NavArea method calls"
        );
        assert_eq!(after, 36);
        assert_eq!(
            getter_call(&COST_SO_FAR, 0x158DD0, 2),
            None,
            "it asks no second area"
        );
    }

    #[test]
    fn test_the_cost_so_far_is_the_float_read_after_the_getter() {
        let (_, after) = getter_call(&COST_SO_FAR, 0x158DD0, 1).unwrap();
        assert_eq!(
            first_rax_operand(&COST_SO_FAR, after, &[0xF3, 0x0F, 0x10]),
            Some(0x48)
        );
    }

    #[test]
    fn test_rax_displacement_reads_disp8_and_disp32_only() {
        assert_eq!(rax_displacement(&[0x48, 0x30], 0), Some((0x30, 2)));
        assert_eq!(rax_displacement(&[0x90, 0xC0, 0, 0, 0], 0), Some((0xC0, 5)));
        assert_eq!(rax_displacement(&[0x08], 0), None, "no displacement");
        assert_eq!(rax_displacement(&[0x49, 0x30], 0), None, "rcx, not rax");
    }

    #[test]
    fn test_check_refuses_fields_that_do_not_fit() {
        let good = AreaLayout {
            get_area: 1,
            height_change: 2,
            id: 0xC0,
            cost_so_far: 0x48,
            center: 0x30,
        };
        assert_eq!(good.check(), Ok(()));
        assert!(AreaLayout { id: 0x4, ..good }
            .check()
            .unwrap_err()
            .contains("not a field"));
        assert!(AreaLayout { id: 0xC1, ..good }
            .check()
            .unwrap_err()
            .contains("not a field"));
        assert!(AreaLayout {
            cost_so_far: 0x34,
            ..good
        }
        .check()
        .unwrap_err()
        .contains("overlap"));
    }

    /// NavArea:GetCostSoFar's body in linux64's server.so (b64e4239...), at 0xC5BE50.
    const COST_SO_FAR_ITANIUM: [u8; 54] = [
        0x55, 0xBF, 0x01, 0x00, 0x00, 0x00, 0x48, 0x89, 0xE5, 0xE8, 0xB2, 0xA2, 0xFF, 0xFF, 0x48,
        0x85, 0xC0, 0x74, 0x25, 0x48, 0x8B, 0x15, 0xB6, 0xD3, 0xD8, 0x00, 0xF3, 0x0F, 0x10, 0x40,
        0x48, 0x0F, 0x5A, 0xC0, 0x48, 0x8B, 0x3A, 0x48, 0x8B, 0x17, 0xFF, 0x92, 0xF0, 0x00, 0x00,
        0x00, 0xB8, 0x01, 0x00, 0x00, 0x00, 0x5D, 0xC3, 0x0F,
    ];

    /// NavArea:ComputeAdjacentConnectionHeightChange's body there (0xC5B530), to its call of
    /// the engine's, then a `ret` in place of the rest.
    const HEIGHT_CHANGE_ITANIUM: [u8; 116] = [
        0x55, 0x48, 0x89, 0xE5, 0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x53, 0x48, 0x83,
        0xEC, 0x08, 0x48, 0x8B, 0x1D, 0x30, 0xD7, 0xD8, 0x00, 0x8B, 0x93, 0x0C, 0x10, 0x00, 0x00,
        0x85, 0xD2, 0x41, 0x0F, 0x95, 0xC6, 0x0F, 0x85, 0xFE, 0x00, 0x00, 0x00, 0xBF, 0x01, 0x00,
        0x00, 0x00, 0xE8, 0xAC, 0xAB, 0xFF, 0xFF, 0x48, 0x85, 0xC0, 0x49, 0x89, 0xC4, 0x0F, 0x84,
        0xC0, 0x00, 0x00, 0x00, 0xBF, 0x02, 0x00, 0x00, 0x00, 0xE8, 0x96, 0xAB, 0xFF, 0xFF, 0x48,
        0x85, 0xC0, 0x0F, 0x84, 0xAD, 0x00, 0x00, 0x00, 0x4C, 0x8B, 0x2D, 0x96, 0xDC, 0xD8, 0x00,
        0x48, 0x89, 0xC6, 0x4C, 0x89, 0xE7, 0x49, 0x8B, 0x55, 0x00, 0x48, 0x8B, 0x12, 0x4C, 0x8B,
        0xBA, 0xF0, 0x00, 0x00, 0x00, 0xE8, 0xCD, 0x0D, 0x4B, 0x00, 0xC3,
    ];

    #[test]
    fn test_asks_area_reads_gccs_getter_call_past_its_frame() -> Result<(), String> {
        let body = crate::memory::x86::decode(&COST_SO_FAR_ITANIUM, 0xC5_BE50).ok_or("decodes")?;
        let (getter, after) = asks_area(&body, 1).ok_or("asks the area at 1")?;
        assert_eq!(
            getter, 0xC5_6110,
            "the area getter every NavArea method calls"
        );
        assert_eq!(asks_area(&body, 2), None, "it asks no second area");
        assert_eq!(
            rax_field(&body[after..], &[0xF3, 0x0F, 0x10]),
            Some(0x48),
            "movss xmm0, [rax + 0x48]: the cost so far"
        );
        Ok(())
    }

    #[test]
    fn test_height_change_is_called_with_the_first_area_as_this() -> Result<(), String> {
        let body =
            crate::memory::x86::decode(&HEIGHT_CHANGE_ITANIUM, 0xC5_B530).ok_or("decodes")?;
        assert_eq!(height_change_itanium(&body, 0xC5_6110), Ok(0x110_C370));
        let mut swapped = HEIGHT_CHANGE_ITANIUM;
        swapped[95] = 0xE6; // mov rsi, r12: the first area as the argument, not as this
        let body = crate::memory::x86::decode(&swapped, 0xC5_B530).ok_or("decodes")?;
        assert!(height_change_itanium(&body, 0xC5_6110).is_err());
        Ok(())
    }

    /// linux64's server.so, its Lua method tables rebuilt from its static init: what the live
    /// process's give (`nextbot-linux-paths`).
    #[test]
    fn test_read_itanium_holds_the_servers_file() -> Result<(), Box<dyn std::error::Error>> {
        let Some(bytes) = crate::memory::image::server_so() else {
            return Ok(());
        };
        let image = crate::memory::elf::parse_file_initialized(&bytes)?;
        let layout = read_itanium(&image)?;
        assert_eq!(
            layout,
            AreaLayout {
                get_area: 0xC5_6110,
                height_change: 0x110_C370,
                id: 0xC0,
                cost_so_far: 0x48,
                center: 0x30,
            }
        );
        let plain = crate::memory::elf::parse_file(&bytes)?;
        assert!(read_itanium(&plain).is_err(), "a file without its tables");
        Ok(())
    }

    #[test]
    fn test_read_holds_the_running_binary() {
        let Some(bytes) = crate::memory::image::server_dll() else {
            return;
        };
        let image = crate::memory::pe::parse(&bytes, None).unwrap();
        let layout = read(&image).unwrap();
        assert_eq!(layout.id, 0xC0);
        assert_eq!(layout.cost_so_far, 0x48);
        assert_eq!(layout.center, 0x30);
        assert_eq!(layout.get_area, 0x15D550);
        assert_eq!(layout.height_change, 0x91B20);
    }
}
