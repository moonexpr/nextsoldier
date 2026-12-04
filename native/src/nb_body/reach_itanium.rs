//! What the binding reaches of an entity in linux64's server.so, into `reach`'s `Reach`: GCC's
//! code is not MSVC's, and GMod's Lua methods on Linux are written into `.bss` at static init, so
//! this reader stands on two witnesses where `reach` stands on the methods alone
//! (`docs/nextbot2-linux-plan.md` §5).
//!
//! From the binary, file or process alike (`read_binary`): CBaseEntity's fields from its datamap
//! (`memory::datamap`); CalcAbsoluteVelocity by its own body, which tests and clears m_iEFlags'
//! EFL_DIRTY_ABSVELOCITY and writes m_vecAbsVelocity at the offsets the datamap gave; IsAlive as
//! the field where every class's IsAlive slot reads that byte (a slot reading another refuses);
//! the player classes by their IsPlayer slots; GetRefEHandle's slot by its body.
//!
//! In the running process (`read`): each Lua method the binding stands in for, found in the
//! method tables static init has filled, must reach what was read: `EyePos`, `EyeAngles` and
//! `Alive` call their slots, `Team` a getter of m_iTeamNum, `IsOnGround` reads m_fFlags,
//! `GetVelocity` calls CalcAbsoluteVelocity; and `SetEyeAngles` gives CBasePlayer's setter of the
//! eyes (a soldier's head and drive turn it by). The server's file has no tables, so these are
//! proven live only (J6).

use crate::memory::abi::itanium::{
    ENTITY_REF_EHANDLE, EYE_ANGLES, EYE_POSITION, IS_ALIVE, IS_PLAYER,
};
use crate::memory::datamap::{Datamap, FieldType};
use crate::memory::image::Image;
use crate::memory::layout::EFL_DIRTY_ABSVELOCITY;
use crate::memory::rtti::{Class, Itanium, Rtti};
use crate::memory::x86;
use crate::nb_body::reach::{Fields, Reach};

/// The class whose datamap holds the fields, as the server names it.
const ENTITY: &str = "CBaseEntity";

/// linux64's reach: what the binary says (`read_binary`), held to the Lua methods' calls, and
/// CBasePlayer's setter of its eyes, which only the Lua method SetEyeAngles reaches (`setter_of`).
pub fn read(image: &Image) -> Result<Reach<usize>, String> {
    let reach = read_binary(image)?;
    lua_witness(image, &reach)?;
    let code = |rva: usize| image.code_upto(rva, BODY).map(<[u8]>::to_vec);
    let mut setters: Vec<usize> = lua_methods(image, "SetEyeAngles")
        .into_iter()
        .filter_map(|method| setter_of(method, &code))
        .collect();
    setters.dedup();
    let [set_eye_angles] = setters[..] else {
        return Err(format!(
            "SetEyeAngles reaches not one setter of a player's eyes ({} found)",
            setters.len()
        ));
    };
    Ok(Reach {
        set_eye_angles,
        fields: reach.fields,
        alive_is_field: reach.alive_is_field,
        player_vtables: reach.player_vtables,
        calc_abs_velocity: reach.calc_abs_velocity,
    })
}

