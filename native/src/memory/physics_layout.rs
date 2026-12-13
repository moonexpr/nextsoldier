//! `IPhysicsObject` as vphysics lays it out: the slots a physics flyer's push calls
//! (`engine::physics`), the built engine's column of `layout.toml`'s [physics]. win64's are the
//! SDK's `vphysics_interface.h` under MSVC (one slot for the virtual destructor, then the
//! virtuals in declaration order); GMod's `vphysics.dll` carries no RTTI for its physics object,
//! so they are held to what `server.dll`'s own `PhysObj` Lua methods call (`AddVelocity`,
//! `GetAngleVelocity`, `GetPos`). linux64's are what `server.so`'s `PhysObj` methods call, and
//! `vphysics.so` names its class, whose vtable an object must have (`Tables`). The tests read
//! the binaries, and a build whose methods call other slots fails them. At run time an object
//! is held to vphysics' own vtable before any slot is called.

// The physics object's class and slots, the built engine's column of `layout.toml`'s
// [physics] (build.rs).
include!(concat!(env!("OUT_DIR"), "/physics.rs"));

/// The physics object's class in the library's RTTI, where the build carries it.
pub fn class() -> Option<&'static str> {
    (!PHYSICS_CLASS.is_empty()).then_some(PHYSICS_CLASS)
}

/// What a physics object's vtable is held to before a slot of it is called.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tables {
    /// The class's own vtable, at this address: a build whose RTTI names the class.
    Class(usize),
    /// Any table of `PHYSICS_OBJECT_SLOTS` slots lying in the library's span: a build with no
    /// RTTI for it.
    Within {
        /// The library's first address.
        start: usize,
        /// The address past its last.
        end: usize,
    },
}

