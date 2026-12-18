//! Where a combat character keeps the nav area it last stood in (`CBaseCombatCharacter::
//! m_lastNavArea`), which the engine's `Path::Compute` starts a bot's search from
//! (`GetLastKnownArea`, a virtual). Read from GMod's own Lua method `NextBot:GetLastKnownArea`,
//! so a GMod update that moves it moves what is read, or refuses it:
//!
//!   NextBot:GetLastKnownArea   call get_nextbot; ...; mov rdx, [r]; ...; call [rdx + slot * 8]
//!   the slot in CLuaNextBot's vtable
//!                              mov rax, [this + field]; ret   (GCC's framed by push rbp ... pop rbp)
//!
//! GCC's method is a wrapper that jumps to the body read here, near or short (MSVC's is the body).
//! Both builds' bodies call the virtual through `rdx` (`FF 92 disp32`), the first such call in
//! them: slot 378 and field 0x2220 in win64's server.dll, 379 and 0x2238 in linux64's server.so
//! (build 27328237).
//! A bot player is a combat character too, so the slot and the field are a bot player's as well.

use crate::memory::image::Image;

/// The slot and the field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LastArea {
    /// `GetLastKnownArea`'s slot in a combat character's vtable.
    pub slot: usize,
    /// `CNavArea *m_lastNavArea`'s byte offset in a combat character.
    pub field: usize,
}

/// How far into a method its code is read.
const METHOD_BYTES: usize = 0x100;
/// How far into the getter its code is read.
const GETTER_BYTES: usize = 0x20;

/// The slot of the first `call qword ptr [rdx + disp32]` in `code`.
fn first_call_through_rdx(code: &[u8]) -> Option<usize> {
    code.windows(6).find_map(|w| {
        let displacement = u32::from_le_bytes([w[2], w[3], w[4], w[5]]) as usize;
        (w[0] == 0xFF && w[1] == 0x92 && displacement % 8 == 0).then_some(displacement / 8)
    })
}

/// Where the first jump in `code` (at `rva`) goes, near (`E9 rel32`) or short (`EB rel8`).
fn first_jump(code: &[u8], rva: usize) -> Option<usize> {
    code.iter().enumerate().find_map(|(at, &op)| {
        let (relative, length) = match op {
            0xE9 => (
                i64::from(i32::from_le_bytes(
                    code.get(at + 1..at + 5)?.try_into().ok()?,
                )),
                5,
            ),
            0xEB => (i64::from(*code.get(at + 1)? as i8), 2),
            _ => return None,
        };
        usize::try_from(rva as i64 + at as i64 + length + relative).ok()
    })
}

/// The field a getter at `code` returns: `mov rax, [rcx + disp32]` (MSVC's `this`) or `mov rax,
/// [rdi + disp32]` (GCC's), then its return, with no more than a frame around it.
fn returned_field(code: &[u8]) -> Option<usize> {
    let at = code
        .windows(3)
        .position(|w| w[0] == 0x48 && w[1] == 0x8B && (w[2] == 0x81 || w[2] == 0x87))?;
    let field = u32::from_le_bytes(code.get(at + 3..at + 7)?.try_into().ok()?) as usize;
    let rest = code.get(at + 7..)?;
    let returns = rest.first() == Some(&0xC3) || rest.get(..2) == Some(&[0x5D, 0xC3]);
    (at <= 4 && returns).then_some(field)
}

/// The slot `NextBot:GetLastKnownArea` (registered at `registered`) calls, and the field that
/// slot of the bot's vtable (`bot_vtable`, an RVA) returns; or what the binary no longer holds.
pub fn read_from(image: &Image, registered: usize, bot_vtable: usize) -> Result<LastArea, String> {
    let code = image
        .code(registered, METHOD_BYTES)
        .ok_or("NextBot:GetLastKnownArea has no code")?;
    let body = if cfg!(engine = "linux64") {
        first_jump(code, registered).ok_or("NextBot:GetLastKnownArea's wrapper jumps nowhere")?
    } else {
        registered
    };
    let code = image
        .code(body, METHOD_BYTES)
        .ok_or("NextBot:GetLastKnownArea's body has no code")?;
    let slot = first_call_through_rdx(code).ok_or("NextBot:GetLastKnownArea calls no slot")?;
    let getter = *image
        .slots(bot_vtable)
        .get(slot)
        .ok_or_else(|| format!("CLuaNextBot has no slot {slot}"))?;
    let code = image
        .code(getter, GETTER_BYTES)
        .ok_or("GetLastKnownArea has no code")?;
    let field = returned_field(code).ok_or("GetLastKnownArea returns no field")?;
    Ok(LastArea { slot, field })
}