/// What the binary itself says, as RVAs: the same in the server's file as in its process.
pub fn read_binary(image: &Image) -> Result<Reach<()>, String> {
    let map = Datamap::of(image, ENTITY).map_err(|e| e.to_string())?;
    let field =
        |name: &str, kind: FieldType| map.field(image, name, kind).map_err(|e| e.to_string());
    let fields = Fields {
        team: field("m_iTeamNum", FieldType::Integer)?,
        life_state: field("m_lifeState", FieldType::Character)?,
        flags: field("m_fFlags", FieldType::Integer)?,
        eflags: field("m_iEFlags", FieldType::Integer)?,
        abs_velocity: field("m_vecAbsVelocity", FieldType::Vector)?,
    };
    let calc_abs_velocity = calc_abs_velocity(image, &fields).ok_or(format!(
        "no one CalcAbsoluteVelocity brings m_vecAbsVelocity ({:#x}) up to date by m_iEFlags ({:#x})",
        fields.abs_velocity, fields.eflags
    ))?;
    let tables = Itanium
        .classes(image, &CLASSES)
        .map_err(|e| e.to_string())?;
    let slot_code = |class: Class, slot: usize| -> Option<(usize, &[u8])> {
        let table = tables.get(&class)?.first()?.rva;
        let function = *image.slots(table).get(slot)?;
        Some((table, image.code_upto(function, BODY)?))
    };
    let mut handles = CLASSES
        .iter()
        .map(|c| slot_code(*c, ENTITY_REF_EHANDLE).and_then(|(_, code)| handle_field(code)));
    let first = handles.next().flatten();
    if first.is_none() || !handles.all(|h| h == first) {
        return Err(format!(
            "slot {ENTITY_REF_EHANDLE} is not GetRefEHandle on every entity class read"
        ));
    }
    let mut alive_is_field = true;
    for class in CLASSES {
        match slot_code(class, IS_ALIVE).and_then(|(_, code)| alive_field(code)) {
            Some(at) if at == fields.life_state => {}
            Some(at) => {
                return Err(format!(
                    "{class:?}'s IsAlive reads {at:#x}, but the datamap has m_lifeState at {:#x}",
                    fields.life_state
                ))
            }
            None => alive_is_field = false,
        }
    }
    let base_is_none =
        slot_code(Class::BaseEntity, IS_PLAYER).is_some_and(|(_, c)| returns_bool(c, false));
    let players: Vec<usize> = PLAYERS
        .iter()
        .filter_map(|class| slot_code(*class, IS_PLAYER))
        .filter(|(_, code)| returns_bool(code, true))
        .map(|(table, _)| table)
        .collect();
    let player_vtables = if base_is_none && players.len() == PLAYERS.len() {
        players
    } else {
        Vec::new()
    };
    Ok(Reach {
        set_eye_angles: (),
        fields,
        alive_is_field,
        player_vtables,
        calc_abs_velocity,
    })
}

/// The entity classes whose slots are read: CBaseEntity, GMod's two players, the CLuaNextBot.
const CLASSES: [Class; 4] = [
    Class::BaseEntity,
    Class::GmodPlayer,
    Class::NextBotPlayer,
    Class::LuaNextBot,
];
/// GMod's player classes, whose IsPlayer answers true.
const PLAYERS: [Class; 2] = [Class::GmodPlayer, Class::NextBotPlayer];
/// How much of a body is read: the getters are shorter, and the Lua methods' within it.
const BODY: usize = 0xA0;

/// The Lua methods' calls, which only the running process holds (their tables are `.bss`).
fn lua_witness(image: &Image, reach: &Reach<()>) -> Result<(), String> {
    let fields = &reach.fields;
    type Holds<'a> = Box<dyn Fn(usize, &[u8]) -> bool + 'a>;
    let witnesses: [(&str, Holds, String); 6] = [
        (
            "EyePos",
            Box::new(|_, c| calls_slot(c, EYE_POSITION)),
            format!("calls slot {EYE_POSITION}"),
        ),
        (
            "EyeAngles",
            Box::new(|_, c| calls_slot(c, EYE_ANGLES)),
            format!("calls slot {EYE_ANGLES}"),
        ),
        (
            "Alive",
            Box::new(|_, c| calls_slot(c, IS_ALIVE)),
            format!("calls slot {IS_ALIVE}"),
        ),
        (
            "Team",
            Box::new(|rva, c| {
                direct_calls(c, rva).any(|target| {
                    image
                        .code_upto(target, BODY)
                        .is_some_and(|getter| dword_field(getter) == Some(fields.team))
                })
            }),
            format!("calls a getter of m_iTeamNum at {:#x}", fields.team),
        ),
        (
            "IsOnGround",
            Box::new(|_, c| reads_dword(c, fields.flags)),
            format!("reads m_fFlags at {:#x}", fields.flags),
        ),
        (
            "GetVelocity",
            Box::new(|rva, c| direct_calls(c, rva).any(|t| t == reach.calc_abs_velocity)),
            format!(
                "calls CalcAbsoluteVelocity at {:#x}",
                reach.calc_abs_velocity
            ),
        ),
    ];
    for (name, holds, what) in witnesses {
        let bodies = lua_methods(image, name);
        if bodies.is_empty() {
            return Err(format!("{name} is not among server.so's Lua methods"));
        }
        let held = bodies.iter().any(|&rva| {
            image
                .code_upto(rva, BODY)
                .is_some_and(|code| holds(rva, code))
        });
        if !held {
            return Err(format!("no Lua method {name} {what}"));
        }
    }
    Ok(())
}

