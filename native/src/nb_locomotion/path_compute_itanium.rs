//! What `engine.ComputePath` needs of linux64's server.so, where GCC inlined the SDK's
//! `Path::Compute` into GMod's Lua method `Path:Compute` (`docs/nextbot2-linux-plan.md`, slice 6):
//! with no Path::Compute to call, the binding runs the SDK's own (`path_compute::compute`) over
//! the engine's parts, each read from where the inlined body uses it, in the SDK's order.
//!
//! GMod's method (its wrapper jumps to the body), Lua's cost branch:
//!
//!   mov esi, 1; lea rdi, [rip + path_type]; call get_userdata    the PathFollower at 1
//!   comiss xmm, [rax + computing]                                 refused while it computes
//!   mov edi, 3; call get_vector                                   the goal at 3
//!   lea rdi, [rip + cost_vtable]; mov dword [rbx + computing], 1.0
//!   call [rax + invalidate]                                       Path::Invalidate
//!   call [rax + get_position]; call [rax + get_entity]            INextBot's
//!   call [rdx + last_known_area]                                  the entity's
//!   mov rax, [rip + &TheNavMesh]; movss xmm0, [rip + reach]; call nearest
//!   je trivial (start == goal area: call build_trivial_path)
//!   je ground (no goal area: call ground_height); call get_z
//!   call [rax + get_entity]; call team_number; call build_path    NavAreaBuildPath<IPathCost>
//!   cmp edi, max - 1; mov rax, [rax + parent]                     the chain counted
//!   mov [rbx + segment_count], edi; lea rdx, [rdx + rdx*4]; shl rdx, 4
//!   mov [rdx + segments], rax; mov esi, [rax + parent_how]        the chain assembled
//!   call compute_details; call optimize; call post_process; call [rax + on_path_changed]
//!   ... call [rax + after]; comiss xmm, [rbx + doomed]            the path's own, after
//!
//! and its IPathCost's `operator()` (the cost vtable's slot 0), which reads a ladder's length
//! at `ladder_length`. A GMod update that moves any of these moves what is read, or refuses
//! ComputePath alone; it never calls a stale address.

use crate::memory::image::Image;
use crate::memory::x86::{self, Flow, Instruction};

/// linux64's Path:Compute and the parts of the SDK's Path::Compute it inlined: RVAs for
/// functions and statics, byte offsets for fields and vtable slots.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ComputeItanium {
    /// GMod's `void* (const TypeInfo*, int stack_index)`: a typed userdata's object.
    pub get_userdata: usize,
    /// The PathFollower's type, as get_userdata takes it.
    pub path_type: usize,
    /// GMod's `Vector* (int stack_index)`.
    pub get_vector: usize,
    /// The path's float set to 1 while it computes.
    pub computing: usize,
    /// The path's float set when Lua deleted it mid-compute: deleted once done.
    pub doomed: usize,
    /// The vtable offset of the path's method GMod calls once computed.
    pub after: usize,
    /// `float CNavLadder::m_length`.
    pub ladder_length: usize,
    /// `Path::Invalidate`'s vtable offset.
    pub invalidate: usize,
    /// `Path::OnPathChanged`'s vtable offset.
    pub on_path_changed: usize,
    /// `INextBot::GetPosition`'s vtable offset.
    pub get_position: usize,
    /// `INextBot::GetEntity`'s vtable offset.
    pub get_entity: usize,
    /// `CBaseCombatCharacter::GetLastKnownArea`'s vtable offset.
    pub last_known_area: usize,
    /// `CBaseEntity::GetTeamNumber`.
    pub team_number: usize,
    /// `TheNavMesh`, the static holding the mesh.
    pub nav_mesh: usize,
    /// `CNavMesh::GetNearestNavArea(const Vector&, bool, float, bool, bool, int)`.
    pub nearest: usize,
    /// `maxDistanceToArea`, the goal's area looked for within it.
    pub reach: f32,
    /// `CNavArea::GetZ(float, float)`.
    pub get_z: usize,
    /// `CNavMesh::GetGroundHeight(const Vector&, float*, Vector*)`.
    pub ground_height: usize,
    /// `NavAreaBuildPath<IPathCost>`.
    pub build_path: usize,
    /// `Path::BuildTrivialPath(INextBot*, const Vector&)`.
    pub build_trivial_path: usize,
    /// `Path::ComputePathDetails(INextBot*, const Vector&)`.
    pub compute_details: usize,
    /// `Path::Optimize(INextBot*)`.
    pub optimize: usize,
    /// `Path::PostProcess()`.
    pub post_process: usize,
    /// `CNavArea::m_parent`.
    pub parent: usize,
    /// `CNavArea::m_parentHow`.
    pub parent_how: usize,
    /// `Path::m_path`, the segments.
    pub segments: usize,
    /// `sizeof(Path::Segment)`.
    pub stride: usize,
    /// `Path::m_segmentCount`.
    pub segment_count: usize,
    /// `MAX_PATH_SEGMENTS`.
    pub max_segments: usize,
}