impl Tables {
    /// Whether an object whose vtable is at `table` is vphysics' own.
    pub fn admits(&self, table: usize) -> bool {
        match *self {
            Tables::Class(class) => table == class,
            Tables::Within { start, end } => {
                let slots = 8 * PHYSICS_OBJECT_SLOTS;
                table >= start && table.checked_add(slots).is_some_and(|last| last <= end)
            }
        }
    }
}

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
    fn test_slots_are_the_built_engines() {
        let slots = (
            WAKE,
            GET_POSITION,
            GET_VELOCITY,
            ADD_VELOCITY,
            PHYSICS_OBJECT_SLOTS,
        );
        if cfg!(engine = "linux64") {
            assert_eq!(slots, (25, 49, 53, 54, 92));
            assert_eq!(class(), Some("14CPhysicsObject"));
        } else {
            assert_eq!(slots, (24, 47, 51, 52, 83), "the SDK's order");
            assert_eq!(class(), None, "vphysics.dll has no RTTI for it");
        }
        const { assert!(ADD_VELOCITY < PHYSICS_OBJECT_SLOTS) };
    }

    #[test]
    fn test_admits_class_only_its_own_table() {
        let tables = Tables::Class(0x7000_1000);
        assert!(tables.admits(0x7000_1000));
        assert!(!tables.admits(0x7000_1008), "another table of the library");
        assert!(!tables.admits(0));
    }

    #[test]
    fn test_admits_within_a_whole_table_inside_the_span() {
        let bytes = 8 * PHYSICS_OBJECT_SLOTS;
        let tables = Tables::Within {
            start: 0x1000,
            end: 0x9000,
        };
        assert!(tables.admits(0x1000));
        assert!(
            tables.admits(0x9000 - bytes),
            "its last slot the span's last"
        );
        assert!(
            !tables.admits(0x9000 - bytes + 8),
            "its last slot past the end"
        );
        assert!(!tables.admits(0xFF8), "before the library");
        assert!(!tables.admits(usize::MAX - 8), "no wrap around");
    }

    /// The displacements of the indirect calls and jumps through a register (`call` or `jmp`
    /// `[reg+disp32]`) in `code`: the vtable slots a function calls, times 8.
    fn virtual_calls(code: &[u8]) -> Vec<u32> {
        code.windows(6)
            .filter(|w| w[0] == 0xFF && matches!(w[1] & 0xF8, 0x90 | 0xA0) && w[1] & 7 != 4)
            .map(|w| u32::from_le_bytes([w[2], w[3], w[4], w[5]]))
            .collect()
    }

    #[cfg(engine = "win64")]
    #[test]
    fn test_gmods_own_physobj_methods_call_these_slots() {
        let Some(bytes) = crate::memory::image::server_dll() else {
            return;
        };
        let image = crate::memory::image::Image::parse(&bytes, None).expect("server.dll parses");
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

    /// GCC's: a `PhysObj` method is a wrapper a running server registered (its static
    /// constructors fill the method table, so the file has none: these are that build's, read
    /// from a live process), and its body the function before it, which makes one call into
    /// the object's vtable.
    #[cfg(engine = "linux64")]
    #[test]
    fn test_gmods_own_physobj_methods_call_these_slots() {
        let Some(binary) = crate::memory::image::ServerBinary::find() else {
            return;
        };
        let image = binary.image();
        // (the method, its body, its wrapper, the slot)
        for (method, body, wrapper, slot) in [
            ("Wake", 0xCC_3760, 0xCC_3780, WAKE),
            ("Sleep", 0xCC_37D0, 0xCC_37F0, WAKE + 1),
            ("GetMass", 0xCC_3AB0, 0xCC_3B00, 30),
            ("GetPos", 0xCC_5330, 0xCC_5380, GET_POSITION),
            ("GetVelocity", 0xCC_5910, 0xCC_5980, GET_VELOCITY),
            ("GetAngleVelocity", 0xCC_5A90, 0xCC_5B00, GET_VELOCITY),
            ("AddVelocity", 0xCC_5B50, 0xCC_5BD0, ADD_VELOCITY),
            ("AddAngleVelocity", 0xCC_5C20, 0xCC_5CA0, ADD_VELOCITY),
        ] {
            let code = image.code(body, wrapper - body).expect("the body is code");
            let called = virtual_calls(code);
            assert_eq!(
                called,
                [slot as u32 * 8],
                "{method} calls slot {slot} alone"
            );
        }
    }

    /// vphysics.so names its physics object's class, whose vtable has the slots counted and,
    /// at the four called, code of their shape.
    #[test]
    fn test_vphysics_so_has_the_class_and_the_slots_code() {
        let Some(file) = crate::memory::elf::vphysics_so() else {
            return;
        };
        let (elf, loaded) = crate::memory::elf::map(&file).expect("vphysics.so is an ELF");
        let image = elf.image(&loaded, crate::memory::elf::FILE_BASE);
        let class = class().expect("linux64 names it");
        let tables = image.vtables(class).expect("vphysics.so has the class");
        let table = tables.iter().find(|t| t.1 == 0).expect("its primary").0;
        let slots = image.slots(table);
        assert_eq!(slots.len(), PHYSICS_OBJECT_SLOTS);
        // Wake and Sleep: `push rbp; mov rbp, rsp; mov rdi, [rdi + 0x10]; pop rbp; jmp ...`
        let to_the_core = [0x55, 0x48, 0x89, 0xE5, 0x48, 0x8B, 0x7F, 0x10, 0x5D, 0xE9];
        for slot in [WAKE, WAKE + 1] {
            let code = image.code(slots[slot], 10).unwrap();
            assert_eq!(code, to_the_core, "slot {slot} hands on to the core");
        }
        // GetPosition keeps both of its out pointers: `mov r13, rdx` and `mov rbx, rsi`
        let position = image.code(slots[GET_POSITION], 0x20).unwrap();
        assert!(position.windows(3).any(|w| w == [0x49, 0x89, 0xD5]));
        assert!(position.windows(3).any(|w| w == [0x48, 0x89, 0xF3]));
        // GetVelocity returns at once with neither out pointer: `test rsi, rsi`, `test rdx, rdx`
        let velocity = image.code(slots[GET_VELOCITY], 0x18).unwrap();
        assert!(velocity.windows(3).any(|w| w == [0x48, 0x85, 0xF6]));
        assert!(velocity.windows(3).any(|w| w == [0x48, 0x85, 0xD2]));
        // AddVelocity asks IsMoveable (slot 11) first: `mov rax, [rdi]; call [rax + 0x58]`
        let add = image.code(slots[ADD_VELOCITY], 0x20).unwrap();
        let moveable = [0x48, 0x8B, 0x07, 0xFF, 0x50, 0x58];
        assert!(add.windows(6).any(|w| w == moveable), "AddVelocity");
    }
}
