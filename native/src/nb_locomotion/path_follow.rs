//! Where a PathFollower's `Update (INextBot *)` is in its vtable, read from GMod's `Path:Update`
//! (the PathFollower's Lua method), which calls it by the path's own table:
//!
//!   lea rcx, [rip + path_type]; mov edx, 1; call get_userdata   the PathFollower at 1
//!   ...                                                           the bot at 2: a NextBot's
//!                                                                 INextBot, else a player's
//!   mov r8, [rbx]; mov rdx, rax; mov rcx, rbx; call [r8 + update]
//!
//! So the engine's method takes any INextBot, a bot player's as well as a CLuaNextBot's, and what
//! calls it natively (`nb_player::follow_bind`) goes through the same slot. That is MSVC's build:
//! `path_follow_linux64` reads GCC's.

use crate::memory::image::Image;

/// `mov r8, [rbx]; mov rdx, rax; mov rcx, rbx; call [r8 + disp32]`, up to the displacement.
const CALL_BY_PATH_VTABLE: [u8; 12] = [
    0x4C, 0x8B, 0x03, 0x48, 0x8B, 0xD0, 0x48, 0x8B, 0xCB, 0x41, 0xFF, 0x90,
];

/// How much of the method is read: it is under 0xC0 bytes.
const METHOD_LENGTH: usize = 0xC0;

/// The offset of `PathFollower::Update` in a path's vtable, found in `code` (the Lua method's):
/// the one call it makes through the path's own table.
pub fn update_offset(code: &[u8]) -> Result<usize, String> {
    let mut calls = code
        .windows(CALL_BY_PATH_VTABLE.len() + 4)
        .filter(|w| w.starts_with(&CALL_BY_PATH_VTABLE));
    let call = calls
        .next()
        .ok_or("Path:Update calls nothing by the path's vtable")?;
    if calls.next().is_some() {
        return Err("Path:Update calls the path's vtable more than once".into());
    }
    let offset = u32::from_le_bytes([call[12], call[13], call[14], call[15]]) as usize;
    if offset & 7 != 0 {
        return Err(format!("{offset:#x} is no vtable slot"));
    }
    Ok(offset)
}

/// The offset as the binary has it, or what it no longer holds. `path_type` is the
/// PathFollower's type as `path_compute` read it: the method must ask for the same.
pub fn read(image: &Image, path_type: usize) -> Result<usize, String> {
    let entry = image.lua_method("Update").ok_or("no Lua method Update")?;
    let code = image
        .code(entry, METHOD_LENGTH)
        .ok_or("Update is not code")?;
    if !image.loads_address(entry, METHOD_LENGTH, path_type) {
        return Err("the Lua method Update is not a PathFollower's".into());
    }
    update_offset(code)
}

/// Whether the binary's paths lie as `layout.toml`'s [path] has them. Nothing of MSVC's build is
/// read for it: the layout was made from that build, and `path_segments` holds each path to it.
pub fn layout_held(_image: &Image, _path_type: usize) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn method(calls: &[u32]) -> Vec<u8> {
        let mut code = vec![0x53, 0x48, 0x83, 0xEC, 0x20];
        for offset in calls {
            code.extend_from_slice(&CALL_BY_PATH_VTABLE);
            code.extend_from_slice(&offset.to_le_bytes());
            code.extend_from_slice(&[0x33, 0xC0]);
        }
        code.push(0xC3);
        code
    }

    #[test]
    fn test_update_offset_is_the_call_s_displacement() {
        assert_eq!(update_offset(&method(&[0xF0])), Ok(0xF0));
    }

    #[test]
    fn test_update_offset_refuses_a_method_with_no_call_or_with_two() {
        assert!(update_offset(&method(&[])).is_err());
        assert!(update_offset(&method(&[0xF0, 0xF8])).is_err());
    }

    #[test]
    fn test_update_offset_refuses_a_displacement_that_is_no_slot() {
        assert!(update_offset(&method(&[0xF4])).is_err());
    }

    #[test]
    fn test_read_holds_the_running_binary() {
        let Some(bytes) = crate::memory::image::server_dll() else {
            return;
        };
        let image = Image::parse(&bytes, None).unwrap();
        let path_type = crate::nb_locomotion::path_compute::read(&image)
            .unwrap()
            .path_type;
        assert_eq!(read(&image, path_type), Ok(0xF0));
    }
}