/// Where a Lua method's entry (`{ name, "", function, ... }`) holds its function.
const FUNCTION_AFTER_NAME: usize = 16;
/// Where it holds the empty string after its name.
const EMPTY_AFTER_NAME: usize = 8;

/// The bodies (RVAs) of every class's Lua method `name`: each entry of the tables static init
/// wrote into writable data that points at the name, its function's own body past the wrapper
/// that checks its arguments and jumps there (the wrapper itself where it jumps nowhere).
fn lua_methods(image: &Image, name: &str) -> Vec<usize> {
    let mut found = Vec::new();
    for string in image.suffixes(name) {
        for entry in image.pointers_to(string, true) {
            let at = |offset: usize| {
                image
                    .word(entry + offset)
                    .map(|word| word.wrapping_sub(image.base) as usize)
            };
            let empty = at(EMPTY_AFTER_NAME).and_then(|s| image.code(s, 1)) == Some(&[0][..]);
            let Some(function) = at(FUNCTION_AFTER_NAME).filter(|f| empty && image.is_code(*f))
            else {
                continue;
            };
            let body = image
                .code_upto(function, BODY)
                .and_then(|code| x86::decode(code, function))
                .and_then(|body| body.last().cloned())
                .filter(|last| last.flow == x86::Flow::Jump)
                .and_then(|last| last.target)
                .unwrap_or(function);
            found.push(body);
        }
    }
    found
}

/// `call qword ptr [reg + slot * 8]`, through any of rax to rbx (`reach`'s, for GCC's code too).
fn calls_slot(code: &[u8], slot: usize) -> bool {
    crate::nb_body::reach::calls_slot(code, slot)
}

/// Where each relative call (`E8 rel32`) in `code` (at `rva`) lands: a scan, not a decoding.
fn direct_calls(code: &[u8], rva: usize) -> impl Iterator<Item = usize> + '_ {
    code.windows(5)
        .enumerate()
        .filter(|(_, w)| w[0] == 0xE8)
        .map(move |(at, w)| {
            let relative = i32::from_le_bytes([w[1], w[2], w[3], w[4]]);
            (rva as i64 + at as i64 + 5 + relative as i64) as usize
        })
}

/// Whether `code` loads the dword at `field` of some register: `mov r32, [reg+disp32]`.
fn reads_dword(code: &[u8], field: usize) -> bool {
    let disp = (field as u32).to_le_bytes();
    code.windows(6)
        .any(|w| w[0] == 0x8B && w[1] & 0xC0 == 0x80 && w[1] & 7 != 4 && w[2..6] == disp)
}

/// A body's instructions without GCC's frame, each as its bytes (RIP-relative displacements and
/// branch targets zeroed), to its first return or jump; None where it does not decode.
fn unframed(code: &[u8]) -> Option<Vec<Vec<u8>>> {
    Some(
        x86::decode(code, 0)?
            .into_iter()
            .filter(|i| !i.is_frame())
            .map(|i| i.masked)
            .collect(),
    )
}

/// A disp32 at `at` in `bytes`, as an offset.
fn disp32_at(bytes: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?) as usize)
}

/// IsAlive's body as GCC builds it reading a byte field: `cmp byte ptr [rdi+field], 0; sete al;
/// ret`, its frame between; the field, or None for any other body.
fn alive_field(code: &[u8]) -> Option<usize> {
    match &unframed(code)?[..] {
        [cmp, sete, ret]
            if cmp.len() == 7
                && cmp[..2] == [0x80, 0xBF]
                && cmp[6] == 0
                && sete[..] == [0x0F, 0x94, 0xC0]
                && ret[..] == [0xC3] =>
        {
            disp32_at(cmp, 2)
        }
        _ => None,
    }
}

/// Whether the body is `mov eax, answer; ret` (`xor eax, eax` for false), its frame between.
fn returns_bool(code: &[u8], answer: bool) -> bool {
    let wanted: &[u8] = if answer {
        &[0xB8, 1, 0, 0, 0]
    } else {
        &[0x31, 0xC0]
    };
    matches!(unframed(code).as_deref(), Some([set, ret]) if set[..] == *wanted && ret[..] == [0xC3])
}

