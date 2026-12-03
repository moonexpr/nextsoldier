//! What a soldier's head reaches in the engine with no Lua in between, read from the Lua
//! methods' own C functions, which are the binary's answer to where each thing is. The
//! virtual slots and the field are checked against their calls; the function behind
//! SetEyeAngles, which no vtable holds, is read from its.

use crate::memory::image::Image;
use crate::memory::layout::{
    ENTITY_ABS_VELOCITY, ENTITY_EFLAGS, ENTITY_FLAGS, ENTITY_LIFE_STATE, ENTITY_TEAM, EYE_ANGLES,
    EYE_POSITION, GMOD_PLAYER_CLASS, IS_ALIVE, IS_PLAYER, PLAYER_CLASS,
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

/// IsAlive as the field: `cmp byte ptr [rcx + ENTITY_LIFE_STATE], 0; sete al; ret`.
fn alive_reads_field(code: &[u8]) -> bool {
    code.starts_with(&x86::returns_byte_is_zero(ENTITY_LIFE_STATE))
}

/// IsPlayer's `mov al, 1; ret`.
const IS_A_PLAYER: [u8; 3] = [0xB0, 0x01, 0xC3];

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

fn method(image: &Image, name: &str, within: usize) -> Result<Vec<u8>, String> {
    let rva = image
        .lua_method(name)
        .ok_or_else(|| format!("{name} is not among server.dll's Lua methods"))?;
    let code = image
        .code(rva, within)
        .ok_or_else(|| format!("{name}'s function is not in the image"))?;
    Ok(code.to_vec())
}

/// `call qword ptr [reg + slot * 8]`, whichever of rax to rbx or r8 to r11 it goes through.
pub(crate) fn calls_slot(code: &[u8], slot: usize) -> bool {
    let displacement = ((slot * 8) as u32).to_le_bytes();
    code.windows(6)
        .any(|w| w[0] == 0xFF && (0x90..=0x93).contains(&w[1]) && w[2..6] == displacement)
}

fn needs(code: &[u8], name: &str, slot: usize) -> Result<(), String> {
    if calls_slot(code, slot) {
        Ok(())
    } else {
        Err(format!("{name} no longer calls virtual slot {slot}"))
    }
}

/// Where the nth relative call in code lands, as an RVA, from the code's own RVA.
fn nth_call(code: &[u8], from: usize, nth: usize) -> Option<usize> {
    let mut calls = code.windows(5).enumerate().filter(|(_, w)| w[0] == 0xE8);
    let (at, w) = calls.nth(nth)?;
    let relative = i32::from_le_bytes([w[1], w[2], w[3], w[4]]);
    Some((from as i64 + at as i64 + 5 + relative as i64) as usize)
}

/// Whether one of code's relative calls lands on `getter`'s exact bytes. Every 0xE8 is taken
/// for a call, as `nth_call` does, so a displacement holding one (2026.12.03's Team has
/// `mov rdx, [rip + 0xbdb5e8]` before its getter's call) only adds a candidate, which must
/// still land on the getter itself.
fn calls_getter<'a>(
    code: &[u8],
    from: usize,
    code_at: impl Fn(usize) -> Option<&'a [u8]>,
    getter: &[u8],
) -> bool {
    (0..)
        .map_while(|nth| nth_call(code, from, nth))
        .any(|target| code_at(target) == Some(getter))
}

/// How much of a glue method is read: 2026.12.03's GetVelocity reads the velocity at +0xC7, its
/// instruction ending at +0xCF, past the 200 bytes that held 2026.04.29's.
const GLUE_BYTES: usize = 0x100;
/// What the field's getter is: `mov eax, dword ptr [rcx + field]; ret`.
const GET_TEAM: [u8; 7] = x86::returns_dword_at(ENTITY_TEAM);