/// How much of the method's body is decoded: it ends within this.
const BODY: usize = 0xC00;
/// How much of the cost's `operator()` is decoded, straight through: its ladder's length is read
/// on a branch after its first return.
const OPERATOR: usize = 0x300;

/// GMod's method, decoded straight through (`x86::decode_through`), and where to look next.
struct Body {
    code: Vec<Instruction>,
}

impl Body {
    /// The place of the first instruction from `from` that `wanted` holds of.
    fn find(&self, from: usize, wanted: impl Fn(&Instruction) -> bool) -> Option<usize> {
        Some(from + self.code.get(from..)?.iter().position(wanted)?)
    }

    /// As `find`, or the error naming what was looked for.
    fn expect(
        &self,
        from: usize,
        what: &str,
        wanted: impl Fn(&Instruction) -> bool,
    ) -> Result<usize, String> {
        self.find(from, wanted)
            .ok_or_else(|| format!("Path:Compute has no {what}"))
    }

    /// The place of the instruction at `rva`.
    fn at(&self, rva: usize) -> Option<usize> {
        self.code.iter().position(|i| i.rva == rva)
    }

    /// The target of the first direct call from `from`, and its place.
    fn call(&self, from: usize, what: &str) -> Result<(usize, usize), String> {
        let at = self.expect(from, what, is_direct_call)?;
        Ok((self.code[at].target.ok_or(what.to_owned())?, at))
    }

    /// The slot offset of the first indirect call from `from` (`indirect_call`), and its place.
    fn slot(&self, from: usize, what: &str) -> Result<(usize, usize), String> {
        let at = self.expect(from, what, |i| indirect_call(i).is_some())?;
        Ok((indirect_call(&self.code[at]).ok_or(what.to_owned())?, at))
    }

    /// The first direct call in the branch the instruction at `branch` takes.
    fn call_in_branch(&self, branch: usize, what: &str) -> Result<usize, String> {
        let target = self.code[branch].target.ok_or(what.to_owned())?;
        let from = self
            .at(target)
            .ok_or_else(|| format!("Path:Compute's {what} branch is not in its body"))?;
        self.call(from, what).map(|(target, _)| target)
    }
}

fn is_direct_call(i: &Instruction) -> bool {
    i.flow == Flow::Call && i.masked.first() == Some(&0xE8)
}

/// `call qword ptr [reg + disp32]` (FF /2, mod 10, no SIB): the disp32, a vtable slot's offset.
fn indirect_call(i: &Instruction) -> Option<usize> {
    match i.masked[..] {
        [0xFF, modrm, a, b, c, d] if modrm & 0xF8 == 0x90 && modrm & 7 != 4 => {
            Some(u32::from_le_bytes([a, b, c, d]) as usize)
        }
        _ => None,
    }
}

/// The disp32 of an operand `[reg + disp32]` whose ModRM is at `at` in `bytes`, where the ModRM
/// is mod 10 with r/m `rm` (no SIB).
fn disp32_of(bytes: &[u8], at: usize, rm: u8) -> Option<usize> {
    let modrm = *bytes.get(at)?;
    (modrm >> 6 == 2 && modrm & 7 == rm && rm != 4).then_some(())?;
    Some(u32::from_le_bytes(bytes.get(at + 1..at + 5)?.try_into().ok()?) as usize)
}

/// `comiss xmm, [reg + disp32]` (0F 2F): the disp32, where its base is `rm`.
fn compares_float_at(i: &Instruction, rm: u8) -> Option<usize> {
    i.masked
        .starts_with(&[0x0F, 0x2F])
        .then(|| disp32_of(&i.masked, 2, rm))
        .flatten()
}