/// GetRefEHandle's body: `lea rax, [rdi+field]; ret`, its frame between; the field.
fn handle_field(code: &[u8]) -> Option<usize> {
    match &unframed(code)?[..] {
        [lea, ret] if lea.len() == 7 && lea[..3] == [0x48, 0x8D, 0x87] && ret[..] == [0xC3] => {
            disp32_at(lea, 3)
        }
        _ => None,
    }
}

/// A getter's body `mov eax, [rdi+field]; ret`, its frame between; the field.
fn dword_field(code: &[u8]) -> Option<usize> {
    match &unframed(code)?[..] {
        [mov, ret] if mov.len() == 6 && mov[..2] == [0x8B, 0x87] && ret[..] == [0xC3] => {
            disp32_at(mov, 2)
        }
        _ => None,
    }
}

/// How far before its test of m_iEFlags CalcAbsoluteVelocity may begin (its frame and pushes).
const PROLOGUE: usize = 0x20;
/// How far after it its store into m_vecAbsVelocity may be.
const STORE_WITHIN: usize = 0x60;

/// CalcAbsoluteVelocity's entry (an RVA), found by its own body: `mov eax, [rdi+eflags]; test ah,
/// 0x10; je; and ah, 0xEF; mov [rdi+eflags], eax` (EFL_DIRTY_ABSVELOCITY tested and cleared), then
/// a store into m_vecAbsVelocity, in a function that begins at most `PROLOGUE` bytes before, on
/// 16 (GCC aligns functions so); exactly one in the image.
fn calc_abs_velocity(image: &Image, fields: &Fields) -> Option<usize> {
    let eflags = (fields.eflags as u32).to_le_bytes();
    let bit = (EFL_DIRTY_ABSVELOCITY >> 8) as u8;
    let test = [&[0x8B, 0x87][..], &eflags, &[0xF6, 0xC4, bit, 0x74]].concat();
    let clear = [&[0x80, 0xE4, !bit, 0x89, 0x87][..], &eflags].concat();
    let store = (fields.abs_velocity as u32).to_le_bytes();
    let mut found = Vec::new();
    for (segment, code) in image.all().filter(|(s, _)| s.executable) {
        for at in 0..code.len().saturating_sub(test.len() + 1 + clear.len()) {
            let after = at + test.len() + 1;
            if code[at..at + test.len()] != test[..]
                || code[after..after + clear.len()] != clear[..]
            {
                continue;
            }
            let rest = &code[after..(after + STORE_WITHIN).min(code.len())];
            let stores = rest.windows(8).any(|w| {
                w[..3] == [0xF3, 0x0F, 0x11]
                    && w[3] & 0xC0 == 0x80
                    && w[3] & 7 != 4
                    && w[4..8] == store
            });
            let entry = (at.saturating_sub(PROLOGUE)..=at)
                .rev()
                .find(|&from| (segment.rva + from) % 16 == 0 && code[from] == 0x55);
            if let (true, Some(entry)) = (stores, entry) {
                found.push(segment.rva + entry);
            }
        }
    }
    match found[..] {
        [one] => Some(one),
        _ => None,
    }
}

/// CBasePlayer's setter of its eyes as GCC built it: the QAngle at rsi read a float at a time
/// (`movss xmm0, [rsi]`, `[rsi+4]`, `[rsi+8]`), each stored into three consecutive floats of the
/// player (`v_angle`), and one dword set to 1 (`fixangle`, FIXANGLE_ABSOLUTE), its frame between,
/// then `ret`.
fn snaps_eye_angles(code: &[u8]) -> bool {
    let Some(body) = unframed(code) else {
        return false;
    };
    let loads: Vec<u8> = body
        .iter()
        .filter_map(|i| match i.as_slice() {
            [0xF3, 0x0F, 0x10, 0x06] => Some(0),
            [0xF3, 0x0F, 0x10, 0x46, at] => Some(*at),
            _ => None,
        })
        .collect();
    let stores: Vec<usize> = body
        .iter()
        .filter(|i| i.len() == 8 && i[..4] == [0xF3, 0x0F, 0x11, 0x87])
        .filter_map(|i| disp32_at(i, 4))
        .collect();
    let fixes = body
        .iter()
        .filter(|i| i.len() == 10 && i[..2] == [0xC7, 0x87] && i[6..] == [1, 0, 0, 0])
        .count();
    body.len() == 8
        && body.last().map(Vec::as_slice) == Some(&[0xC3][..])
        && loads == [0, 4, 8]
        && fixes == 1
        && matches!(stores[..], [a, b, c] if b == a + 4 && c == a + 8)
}

