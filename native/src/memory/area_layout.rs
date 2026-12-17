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
//!   GetAttributes  mov ecx, 1; call get_area; ...; movd xmm1, [rax + attributes]
//!   ComputeAdjacentConnectionHeightChange
//!                  mov ecx, 1; call get_area; mov rsi, rax; ...; mov ecx, 2; call get_area;
//!                  ...; mov rcx, rsi; call height_change
//!
//! GCC's code reads the same but for its registers (the index in `edi`, a `mov rbp, rsp` at
//! times between it and the call; the first area kept in `r12` and handed on as `mov rdi,
//! r12`) and the flags' load (`cvtsi2sd xmm0, [rax + attributes]`), and each method is a
//! wrapper jumping to the body read here (`x86::jump_target`).
//!
//! What a hull's clearance needs over that (`MeshLayout`: an area's corners and what it connects
//! to) is read apart, so a build that no longer holds it loses the clearance and not the paths:
//!
//!   GetSizeX, GetSizeY
//!                  mov ecx, 1; call get_area; ...; movss xmm0, [rax + se]; subss xmm0, [rax + nw]
//!   GetCorner      the corners' heights, each a float load: the two the extent lacks stand just
//!                  under the centre
//!   GetAdjacentCountAtSide
//!                  mov r64, [area + side * 8 + connections]; then the count, an int at its start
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
    /// `int m_attributeFlags` (NAV_MESH_*).
    pub attributes: usize,
}

/// What differs in the methods' code by the engine's compiler.
#[cfg(not(engine = "linux64"))]
mod shape {
    /// `mov ecx, imm32`: the stack index handed to the getter, its opcode.
    pub(super) const INDEX: u8 = 0xB9;
    /// What may stand between the index and the call: nothing.
    pub(super) const BETWEEN: &[u8] = &[];
    /// `mov rcx, rsi`: the first area, kept in `rsi`, as the rise's `this`.
    pub(super) const FIRST_AS_THIS: [u8; 3] = [0x48, 0x8B, 0xCE];
    /// `movd xmm, [rax + disp]`: an int field loaded to be made a double, its opcode.
    pub(super) const INT_AS_NUMBER: [u8; 3] = [0x66, 0x0F, 0x6E];

    /// Where the method registered at `rva` has its code: there.
    pub(super) fn body(_: &crate::memory::image::Image, rva: usize) -> usize {
        rva
    }
}

/// What differs in the methods' code by the engine's compiler.
#[cfg(engine = "linux64")]
mod shape {
    use crate::memory::x86;

    /// `mov edi, imm32`: the stack index handed to the getter, its opcode.
    pub(super) const INDEX: u8 = 0xBF;
    /// What may stand between the index and the call: `mov rbp, rsp`, the frame GCC sets up
    /// around it.
    pub(super) const BETWEEN: &[u8] = &[0x48, 0x89, 0xE5];
    /// `mov rdi, r12`: the first area, kept in `r12`, as the rise's `this`.
    pub(super) const FIRST_AS_THIS: [u8; 3] = [0x4C, 0x89, 0xE7];
    /// `cvtsi2sd xmm, [rax + disp]`: an int field made a double, its opcode.
    pub(super) const INT_AS_NUMBER: [u8; 3] = [0xF2, 0x0F, 0x2A];
    /// How much of a wrapper is read for its jump.
    const WRAPPER_BYTES: usize = 0x40;

    /// Where the method registered at `rva` has its code: where its wrapper jumps.
    pub(super) fn body(image: &crate::memory::image::Image, rva: usize) -> usize {
        image
            .code(rva, WRAPPER_BYTES)
            .map_or(rva, |wrapper| x86::jump_target(wrapper, rva))
    }
}