/// The ladder's length as the cost's `operator()` reads it: the register it keeps its ladder
/// argument in (`mov r64, rcx`), then the first `movss xmm, [that + disp8]`.
fn ladder_length(code: &[Instruction]) -> Option<usize> {
    let kept = code.iter().find_map(|i| match i.masked[..] {
        [rex @ (0x48 | 0x49), 0x89, modrm] if modrm & 0xF8 == 0xC8 => {
            Some((modrm & 7) | ((rex & 1) << 3))
        }
        _ => None,
    })?;
    code.iter().find_map(|i| {
        let rest = i.masked.strip_prefix(&[0xF3])?;
        let rest = match rest.first() {
            Some(&rex) if rex & 0xF0 == 0x40 => (rex & 1 == kept >> 3).then_some(&rest[1..])?,
            _ => (kept < 8).then_some(rest)?,
        };
        match rest[..] {
            [0x0F, 0x10, modrm, disp] if modrm & 0xC7 == 0x40 | (kept & 7) => Some(disp as usize),
            _ => None,
        }
    })
}

/// The method's body: its wrapper's jump followed (`lua_itanium::methods`); exactly one.
fn body(image: &Image) -> Result<(usize, Body), String> {
    let found = crate::memory::lua_itanium::methods(image, "Compute");
    let [rva] = found[..] else {
        return Err(format!(
            "not one Lua method Compute ({} found)",
            found.len()
        ));
    };
    let code = image
        .code_upto(rva, BODY)
        .ok_or("Compute's body is not code")?;
    Ok((
        rva,
        Body {
            code: x86::decode_through(code, rva),
        },
    ))
}

