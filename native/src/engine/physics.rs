//! A physics object as the engine holds it (`IPhysicsObject`, vphysics' own), called with no
//! Lua in between: what a physics flyer's push reads and adds to (`memory::physics_layout`'s
//! slots). An object is taken from a Lua `PhysObj` as GMod's own methods take it: the userdata's
//! block holds the object's address, then its GMod type, which must be `PhysObj`'s. Whether it is
//! still valid is the caller's to say (Lua's `IsValid`, each call): GMod checks that against the
//! physics environment's objects, which this does not reach. Its vtable must be vphysics' own
//! (`physics_layout::Tables`) before any slot is called.

use crate::engine::module::{self, Library};
use crate::memory::physics_layout::{
    self, holds_userdata_block, Tables, ADD_VELOCITY, GET_POSITION, GET_VELOCITY,
    PHYSICS_OBJECT_SLOTS, PHYSOBJ_TYPE, TYPE_AT, WAKE,
};
use crate::nb_player::component::Vector;
use foundation::lua::L;
use std::ffi::c_int;

/// vphysics where it is mapped, as what a physics object's vtable is held to.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Physics {
    tables: Tables,
}

/// Finds vphysics and what its objects' vtables are held to: the class's own where the build
/// names it, else the library's span; the reason when it cannot.
pub(crate) unsafe fn open() -> Result<Physics, String> {
    let library = Library::find(module::VPHYSICS)?;
    let Some(class) = physics_layout::class() else {
        let (start, end) = (library.base, library.end);
        return Ok(Physics {
            tables: Tables::Within { start, end },
        });
    };
    let image = library.image()?;
    let table = image
        .vtables(class)
        .map_err(|_| format!("{class} is not in {}", module::VPHYSICS))?
        .into_iter()
        .find(|table| table.1 == 0)
        .map(|table| table.0)
        .ok_or_else(|| format!("{class} has no vtable"))?;
    let have = image.slots(table).len();
    if have != PHYSICS_OBJECT_SLOTS {
        return Err(format!(
            "{class} has {have} slots, not {PHYSICS_OBJECT_SLOTS}"
        ));
    }
    Ok(Physics {
        tables: Tables::Class(library.base + table),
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
        // a lightuserdata's pointer, or a block too short, is read no further
        if !holds_userdata_block(l.type_of(index), l.objlen(index)) {
            return Err(format!("argument {index} is not a PhysObj"));
        }
        let block = l.touserdata(index).cast::<u8>();
        if *block.add(TYPE_AT) != PHYSOBJ_TYPE {
            return Err(format!("argument {index} is not a PhysObj"));
        }
        let object = *block.cast::<usize>();
        if object == 0 {
            return Err(format!("argument {index} is a NULL PhysObj"));
        }
        if !self.tables.admits(*(object as *const usize)) {
            return Err(format!(
                "argument {index}'s object is not {}'s",
                module::VPHYSICS
            ));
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
        let get: unsafe extern "C" fn(usize, *mut [f32; 3], *mut [f32; 3]) =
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
        let get: unsafe extern "C" fn(usize, *mut [f32; 3], *mut [f32; 3]) =
            slot(self.0, GET_VELOCITY);
        get(self.0, &mut linear, &mut angular);
        (Vector(linear), Vector(angular))
    }

    /// Adds to its velocity (world) and its angular velocity (its own axes).
    ///
    /// # Safety
    /// As `position`.
    pub(crate) unsafe fn add_velocity(self, linear: Vector, angular: Vector) {
        let add: unsafe extern "C" fn(usize, *const [f32; 3], *const [f32; 3]) =
            slot(self.0, ADD_VELOCITY);
        add(self.0, &linear.0, &angular.0);
    }

    /// Wakes it, so the simulation moves it.
    ///
    /// # Safety
    /// As `position`.
    pub(crate) unsafe fn wake(self) {
        let wake: unsafe extern "C" fn(usize) = slot(self.0, WAKE);
        wake(self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_open_is_not_refused_as_unported() {
        // with no engine loaded in a test process, it gets as far as looking for vphysics
        let why = unsafe { open() }.unwrap_err();
        assert!(why.contains("is not loaded"), "{why}");
    }
}