/// The index `index` loaded as the getter's argument, then `call rel32` (after what the
/// compiler may put between): the getter asked for the area at that stack index. The call's
/// target, and where the code after it begins.
fn getter_call(code: &[u8], rva: usize, index: u8) -> Option<(usize, usize)> {
    const CALL: u8 = 0xE8;
    let load = [shape::INDEX, index, 0, 0, 0];
    let call = code
        .windows(load.len())
        .enumerate()
        .filter(|(_, w)| *w == load)
        .find_map(|(at, _)| {
            let rest = &code[at + load.len()..];
            let between = if rest.starts_with(shape::BETWEEN) {
                shape::BETWEEN.len()
            } else {
                0
            };
            (rest.get(between) == Some(&CALL)).then_some(at + load.len() + between)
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

/// A method's code: where it is (`shape::body` of where it was registered) and its bytes.
fn method<'a>(image: &'a Image, registered: usize) -> Option<(usize, &'a [u8])> {
    let rva = shape::body(image, registered);
    Some((rva, image.code(rva, METHOD_BYTES)?))
}

/// The area's method `name`: the one of that name calling `get_area` for the area at index 1.
fn area_method<'a>(
    image: &'a Image,
    registered: &dyn Fn(&str) -> Vec<usize>,
    name: &str,
    get_area: usize,
) -> Result<(usize, &'a [u8]), String> {
    registered(name)
        .into_iter()
        .find_map(|rva| {
            let (rva, code) = method(image, rva)?;
            (getter_call(code, rva, 1)?.0 == get_area).then_some((rva, code))
        })
        .ok_or_else(|| format!("no NavArea:{name} calling the area getter"))
}

/// The layout as the binary has it, or what it no longer holds.
pub fn read(image: &Image) -> Result<AreaLayout, String> {
    read_from(image, &|name| image.lua_methods(name))
}

/// `read`, with where each Lua method of a name is registered given by `registered`: GCC's
/// build fills its method tables as it starts, so only a running server's image has them.
pub fn read_from(
    image: &Image,
    registered: &dyn Fn(&str) -> Vec<usize>,
) -> Result<AreaLayout, String> {
    let (cost, code) = registered("GetCostSoFar")
        .into_iter()
        .find_map(|rva| method(image, rva))
        .ok_or("no NavArea:GetCostSoFar")?;
    let (get_area, after) = getter_call(code, cost, 1).ok_or("GetCostSoFar asks no area getter")?;
    // movss xmm, [rax + disp]
    let cost_so_far = first_rax_operand(code, after, &[0xF3, 0x0F, 0x10])
        .ok_or("GetCostSoFar reads no float from its area")?;

    let (id_rva, code) = area_method(image, registered, "GetID", get_area)?;
    let (_, after) = getter_call(code, id_rva, 1).ok_or("GetID asks no area getter")?;
    // mov r32, [rax + disp]
    let id = first_rax_operand(code, after, &[0x8B]).ok_or("GetID reads no id from its area")?;

    let (center_rva, code) = area_method(image, registered, "GetCenter", get_area)?;
    let (_, after) = getter_call(code, center_rva, 1).ok_or("GetCenter asks no area getter")?;
    // lea r64, [rax + disp]
    let center = first_rax_operand(code, after, &[0x48, 0x8D])
        .ok_or("GetCenter takes no address in its area")?;

    let (attributes_rva, code) = area_method(image, registered, "GetAttributes", get_area)?;
    let (_, after) =
        getter_call(code, attributes_rva, 1).ok_or("GetAttributes asks no area getter")?;
    // the flags, an int, made the number Lua is given
    let attributes = first_rax_operand(code, after, &shape::INT_AS_NUMBER)
        .ok_or("GetAttributes reads no flags from its area")?;

    let (rise_rva, code) = area_method(
        image,
        registered,
        "ComputeAdjacentConnectionHeightChange",
        get_area,
    )?;
    let (second, after) = getter_call(code, rise_rva, 2)
        .ok_or("ComputeAdjacentConnectionHeightChange asks no second area")?;
    if second != get_area {
        return Err(
            "ComputeAdjacentConnectionHeightChange's second area is another getter's".into(),
        );
    }
    // the first area as this, then within a few instructions call rel32
    let this = shape::FIRST_AS_THIS;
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
        attributes,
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
            ("attributes", self.attributes, 4),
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

/// Where a CNavArea holds its corners and its connections, byte offsets into it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeshLayout {
    /// `Vector m_nwCorner`: the least x and y, and the height there.
    pub nw: usize,
    /// `Vector m_seCorner`: the greatest x and y, and the height there.
    pub se: usize,
    /// `float m_neZ`.
    pub ne_z: usize,
    /// `float m_swZ`.
    pub sw_z: usize,
    /// `NavConnectVector m_connect[4]`: a pointer a side (north, east, south, west) to its count
    /// (an int) and, from `CONNECTIONS_AT`, its `NavConnect`s.
    pub connections: usize,
}

/// Where a side's list of connections has its first, past its count.
pub const CONNECTIONS_AT: usize = 8;
/// A `NavConnect`: the area's pointer, then its length.
pub const CONNECTION_SIZE: usize = 16;

/// How much of a longer method is read for what stands at its end.
const LONG_METHOD_BYTES: usize = 0x240;

/// `movss xmm0, [rax + a]; subss xmm0, [rax + b]` after the getter's call: a and b, an area's
/// extent along an axis.
fn extent_operands(code: &[u8], from: usize) -> Option<(usize, usize)> {
    const LOAD: [u8; 4] = [0xF3, 0x0F, 0x10, 0x40];
    const SUBTRACT: [u8; 4] = [0xF3, 0x0F, 0x5C, 0x40];
    code.get(from..)?.windows(10).find_map(|w| {
        (w[..4] == LOAD && w[5..9] == SUBTRACT).then_some((w[4] as usize, w[9] as usize))
    })
}

/// Whether the code loads a float from `[reg + disp8]` for this displacement, whatever the
/// register.
fn loads_float_at(code: &[u8], disp: usize) -> bool {
    const SIB_FOLLOWS: u8 = 0b100;
    code.windows(8).any(|w| {
        // an optional REX between the prefix and the opcode
        let opcode = if w[1] & 0xF0 == 0x40 { 2 } else { 1 };
        if w[0] != 0xF3 || w[opcode..opcode + 2] != [0x0F, 0x10] {
            return false;
        }
        let modrm = w[opcode + 2];
        let at = opcode + 3 + usize::from(modrm & 0b111 == SIB_FOLLOWS);
        modrm >> 6 == 0b01 && w.get(at).is_some_and(|&byte| usize::from(byte) == disp)
    })
}

/// `mov r64, [reg + reg * 8 + disp8]`: the first pointer taken out of an array in the area, its
/// place.
fn pointer_array(code: &[u8]) -> Option<usize> {
    code.windows(5).find_map(|w| {
        let loads = w[0] & 0xF8 == 0x48 && w[1] == 0x8B;
        let indexed = w[2] & 0b1100_0111 == 0b0100_0100 && w[3] >> 6 == 3;
        (loads && indexed).then_some(w[4] as usize)
    })
}

/// An area's corners and connections as the binary has them, for the areas `layout` is of; or
/// what it no longer holds.
pub fn read_mesh(image: &Image, layout: &AreaLayout) -> Result<MeshLayout, String> {
    read_mesh_from(image, layout, &|name| image.lua_methods(name))
}

/// `read_mesh`, with where each Lua method of a name is registered given by `registered`.
pub fn read_mesh_from(
    image: &Image,
    layout: &AreaLayout,
    registered: &dyn Fn(&str) -> Vec<usize>,
) -> Result<MeshLayout, String> {
    let extent = |name: &str| -> Result<(usize, usize), String> {
        let (rva, code) = area_method(image, registered, name, layout.get_area)?;
        let (_, after) = getter_call(code, rva, 1).ok_or("it asks no area getter")?;
        extent_operands(code, after).ok_or_else(|| format!("{name} is no difference of corners"))
    };
    let (se, nw) = extent("GetSizeX")?;
    let along_y = extent("GetSizeY")?;
    let (corner, _) = area_method(image, registered, "GetCorner", layout.get_area)?;
    let corners = image
        .code(corner, LONG_METHOD_BYTES)
        .ok_or("GetCorner is cut short")?;
    let (count, _) = area_method(image, registered, "GetAdjacentCountAtSide", layout.get_area)?;
    let connections = image
        .code(count, LONG_METHOD_BYTES)
        .and_then(pointer_array)
        .ok_or("GetAdjacentCountAtSide takes no list by its side")?;
    // the heights of the two corners the extent lacks, just under the centre
    let heights = layout
        .center
        .checked_sub(8)
        .ok_or("the centre has no heights under it")?;
    let mesh = MeshLayout {
        nw,
        se,
        ne_z: heights,
        sw_z: heights + 4,
        connections,
    };
    mesh.check(layout, along_y)?;
    for (name, at) in [("north-east", mesh.ne_z), ("south-west", mesh.sw_z)] {
        if !loads_float_at(corners, at) {
            return Err(format!("GetCorner reads no {name} height at {at:#x}"));
        }
    }
    Ok(mesh)
}

impl MeshLayout {
    /// Refuses fields that do not fit a CNavArea as the SDK lays it: the two corners beside each
    /// other, `along_y` (the extent's fields along y) their second floats, the sides' lists
    /// pointers past the vtable, and none of it over another or over a field of `area`'s.
    fn check(&self, area: &AreaLayout, along_y: (usize, usize)) -> Result<(), String> {
        if along_y != (self.se + 4, self.nw + 4) || self.se != self.nw + 12 {
            return Err(format!(
                "the area's corners at {:#x} and {:#x} are not two vectors side by side",
                self.nw, self.se
            ));
        }
        let fields = [
            ("north-west corner", self.nw, 12),
            ("south-east corner", self.se, 12),
            ("corner heights", self.ne_z, 8),
            ("connections", self.connections, 32),
            ("id", area.id, 4),
            ("cost so far", area.cost_so_far, 4),
            ("centre", area.center, 12),
            ("attributes", area.attributes, 4),
        ];
        if self.nw < 8 || !self.nw.is_multiple_of(4) || !self.connections.is_multiple_of(8) {
            return Err("the area's corners or connections are no fields".into());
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

    const AREA: AreaLayout = AreaLayout {
        get_area: 1,
        height_change: 2,
        id: 0xC0,
        cost_so_far: 0x48,
        center: 0x30,
        attributes: 0x64,
    };
    const MESH: MeshLayout = MeshLayout {
        nw: 0x08,
        se: 0x14,
        ne_z: 0x28,
        sw_z: 0x2C,
        connections: 0x68,
    };

    #[test]
    fn test_extent_operands_reads_the_corners_the_extent_is_the_difference_of() {
        // movss xmm0, [rax + 0x14]; subss xmm0, [rax + 8]
        let code = [
            0x90, 0xF3, 0x0F, 0x10, 0x40, 0x14, 0xF3, 0x0F, 0x5C, 0x40, 8,
        ];
        assert_eq!(extent_operands(&code, 0), Some((0x14, 8)));
        assert_eq!(extent_operands(&code[..10], 0), None, "cut short");
    }

    #[test]
    fn test_loads_float_at_reads_either_register_form() {
        // movss xmm0, [rbx + 0x2c] as MSVC has it; movss xmm0, [r12 + 0x2c] as GCC has it
        let msvc = [0xF3, 0x0F, 0x10, 0x43, 0x2C, 0x90, 0x90, 0x90];
        let gcc = [0xF3, 0x41, 0x0F, 0x10, 0x44, 0x24, 0x2C, 0x90];
        for code in [msvc, gcc] {
            assert!(loads_float_at(&code, 0x2C));
            assert!(!loads_float_at(&code, 0x28));
        }
    }

    #[test]
    fn test_pointer_array_reads_the_sides_lists_on_both_engines() {
        // mov r8, [rdi + rdx * 8 + 0x68]; mov rax, [r12 + rax * 8 + 0x68]
        assert_eq!(pointer_array(&[0x4C, 0x8B, 0x44, 0xD7, 0x68]), Some(0x68));
        assert_eq!(pointer_array(&[0x49, 0x8B, 0x44, 0xC4, 0x68]), Some(0x68));
        // mov rcx, [rsp + 0x40]: no array
        assert_eq!(pointer_array(&[0x48, 0x8B, 0x4C, 0x24, 0x40]), None);
    }

    #[test]
    fn test_mesh_check_refuses_corners_and_connections_that_do_not_fit() {
        let along_y = (0x18, 0x0C);
        assert_eq!(MESH.check(&AREA, along_y), Ok(()));
        let why = MESH.check(&AREA, (0x18, 0x10)).unwrap_err();
        assert!(why.contains("side by side"), "{why}");
        let over = MeshLayout {
            connections: 0xB0,
            ..MESH
        };
        let why = over.check(&AREA, along_y).unwrap_err();
        assert!(why.contains("overlap"), "{why}");
    }

    #[cfg(not(engine = "linux64"))]
    #[test]
    fn test_read_mesh_holds_the_running_binary() {
        let Some(bytes) = crate::memory::image::server_dll() else {
            return;
        };
        let image = Image::parse(&bytes, None).unwrap();
        let layout = read(&image).unwrap();
        assert_eq!(read_mesh(&image, &layout), Ok(MESH));
    }

    /// The corners' and connections' methods as a running server (build 27328237) registered
    /// them, by the wrappers whose bodies read what their names say.
    #[cfg(engine = "linux64")]
    #[test]
    fn test_read_mesh_from_holds_the_servers_binary() {
        let Some(binary) = crate::memory::image::ServerBinary::find() else {
            return;
        };
        let image = binary.image();
        let registered = |name: &str| match name {
            "GetSizeX" => vec![0xC5_9040],
            "GetSizeY" => vec![0xC5_90F0],
            "GetCorner" => vec![0xC5_A7E0],
            "GetAdjacentCountAtSide" => vec![0xC5_B160],
            _ => vec![],
        };
        let area = AreaLayout {
            get_area: 0xC5_7F50,
            ..AREA
        };
        assert_eq!(read_mesh_from(&image, &area, &registered), Ok(MESH));
        let why = read_mesh_from(&image, &area, &|_| vec![]).unwrap_err();
        assert!(why.contains("GetSizeX"), "{why}");
    }

    /// GetCostSoFar's bytes from server.dll (2026.04.29), at 0x158dd0.
    #[cfg(not(engine = "linux64"))]
    const COST_SO_FAR: [u8; 92] = [
        0x48, 0x83, 0xEC, 0x28, 0x48, 0x8B, 0xD1, 0x48, 0x8B, 0x49, 0x78, 0x48, 0x8B, 0x01, 0xFF,
        0x90, 0x90, 0x01, 0x00, 0x00, 0xFF, 0x05, 0x76, 0x26, 0xB2, 0x00, 0xB9, 0x01, 0x00, 0x00,
        0x00, 0xE8, 0x5C, 0x47, 0x00, 0x00, 0x48, 0x8B, 0x0D, 0xDD, 0xFD, 0xC3, 0x00, 0x48, 0x85,
        0xC0, 0x75, 0x17, 0x48, 0x8B, 0x01, 0x48, 0x8D, 0x15, 0xE6, 0xAC, 0x77, 0x00, 0xFF, 0x90,
        0xF0, 0x02, 0x00, 0x00, 0x33, 0xC0, 0x48, 0x83, 0xC4, 0x28, 0xC3, 0xF3, 0x0F, 0x10, 0x48,
        0x48, 0x48, 0x8B, 0x11, 0x0F, 0x5A, 0xC9, 0xFF, 0x92, 0xF0, 0x00, 0x00, 0x00, 0xB8, 0x01,
        0x00, 0x00,
    ];
    /// Where `COST_SO_FAR` is, the getter it calls, and where its code goes on after.
    #[cfg(not(engine = "linux64"))]
    const COST_SO_FAR_AT: (usize, usize, usize) = (0x158DD0, 0x15D550, 36);

    /// GetCostSoFar's body from server.so (build 27328237), at 0xc5dc90: `push rbp; mov edi,
    /// 1; mov rbp, rsp; call 0xc57f50; test rax, rax; je; mov rdx, [rip + ...]; movss xmm0,
    /// [rax + 0x48]`.
    #[cfg(engine = "linux64")]
    const COST_SO_FAR: [u8; 31] = [
        0x55, 0xBF, 0x01, 0x00, 0x00, 0x00, 0x48, 0x89, 0xE5, 0xE8, 0xB2, 0xA2, 0xFF, 0xFF, 0x48,
        0x85, 0xC0, 0x74, 0x25, 0x48, 0x8B, 0x15, 0x76, 0xE5, 0xD8, 0x00, 0xF3, 0x0F, 0x10, 0x40,
        0x48,
    ];
    /// Where `COST_SO_FAR` is, the getter it calls, and where its code goes on after.
    #[cfg(engine = "linux64")]
    const COST_SO_FAR_AT: (usize, usize, usize) = (0xC5_DC90, 0xC5_7F50, 14);

    #[test]
    fn test_getter_call_reads_the_getter_and_its_end() {
        let (rva, getter, end) = COST_SO_FAR_AT;
        let (target, after) = getter_call(&COST_SO_FAR, rva, 1).unwrap();
        assert_eq!(target, getter, "the area getter every NavArea method calls");
        assert_eq!(after, end);
        assert_eq!(
            getter_call(&COST_SO_FAR, rva, 2),
            None,
            "it asks no second area"
        );
    }

    /// An index loaded and not handed to a call at once is no getter call: the next one is.
    #[test]
    fn test_getter_call_passes_an_index_loaded_for_something_else() {
        let load = [shape::INDEX, 1, 0, 0, 0];
        let code = [
            &load[..],
            &[0x90],
            &load,
            shape::BETWEEN,
            &[0xE8, 0x10, 0, 0, 0],
        ]
        .concat();
        let after = code.len();
        assert_eq!(getter_call(&code, 0x1000, 1), Some((0x1010 + after, after)));
        assert_eq!(getter_call(&code[..after - 5], 0x1000, 1), None);
    }

    #[test]
    fn test_the_cost_so_far_is_the_float_read_after_the_getter() {
        let (_, after) = getter_call(&COST_SO_FAR, COST_SO_FAR_AT.0, 1).unwrap();
        assert_eq!(
            first_rax_operand(&COST_SO_FAR, after, &[0xF3, 0x0F, 0x10]),
            Some(0x48)
        );
    }

    /// GetAttributes' body from server.so (build 26623757), at 0xc5e770: `push rbp; mov edi, 1;
    /// mov rbp, rsp; call 0xc5bc00; test rax, rax; je; mov rdx, [rip + ...]; cvtsi2sd xmm0,
    /// [rax + 0x64]`.
    #[cfg(engine = "linux64")]
    const ATTRIBUTES: [u8; 31] = [
        0x55, 0xBF, 0x01, 0x00, 0x00, 0x00, 0x48, 0x89, 0xE5, 0xE8, 0x82, 0xD4, 0xFF, 0xFF, 0x48,
        0x85, 0xC0, 0x74, 0x25, 0x48, 0x8B, 0x15, 0x8E, 0x3A, 0xD8, 0x00, 0xF2, 0x0F, 0x2A, 0x40,
        0x64,
    ];

    #[cfg(engine = "linux64")]
    #[test]
    fn test_the_attributes_are_the_int_made_a_number_after_the_getter() {
        let (getter, after) = getter_call(&ATTRIBUTES, 0xC5_E770, 1).unwrap();
        assert_eq!(getter, 0xC5_BC00);
        assert_eq!(
            first_rax_operand(&ATTRIBUTES, after, &shape::INT_AS_NUMBER),
            Some(0x64)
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
            attributes: 0x64,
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
        assert!(AreaLayout {
            attributes: 0x4A,
            ..good
        }
        .check()
        .unwrap_err()
        .contains("not a field"));
    }

    #[cfg(not(engine = "linux64"))]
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
        assert_eq!(
            layout.attributes, 0x64,
            "m_attributeFlags, past the open list's links"
        );
        assert_eq!(layout.get_area, 0x15D550);
        assert_eq!(layout.height_change, 0x91B20);
    }

    /// What a running server (build 27328237) registered for each name, every class's: a nav
    /// ladder has a GetID of its own.
    #[cfg(engine = "linux64")]
    fn registered(name: &str) -> Vec<usize> {
        match name {
            "GetCostSoFar" => vec![0xC5_DCF0],
            "GetID" => vec![0xC6_11C0, 0xC5_8730],
            "GetCenter" => vec![0xC5_ABB0],
            "ComputeAdjacentConnectionHeightChange" => vec![0xC5_D530],
            _ => vec![],
        }
    }

    #[cfg(engine = "linux64")]
    #[test]
    fn test_read_from_holds_the_servers_binary() {
        let Some(binary) = crate::memory::image::ServerBinary::find() else {
            return;
        };
        let image = binary.image();
        let with_attributes = |name: &str| match name {
            "GetAttributes" => attributes_methods(&image, 0xC5_7F50),
            _ => registered(name),
        };
        let layout = read_from(&image, &with_attributes).unwrap();
        assert_eq!(
            layout,
            AreaLayout {
                get_area: 0xC5_7F50,
                height_change: 0x110_E2B0,
                id: 0xC0,
                cost_so_far: 0x48,
                center: 0x30,
                attributes: 0x64,
            }
        );
    }

    /// Where GetAttributes is in the binary, found by its code: what that server registered
    /// for the name was not recorded with the others. The methods near the getter `get_area`
    /// opening as `ATTRIBUTES` does (the area at 1 asked of that getter, then an int of it made
    /// a number).
    #[cfg(engine = "linux64")]
    fn attributes_methods(image: &Image, get_area: usize) -> Vec<usize> {
        const NEAR: usize = 0x1_0000;
        (get_area..get_area + NEAR)
            .filter(|&rva| {
                image.code(rva, ATTRIBUTES.len()).is_some_and(|code| {
                    code[0] == ATTRIBUTES[0]
                        && getter_call(&code[..14], rva, 1) == Some((get_area, 14))
                        && first_rax_operand(code, 14, &shape::INT_AS_NUMBER).is_some()
                })
            })
            .collect()
    }

    /// The ladder's GetID alone, which calls another getter, is not the area's.
    #[cfg(engine = "linux64")]
    #[test]
    fn test_read_from_refuses_a_method_of_another_class_alone() {
        let Some(binary) = crate::memory::image::ServerBinary::find() else {
            return;
        };
        let image = binary.image();
        let ladders = |name: &str| match name {
            "GetID" => vec![0xC6_11C0],
            "GetAttributes" => attributes_methods(&image, 0xC5_7F50),
            _ => registered(name),
        };
        let why = read_from(&image, &ladders).unwrap_err();
        assert!(why.contains("GetID"), "{why}");
    }
}