/// The layout as the binary has it, or what it no longer holds.
pub fn read(image: &Image) -> Result<ComputeItanium, String> {
    let (_, body) = body(image)?;
    let code = &body.code;
    let masked = |at: usize| code[at].masked.as_slice();
    let rva_of = |address: usize| address.wrapping_sub(image.base as usize);
    // mov esi, 1; lea rdi, [rip + path_type]; call get_userdata
    let lea = body.expect(0, "lea rdi of the path's type", |i| {
        i.masked == [0x48, 0x8D, 0x3D, 0, 0, 0, 0]
    })?;
    if !code[..lea].iter().any(|i| i.masked == [0xBE, 1, 0, 0, 0]) {
        return Err("Path:Compute asks its path of another argument than the first".into());
    }
    let path_type = code[lea].target.ok_or("the path's type")?;
    let (get_userdata, at) = body.call(lea, "call of the userdata getter")?;
    // comiss xmm, [rax + computing]
    let at = body.expect(at, "check of the computing flag", |i| {
        compares_float_at(i, 0).is_some()
    })?;
    let computing = compares_float_at(&code[at], 0).ok_or("the computing flag")?;
    // mov edi, 3; call get_vector
    let at = body.expect(at, "goal asked", |i| i.masked == [0xBF, 3, 0, 0, 0])?;
    let (get_vector, at) = body.call(at, "call of the vector getter")?;
    // mov dword [rbx + computing], 1.0, the cost's vtable loaded just before
    let mut set = vec![0xC7, 0x83];
    set.extend_from_slice(&(computing as u32).to_le_bytes());
    set.extend_from_slice(&1.0f32.to_le_bytes());
    let set = body.expect(at, "computing flag set", |i| i.masked == set)?;
    let cost_vtable = code[set.saturating_sub(4)..set]
        .iter()
        .rev()
        .find(|i| matches!(i.masked[..], [0x48 | 0x4C, 0x8D, modrm, ..] if modrm & 0xC7 == 0x05))
        .and_then(|i| i.target)
        .ok_or("Path:Compute loads no IPathCost before it computes")?;
    let operator = *image
        .slots(cost_vtable)
        .first()
        .ok_or("the IPathCost has no operator()")?;
    let operator_code = image
        .code_upto(operator, OPERATOR)
        .map(|c| x86::decode_through(c, operator))
        .ok_or("its operator() is not code")?;
    let ladder_length = ladder_length(&operator_code).ok_or("no ladder length read")?;
    // Invalidate, GetPosition, GetEntity, GetLastKnownArea
    let (invalidate, at) = body.slot(set, "Invalidate")?;
    let (get_position, at) = body.slot(at + 1, "GetPosition")?;
    let (get_entity, at) = body.slot(at + 1, "GetEntity")?;
    let (last_known_area, at) = body.slot(at + 1, "GetLastKnownArea")?;
    // mov rax, [rip + &TheNavMesh]; movss xmm0, [rip + reach]; call GetNearestNavArea
    let mesh = body.expect(at, "TheNavMesh", |i| {
        i.masked == [0x48, 0x8B, 0x05, 0, 0, 0, 0]
    })?;
    let slot = code[mesh].target.ok_or("TheNavMesh")?;
    let nav_mesh = image
        .word(slot)
        .map(|w| rva_of(w as usize))
        .ok_or("TheNavMesh's pointer is not in the image")?;
    let at = body.expect(mesh, "maxDistanceToArea", |i| {
        i.masked == [0xF3, 0x0F, 0x10, 0x05, 0, 0, 0, 0]
    })?;
    let reach = code[at]
        .target
        .and_then(|t| image.code(t, 4))
        .and_then(|b| b.try_into().ok())
        .map(f32::from_le_bytes)
        .ok_or("maxDistanceToArea is not in the image")?;
    let (nearest, at) = body.call(at, "GetNearestNavArea")?;
    if !code[mesh..at]
        .iter()
        .any(|i| i.masked == [0x41, 0xB9, 0xFE, 0xFF, 0xFF, 0xFF])
    {
        return Err("GetNearestNavArea is asked for another team than TEAM_ANY".into());
    }
    // je trivial (start == goal area); je ground (no goal area); call GetZ
    let trivial = body.expect(at, "start area against the goal's", |i| {
        i.flow == Flow::Branch
    })?;
    let ground = body.expect(trivial + 1, "goal area tested", |i| i.flow == Flow::Branch)?;
    let build_trivial_path = body.call_in_branch(trivial, "BuildTrivialPath")?;
    let ground_height = body.call_in_branch(ground, "GetGroundHeight")?;
    let (get_z, at) = body.call(ground + 1, "GetZ")?;
    // call [rax + get_entity]; call GetTeamNumber; call NavAreaBuildPath
    let (entity_again, at) = body.slot(at + 1, "GetEntity for the team")?;
    if entity_again != get_entity {
        return Err("Path:Compute asks the team of another than the bot's entity".into());
    }
    let (team_number, at) = body.call(at + 1, "GetTeamNumber")?;
    let (build_path, at) = body.call(at + 1, "NavAreaBuildPath")?;
    // cmp edi, max - 1; mov rax, [rax + parent]
    let max = body.expect(at, "segments' limit", |i| {
        i.masked.starts_with(&[0x81, 0xFF])
    })?;
    let max_segments = masked(max)
        .get(2..6)
        .and_then(|b| b.try_into().ok())
        .map(|b| u32::from_le_bytes(b) as usize + 1)
        .ok_or("the segments' limit")?;
    let at = body.expect(max, "parent read", |i| {
        i.masked.starts_with(&[0x48, 0x8B, 0x80])
    })?;
    let parent = disp32_of(masked(at), 2, 0).ok_or("the parent")?;
    // mov [rbx + segment_count], edi
    let at = body.expect(at, "segment count set", |i| {
        i.masked.starts_with(&[0x89, 0xBB])
    })?;
    let segment_count = disp32_of(masked(at), 1, 3).ok_or("the segment count")?;
    // lea rdx, [rdx + rdx*4]; shl rdx, 4: a segment's size
    let scale = body.expect(at, "segment's size", |i| {
        i.masked == [0x48, 0x8D, 0x14, 0x92]
    })?;
    let stride = match code.get(scale + 1).map(|i| i.masked.as_slice()) {
        Some([0x48, 0xC1, 0xE2, shift]) => 5 << shift,
        _ => return Err("Path:Compute's segment size is not as read".into()),
    };
    // mov [rdx + segments], rax; mov esi, [rax + parent_how]
    let at = body.expect(scale, "segment's area set", |i| {
        i.masked.len() == 4 && i.masked[..3] == [0x48, 0x89, 0x42]
    })?;
    let segments = masked(at)[3] as usize;
    let at = body.expect(at, "parent's how read", |i| {
        i.masked.starts_with(&[0x8B, 0xB0])
    })?;
    let parent_how = disp32_of(masked(at), 1, 0).ok_or("the parent's how")?;
    // ComputePathDetails, Optimize, PostProcess, OnPathChanged
    let (compute_details, at) = body.call(at, "ComputePathDetails")?;
    let (optimize, at) = body.call(at + 1, "Optimize")?;
    let (post_process, at) = body.call(at + 1, "PostProcess")?;
    let (on_path_changed, at) = body.slot(at + 1, "OnPathChanged")?;
    // call [rax + after]; comiss xmm, [rbx + doomed]
    let doomed_at = body.expect(at, "deferred delete", |i| {
        compares_float_at(i, 3).is_some_and(|d| d != computing)
    })?;
    let doomed = compares_float_at(&code[doomed_at], 3).ok_or("the deferred delete")?;
    let after = code[doomed_at.saturating_sub(3)..doomed_at]
        .iter()
        .rev()
        .find_map(indirect_call)
        .ok_or("Path:Compute calls no method of its path after")?;
    let layout = ComputeItanium {
        get_userdata,
        path_type,
        get_vector,
        computing,
        doomed,
        after,
        ladder_length,
        invalidate,
        on_path_changed,
        get_position,
        get_entity,
        last_known_area,
        team_number,
        nav_mesh,
        nearest,
        reach,
        get_z,
        ground_height,
        build_path,
        build_trivial_path,
        compute_details,
        optimize,
        post_process,
        parent,
        parent_how,
        segments,
        stride,
        segment_count,
        max_segments,
    };
    layout.check(image)?;
    Ok(layout)
}

