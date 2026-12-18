//! What a soldier's head reaches in the engine with no Lua in between, read from the Lua
//! methods' own C functions, which are the binary's answer to where each thing is. The
//! virtual slots and the field are checked against their calls; the function behind
//! SetEyeAngles, which no vtable holds, is read from its.

use crate::memory::image::Image;
use crate::memory::layout::{
    BASE_ENTITY_CLASS, ENTITY_ABS_VELOCITY, ENTITY_EFLAGS, ENTITY_FLAGS, ENTITY_LIFE_STATE,
    ENTITY_TEAM, EYE_ANGLES, EYE_POSITION, GMOD_PLAYER_CLASS, IS_ALIVE, IS_PLAYER, PLAYER_CLASS,
};
use crate::memory::x86;

#[derive(Debug, PartialEq)]
pub struct Reach {
    /// CBasePlayer's, as an RVA: (this, const QAngle*).
    pub set_eye_angles: usize,
    /// Whether IsAlive is its field on every class the roster reads (ENTITY_LIFE_STATE): then
    /// the roster reads the byte, not the virtual.
    pub alive_is_field: bool,
    /// The vtables (RVAs) of GMod's player classes, whose IsPlayer answers true and nothing else:
    /// a player is an entity with one of them. Empty when one did not check out: then the
    /// virtual is asked.
    pub player_vtables: Vec<usize>,
    /// CBaseEntity::CalcAbsoluteVelocity, as an RVA: (this). What GetVelocity calls before it
    /// reads m_vecAbsVelocity, when m_iEFlags says it is dirty.
    pub calc_abs_velocity: usize,
}

/// `movzx edx, byte ptr [rbx + ENTITY_FLAGS]; and dl, 1`: IsOnGround reading FL_ONGROUND.
#[cfg(not(engine = "linux64"))]
fn reads_on_ground(code: &[u8]) -> bool {
    let read = [
        &[0x0F, 0xB6, 0x93][..],
        &(ENTITY_FLAGS as u32).to_le_bytes(),
        &[0x80, 0xE2, 0x01],
    ]
    .concat();
    code.windows(read.len()).any(|w| w == read)
}

/// GetVelocity's CalcAbsoluteVelocity, as an RVA, from its code at `from`: after
/// `mov eax, [rbx + ENTITY_EFLAGS]; shr eax, 12; test al, 1` and before it reads
/// `movss xmm0, [rbx + ENTITY_ABS_VELOCITY]`, `mov rcx, rbx; call CalcAbsoluteVelocity`. None
/// when the code is not so.
#[cfg(not(engine = "linux64"))]
fn calc_abs_velocity_call(code: &[u8], from: usize) -> Option<usize> {
    let dirty = [
        &[0x8B, 0x83][..],
        &(ENTITY_EFLAGS as u32).to_le_bytes(),
        &[0xC1, 0xE8, 0x0C, 0xA8, 0x01],
    ]
    .concat();
    let read = [
        &[0xF3, 0x0F, 0x10, 0x83][..],
        &(ENTITY_ABS_VELOCITY as u32).to_le_bytes(),
    ]
    .concat();
    let tested = code.windows(dirty.len()).position(|w| w == dirty)?;
    let reads = code.windows(read.len()).position(|w| w == read)?;
    let call = code[tested..reads]
        .windows(8)
        .position(|w| w[..4] == [0x48, 0x8B, 0xCB, 0xE8])?
        + tested;
    let relative = i32::from_le_bytes([
        code[call + 4],
        code[call + 5],
        code[call + 6],
        code[call + 7],
    ]);
    Some((from as i64 + call as i64 + 8 + relative as i64) as usize)
}

/// GCC's IsOnGround: `mov esi, [rax + ENTITY_FLAGS]`, then within the next instruction or two
/// `and esi, 1`.
#[cfg(engine = "linux64")]
fn reads_on_ground(code: &[u8]) -> bool {
    const MASK: [u8; 3] = [0x83, 0xE6, 0x01];
    let read = [&[0x8B, 0xB0][..], &(ENTITY_FLAGS as u32).to_le_bytes()].concat();
    code.windows(read.len())
        .position(|w| w == read)
        .is_some_and(|at| {
            let after = &code[at + read.len()..];
            after[..after.len().min(8)]
                .windows(MASK.len())
                .any(|w| w == MASK)
        })
}

