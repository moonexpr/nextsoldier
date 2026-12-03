//! Where an Action's slots are, by the C++ ABI the server was built with: MSVC's for win64's
//! server.dll (`msvc`), Itanium's for linux64's server.so (`itanium`). Both are always compiled,
//! so their tests run on any host; `host` is the one this build binds, and `action` re-exports
//! it, so `action::UPDATE` means the slot of the server this binary runs in. Every build but
//! Linux's keeps MSVC's (macOS too, whose tests read win64's server.dll).

pub mod itanium;
pub mod msvc;

#[cfg(target_os = "linux")]
pub use itanium as host;
#[cfg(not(target_os = "linux"))]
pub use msvc as host;

/// A hook the engine calls as a member function returning a class in memory (`ActionResult`,
/// `EventResult`): one ABI-free body and the shim the engine calls, whose parameters put the
/// return buffer where the host's ABI does. MSVC passes `this` first and the buffer second;
/// Itanium the buffer first (`rdi`) and `this` second (`rsi`). Either returns the buffer.
///
/// ```ignore
/// sret_hook! {
///     unsafe fn update(this: *mut LuaAction, me: *mut u8, interval: f32) -> ActionResult {
///         update_body(this, me, interval)
///     }
/// }
/// ```
///
/// The body may name a generic parameter (`unsafe fn on_start<B: Bind>(...)`) and `return`
/// early; the shim writes what it gives.
#[macro_export]
macro_rules! sret_hook {
    (
        $(#[$meta:meta])*
        $vis:vis unsafe fn $name:ident $(<$generic:ident : $bound:path>)?
        ($this:ident : $this_ty:ty $(, $arg:ident : $ty:ty)* $(,)?) -> $ret:ty
        $body:block
    ) => {
        $(#[$meta])*
        #[cfg(not(target_os = "linux"))]
        $vis unsafe extern "C" fn $name $(<$generic: $bound>)? (
            $this: $this_ty,
            ret: *mut $ret,
            $($arg: $ty),*
        ) -> *mut $ret {
            $(#[$meta])*
            unsafe fn body $(<$generic: $bound>)? ($this: $this_ty, $($arg: $ty),*) -> $ret $body
            ret.write(body $(::<$generic>)? ($this, $($arg),*));
            ret
        }
        $(#[$meta])*
        #[cfg(target_os = "linux")]
        $vis unsafe extern "C" fn $name $(<$generic: $bound>)? (
            ret: *mut $ret,
            $this: $this_ty,
            $($arg: $ty),*
        ) -> *mut $ret {
            $(#[$meta])*
            unsafe fn body $(<$generic: $bound>)? ($this: $this_ty, $($arg: $ty),*) -> $ret $body
            ret.write(body $(::<$generic>)? ($this, $($arg),*));
            ret
        }
    };
}

#[cfg(test)]
mod tests {
    use crate::memory::action::ActionResult;
    use std::ptr::null_mut;

    trait Scale {
        const BY: i32;
    }

    struct Ten;

    impl Scale for Ten {
        const BY: i32 = 10;
    }

    crate::sret_hook! {
        unsafe fn plain(this: *mut i32, add: i32) -> ActionResult {
            if add < 0 {
                return ActionResult { kind: -1, action: null_mut(), reason: std::ptr::null() };
            }
            ActionResult { kind: *this + add, action: null_mut(), reason: std::ptr::null() }
        }
    }

    crate::sret_hook! {
        unsafe fn scaled<S: Scale>(this: *mut i32) -> ActionResult {
            ActionResult { kind: *this * S::BY, action: null_mut(), reason: std::ptr::null() }
        }
    }

    fn empty() -> ActionResult {
        ActionResult {
            kind: 0,
            action: null_mut(),
            reason: std::ptr::null(),
        }
    }

    /// The shim as the host's engine calls it: the buffer where its ABI puts it, returned.
    #[test]
    fn test_sret_hook_writes_the_buffer_where_the_host_passes_it() {
        let mut this = 3;
        let (mut out, mut early, mut generic) = (empty(), empty(), empty());
        // SAFETY: each pointer is a live local, as the engine's would be.
        unsafe {
            #[cfg(target_os = "linux")]
            let returned = (
                plain(&mut out, &mut this, 4),
                plain(&mut early, &mut this, -1),
                scaled::<Ten>(&mut generic, &mut this),
            );
            #[cfg(not(target_os = "linux"))]
            let returned = (
                plain(&mut this, &mut out, 4),
                plain(&mut this, &mut early, -1),
                scaled::<Ten>(&mut this, &mut generic),
            );
            assert_eq!(returned.0, &mut out as *mut ActionResult);
            assert_eq!(returned.2, &mut generic as *mut ActionResult);
        }
        assert_eq!((out.kind, early.kind, generic.kind), (7, -1, 30));
    }
}
