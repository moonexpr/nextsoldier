//! Where a PathFollower's `Update (INextBot *)` is in its vtable, and whether its segments lie as
//! `layout.toml`'s [path] has them, read from the linux64 build's own Lua methods.
//!
//! GCC writes each method as a wrapper whose tail jumps to its body. `Path:Update`'s:
//!
//!   lea rdi, [rip + path_type]; mov esi, 1; call get_userdata   the PathFollower at 1, in rbx
//!   ...; lea rsi, [rax + INEXTBOT_OFFSET]                        the bot at 2: a NextBot's
//!                                                                 INextBot, else a player's
//!   mov rax, [rbx]; mov rdi, rbx; call [rax + update]
//!
//! `Path:GetAllSegments` walks the path by its own table (`FirstSegment`, then `NextSegment` from
//! one to the next) and hands each segment to a function that sets its fields in a Lua table, each
//! by name: so the binary names every offset the fit reads or writes. The two virtuals hold where
//! the segments begin, how far apart they are and where their count is. Whatever of it is not as
//! the layout has it refuses every path here, before a byte of one is read.

use crate::memory::image::{relative_targets, Image};
use crate::memory::x86;
use crate::nb_locomotion::path_segments as layout;

/// `mov rax, [rbx]; mov rdi, rbx; call [rax + disp32]`, up to the displacement: a virtual of the
/// path, which the method keeps in rbx.
const CALL_BY_PATH_VTABLE: [u8; 8] = [0x48, 0x8B, 0x03, 0x48, 0x89, 0xDF, 0xFF, 0x90];
/// `call [rax + disp32]`, up to the displacement.
const CALL_BY_VTABLE: [u8; 2] = [0xFF, 0x90];
/// `lea rsi, [rip + disp32]`, up to the displacement: a field's name.
const LEA_NAME: [u8; 3] = [0x48, 0x8D, 0x35];
/// `lea rsi, [rsi + 4 * rsi]; shl, 4`: an index times 80.
const TIMES_80: [u8; 8] = [0x48, 0x8D, 0x04, 0xB6, 0x48, 0xC1, 0xE0, 0x04];

/// How much of a wrapper, of a method's body and of the function that names the fields is read.
const WRAPPER_LENGTH: usize = 0x40;
const UPDATE_LENGTH: usize = 0x50;
const WALK_LENGTH: usize = 0x120;
const NAMING_LENGTH: usize = 0x1E0;
/// How much of a virtual over the segments is read: each is shorter.
const VIRTUAL_LENGTH: usize = 0x80;
/// How far from its name a field's read may stand, to either side.
const BESIDE: usize = 12;
const BESIDE_ENTITY: usize = 0x20;

/// How the naming function (the segment in r12) reads a field, up to the 8-bit offset.
const FLOAT: &[u8] = &[0xF3, 0x41, 0x0F, 0x10, 0x44, 0x24]; // movss xmm0, [r12 + disp8]
const VECTOR: &[u8] = &[0x49, 0x8D, 0x54, 0x24]; // lea rdx, [r12 + disp8]
const INT: &[u8] = &[0x41, 0x8B, 0x54, 0x24]; // mov edx, [r12 + disp8]
const POINTER: &[u8] = &[0x4D, 0x8B, 0x7C, 0x24]; // mov r15, [r12 + disp8]

/// The fields by the names GMod gives them, how each is read, its offset, and how near.
const FIELDS: [(&str, &[u8], usize, usize); 9] = [
    ("how", INT, layout::SEGMENT_HOW, BESIDE),
    ("pos", VECTOR, layout::SEGMENT_POS, BESIDE),
    ("ladder", POINTER, layout::SEGMENT_LADDER, BESIDE_ENTITY),
    ("type", INT, layout::SEGMENT_TYPE, BESIDE),
    ("forward", VECTOR, layout::SEGMENT_FORWARD, BESIDE),
    ("length", FLOAT, layout::SEGMENT_LENGTH, BESIDE),
    ("distanceFromStart", FLOAT, layout::SEGMENT_DISTANCE, BESIDE),
    (
        "m_portalCenter",
        VECTOR,
        layout::SEGMENT_PORTAL_CENTER,
        BESIDE,
    ),
    (
        "m_portalHalfWidth",
        FLOAT,
        layout::SEGMENT_PORTAL_HALF_WIDTH,
        BESIDE,
    ),
];

fn disp32(code: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(code.get(at..at + 4)?.try_into().ok()?) as usize)
}

fn positions<'a>(code: &'a [u8], pattern: &'a [u8]) -> impl Iterator<Item = usize> + 'a {
    code.windows(pattern.len())
        .enumerate()
        .filter(move |(_, bytes)| *bytes == pattern)
        .map(|(at, _)| at)
}

fn holds(code: &[u8], pattern: &[u8]) -> bool {
    positions(code, pattern).next().is_some()
}

/// `pattern` with `displacement` after it.
fn with_disp32(pattern: &[u8], displacement: usize) -> Vec<u8> {
    let mut bytes = pattern.to_vec();
    bytes.extend_from_slice(&(displacement as u32).to_le_bytes());
    bytes
}