pub fn read(image: &Image) -> Result<Reach, String> {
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
    if !calls_getter(
        &team,
        team_rva,
        |rva| image.code(rva, GET_TEAM.len()),
        &GET_TEAM,
    ) {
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
    let players = [GMOD_PLAYER_CLASS, PLAYER_CLASS];
    let alive_is_field = [".?AVCBaseEntity@@", GMOD_PLAYER_CLASS, PLAYER_CLASS]
        .iter()
        .all(|class| {
            slot_code(image, class, IS_ALIVE, 11).is_some_and(|(_, code)| alive_reads_field(code))
        });
    let player_vtables: Vec<usize> = players
        .iter()
        .filter_map(|class| slot_code(image, class, IS_PLAYER, IS_A_PLAYER.len()))
        .filter(|(_, code)| *code == IS_A_PLAYER)
        .map(|(table, _)| table)
        .collect();
    let player_vtables = if player_vtables.len() == players.len() {
        player_vtables
    } else {
        Vec::new()
    };
    Ok(Reach {
        set_eye_angles,
        alive_is_field,
        player_vtables,
        calc_abs_velocity,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_image_without_the_methods_is_refused_by_name() {
        let image = Image::new(&[], 0x1_8000_0000, vec![]);
        let why = read(&image).unwrap_err();
        assert!(why.contains("EyePos"), "{why}");
    }

    #[test]
    fn the_servers_binary_has_what_a_head_reaches() {
        let Some(bytes) = crate::memory::image::server_dll() else {
            return;
        };
        let image = Image::parse(&bytes, None).unwrap();
        let reach = read(&image).unwrap();
        assert_eq!(
            reach.set_eye_angles, 0x3F_4F40,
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
            reach.calc_abs_velocity, 0x2D_D250,
            "CalcAbsoluteVelocity, as GetVelocity calls it in the build read"
        );
    }

    /// GetVelocity's bytes in the build read (server.dll, 2026.12.03, x86-64), from its eflags test
    /// to its read of the velocity's x, at rva 0x1953E2.
    const GET_VELOCITY: [u8; 29] = [
        0x8B, 0x83, 0x98, 0x01, 0x00, 0x00, 0xC1, 0xE8, 0x0C, 0xA8, 0x01, 0x74, 0x08, 0x48, 0x8B,
        0xCB, 0xE8, 0x59, 0x7E, 0x14, 0x00, 0xF3, 0x0F, 0x10, 0x83, 0xDC, 0x02, 0x00, 0x00,
    ];

    #[test]
    fn test_calc_abs_velocity_call_lands_where_getvelocity_calls_it() {
        assert_eq!(
            calc_abs_velocity_call(&GET_VELOCITY, 0x19_53E2),
            Some(0x2D_D250)
        );
        let mut other_field = GET_VELOCITY;
        other_field[25] = 0xE0;
        assert_eq!(
            calc_abs_velocity_call(&other_field, 0x19_53E2),
            None,
            "another velocity"
        );
        let mut no_test = GET_VELOCITY;
        no_test[2] = 0x90;
        assert_eq!(
            calc_abs_velocity_call(&no_test, 0x19_53E2),
            None,
            "another flags field"
        );
    }

    /// Team's bytes from server.dll (2026.12.03, x86-64), at 0x1CF1D0, to its getter's call:
    /// its first call is the entity's, then a displacement holding 0xE8 (at +0x74), then the
    /// getter's, at +0x7E to 0x2E28C0.
    const TEAM_2026_12: [u8; 131] = [
        0x40, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x8B, 0x59, 0x78, 0x48, 0x8B, 0xD1, 0x48, 0x8B,
        0xCB, 0x48, 0x8B, 0x03, 0xFF, 0x90, 0x90, 0x01, 0x00, 0x00, 0x48, 0x8B, 0x03, 0x48, 0x8B,
        0xCB, 0xFF, 0x90, 0xD0, 0x01, 0x00, 0x00, 0x48, 0x85, 0xC0, 0x75, 0x06, 0x48, 0x83, 0xC4,
        0x20, 0x5B, 0xC3, 0x33, 0xD2, 0x48, 0x89, 0x7C, 0x24, 0x30, 0x8D, 0x4A, 0x01, 0xE8, 0x71,
        0x55, 0xFD, 0xFF, 0x48, 0x8B, 0xF8, 0x48, 0x85, 0xC0, 0x74, 0x10, 0x48, 0x8B, 0x00, 0x48,
        0x8B, 0xCF, 0xFF, 0x90, 0x88, 0x02, 0x00, 0x00, 0x84, 0xC0, 0x75, 0x1A, 0x48, 0x8B, 0x0D,
        0x02, 0xB6, 0xBD, 0x00, 0x48, 0x8D, 0x15, 0xDB, 0x65, 0x70, 0x00, 0x4C, 0x8B, 0x01, 0x41,
        0xFF, 0x90, 0xF0, 0x02, 0x00, 0x00, 0x33, 0xFF, 0x48, 0x8B, 0x15, 0xE8, 0xB5, 0xBD, 0x00,
        0x48, 0x8B, 0xCF, 0x48, 0x8B, 0x1A, 0xE8, 0x6D, 0x36, 0x11, 0x00,
    ];

    #[test]
    fn test_calls_getter_finds_the_getter_past_a_displacement_holding_e8() {
        let getter = x86::returns_dword_at(0x2AC);
        let at = |rva: usize| (rva == 0x2E28C0).then_some(&getter[..]);
        assert!(calls_getter(&TEAM_2026_12, 0x1CF1D0, at, &getter));
        assert_ne!(
            nth_call(&TEAM_2026_12, 0x1CF1D0, 1),
            Some(0x2E28C0),
            "the second 0xE8 is the displacement's, not the getter's call"
        );
        let other = x86::returns_dword_at(0x2A4);
        assert!(
            !calls_getter(&TEAM_2026_12, 0x1CF1D0, at, &other),
            "a getter of another field is not Team's"
        );
    }

    #[test]
    fn test_reads_on_ground_only_the_exact_read() {
        let exact = [0x0F, 0xB6, 0x93, 0x9C, 0x01, 0x00, 0x00, 0x80, 0xE2, 0x01];
        assert!(reads_on_ground(&exact));
        let mut moved = exact;
        moved[3] = 0x94;
        assert!(!reads_on_ground(&moved), "another field");
        let mut other_bit = exact;
        other_bit[9] = 0x02;
        assert!(!reads_on_ground(&other_bit), "another flag");
    }

    /// The entity fields the binding reads, as the server's own send tables make them: every
    /// SendProp of m_lifeState at ENTITY_LIFE_STATE, and CBaseEntity's m_iTeamNum at ENTITY_TEAM
    /// (a team entity sends its own m_iTeamNum elsewhere).
    #[test]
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
    }

    #[test]
    fn test_alive_reads_field_only_the_exact_read() {
        let exact = [
            0x80, 0xB9, 0x70, 0x01, 0x00, 0x00, 0x00, 0x0F, 0x94, 0xC0, 0xC3,
        ];
        assert!(alive_reads_field(&exact));
        let mut moved = exact;
        moved[2] = 0x68;
        assert!(!alive_reads_field(&moved), "another field");
        assert!(!alive_reads_field(&exact[..10]), "cut short");
    }
}