/// CBasePlayer's setter of its eyes (an RVA), from the body of the Lua method SetEyeAngles at
/// `method` (`code` the bytes at an RVA): its own helpers' calls come first, the player (a getter
/// that asks IsPlayer, slot `IS_PLAYER`), then the angle, then the setter (`snaps_eye_angles`).
/// None when the body is not so.
fn setter_of(method: usize, code: &impl Fn(usize) -> Option<Vec<u8>>) -> Option<usize> {
    let calls: Vec<usize> = x86::decode(&code(method)?, method)?
        .into_iter()
        .filter(|i| i.flow == x86::Flow::Call)
        .filter_map(|i| i.target)
        .collect();
    let [player, _, setter, ..] = calls[..] else {
        return None;
    };
    let checks_player = code(player).is_some_and(|getter| calls_slot(&getter, IS_PLAYER));
    let snaps = code(setter).is_some_and(|body| snaps_eye_angles(&body));
    (checks_player && snaps).then_some(setter)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::error::Error;

    /// `push rbp; cmp byte ptr [rdi+0x198], 0; mov rbp, rsp; pop rbp; sete al; ret`, as
    /// CBaseEntity::IsAlive is in the server read.
    const IS_ALIVE_BODY: [u8; 16] = [
        0x55, 0x80, 0xBF, 0x98, 0x01, 0x00, 0x00, 0x00, 0x48, 0x89, 0xE5, 0x5D, 0x0F, 0x94, 0xC0,
        0xC3,
    ];

    #[test]
    fn test_alive_field_reads_the_byte_compared() {
        assert_eq!(alive_field(&IS_ALIVE_BODY), Some(0x198));
        let mut other = IS_ALIVE_BODY;
        other[13] = 0x95; // setne
        assert_eq!(alive_field(&other), None, "not alive when zero");
        assert_eq!(alive_field(&IS_ALIVE_BODY[..12]), None, "cut short");
    }

    #[test]
    fn test_returns_bool_reads_gccs_constant_answers() {
        // push rbp; mov eax, 1; mov rbp, rsp; pop rbp; ret
        let yes = [0x55, 0xB8, 1, 0, 0, 0, 0x48, 0x89, 0xE5, 0x5D, 0xC3];
        // push rbp; xor eax, eax; mov rbp, rsp; pop rbp; ret
        let no = [0x55, 0x31, 0xC0, 0x48, 0x89, 0xE5, 0x5D, 0xC3];
        assert!(returns_bool(&yes, true) && !returns_bool(&yes, false));
        assert!(returns_bool(&no, false) && !returns_bool(&no, true));
    }

    #[test]
    fn test_handle_field_reads_the_lea() {
        // push rbp; lea rax, [rdi+0x42c]; mov rbp, rsp; pop rbp; ret
        let body = [
            0x55, 0x48, 0x8D, 0x87, 0x2C, 0x04, 0x00, 0x00, 0x48, 0x89, 0xE5, 0x5D, 0xC3,
        ];
        assert_eq!(handle_field(&body), Some(0x42C));
        assert_eq!(handle_field(&body[..8]), None, "no return");
    }

    /// The server read, from its file: the fields its datamap gives, CalcAbsoluteVelocity where
    /// GetVelocity calls it, IsAlive the field on every class, and both of GMod's players.
    #[test]
    fn test_read_binary_reads_the_servers_entity() -> Result<(), Box<dyn Error>> {
        let Some(bytes) = crate::memory::image::server_so() else {
            return Ok(());
        };
        let image = crate::memory::elf::parse_file(&bytes)?;
        let reach = read_binary(&image)?;
        assert_eq!(
            reach.fields,
            Fields {
                team: 0x2D4,
                life_state: 0x198,
                flags: 0x1C4,
                eflags: 0x1C0,
                abs_velocity: 0x304
            }
        );
        assert_eq!(reach.calc_abs_velocity, 0x91_26B0, "the build read");
        assert!(reach.alive_is_field);
        assert_eq!(
            reach.player_vtables.len(),
            2,
            "CGMOD_Player and the bot player"
        );
        Ok(())
    }

    /// The file has no Lua method tables (they are `.bss`): what the binary says is read, and the
    /// methods' witness refuses, naming the first it looks for.
    #[test]
    fn test_read_refuses_a_file_without_the_lua_methods() -> Result<(), Box<dyn Error>> {
        let Some(bytes) = crate::memory::image::server_so() else {
            return Ok(());
        };
        let image = crate::memory::elf::parse_file(&bytes)?;
        let why = read(&image)
            .err()
            .ok_or("the file has no Lua method tables")?;
        assert!(why.contains("EyePos"), "{why}");
        Ok(())
    }

    /// CBasePlayer's setter of the eyes, as the server read has it: `v_angle` from the QAngle at
    /// rsi, a float at a time, and `fixangle` set to FIXANGLE_ABSOLUTE.
    const SNAP_EYE_ANGLES: [u8; 54] = [
        0xF3, 0x0F, 0x10, 0x06, 0x55, 0x48, 0x89, 0xE5, 0xF3, 0x0F, 0x11, 0x87, 0xDC, 0x24, 0x00,
        0x00, 0xF3, 0x0F, 0x10, 0x46, 0x04, 0xF3, 0x0F, 0x11, 0x87, 0xE0, 0x24, 0x00, 0x00, 0xF3,
        0x0F, 0x10, 0x46, 0x08, 0xC7, 0x87, 0xF0, 0x24, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0xF3,
        0x0F, 0x11, 0x87, 0xE4, 0x24, 0x00, 0x00, 0x5D, 0xC3,
    ];

    #[test]
    fn test_snaps_eye_angles_takes_the_three_floats_and_fixes_the_angle() {
        assert!(snaps_eye_angles(&SNAP_EYE_ANGLES));
        let mut two = SNAP_EYE_ANGLES;
        two[33] = 0x04; // the third float read from +4 again
        assert!(!snaps_eye_angles(&two), "a float read twice");
        let mut apart = SNAP_EYE_ANGLES;
        apart[48] = 0x28; // the third stored elsewhere
        assert!(!snaps_eye_angles(&apart), "the angle's floats not together");
        assert!(!snaps_eye_angles(&IS_ALIVE_BODY));
    }

    /// The Lua method's body (the server read's, at 0xcc6ec0): its player (a getter calling
    /// IsPlayer), its angle, then the setter, each a relative call; `setter_of` finds the setter.
    #[test]
    fn test_setter_of_is_the_third_call_after_a_player_check() {
        const METHOD: usize = 0xCC_6EC0;
        const PLAYER: usize = 0xCC_6860;
        const ANGLE: usize = 0xCD_F800;
        const SETTER: usize = 0xA8_C430;
        let call = |from: usize, to: usize| {
            [
                &[0xE8][..],
                &((to as i64 - (from as i64 + 5)) as i32).to_le_bytes(),
            ]
            .concat()
        };
        let method = [
            &[
                0x55, 0x31, 0xF6, 0xBF, 0x01, 0x00, 0x00, 0x00, 0x48, 0x89, 0xE5, 0x53,
            ][..],
            &call(METHOD + 12, PLAYER),
            &[0xBF, 0x02, 0x00, 0x00, 0x00],
            &call(METHOD + 22, ANGLE),
            &[0x48, 0x89, 0xDF],
            &call(METHOD + 30, SETTER),
            &[0x5B, 0x5D, 0xC3],
        ]
        .concat();
        // the player getter: `call qword ptr [rax + IS_PLAYER * 8]`
        let player = [
            &[0x55, 0x48, 0x8B, 0x00, 0xFF, 0x90][..],
            &((IS_PLAYER * 8) as u32).to_le_bytes(),
            &[0x5D, 0xC3],
        ]
        .concat();
        let code = |rva: usize| -> Option<Vec<u8>> {
            match rva {
                METHOD => Some(method.clone()),
                PLAYER => Some(player.clone()),
                ANGLE => Some(vec![0xC3]),
                SETTER => Some(SNAP_EYE_ANGLES.to_vec()),
                _ => None,
            }
        };
        assert_eq!(setter_of(METHOD, &code), Some(SETTER));
        let unchecked = |rva: usize| {
            if rva == PLAYER {
                Some(vec![0xC3])
            } else {
                code(rva)
            }
        };
        assert_eq!(setter_of(METHOD, &unchecked), None, "no IsPlayer");
        let other = |rva: usize| {
            if rva == SETTER {
                Some(vec![0xC3])
            } else {
                code(rva)
            }
        };
        assert_eq!(setter_of(METHOD, &other), None, "not the setter");
    }
}