/// The bodies of the PathFollower's Lua methods registered as `name`: those that ask for a path.
fn bodies<'a>(
    image: &'a Image,
    path_type: usize,
    methods: Vec<usize>,
    length: usize,
) -> Vec<(usize, &'a [u8])> {
    methods
        .into_iter()
        .filter_map(|method| {
            let body = x86::jump_target(image.code(method, WRAPPER_LENGTH)?, method);
            (body != method && image.loads_address(body, WRAPPER_LENGTH, path_type))
                .then(|| image.code(body, length))
                .flatten()
                .map(|code| (body, code))
        })
        .collect()
}

/// The offset of `PathFollower::Update` in a path's vtable, found in `code` (the Lua method's
/// body): the one call it makes through the path's own table.
pub fn update_offset(code: &[u8]) -> Result<usize, String> {
    let mut calls = positions(code, &CALL_BY_PATH_VTABLE);
    let call = calls
        .next()
        .ok_or("Path:Update calls nothing by the path's vtable")?;
    if calls.next().is_some() {
        return Err("Path:Update calls the path's vtable more than once".into());
    }
    let offset = disp32(code, call + CALL_BY_PATH_VTABLE.len()).ok_or("cut short")?;
    if offset & 7 != 0 {
        return Err(format!("{offset:#x} is no vtable slot"));
    }
    Ok(offset)
}

/// The offset as the running binary has it, or what it no longer holds. `path_type` is the
/// PathFollower's type as `path_compute` read it: the method must ask for the same.
pub fn read(image: &Image, path_type: usize) -> Result<usize, String> {
    read_from(image, path_type, &|name| image.lua_methods(name))
}

/// `read`, the Lua methods registered under a name given by `registered` (GCC fills those
/// tables as the library loads, so a file's image has none).
pub fn read_from(
    image: &Image,
    path_type: usize,
    registered: &dyn Fn(&str) -> Vec<usize>,
) -> Result<usize, String> {
    let found = bodies(image, path_type, registered("Update"), UPDATE_LENGTH);
    let [(_, code)] = found[..] else {
        return Err(format!("{} Lua methods Update are a path's", found.len()));
    };
    update_offset(code)
}

/// Whether the running binary's paths lie as `layout.toml`'s [path] has them, or what differs.
pub fn layout_held(image: &Image, path_type: usize) -> Result<(), String> {
    layout_held_from(image, path_type, &|name| image.lua_methods(name))
}

/// `layout_held`, the Lua methods given by `registered`, as `read_from`.
pub fn layout_held_from(
    image: &Image,
    path_type: usize,
    registered: &dyn Fn(&str) -> Vec<usize>,
) -> Result<(), String> {
    let found = bodies(image, path_type, registered("GetAllSegments"), WALK_LENGTH);
    let [(body, code)] = found[..] else {
        return Err(format!(
            "{} Lua methods GetAllSegments are a path's",
            found.len()
        ));
    };
    if !relative_targets(code, body)
        .into_iter()
        .any(|target| names_fields(image, target))
    {
        return Err(
            "no function it calls names a segment's fields where the layout has them".into(),
        );
    }
    // the path's virtuals it calls: FirstSegment twice, then NextSegment
    let mut slots: Vec<usize> = positions(code, &CALL_BY_VTABLE)
        .filter_map(|at| disp32(code, at + CALL_BY_VTABLE.len()))
        .take(3)
        .collect();
    slots.dedup();
    let [first, next] = slots[..] else {
        return Err("it does not walk the path by FirstSegment and NextSegment".into());
    };
    let classes = image
        .vtables("12PathFollower")
        .map_err(|e| format!("no PathFollower: {e:?}"))?;
    let path = classes
        .iter()
        .find(|(_, offset)| *offset == 0)
        .ok_or("PathFollower has no vtable of its own")?
        .0;
    let slots = image.slots(path);
    let virtual_at = |offset: usize| {
        let function = slots
            .get(offset / 8)
            .ok_or(format!("PathFollower has no slot {offset:#x}"))?;
        image
            .code(*function, VIRTUAL_LENGTH)
            .ok_or(format!("slot {offset:#x} is not code"))
    };
    let first = virtual_at(first)?;
    let next = virtual_at(next)?;
    // FirstSegment: add rbx, m_path; mov rax, [rdi]; call [rax + is_valid]
    let begin = layout::PATH_SEGMENTS as u8;
    if !holds(&first[..0x20], &[0x48, 0x83, 0xC3, begin]) {
        return Err("a path's segments do not begin where the layout has them".into());
    }
    let valid = positions(first, &CALL_BY_VTABLE)
        .next()
        .and_then(|at| disp32(first, at + CALL_BY_VTABLE.len()))
        .ok_or("FirstSegment does not ask whether the path is valid")?;
    // IsValid: mov eax, [rdi + m_segmentCount]; ...; setg al
    let valid = &virtual_at(valid)?[..0x10];
    if !holds(
        valid,
        &with_disp32(&[0x8B, 0x87], layout::PATH_SEGMENT_COUNT),
    ) || !holds(valid, &[0x0F, 0x9F, 0xC0])
    {
        return Err("a path's count is not where the layout has it".into());
    }
    // NextSegment: lea rax, [rbx + m_path]; ...; mov eax, [rbx + m_segmentCount]; ...; * 80
    const { assert!(layout::PATH_SEGMENT_SIZE == 80) };
    if !holds(next, &[0x48, 0x8D, 0x43, begin])
        || !holds(
            next,
            &with_disp32(&[0x8B, 0x83], layout::PATH_SEGMENT_COUNT),
        )
        || !holds(next, &TIMES_80)
    {
        return Err("a path's segments are not as far apart as the layout has them".into());
    }
    Ok(())
}