/// GCC's GetVelocity: `test byte ptr [rax + ENTITY_EFLAGS + 1], 0x10` (EFL_DIRTY_ABSVELOCITY,
/// bit 12), its read `movss xmm0, [rax + ENTITY_ABS_VELOCITY]`, and, set out of line after
/// both, `mov rdi, rax; mov [rbp - n], rax; call CalcAbsoluteVelocity`: the call's target as
/// an RVA. None when the code is not so.
#[cfg(engine = "linux64")]
fn calc_abs_velocity_call(code: &[u8], from: usize) -> Option<usize> {
    const KEEP_AND_CALL: usize = 8;
    let dirty = [
        &[0xF6, 0x80][..],
        &(ENTITY_EFLAGS as u32 + 1).to_le_bytes(),
        &[0x10],
    ]
    .concat();
    let read = [
        &[0xF3, 0x0F, 0x10, 0x80][..],
        &(ENTITY_ABS_VELOCITY as u32).to_le_bytes(),
    ]
    .concat();
    let tested = code.windows(dirty.len()).position(|w| w == dirty)?;
    code[tested..].windows(read.len()).position(|w| w == read)?;
    let call = code[tested..]
        .windows(KEEP_AND_CALL + 4)
        .position(|w| w[..6] == [0x48, 0x89, 0xC7, 0x48, 0x89, 0x45] && w[7] == 0xE8)?
        + tested;
    let relative = i32::from_le_bytes([
        code[call + 8],
        code[call + 9],
        code[call + 10],
        code[call + 11],
    ]);
    Some((from as i64 + call as i64 + 12 + relative as i64) as usize)
}

/// IsAlive as the field: `cmp byte ptr [this + ENTITY_LIFE_STATE], 0; sete al; ret`.
fn alive_reads_field(code: &[u8]) -> bool {
    let [compare, set] = x86::byte_is_zero(ENTITY_LIFE_STATE);
    x86::is_only(code, &[&compare, &set])
}

/// The primary vtable of each class, and the code of its slot.
fn slot_code<'a>(
    image: &'a Image,
    class: &str,
    slot: usize,
    len: usize,
) -> Option<(usize, &'a [u8])> {
    let table = image.vtables(class).ok()?.first()?.0;
    let function = *image.slots(table).get(slot)?;
    Some((table, image.code(function, len)?))
}

#[cfg(not(engine = "linux64"))]
fn method(image: &Image, name: &str, within: usize) -> Result<Vec<u8>, String> {
    let rva = image
        .lua_method(name)
        .ok_or_else(|| format!("{name} is not among server.dll's Lua methods"))?;
    let code = image
        .code(rva, within)
        .ok_or_else(|| format!("{name}'s function is not in the image"))?;
    Ok(code.to_vec())
}

/// Whether `code` calls virtual slot `slot` of an object: `call qword ptr [reg + slot * 8]`,
/// whichever of rax to rbx or r8 to r11 it goes through. GCC also takes the slot into a
/// register first, to compare it with the function it expects before calling through it
/// (`mov r64, [reg + slot * 8]` ... `call r64`), so on linux64 that load counts too.
pub(crate) fn calls_slot(code: &[u8], slot: usize) -> bool {
    let displacement = ((slot * 8) as u32).to_le_bytes();
    let direct = code
        .windows(6)
        .any(|w| w[0] == 0xFF && (0x90..=0x93).contains(&w[1]) && w[2..6] == displacement);
    direct || (cfg!(engine = "linux64") && loads_slot(code, &displacement))
}

