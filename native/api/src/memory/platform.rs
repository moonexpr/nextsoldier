//! The engine's two builds, side by side: what differs between GMod's win64 server.dll (MSVC)
//! and its linux64 server.so (GCC, the Itanium C++ ABI) is a table with a column for each
//! (`platform_constants!`), and how their compilers call a C++ method is here (`sret!`,
//! `Triple`, the destructors). The code that binds reads the column and the convention of the
//! engine it is built for (the `engine` cfg its build script sets), so a platform is a column
//! and these few seams, not a second binding.
//!
//! What the two ABIs do differently, of what a binding meets:
//!
//! ```text
//!                        MSVC x64                      Itanium (SysV x86-64)
//! this                   rcx                           rdi
//! a struct returned      (this, ret, args...)          (ret, this, args...)
//!   through a pointer
//! a Vector returned      through a pointer             in xmm0 (x, y) and xmm1 (z)
//! the destructor         one slot: (this, flags),      two slots: complete (this), then
//!                        flags & 1 frees               deleting (this), which frees
//! overloaded virtuals    together, last declared       where each is declared
//!                        first
//! a vtable               its slots                     offset-to-top, typeinfo, its slots
//! ```

/// Constants that differ by the engine's build, a column each: `NAME: type = win64, linux64;`.
/// Each is the built engine's value, a `pub const` where the macro is invoked.
#[macro_export]
macro_rules! platform_constants {
    ($($(#[$meta:meta])* $name:ident: $kind:ty = $win64:expr, $linux64:expr;)*) => {
        $(
            #[cfg(not(engine = "linux64"))]
            $(#[$meta])*
            pub const $name: $kind = $win64;
            #[cfg(engine = "linux64")]
            $(#[$meta])*
            pub const $name: $kind = $linux64;
        )*
    };
}

/// A C++ method of the engine's returning a struct through a hidden pointer, as a function
/// of ours the engine calls: written `(this, ret, args...)`, and declared in the order the
/// engine's compiler passes them.
#[macro_export]
macro_rules! sret {
    (
        $(#[$meta:meta])*
        $vis:vis unsafe fn $name:ident $(<$generic:ident: $bound:path>)? (
            $this:ident: $this_type:ty,
            $ret:ident: $ret_type:ty
            $(, $arg:ident: $arg_type:ty)* $(,)?
        ) -> $returns:ty $body:block
    ) => {
        #[cfg(not(engine = "linux64"))]
        $(#[$meta])*
        $vis unsafe extern "C" fn $name $(<$generic: $bound>)? (
            $this: $this_type,
            $ret: $ret_type
            $(, $arg: $arg_type)*
        ) -> $returns $body
        #[cfg(engine = "linux64")]
        $(#[$meta])*
        $vis unsafe extern "C" fn $name $(<$generic: $bound>)? (
            $ret: $ret_type,
            $this: $this_type
            $(, $arg: $arg_type)*
        ) -> $returns $body
    };
}

/// The type of such a method, to call one of the engine's by: `sret_fn!(This, Ret, args...)`
/// takes `this` and the pointer in the engine's order (`sret_pair` gives them so).
#[cfg(not(engine = "linux64"))]
#[macro_export]
macro_rules! sret_fn {
    ($this:ty, $ret:ty $(, $arg:ty)* $(,)?) => {
        unsafe extern "C" fn($this, *mut $ret $(, $arg)*) -> *mut $ret
    };
}
/// The type of such a method, to call one of the engine's by: `sret_fn!(This, Ret, args...)`
/// takes `this` and the pointer in the engine's order (`sret_pair` gives them so).
#[cfg(engine = "linux64")]
#[macro_export]
macro_rules! sret_fn {
    ($this:ty, $ret:ty $(, $arg:ty)* $(,)?) => {
        unsafe extern "C" fn(*mut $ret, $this $(, $arg)*) -> *mut $ret
    };
}

/// `this` and the hidden pointer a struct is returned through, in the order the engine's
/// compiler passes them.
#[cfg(not(engine = "linux64"))]
pub type SretPair<This, Ret> = (This, *mut Ret);
/// `this` and the hidden pointer a struct is returned through, in the order the engine's
/// compiler passes them.
#[cfg(engine = "linux64")]
pub type SretPair<This, Ret> = (*mut Ret, This);

/// `this` and the hidden pointer, in the engine's order.
#[cfg(not(engine = "linux64"))]
pub fn sret_pair<This, Ret>(this: This, ret: *mut Ret) -> SretPair<This, Ret> {
    (this, ret)
}
/// `this` and the hidden pointer, in the engine's order.
#[cfg(engine = "linux64")]
pub fn sret_pair<This, Ret>(this: This, ret: *mut Ret) -> SretPair<This, Ret> {
    (ret, this)
}

/// Three floats as the engine returns a Vector or a QAngle by value.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Triple {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

/// Calls a method of the engine's that returns a Vector by value (`fn(this) -> Vector`):
/// MSVC returns it through a hidden pointer after `this`, GCC in registers.
///
/// # Safety
/// `function` is such a method of the engine's and `this` an object it takes.
pub unsafe fn call_returning_vector(function: usize, this: usize) -> [f32; 3] {
    #[cfg(not(engine = "linux64"))]
    {
        let mut out = [0f32; 3];
        let method: unsafe extern "C" fn(usize, *mut [f32; 3]) -> *mut [f32; 3] =
            std::mem::transmute(function);
        method(this, &mut out);
        out
    }
    #[cfg(engine = "linux64")]
    {
        let method: unsafe extern "C" fn(usize) -> Triple = std::mem::transmute(function);
        let v = method(this);
        [v.x, v.y, v.z]
    }
}

/// The slot of a class's destructor that frees the object too: MSVC's one (asked with flag
/// 1), Itanium's second.
#[cfg(not(engine = "linux64"))]
pub const DELETING_DESTRUCTOR: usize = 0;
/// The slot of a class's destructor that frees the object too: MSVC's one (asked with flag
/// 1), Itanium's second.
#[cfg(engine = "linux64")]
pub const DELETING_DESTRUCTOR: usize = 1;

/// The words before a vtable's first slot: Itanium's offset-to-top and typeinfo, which the
/// engine's `dynamic_cast` reads of any object it is handed.
#[cfg(not(engine = "linux64"))]
pub const VTABLE_HEADER: usize = 0;
/// The words before a vtable's first slot: Itanium's offset-to-top and typeinfo, which the
/// engine's `dynamic_cast` reads of any object it is handed.
#[cfg(engine = "linux64")]
pub const VTABLE_HEADER: usize = 2;

/// A vtable of ours for an object of the engine's: `slots`, behind the words the engine's own
/// vtable at `class_vtable` has before its first slot (none under MSVC), so a `dynamic_cast`
/// of the object still finds its class. The object points at [`first_slot`] of it.
///
/// # Safety
/// `class_vtable` is the address of the first slot of a vtable in the running binary.
pub unsafe fn headed(class_vtable: usize, slots: &[usize]) -> Box<[usize]> {
    let header = (class_vtable as *const usize).sub(VTABLE_HEADER);
    let mut table = Vec::with_capacity(VTABLE_HEADER + slots.len());
    table.extend_from_slice(std::slice::from_raw_parts(header, VTABLE_HEADER));
    table.extend_from_slice(slots);
    table.into_boxed_slice()
}

/// The address an object's vtable pointer takes for `table`, a vtable [`headed`] made.
pub fn first_slot(table: &[usize]) -> usize {
    table[VTABLE_HEADER..].as_ptr() as usize
}

/// Runs the engine's destructor `complete` (a class's slot 0) on `this` without freeing it.
///
/// # Safety
/// `complete` is the destructor in slot 0 of a vtable of `this`'s class or a base of it.
pub unsafe fn destroy_in_place(complete: usize, this: usize) {
    #[cfg(not(engine = "linux64"))]
    {
        let destructor: unsafe extern "C" fn(usize, u32) -> usize = std::mem::transmute(complete);
        destructor(this, 0);
    }
    #[cfg(engine = "linux64")]
    {
        let destructor: unsafe extern "C" fn(usize) = std::mem::transmute(complete);
        destructor(this);
    }
}

/// Destroys and frees `this` through its own vtable, as the engine's `delete` does.
///
/// # Safety
/// `this` is a live object of the engine's with a virtual destructor first in its vtable.
pub unsafe fn delete(this: usize) {
    let vtable = *(this as *const *const usize);
    delete_by(*vtable.add(DELETING_DESTRUCTOR), this);
}

/// Destroys and frees `this` by `deleting`, the deleting destructor of a vtable of its class
/// (slot `DELETING_DESTRUCTOR`).
///
/// # Safety
/// `deleting` is that destructor, and `this` a live object of the class.
pub unsafe fn delete_by(deleting: usize, this: usize) {
    #[cfg(not(engine = "linux64"))]
    {
        let destructor: unsafe extern "C" fn(usize, u32) -> usize = std::mem::transmute(deleting);
        destructor(this, 1);
    }
    #[cfg(engine = "linux64")]
    {
        let destructor: unsafe extern "C" fn(usize) = std::mem::transmute(deleting);
        destructor(this);
    }
}

/// Whether `what`, a part of the binding read from MSVC's code and not yet from GCC's, may be
/// read on this engine: the reason it may not on linux64, where reading it would take one
/// compiler's bytes for the other's.
pub fn ported(what: &str) -> Result<(), String> {
    if cfg!(engine = "linux64") {
        Err(format!("{what} is not ported to linux64 yet"))
    } else {
        Ok(())
    }
}

/// A class's own destructors, taken from its vtable before ours go over them: one function
/// under MSVC (its flag says whether to free), the complete and the deleting one under Itanium.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Destructors {
    complete: usize,
    deleting: usize,
}

impl Destructors {
    /// The destructors in `table`, a vtable's slots as addresses.
    pub fn of(table: &[usize]) -> Self {
        Destructors {
            complete: table[0],
            deleting: table[DELETING_DESTRUCTOR],
        }
    }

    /// The one destroying in place.
    pub fn complete(self) -> usize {
        self.complete
    }

    /// Destroys `this` as the class itself would have: freed too when `flags & 1`, the flag a
    /// destructor of ours is called with (`install_destructor!`).
    ///
    /// # Safety
    /// `this` is a live object of the class these were read from.
    pub unsafe fn run(self, this: usize, flags: u32) {
        if flags & 1 != 0 {
            delete_by(self.deleting, this);
        } else {
            destroy_in_place(self.complete, this);
        }
    }
}

/// Puts a destructor of ours in a vtable's destructor slots. `$hook` is written once, as
/// MSVC calls it, `unsafe fn(this: $this, flags: u32) -> $this` (flag 1 frees); under Itanium
/// the two slots get one function each, calling it with 0 and with 1.
#[macro_export]
macro_rules! install_destructor {
    ($table:expr, $hook:path, $this:ty) => {{
        #[cfg(not(engine = "linux64"))]
        {
            unsafe extern "C" fn scalar(this: $this, flags: u32) -> $this {
                $hook(this, flags)
            }
            $table[0] = scalar as *const () as usize;
        }
        #[cfg(engine = "linux64")]
        {
            unsafe extern "C" fn complete(this: $this) {
                $hook(this, 0);
            }
            unsafe extern "C" fn deleting(this: $this) {
                $hook(this, 1);
            }
            $table[0] = complete as *const () as usize;
            $table[1] = deleting as *const () as usize;
        }
    }};
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_headed_keeps_the_classes_words_before_its_first_slot() {
        let class = [0xAAAA_usize, 0xBBBB, 10, 20, 30];
        let own = class[2..].as_ptr() as usize;
        // SAFETY: `own` is two words into `class`, which has them before it.
        let table = unsafe { headed(own, &[11, 21, 31]) };
        assert_eq!(table.len(), VTABLE_HEADER + 3);
        assert_eq!(table[..VTABLE_HEADER], class[2 - VTABLE_HEADER..2]);
        let first = first_slot(&table) as *const usize;
        // SAFETY: `first` points at the three slots within `table`.
        assert_eq!(
            unsafe { std::slice::from_raw_parts(first, 3) },
            [11, 21, 31]
        );
    }

    #[test]
    fn test_ported_refuses_by_name_only_on_linux64() {
        let answer = ported("a bot player's keys");
        if cfg!(engine = "linux64") {
            assert_eq!(
                answer,
                Err("a bot player's keys is not ported to linux64 yet".to_string())
            );
        } else {
            assert_eq!(answer, Ok(()));
        }
    }

    #[test]
    fn test_destructors_run_frees_only_when_flagged() {
        use std::sync::atomic::{AtomicU32, Ordering};
        static SEEN: AtomicU32 = AtomicU32::new(0);
        #[cfg(not(engine = "linux64"))]
        let table = {
            unsafe extern "C" fn scalar(this: usize, flags: u32) -> usize {
                SEEN.fetch_add(1 + 10 * (flags & 1), Ordering::SeqCst);
                this
            }
            [scalar as *const () as usize, 0]
        };
        #[cfg(engine = "linux64")]
        let table = {
            unsafe extern "C" fn complete(_this: usize) {
                SEEN.fetch_add(1, Ordering::SeqCst);
            }
            unsafe extern "C" fn deleting(_this: usize) {
                SEEN.fetch_add(11, Ordering::SeqCst);
            }
            [
                complete as *const () as usize,
                deleting as *const () as usize,
            ]
        };
        let own = Destructors::of(&table);
        // SAFETY: the stand-ins above read nothing of `this`.
        unsafe {
            own.run(0, 0);
            own.run(0, 1);
        }
        assert_eq!(SEEN.load(Ordering::SeqCst), 12);
    }

    platform_constants! {
        /// A slot past a destructor.
        AFTER_DESTRUCTOR: usize = 1, 2;
        NAME: &str = ".?AVWidget@@", "6Widget";
    }

    #[test]
    fn test_platform_constants_gives_the_built_engines_column() {
        let built = if cfg!(engine = "linux64") {
            (2, "6Widget")
        } else {
            (1, ".?AVWidget@@")
        };
        assert_eq!((AFTER_DESTRUCTOR, NAME), built);
    }

    unsafe fn count(this: *mut u32, flags: u32) -> *mut u32 {
        *this += 1 + flags * 10;
        this
    }

    #[test]
    fn test_install_destructor_fills_the_slots_the_engines_delete_calls() {
        let mut table = [0usize; 3];
        install_destructor!(table, count, *mut u32);
        let seen = Box::into_raw(Box::new(0u32));
        // SAFETY: the slots hold the functions just installed, which take the *mut u32 that
        // `seen` is until the box is taken back.
        // the engine calls the slots by its own types, through a table it cannot see into
        let table = std::hint::black_box(table);
        let counted = unsafe {
            destroy_in_place(table[0], seen as usize);
            let in_place = *seen;
            delete_by(table[DELETING_DESTRUCTOR], seen as usize);
            (in_place, *Box::from_raw(seen))
        };
        assert_eq!(counted, (1, 12), "in place without freeing, then freeing");
        assert_eq!(table[2], 0, "nothing past the destructor's slots");
    }

    sret! {
        unsafe fn doubled(this: *const i32, ret: *mut [i64; 3], by: i64) -> *mut [i64; 3] {
            ret.write([*this as i64 * by; 3]);
            ret
        }
    }

    #[test]
    fn test_sret_takes_this_and_the_pointer_in_the_engines_order() {
        let (seven, mut out) = (7i32, [0i64; 3]);
        // SAFETY: both pointers are to live locals of the types the function takes.
        unsafe {
            let method: sret_fn!(*const i32, [i64; 3], i64) = doubled;
            let (a, b) = sret_pair(&seven as *const i32, &mut out as *mut [i64; 3]);
            method(a, b, 3);
        }
        assert_eq!(out, [21; 3]);
    }

    #[test]
    fn test_call_returning_vector_reads_it_where_the_engine_puts_it() {
        #[cfg(not(engine = "linux64"))]
        unsafe extern "C" fn eye(this: usize, ret: *mut [f32; 3]) -> *mut [f32; 3] {
            ret.write([this as f32, 2.0, 3.0]);
            ret
        }
        #[cfg(engine = "linux64")]
        unsafe extern "C" fn eye(this: usize) -> Triple {
            Triple {
                x: this as f32,
                y: 2.0,
                z: 3.0,
            }
        }
        // SAFETY: `eye` is declared as the engine's compiler would such a method.
        let v = unsafe { call_returning_vector(eye as *const () as usize, 1) };
        assert_eq!(v, [1.0, 2.0, 3.0]);
    }
}