/// Whether the function at `rva` sets each of `FIELDS` by its name, read at its offset.
fn names_fields(image: &Image, rva: usize) -> bool {
    let Some(code) = image.code(rva, NAMING_LENGTH) else {
        return false;
    };
    FIELDS.iter().all(|(name, reads, offset, near)| {
        let mut read = reads.to_vec();
        read.push(*offset as u8);
        let named: Vec<u8> = name.bytes().chain([0]).collect();
        positions(code, &LEA_NAME).any(|at| {
            let end = at + LEA_NAME.len() + 4;
            let is_name = disp32(code, end - 4).is_some_and(|disp| {
                let text = (rva + end).wrapping_add_signed(disp as u32 as i32 as isize);
                image.code(text, named.len()) == Some(&named[..])
            });
            let beside = at.saturating_sub(*near)..(end + read.len()).min(code.len());
            is_name && holds(&code[beside], &read)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::elf;

    const PATH_TYPE: usize = 0x1C8_10E0;

    /// What a loaded server.so (build 27328237) registers: another class's method of the name
    /// first, as names are shared between classes.
    fn registered(name: &str) -> Vec<usize> {
        match name {
            "Update" => vec![0xC5_DCF0, 0x10D_8360],
            "GetAllSegments" => vec![0x10D_9BB0],
            _ => vec![],
        }
    }

    /// The layout's verdict on the server's binary with `change` made to it, where this machine
    /// has one.
    fn held_after(change: impl Fn(&mut [u8])) -> Option<Result<(), String>> {
        let (elf, mut loaded) = elf::map(&elf::server_so()?).expect("server.so is an ELF");
        change(&mut loaded);
        Some(layout_held_from(
            &elf.image(&loaded, elf::FILE_BASE),
            PATH_TYPE,
            &registered,
        ))
    }

    fn method(calls: &[u32]) -> Vec<u8> {
        let mut code = vec![0x55, 0x48, 0x89, 0xE5];
        for offset in calls {
            code.extend_from_slice(&with_disp32(&CALL_BY_PATH_VTABLE, *offset as usize));
            code.extend_from_slice(&[0x31, 0xC0]);
        }
        code.push(0xC3);
        code
    }

    #[test]
    fn test_update_offset_is_the_call_s_displacement() {
        assert_eq!(update_offset(&method(&[0xF8])), Ok(0xF8));
    }

    #[test]
    fn test_update_offset_refuses_a_method_with_no_call_or_with_two() {
        assert!(update_offset(&method(&[])).is_err());
        assert!(update_offset(&method(&[0xF8, 0xF0])).is_err());
    }

    #[test]
    fn test_update_offset_refuses_a_displacement_that_is_no_slot() {
        assert!(update_offset(&method(&[0xF4])).is_err());
    }

    #[test]
    fn test_read_from_holds_the_servers_binary() {
        let Some(file) = elf::server_so() else {
            return;
        };
        let (elf, loaded) = elf::map(&file).expect("server.so is an ELF");
        let image = elf.image(&loaded, elf::FILE_BASE);
        assert_eq!(read_from(&image, PATH_TYPE, &registered), Ok(0xF8));
        assert!(read_from(&image, PATH_TYPE, &|_| vec![]).is_err());
        assert!(read_from(&image, PATH_TYPE + 8, &registered).is_err());
    }

    #[test]
    fn test_layout_held_from_holds_the_servers_binary() {
        if let Some(held) = held_after(|_| ()) {
            assert_eq!(held, Ok(()));
        }
    }

    /// A build that moved a field, the count, the first segment or the stride is refused.
    #[test]
    fn test_layout_held_from_refuses_a_path_laid_out_otherwise() {
        let moved = [
            ("pos", 0x10D_80BC),
            ("length", 0x10D_807B),
            ("the portal's half width", 0x10D_80AA),
            ("the count, as IsValid reads it", 0xC5_0F63),
            ("the count, as NextSegment reads it", 0xC5_1081),
            ("the first segment", 0xC5_101F),
            ("the stride", 0xC5_1099),
        ];
        for (what, byte) in moved {
            if let Some(held) = held_after(|loaded| loaded[byte] += 4) {
                assert!(held.is_err(), "{what} moved and the layout held");
            }
        }
    }
}
