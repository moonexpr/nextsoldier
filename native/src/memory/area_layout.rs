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

/// The getter asked for the area at stack index `index`: `mov ecx, imm32` then `call rel32`, or
/// (2026.12.03's build) the index put in another register first, `mov r32, imm32; mov ecx, r32;
/// call rel32`. The call's target, and where the code after it begins.
fn getter_call(code: &[u8], rva: usize, index: u8) -> Option<(usize, usize)> {
    let imm = [index, 0, 0, 0];
    let call = (0..code.len()).find_map(|at| {
        let op = *code.get(at)?;
        if op == 0xB9 && code.get(at + 1..at + 5)? == imm && *code.get(at + 5)? == 0xE8 {
            return Some(at + 5);
        }
        // mov r32, imm32 (not ecx), then mov ecx, r32 as 8B C8+r or 89 C1+8r
        if !(0xB8..=0xBF).contains(&op) || op == 0xB9 || code.get(at + 1..at + 5)? != imm {
            return None;
        }
        let reg = op - 0xB8;
        let moves = [[0x8B, 0xC8 | reg], [0x89, 0xC1 | (reg << 3)]];
        let pair = code.get(at + 5..at + 7)?;
        (moves.iter().any(|m| m == pair) && *code.get(at + 7)? == 0xE8).then_some(at + 7)
    })?;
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

/// The 64-bit register `mov r64, rax` at `at` puts the getter's answer in (0 to 15), or none.
fn held_in(code: &[u8], at: usize) -> Option<u8> {
    let rex = *code.get(at)?;
    let modrm = *code.get(at + 2)?;
    if !matches!(rex, 0x48 | 0x4C) || *code.get(at + 1)? != 0x8B || modrm & 0xC7 != 0xC0 {
        return None;
    }
    let reg = (modrm >> 3) & 7;
    Some(if rex == 0x4C { reg + 8 } else { reg })
}

/// `mov rcx, r64`: the register `reg` (0 to 15) made a call's `this`.
fn as_this(reg: u8) -> [u8; 3] {
    let rex = if reg >= 8 { 0x49 } else { 0x48 };
    [rex, 0x8B, 0xC8 | (reg & 7)]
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
    // the first area kept in a register (`mov rsi, rax`, or rbp in 2026.12.03's build), then
    // `mov rcx, that register` (the first area as this), then within a few instructions call rel32
    let (_, first) = getter_call(code, rise_rva, 1)
        .ok_or("ComputeAdjacentConnectionHeightChange asks no first area")?;
    let kept = held_in(code, first)
        .ok_or("ComputeAdjacentConnectionHeightChange keeps its first area in no register")?;
    let this = as_this(kept);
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

    /// GetCostSoFar's bytes from server.dll (2026.12.03, x86-64), at 0x15CEF0: the index put in
    /// ebx and moved to ecx before the call.
    const COST_SO_FAR_2026_12: [u8; 123] = [
        0x40, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x8B, 0x59, 0x78, 0x48, 0x8B, 0xD1, 0x48, 0x8B,
        0xCB, 0x48, 0x8B, 0x03, 0xFF, 0x90, 0x90, 0x01, 0x00, 0x00, 0x48, 0x8B, 0x03, 0x48, 0x8B,
        0xCB, 0xFF, 0x90, 0xD0, 0x01, 0x00, 0x00, 0x48, 0x85, 0xC0, 0x75, 0x06, 0x48, 0x83, 0xC4,
        0x20, 0x5B, 0xC3, 0xBB, 0x01, 0x00, 0x00, 0x00, 0x8B, 0xCB, 0xE8, 0xE4, 0x4E, 0x00, 0x00,
        0x48, 0x8B, 0x0D, 0xFD, 0xD8, 0xC4, 0x00, 0x48, 0x85, 0xC0, 0x75, 0x1A, 0x48, 0x8B, 0x01,
        0x48, 0x8D, 0x15, 0x1E, 0xD6, 0x76, 0x00, 0xFF, 0x90, 0xF0, 0x02, 0x00, 0x00, 0x33, 0xDB,
        0x8B, 0xC3, 0x48, 0x83, 0xC4, 0x20, 0x5B, 0xC3, 0xF3, 0x0F, 0x10, 0x48, 0x48, 0x48, 0x8B,
        0x11, 0x0F, 0x5A, 0xC9, 0xFF, 0x92, 0xF0, 0x00, 0x00, 0x00, 0x8B, 0xC3, 0x48, 0x83, 0xC4,
        0x20, 0x5B, 0xC3,
    ];

    #[test]
    fn test_getter_call_reads_an_index_moved_through_another_register() {
        let (target, after) = getter_call(&COST_SO_FAR_2026_12, 0x15CEF0, 1).unwrap();
        assert_eq!(target, 0x161E10);
        assert_eq!(after, 0x3C);
        assert_eq!(
            first_rax_operand(&COST_SO_FAR_2026_12, after, &[0xF3, 0x0F, 0x10]),
            Some(0x48)
        );
        assert_eq!(getter_call(&COST_SO_FAR_2026_12, 0x15CEF0, 2), None);
        let mut other = COST_SO_FAR_2026_12;
        other[0x36] = 0xCA; // mov ecx, edx: not the register given the index
        assert_eq!(getter_call(&other, 0x15CEF0, 1), None);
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
    fn test_held_in_reads_the_register_given_the_getters_answer() {
        assert_eq!(
            held_in(&[0x48, 0x8B, 0xF0], 0),
            Some(6),
            "mov rsi, rax (2026.04.29)"
        );
        assert_eq!(
            held_in(&[0x48, 0x8B, 0xE8], 0),
            Some(5),
            "mov rbp, rax (2026.12.03)"
        );
        assert_eq!(held_in(&[0x4C, 0x8B, 0xF0], 0), Some(14), "mov r14, rax");
        assert_eq!(
            held_in(&[0x48, 0x8B, 0xF1], 0),
            None,
            "mov rsi, rcx: not the answer"
        );
        assert_eq!(held_in(&[0x48, 0x85, 0xC0], 0), None, "test rax, rax");
    }

    #[test]
    fn test_as_this_moves_the_register_into_rcx() {
        assert_eq!(as_this(6), [0x48, 0x8B, 0xCE], "mov rcx, rsi");
        assert_eq!(as_this(5), [0x48, 0x8B, 0xCD], "mov rcx, rbp");
        assert_eq!(as_this(14), [0x49, 0x8B, 0xCE], "mov rcx, r14");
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

    #[test]
    fn test_read_holds_the_running_binary() {
        let Some(bytes) = crate::memory::image::server_dll() else {
            return;
        };
        let image = Image::parse(&bytes, None).unwrap();
        let layout = read(&image).unwrap();
        assert_eq!(layout.id, 0xC0);
        assert_eq!(layout.cost_so_far, 0x48);
        assert_eq!(layout.center, 0x30);
        assert_eq!(layout.get_area, 0x161E10);
        assert_eq!(layout.height_change, 0x92D20);
    }
}
