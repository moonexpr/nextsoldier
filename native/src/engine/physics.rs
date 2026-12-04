//! A physics object as the engine holds it (`IPhysicsObject`, `vphysics.dll`'s), called with no
//! Lua in between: what a physics flyer's push reads and adds to (`memory::physics_layout`'s
//! slots). An object is taken from a Lua `PhysObj` as GMod's own methods take it: the userdata's
//! block holds the object's address, then its GMod type, which must be `PhysObj`'s. Whether it is
//! still valid is the caller's to say (Lua's `IsValid`, each call): GMod checks that against the
//! physics environment's objects, which this does not reach. Its vtable must lie in
//! `vphysics.dll` before any slot is called.

use crate::memory::physics_layout::{
    ADD_VELOCITY, GET_POSITION, GET_VELOCITY, PHYSICS_OBJECT_SLOTS, WAKE,
};
use crate::nb_player::component::Vector;
use foundation::lua::L;
use std::ffi::{c_char, c_int, c_void};

extern "system" {
    fn GetModuleHandleA(name: *const c_char) -> *mut c_void;
}

/// GMod's `Type::PhysObj`, the type byte of a `PhysObj`'s userdata.
const PHYSOBJ_TYPE: u8 = 12;
/// Where the type byte sits in GMod's userdata block (`GarrysMod::Lua::UserData`), after the
/// object's address.
const TYPE_AT: usize = 8;

/// `vphysics.dll` where it is mapped, which every physics object's vtable lies in.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Physics {
    start: usize,
    end: usize,
}

/// Finds `vphysics.dll`; the reason when it cannot.
pub(crate) unsafe fn open() -> Result<Physics, String> {
    let module = GetModuleHandleA(c"vphysics.dll".as_ptr());
    if module.is_null() {
        return Err("vphysics.dll is not loaded".into());
    }
    let base = module.cast::<u8>();
    let pe = *base.add(0x3C).cast::<u32>() as usize;
    let size = *base.add(pe + 24 + 56).cast::<u32>() as usize;
    Ok(Physics {
        start: base as usize,
        end: base as usize + size,
    })
}

/// A physics object the engine holds.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PhysicsObject(usize);

impl Physics {
    /// The physics object of the `PhysObj` at `index`; the reason it is not one.
    ///
    /// # Safety
    /// Lua's one thread; the value at `index` valid (`IsValid`) while the object is used.
    pub(crate) unsafe fn object_at(&self, l: L, index: c_int) -> Result<PhysicsObject, String> {
        let block = l.touserdata(index).cast::<u8>();
        if block.is_null() {
            return Err(format!("argument {index} is not a PhysObj"));
        }
        if *block.add(TYPE_AT) != PHYSOBJ_TYPE {
            return Err(format!("argument {index} is not a PhysObj"));
        }
        let object = *block.cast::<usize>();
        if object == 0 {
            return Err(format!("argument {index} is a NULL PhysObj"));
        }
        let table = *(object as *const usize);
        let last = table + 8 * (PHYSICS_OBJECT_SLOTS - 1);
        if !(self.start..self.end).contains(&table) || last >= self.end {
            return Err(format!("argument {index}'s object is not vphysics.dll's"));
        }
        Ok(PhysicsObject(object))
    }
}

unsafe fn slot<T>(object: usize, index: usize) -> T {
    let function = *(*(object as *const *const usize)).add(index);
    std::mem::transmute_copy(&function)
}

impl PhysicsObject {
    /// Where it is, and its angles (pitch, yaw, roll).
    ///
    /// # Safety
    /// The object live, on the engine's thread.
    pub(crate) unsafe fn position(self) -> (Vector, [f32; 3]) {
        let (mut pos, mut angles) = ([0f32; 3], [0f32; 3]);
        let get: unsafe extern "win64" fn(usize, *mut [f32; 3], *mut [f32; 3]) =
            slot(self.0, GET_POSITION);
        get(self.0, &mut pos, &mut angles);
        (Vector(pos), angles)
    }

    /// Its velocity, and its angular velocity about its own axes (degrees a second).
    ///
    /// # Safety
    /// As `position`.
    pub(crate) unsafe fn velocity(self) -> (Vector, Vector) {
        let (mut linear, mut angular) = ([0f32; 3], [0f32; 3]);
        let get: unsafe extern "win64" fn(usize, *mut [f32; 3], *mut [f32; 3]) =
            slot(self.0, GET_VELOCITY);
        get(self.0, &mut linear, &mut angular);
        (Vector(linear), Vector(angular))
    }

    /// Adds to its velocity (world) and its angular velocity (its own axes).
    ///
    /// # Safety
    /// As `position`.
    pub(crate) unsafe fn add_velocity(self, linear: Vector, angular: Vector) {
        let add: unsafe extern "win64" fn(usize, *const [f32; 3], *const [f32; 3]) =
            slot(self.0, ADD_VELOCITY);
        add(self.0, &linear.0, &angular.0);
    }

    /// Wakes it, so the simulation moves it.
    ///
    /// # Safety
    /// As `position`.
    pub(crate) unsafe fn wake(self) {
        let wake: unsafe extern "win64" fn(usize) = slot(self.0, WAKE);
        wake(self.0);
    }
}