/// `mov r64, qword ptr [reg + disp32]`: REX.W (0x48 to 0x4F), 0x8B, a ModRM with mod 10 and a
/// base that is neither rsp (a SIB follows) nor a stack frame's rbp.
fn loads_slot(code: &[u8], displacement: &[u8; 4]) -> bool {
    code.windows(7).any(|w| {
        (0x48..=0x4F).contains(&w[0])
            && w[1] == 0x8B
            && w[2] & 0xC0 == 0x80
            && !matches!(w[2] & 0x07, 4 | 5)
            && w[3..7] == *displacement
    })
}

#[cfg(not(engine = "linux64"))]
fn needs(code: &[u8], name: &str, slot: usize) -> Result<(), String> {
    if calls_slot(code, slot) {
        Ok(())
    } else {
        Err(format!("{name} no longer calls virtual slot {slot}"))
    }
}

/// Where the nth relative call in code lands, as an RVA, from the code's own RVA.
#[cfg(not(engine = "linux64"))]
fn nth_call(code: &[u8], from: usize, nth: usize) -> Option<usize> {
    let mut calls = code.windows(5).enumerate().filter(|(_, w)| w[0] == 0xE8);
    let (at, w) = calls.nth(nth)?;
    let relative = i32::from_le_bytes([w[1], w[2], w[3], w[4]]);
    Some((from as i64 + at as i64 + 5 + relative as i64) as usize)
}

const GLUE_BYTES: usize = 200;

/// What a head reaches, from the image of the server the module is loaded into.
pub fn read(image: &Image) -> Result<Reach, String> {
    read_from(image, &|name| image.lua_methods(name))
}

#[cfg(not(engine = "linux64"))]
fn read_from(image: &Image, _methods: &dyn Fn(&str) -> Vec<usize>) -> Result<Reach, String> {
    let eye_pos = method(image, "EyePos", GLUE_BYTES)?;
    needs(&eye_pos, "EyePos", EYE_POSITION)?;
    let eye_angles = method(image, "EyeAngles", GLUE_BYTES)?;
    needs(&eye_angles, "EyeAngles", EYE_ANGLES)?;
    let alive = method(image, "Alive", GLUE_BYTES)?;
    needs(&alive, "Alive", IS_ALIVE)?;
    let team_rva = image
        .lua_method("Team")
        .ok_or("Team is not among server.dll's Lua methods")?;
    let team = method(image, "Team", GLUE_BYTES)?;
    let getter = nth_call(&team, team_rva, 1).ok_or("Team calls nothing")?;
    // what the field's getter is: `mov eax, dword ptr [this + field]; ret`
    if !image.is_only(getter, &[&x86::load_dword(ENTITY_TEAM)]) {
        return Err(format!(
            "Team no longer reads its field at {ENTITY_TEAM:#x}"
        ));
    }
    let set_rva = image
        .lua_method("SetEyeAngles")
        .ok_or("SetEyeAngles is not among server.dll's Lua methods")?;
    let set = method(image, "SetEyeAngles", GLUE_BYTES)?;
    needs(&set, "SetEyeAngles", IS_PLAYER)?;
    // its own helpers come first: the player, then the angle, then the setter
    let set_eye_angles = nth_call(&set, set_rva, 2).ok_or("SetEyeAngles calls nothing")?;
    if !image.is_code(set_eye_angles) {
        return Err("SetEyeAngles's call lands outside code".into());
    }
    let on_ground = method(image, "IsOnGround", GLUE_BYTES)?;
    if !reads_on_ground(&on_ground) {
        return Err(format!(
            "IsOnGround no longer reads FL_ONGROUND at {ENTITY_FLAGS:#x}"
        ));
    }
    let velocity_rva = image
        .lua_method("GetVelocity")
        .ok_or("GetVelocity is not among server.dll's Lua methods")?;
    let velocity = method(image, "GetVelocity", GLUE_BYTES)?;
    let calc_abs_velocity = calc_abs_velocity_call(&velocity, velocity_rva).ok_or(format!(
        "GetVelocity no longer brings m_vecAbsVelocity ({ENTITY_ABS_VELOCITY:#x}) up to date by m_iEFlags ({ENTITY_EFLAGS:#x})"
    ))?;
    if !image.is_code(calc_abs_velocity) {
        return Err("GetVelocity's CalcAbsoluteVelocity lands outside code".into());
    }
    Ok(with_classes(image, set_eye_angles, calc_abs_velocity))
}

