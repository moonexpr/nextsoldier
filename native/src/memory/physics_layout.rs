//! `IPhysicsObject` as `vphysics.dll` lays it out: the slots a physics flyer's push calls
//! (`engine::physics`), by the SDK's `vphysics_interface.h` on win64 (MSVC: one slot for the
//! virtual destructor, then the virtuals in declaration order). GMod's `vphysics.dll` carries no
//! RTTI for its physics object, so the slots are held instead to what `server.dll`'s own `PhysObj`
//! Lua methods call (`AddVelocity`, `GetAngleVelocity`, `GetPos`): the tests read the binary, and
//! a build whose methods call other slots fails them. At run time an object is held to living in
//! `vphysics.dll` before any slot is called.

/// `IPhysicsObject`'s virtuals in the SDK: its destructor and 82 more.
pub const PHYSICS_OBJECT_SLOTS: usize = 83;
/// `void Wake()`.
pub const WAKE: usize = 24;
/// `void GetPosition(Vector *worldPosition, QAngle *angles) const`.
pub const GET_POSITION: usize = 47;
/// `void GetVelocity(Vector *velocity, AngularImpulse *angularVelocity) const`.
pub const GET_VELOCITY: usize = 51;
/// `void AddVelocity(const Vector *velocity, const AngularImpulse *angularVelocity)`.
pub const ADD_VELOCITY: usize = 52;

/// GMod's `Type::PhysObj`, the type byte of a `PhysObj`'s userdata.
pub const PHYSOBJ_TYPE: u8 = 12;
/// Where the type byte sits in GMod's userdata block (`GarrysMod::Lua::UserData`), after the
/// object's address.
pub const TYPE_AT: usize = 8;
/// The bytes of the block read: the object's address and the type byte.
pub const USERDATA_BLOCK: usize = TYPE_AT + 1;
/// Lua's `LUA_TUSERDATA`: a full userdata, whose block Lua allocated.
const TUSERDATA: i32 = 7;

/// Whether a Lua value of type `kind`, its length `length`, is a userdata block long enough to
/// read a `PhysObj`'s address and type from: a lightuserdata's pointer is no block, and a
/// shorter block ends before them.
pub fn holds_userdata_block(kind: i32, length: usize) -> bool {
    kind == TUSERDATA && length >= USERDATA_BLOCK
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::image::Image;

    /// A lightuserdata's pointer is no userdata block, and a smaller block than GMod's has no
    /// type byte to read.
    #[test]
    fn test_a_physobj_block_is_a_full_userdata_long_enough_to_read() {
        const TUSERDATA: i32 = 7;
        const TLIGHTUSERDATA: i32 = 2;
        assert!(holds_userdata_block(TUSERDATA, USERDATA_BLOCK));
        assert!(holds_userdata_block(TUSERDATA, 64));
        assert!(!holds_userdata_block(TLIGHTUSERDATA, 64), "a lightuserdata");
        assert!(
            !holds_userdata_block(TUSERDATA, TYPE_AT),
            "too short for its type byte"
        );
        assert!(!holds_userdata_block(TUSERDATA, 0));
        assert_eq!((TYPE_AT, USERDATA_BLOCK), (8, 9));
    }

    #[test]
    fn test_slots_in_the_sdks_order() {
        assert_eq!(
            (WAKE, GET_POSITION, GET_VELOCITY, ADD_VELOCITY),
            (24, 47, 51, 52)
        );
        const { assert!(ADD_VELOCITY < PHYSICS_OBJECT_SLOTS) };
    }

    /// The displacements of the indirect calls and jumps through a register (`call` or `jmp`
    /// `[reg+disp32]`) in `code`: the vtable slots a function calls, times 8.
    fn virtual_calls(code: &[u8]) -> Vec<u32> {
        code.windows(6)
            .filter(|w| w[0] == 0xFF && matches!(w[1] & 0xF8, 0x90 | 0xA0) && w[1] & 7 != 4)
            .map(|w| u32::from_le_bytes([w[2], w[3], w[4], w[5]]))
            .collect()
    }

    #[test]
    fn test_gmods_own_physobj_methods_call_these_slots() {
        let Some(bytes) = crate::memory::image::server_dll() else {
            return;
        };
        let image = Image::parse(&bytes, None).expect("server.dll parses");
        // Wake's name is pooled into a longer string, so it has no entry of its own: Sleep, the
        // slot after it, stands for it
        for (method, slot) in [
            ("Sleep", WAKE + 1),
            ("GetMass", 29),
            ("GetPos", GET_POSITION),
            ("GetAngleVelocity", GET_VELOCITY),
            ("AddVelocity", ADD_VELOCITY),
            ("AddAngleVelocity", ADD_VELOCITY),
        ] {
            let called: Vec<Vec<u32>> = image
                .lua_methods(method)
                .into_iter()
                .filter_map(|rva| image.code(rva, 0x200))
                .map(virtual_calls)
                .collect();
            assert!(
                called
                    .iter()
                    .any(|slots| slots.contains(&(slot as u32 * 8))),
                "no {method} calls slot {slot}: {called:x?}"
            );
        }
    }
}