impl ComputeItanium {
    /// Refuses what does not fit: a function not in code, a field or slot not aligned, the
    /// deferred delete not beside the computing flag, a segment smaller than the SDK's.
    fn check(&self, image: &Image) -> Result<(), String> {
        let functions = [
            ("the userdata getter", self.get_userdata),
            ("the vector getter", self.get_vector),
            ("GetTeamNumber", self.team_number),
            ("GetNearestNavArea", self.nearest),
            ("GetZ", self.get_z),
            ("GetGroundHeight", self.ground_height),
            ("NavAreaBuildPath", self.build_path),
            ("BuildTrivialPath", self.build_trivial_path),
            ("ComputePathDetails", self.compute_details),
            ("Optimize", self.optimize),
            ("PostProcess", self.post_process),
        ];
        if let Some((name, _)) = functions.iter().find(|(_, f)| !image.is_code(*f)) {
            return Err(format!("Path:Compute's {name} is not code"));
        }
        let slots = [
            self.after,
            self.invalidate,
            self.on_path_changed,
            self.get_position,
            self.get_entity,
            self.last_known_area,
            self.parent,
            self.segments,
        ];
        if slots.iter().any(|s| !s.is_multiple_of(8))
            || !self.computing.is_multiple_of(4)
            || self.doomed != self.computing + 4
            || self.stride < SEGMENT_TYPE + 4
            || self.max_segments < 2
            || self.segment_count < self.segments + self.stride * self.max_segments
        {
            return Err("the path's fields are not as read".into());
        }
        Ok(())
    }
}

/// `Path::Segment`'s fields the port writes, the SDK's (`NextBotPath.h`), as GMod's inlined
/// code writes them: `area` 0, `how` 8, `pos` 0xC, `ladder` 0x18, `type` 0x20.
pub const SEGMENT_AREA: usize = 0;
/// `Segment::how`.
pub const SEGMENT_HOW: usize = 8;
/// `Segment::pos`.
pub const SEGMENT_POS: usize = 0xC;
/// `Segment::ladder`.
pub const SEGMENT_LADDER: usize = 0x18;
/// `Segment::type`.
pub const SEGMENT_TYPE: usize = 0x20;
/// `NUM_TRAVERSE_TYPES`, the goal segment's `how` (`NavTraverseType`, nav.h).
pub const NUM_TRAVERSE_TYPES: i32 = 9;
/// `Path::ON_GROUND`, every segment's `type` as Compute writes it.
pub const ON_GROUND: i32 = 0;

#[cfg(test)]
mod tests {
    use super::*;

    /// linux64's server.so (b64e4239...), its Lua method tables rebuilt from its static init.
    #[test]
    fn test_read_holds_the_servers_file() -> Result<(), Box<dyn std::error::Error>> {
        let Some(bytes) = crate::memory::image::server_so() else {
            return Ok(());
        };
        let image = crate::memory::elf::parse_file_initialized(&bytes)?;
        assert_eq!(
            read(&image)?,
            ComputeItanium {
                get_userdata: 0xC4_99D0,
                path_type: 0x1C7_E000,
                get_vector: 0xCE_1410,
                computing: 0x5664,
                doomed: 0x5668,
                after: 0xE0,
                ladder_length: 0x18,
                invalidate: 0x88,
                on_path_changed: 0xC0,
                get_position: 0x1B0,
                get_entity: 0x178,
                last_known_area: 0xBD8,
                team_number: 0x91_0B70,
                nav_mesh: 0x1C8_7310,
                nearest: 0x114_87F0,
                reach: 200.0,
                get_z: 0x110_B270,
                ground_height: 0x114_82F0,
                build_path: 0x10D_B1B0,
                build_trivial_path: 0x10F_B120,
                compute_details: 0x10F_95C0,
                optimize: 0x10F_B460,
                post_process: 0x10F_B470,
                parent: 0xA8,
                parent_how: 0xB0,
                segments: 8,
                stride: 0x50,
                segment_count: 0x5008,
                max_segments: 256,
            }
        );
        let plain = crate::memory::elf::parse_file(&bytes)?;
        assert!(
            read(&plain).is_err(),
            "a file without its Lua method tables"
        );
        Ok(())
    }
}