/// [`read_from`], the method found by its name in the image (MSVC's tables, or a loaded GCC
/// build's, filled as it starts).
pub fn read(image: &Image, bot_vtable: usize) -> Result<LastArea, String> {
    let registered = image
        .lua_methods("GetLastKnownArea")
        .into_iter()
        .next()
        .ok_or("no NextBot:GetLastKnownArea")?;
    read_from(image, registered, bot_vtable)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_first_call_through_rdx_is_msvcs_and_gccs_virtual_call() {
        // MSVC: mov rdx, [rbx]; mov rcx, rbx; call [rdx+0xBD0]
        let msvc = [
            0x41, 0xFF, 0x90, 0xF0, 2, 0, 0, 0x48, 0x8B, 0x13, 0x48, 0x8B, 0xCB, 0xFF, 0x92, 0xD0,
            0x0B, 0, 0,
        ];
        assert_eq!(first_call_through_rdx(&msvc), Some(378));
        // GCC: mov rdx, [rax]; mov rdi, rax; call [rdx+0xBD8]
        let gcc = [
            0x48, 0x8B, 0x10, 0x48, 0x89, 0xC7, 0xFF, 0x92, 0xD8, 0x0B, 0, 0,
        ];
        assert_eq!(first_call_through_rdx(&gcc), Some(379));
        assert_eq!(
            first_call_through_rdx(&[0xFF, 0x90, 0xD8, 0x0B, 0, 0]),
            None,
            "through rax"
        );
    }

    #[test]
    fn test_first_jump_reads_near_and_short_jumps() {
        assert_eq!(first_jump(&[0x90, 0xEB, 0xFE], 0x100), Some(0x101));
        assert_eq!(first_jump(&[0xE9, 0x10, 0, 0, 0], 0x100), Some(0x115));
        assert_eq!(first_jump(&[0x90, 0xC3], 0x100), None);
    }

    #[test]
    fn test_returned_field_is_a_getters_load_and_return() {
        assert_eq!(
            returned_field(&[0x48, 0x8B, 0x81, 0x40, 0x0A, 0, 0, 0xC3]),
            Some(0xA40)
        );
        let framed = [
            0x55, 0x48, 0x89, 0xE5, 0x48, 0x8B, 0x87, 0x40, 0x0A, 0, 0, 0x5D, 0xC3,
        ];
        assert_eq!(returned_field(&framed), Some(0xA40));
        assert_eq!(
            returned_field(&[0x48, 0x8B, 0x81, 0x40, 0x0A, 0, 0, 0x48, 0x85, 0xC0, 0xC3]),
            None,
            "more than a load"
        );
    }

    #[cfg(not(engine = "linux64"))]
    #[test]
    fn test_read_holds_the_win64_binary() -> Result<(), String> {
        let Some(bytes) = crate::memory::image::server_dll() else {
            return Ok(());
        };
        let image = Image::parse(&bytes, None).map_err(|e| format!("{e:?}"))?;
        let bot = image
            .vtables(crate::memory::layout::BOT_CLASS)
            .map_err(|e| format!("{e:?}"))?
            .first()
            .ok_or("no bot vtable")?
            .0;
        let found = read(&image, bot)?;
        assert_eq!(
            found,
            LastArea {
                slot: 378,
                field: 0x2220
            }
        );
        Ok(())
    }

    /// Where a running linux64 server (build 27328237) registered `NextBot:GetLastKnownArea`: its
    /// wrapper, which jumps short to its body.
    #[cfg(engine = "linux64")]
    const REGISTERED: usize = 0x10D_7E60;

    #[cfg(engine = "linux64")]
    #[test]
    fn test_read_from_holds_the_linux64_binary() -> Result<(), String> {
        let Some(binary) = crate::memory::image::ServerBinary::find() else {
            return Ok(());
        };
        let image = binary.image();
        let bot = image
            .vtables(crate::memory::layout::BOT_CLASS)
            .map_err(|e| format!("{e:?}"))?
            .first()
            .ok_or("no bot vtable")?
            .0;
        let found = read_from(&image, REGISTERED, bot)?;
        assert_eq!(
            found,
            LastArea {
                slot: 379,
                field: 0x2238
            }
        );
        Ok(())
    }
}