/// What the classes' own vtables say, with what the methods gave.
fn with_classes(image: &Image, set_eye_angles: usize, calc_abs_velocity: usize) -> Reach {
    let players = [GMOD_PLAYER_CLASS, PLAYER_CLASS];
    let alive_is_field = [BASE_ENTITY_CLASS, GMOD_PLAYER_CLASS, PLAYER_CLASS]
        .iter()
        .all(|class| {
            slot_code(image, class, IS_ALIVE, x86::ONLY_SPAN)
                .is_some_and(|(_, code)| alive_reads_field(code))
        });
    let player_vtables: Vec<usize> = players
        .iter()
        .filter_map(|class| slot_code(image, class, IS_PLAYER, x86::ONLY_SPAN))
        .filter(|(_, code)| x86::is_only(code, &[x86::TRUE]))
        .map(|(table, _)| table)
        .collect();
    let player_vtables = if player_vtables.len() == players.len() {
        player_vtables
    } else {
        Vec::new()
    };
    Reach {
        set_eye_angles,
        alive_is_field,
        player_vtables,
        calc_abs_velocity,
    }
}

/// The functions `code` (found at `from`) calls, as RVAs in order: each `call rel32` landing
/// in code on a function's opening, `push rbp` and `mov rbp, rsp` within its first bytes (GCC's
/// build keeps frame pointers, and may set an instruction before or between them). A scan, so
/// a displacement holding 0xE8 reads as a call too, but not as one landing on a function.
#[cfg(engine = "linux64")]
fn functions_called(image: &Image, code: &[u8], from: usize) -> Vec<usize> {
    const OPENING: usize = 16;
    const PUSH_RBP: u8 = 0x55;
    const MOV_RBP_RSP: [u8; 3] = [0x48, 0x89, 0xE5];
    let opens = |code: &[u8]| {
        code.iter().position(|b| *b == PUSH_RBP).is_some_and(|at| {
            code[at + 1..]
                .windows(MOV_RBP_RSP.len())
                .any(|w| w == MOV_RBP_RSP)
        })
    };
    code.windows(5)
        .enumerate()
        .filter(|(_, w)| w[0] == 0xE8)
        .map(|(at, w)| {
            let relative = i32::from_le_bytes([w[1], w[2], w[3], w[4]]);
            (from as i64 + at as i64 + 5 + relative as i64) as usize
        })
        .filter(|target| image.is_code(*target) && image.code(*target, OPENING).is_some_and(opens))
        .collect()
}

/// The body of the Lua method `name` that `fits`, as (RVA, code): a name is several classes'
/// (GetVelocity an entity's and a physics object's), and the entity's is the one that does
/// what is asked of it.
#[cfg(engine = "linux64")]
fn method(
    image: &Image,
    methods: &dyn Fn(&str) -> Vec<usize>,
    name: &str,
    what: &str,
    fits: &dyn Fn(usize, &[u8]) -> bool,
) -> Result<(usize, Vec<u8>), String> {
    const WRAPPER_BYTES: usize = 0x60;
    let registered = methods(name);
    if registered.is_empty() {
        return Err(format!("{name} is not among server.so's Lua methods"));
    }
    registered
        .into_iter()
        .filter_map(|wrapper| {
            let body = x86::jump_target(image.code(wrapper, WRAPPER_BYTES)?, wrapper);
            // a body stands right before its wrapper, which ends it
            let len = match wrapper.checked_sub(body) {
                Some(len) if (1..=GLUE_BYTES).contains(&len) => len,
                _ => GLUE_BYTES,
            };
            Some((body, image.code(body, len)?.to_vec()))
        })
        .find(|(body, code)| fits(*body, code))
        .ok_or_else(|| format!("{name} no longer {what}"))
}

/// As GCC wrote the methods: `methods` gives a name's registered functions (the tables are
/// filled as server.so loads, so only its loaded image has them).
#[cfg(engine = "linux64")]
fn read_from(image: &Image, methods: &dyn Fn(&str) -> Vec<usize>) -> Result<Reach, String> {
    let calls = |name: &str, slot: usize| {
        method(
            image,
            methods,
            name,
            &format!("calls virtual slot {slot}"),
            &|_, code| calls_slot(code, slot),
        )
    };
    calls("EyePos", EYE_POSITION)?;
    calls("EyeAngles", EYE_ANGLES)?;
    calls("Alive", IS_ALIVE)?;
    // what the field's getter is: `mov eax, dword ptr [this + field]; ret`
    method(
        image,
        methods,
        "Team",
        &format!("reads its field at {ENTITY_TEAM:#x}"),
        &|body, code| {
            functions_called(image, code, body)
                .iter()
                .any(|getter| image.is_only(*getter, &[&x86::load_dword(ENTITY_TEAM)]))
        },
    )?;
    // its own helpers come first, the player then the angle; the setter is its last call
    let setter = |body: usize, code: &[u8]| functions_called(image, code, body).last().copied();
    let (set_rva, set) = method(
        image,
        methods,
        "SetEyeAngles",
        "ends by calling its setter",
        &|body, code| setter(body, code).is_some(),
    )?;
    let set_eye_angles = setter(set_rva, &set).ok_or("SetEyeAngles calls nothing")?;
    method(
        image,
        methods,
        "IsOnGround",
        &format!("reads FL_ONGROUND at {ENTITY_FLAGS:#x}"),
        &|_, code| reads_on_ground(code),
    )?;
    let (velocity_rva, velocity) = method(
        image,
        methods,
        "GetVelocity",
        &format!(
            "brings m_vecAbsVelocity ({ENTITY_ABS_VELOCITY:#x}) up to date by m_iEFlags ({ENTITY_EFLAGS:#x})"
        ),
        &|body, code| {
            calc_abs_velocity_call(code, body).is_some_and(|calc| image.is_code(calc))
        },
    )?;
    let calc_abs_velocity =
        calc_abs_velocity_call(&velocity, velocity_rva).ok_or("GetVelocity calls nothing")?;
    Ok(with_classes(image, set_eye_angles, calc_abs_velocity))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_calls_slot_a_direct_call_through_the_vtable() {
        // call qword ptr [rax + 0x428]
        let direct = [0x48, 0x8B, 0x07, 0xFF, 0x90, 0x28, 0x04, 0x00, 0x00];
        assert!(calls_slot(&direct, 133));
        assert!(!calls_slot(&direct, 134));
    }

    #[test]
    fn test_calls_slot_a_slot_taken_into_a_register_counts_on_linux64_alone() {
        // IVision::IsInFieldOfView(entity) on linux64: mov r13, [rax + 0x208] ... call r13
        let loaded = [
            0x4C, 0x8B, 0xA8, 0x08, 0x02, 0x00, 0x00, 0x48, 0x89, 0xDF, 0x41, 0xFF, 0xD5,
        ];
        assert_eq!(calls_slot(&loaded, 65), cfg!(engine = "linux64"));
        assert!(!calls_slot(&loaded, 66));
        // mov rax, [rbp + 0x208]: a local, not a vtable
        let local = [0x48, 0x8B, 0x85, 0x08, 0x02, 0x00, 0x00];
        assert!(!calls_slot(&local, 65));
    }

    #[test]
    fn an_image_without_the_methods_is_refused_by_name() {
        let image = Image::new(0x1_8000_0000, crate::memory::image::Abi::Msvc, vec![]);
        let why = read(&image).unwrap_err();
        assert!(why.contains("EyePos"), "{why}");
    }

    #[test]
    #[cfg(not(engine = "linux64"))] // MSVC's bytes; GCC's are in `gcc` below
    fn the_servers_binary_has_what_a_head_reaches() {
        let Some(bytes) = crate::memory::image::server_dll() else {
            return;
        };
        let image = Image::parse(&bytes, None).unwrap();
        let reach = read(&image).unwrap();
        assert_eq!(
            reach.set_eye_angles, 0x3F_8390,
            "the build these were read from"
        );
        assert!(
            reach.alive_is_field,
            "IsAlive reads m_lifeState at {ENTITY_LIFE_STATE:#x}"
        );
        assert_eq!(
            reach.player_vtables.len(),
            2,
            "CGMOD_Player and the bot player"
        );
        assert_eq!(
            reach.calc_abs_velocity, 0x2D_AED0,
            "CalcAbsoluteVelocity, as GetVelocity calls it in the build read"
        );
    }

    /// GetVelocity's bytes in the build read (server.dll, 2026.04.29), from its eflags test to its
    /// read of the velocity's x, at rva 0x18C5BE.
    #[cfg(not(engine = "linux64"))]
    const GET_VELOCITY: [u8; 29] = [
        0x8B, 0x83, 0x90, 0x01, 0x00, 0x00, 0xC1, 0xE8, 0x0C, 0xA8, 0x01, 0x74, 0x08, 0x48, 0x8B,
        0xCB, 0xE8, 0xFD, 0xE8, 0x14, 0x00, 0xF3, 0x0F, 0x10, 0x83, 0xD4, 0x02, 0x00, 0x00,
    ];

    #[test]
    #[cfg(not(engine = "linux64"))] // MSVC's bytes; GCC's are in `gcc` below
    fn test_calc_abs_velocity_call_lands_where_getvelocity_calls_it() {
        assert_eq!(
            calc_abs_velocity_call(&GET_VELOCITY, 0x18_C5BE),
            Some(0x2D_AED0)
        );
        let mut other_field = GET_VELOCITY;
        other_field[25] = 0xD8;
        assert_eq!(
            calc_abs_velocity_call(&other_field, 0x18_C5BE),
            None,
            "another velocity"
        );
        let mut no_test = GET_VELOCITY;
        no_test[2] = 0x94;
        assert_eq!(
            calc_abs_velocity_call(&no_test, 0x18_C5BE),
            None,
            "another flags field"
        );
    }

    #[test]
    #[cfg(not(engine = "linux64"))] // MSVC's bytes; GCC's are in `gcc` below
    fn test_reads_on_ground_only_the_exact_read() {
        let exact = [0x0F, 0xB6, 0x93, 0x94, 0x01, 0x00, 0x00, 0x80, 0xE2, 0x01];
        assert!(reads_on_ground(&exact));
        let mut moved = exact;
        moved[3] = 0x98;
        assert!(!reads_on_ground(&moved), "another field");
        let mut other_bit = exact;
        other_bit[9] = 0x02;
        assert!(!reads_on_ground(&other_bit), "another flag");
    }

    /// The entity fields the binding reads, as the server's own send tables make them: every
    /// SendProp of m_lifeState at ENTITY_LIFE_STATE, and CBaseEntity's m_iTeamNum at ENTITY_TEAM
    /// (a team entity sends its own m_iTeamNum elsewhere).
    #[test]
    #[cfg(not(engine = "linux64"))] // MSVC's bytes; GCC's are in `gcc` below
    fn test_the_send_tables_put_the_fields_where_the_binding_reads_them() {
        let Some(bytes) = crate::memory::image::server_dll() else {
            return;
        };
        let image = Image::parse(&bytes, None).unwrap();
        let life = image.send_prop_offsets("m_lifeState");
        assert!(!life.is_empty(), "m_lifeState is sent");
        assert!(
            life.iter().all(|&at| at as usize == ENTITY_LIFE_STATE),
            "{life:x?}"
        );
        let team = image.send_prop_offsets("m_iTeamNum");
        assert!(team.contains(&(ENTITY_TEAM as u32)), "{team:x?}");
        let move_type = image.send_prop_offsets("movetype");
        assert_eq!(
            move_type,
            [crate::memory::layout::ENTITY_MOVE_TYPE as u32],
            "m_MoveType, sent as movetype"
        );
    }

    #[test]
    #[cfg(not(engine = "linux64"))] // MSVC's bytes; GCC's are in `gcc` below
    fn test_alive_reads_field_only_the_exact_read() {
        let exact = [
            0x80, 0xB9, 0x68, 0x01, 0x00, 0x00, 0x00, 0x0F, 0x94, 0xC0, 0xC3,
        ];
        assert!(alive_reads_field(&exact));
        let mut moved = exact;
        moved[2] = 0x70;
        assert!(!alive_reads_field(&moved), "another field");
        assert!(!alive_reads_field(&exact[..10]), "cut short");
    }

    /// The same checks on what GCC wrote, from server.so of GMod's x86-64 branch (build
    /// 27328237), whose registered functions were read from a running server's tables.
    #[cfg(engine = "linux64")]
    mod gcc {
        use super::super::*;

        /// GetVelocity's body from its eflags test (rva 0xC95C53) to its out-of-line call.
        const GET_VELOCITY: [u8; 89] = [
            0xF6, 0x80, 0xC1, 0x01, 0x00, 0x00, 0x10, 0x75, 0x44, 0xF3, 0x0F, 0x10, 0x80, 0x04,
            0x03, 0x00, 0x00, 0x48, 0x8D, 0x5D, 0xE0, 0xF3, 0x0F, 0x11, 0x45, 0xE0, 0xF3, 0x0F,
            0x10, 0x80, 0x08, 0x03, 0x00, 0x00, 0xF3, 0x0F, 0x11, 0x45, 0xE4, 0xF3, 0x0F, 0x10,
            0x80, 0x0C, 0x03, 0x00, 0x00, 0xF3, 0x0F, 0x11, 0x45, 0xE8, 0x48, 0x89, 0xDF, 0xE8,
            0xA1, 0xD6, 0x04, 0x00, 0x48, 0x83, 0xC4, 0x28, 0xB8, 0x01, 0x00, 0x00, 0x00, 0x5B,
            0x5D, 0xC3, 0x0F, 0x1F, 0x44, 0x00, 0x00, 0x48, 0x89, 0xC7, 0x48, 0x89, 0x45, 0xD8,
            0xE8, 0xC4, 0xD2, 0xC7, 0xFF,
        ];

        #[test]
        fn test_calc_abs_velocity_call_lands_where_getvelocity_calls_it() {
            assert_eq!(
                calc_abs_velocity_call(&GET_VELOCITY, 0xC9_5C53),
                Some(0x91_2F70)
            );
            let mut other_field = GET_VELOCITY;
            other_field[13] = 0x08;
            assert_eq!(
                calc_abs_velocity_call(&other_field, 0xC9_5C53),
                None,
                "another velocity"
            );
            let mut no_test = GET_VELOCITY;
            no_test[2] = 0xC5;
            assert_eq!(
                calc_abs_velocity_call(&no_test, 0xC9_5C53),
                None,
                "another flags field"
            );
            assert_eq!(
                calc_abs_velocity_call(&GET_VELOCITY[..84], 0xC9_5C53),
                None,
                "no call"
            );
        }

        #[test]
        fn test_reads_on_ground_only_the_exact_read() {
            let exact = [
                0x8B, 0xB0, 0xC4, 0x01, 0x00, 0x00, 0x48, 0x8B, 0x3A, 0x83, 0xE6, 0x01,
            ];
            assert!(reads_on_ground(&exact));
            let mut moved = exact;
            moved[2] = 0xC8;
            assert!(!reads_on_ground(&moved), "another field");
            let mut other_bit = exact;
            other_bit[11] = 0x02;
            assert!(!reads_on_ground(&other_bit), "another flag");
            assert!(!reads_on_ground(&exact[..9]), "never masked");
        }

        #[test]
        fn test_jump_target_follows_the_wrappers_jump() {
            // IsOnGround's wrapper from its `pop rbp` (rva 0xC9D0F5): `jmp 0xC9D080`
            let tail = [
                0x5D, 0xE9, 0x85, 0xFF, 0xFF, 0xFF, 0x0F, 0x1F, 0x44, 0x00, 0x00,
            ];
            assert_eq!(x86::jump_target(&tail, 0xC9_D0F5), 0xC9_D080);
            assert_eq!(
                x86::jump_target(&tail[6..], 0xC9_D0FB),
                0xC9_D0FB,
                "no jump: itself"
            );
        }

        #[test]
        fn test_alive_reads_field_only_the_exact_read() {
            // CBaseEntity::IsAlive: push rbp; cmp byte [rdi + 0x198], 0; mov rbp, rsp; pop rbp;
            // sete al; ret
            let exact = [
                0x55, 0x80, 0xBF, 0x98, 0x01, 0x00, 0x00, 0x00, 0x48, 0x89, 0xE5, 0x5D, 0x0F, 0x94,
                0xC0, 0xC3,
            ];
            assert!(alive_reads_field(&exact));
            let mut moved = exact;
            moved[3] = 0xA0;
            assert!(!alive_reads_field(&moved), "another field");
            assert!(!alive_reads_field(&exact[..15]), "cut short");
        }

        /// What a running server registered for each name in that build (every class's).
        fn registered(name: &str) -> Vec<usize> {
            match name {
                "EyePos" => vec![0xC9_68B0],
                "EyeAngles" => vec![0xC9_CE70],
                "Alive" => vec![0xCA_F470, 0xCC_9F70],
                "Team" => vec![0xCC_9ED0],
                "SetEyeAngles" => vec![0xCC_8DD0],
                "IsOnGround" => vec![0x10D_5AC0, 0xC9_D0C0],
                "GetVelocity" => vec![0x10D_57A0, 0xCB_5590, 0xCC_5980, 0xC9_5CE0],
                _ => vec![],
            }
        }

        #[test]
        fn test_read_from_the_servers_binary_has_what_a_head_reaches() {
            let Some(binary) = crate::memory::image::ServerBinary::find() else {
                return;
            };
            let image = binary.image();
            let reach = read_from(&image, &registered).unwrap();
            assert_eq!(reach.set_eye_angles, 0xA8_D8A0);
            assert_eq!(reach.calc_abs_velocity, 0x91_2F70);
            assert!(
                reach.alive_is_field,
                "IsAlive reads m_lifeState at {ENTITY_LIFE_STATE:#x}"
            );
            assert_eq!(
                reach.player_vtables.len(),
                2,
                "CGMOD_Player and the bot player"
            );
        }

        /// CBaseEntity's SendProp of m_MoveType, as GCC wrote it: the offset loaded into edx
        /// (`mov edx, imm32`) within the 32 bytes before the name's `lea rsi, [rip + name]`.
        #[test]
        fn test_the_send_table_puts_the_move_type_where_the_binding_reads_it() {
            let Some(binary) = crate::memory::image::ServerBinary::find() else {
                return;
            };
            let image = binary.image();
            let names = image.strings("movetype");
            let Some(code) = image.code(0x91_EA00, 0x200) else {
                panic!("CBaseEntity's send table is code at 0x91EA00");
            };
            let mut offsets = Vec::new();
            for at in 32..code.len() - 7 {
                if code[at..at + 3] != [0x48, 0x8D, 0x35] {
                    continue;
                }
                let disp =
                    i32::from_le_bytes([code[at + 3], code[at + 4], code[at + 5], code[at + 6]]);
                let target = (0x91_EA00 + at + 7) as i64 + disp as i64;
                if !names.contains(&(target as usize)) {
                    continue;
                }
                let before = &code[at - 32..at];
                if let Some(mov) = before.windows(5).rev().find(|w| w[0] == 0xBA) {
                    offsets.push(u32::from_le_bytes([mov[1], mov[2], mov[3], mov[4]]));
                }
            }
            assert_eq!(offsets, [crate::memory::layout::ENTITY_MOVE_TYPE as u32]);
        }

        #[test]
        fn test_read_from_refuses_a_name_no_class_registered() {
            let Some(binary) = crate::memory::image::ServerBinary::find() else {
                return;
            };
            let image = binary.image();
            let why = read_from(&image, &|name| {
                if name == "Team" {
                    vec![]
                } else {
                    registered(name)
                }
            })
            .unwrap_err();
            assert!(why.contains("Team"), "{why}");
        }
    }
}
