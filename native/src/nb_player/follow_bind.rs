//! `commands.path` of `engine.DispatchVInputs`: the engine's `PathFollower::Update` run on a bot
//! player whose VInputs are dispatched, each tick of its upkeep, before its keys are made
//! (`vinputs_bind`). The follower asks the
//! bot's `ILocomotion` (`locomotion`) where to go and look; nothing of it runs in Lua but what
//! its own events reach (`OnMoveToSuccess`, `OnMoveToFailure`, `OnStuck`).
//!
//! The path is Lua's object, run by its address. It is kept alive for as long as a bot follows it
//! in a table of Lua's registry, by the bot's entity index (`Slot`, `follow::Leash`): let go of
//! when its commands name another or none, when its VInputs are no longer dispatched, when its
//! entity is removed and when the binding closes. Each tick the object is taken from that table
//! onto Lua's stack for the length of the call, and run only if it is the path the leash names: so
//! the collector cannot delete it under the follower whatever its events do (new commands, a stop,
//! the bot's removal), and an address the table no longer holds is never called.
//!
//! Where a PathFollower's `Update` is in its vtable is read from GMod's own `Path:Update`
//! (`path_follow`). A server whose binary no longer holds it as read follows no path, saying so.

use crate::debug::timers::{Span, TIMERS};
use crate::engine::binding;
use crate::memory::layout::PLAYER_INEXTBOT_OFFSET;
use crate::nb_locomotion::path_compute_bind::path_at;
use crate::nb_locomotion::path_segments;
use crate::nb_player::follow::{Keeper, Release};
use foundation::lua::{L, TUSERDATA};
use std::ffi::{c_int, CStr};
use std::sync::OnceLock;

const REGISTRY: c_int = -10000;
/// The paths followed, by their bots' entity indices, in the registry.
const PATHS: &CStr = c"nextbot2.engine.paths";

/// The offset of `PathFollower::Update` in a path's vtable, or why it was not read.
static UPDATE: OnceLock<Result<usize, String>> = OnceLock::new();

/// The binding's word on the follower's slot (`path_follow::read` over the running server), or
/// why no path is followed, which names what was not read.
pub(crate) fn set_update(offset: Result<usize, String>) {
    let _ = UPDATE.set(offset);
}

/// Why no path can be followed in this build, if none can.
pub(crate) fn refused() -> Option<String> {
    match UPDATE.get() {
        Some(Ok(_)) => None,
        Some(Err(why)) => Some(why.clone()),
        None => Some("the engine is not bound".to_owned()),
    }
}

/// The registry's table of followed paths, made afresh.
///
/// # Safety
/// `l` is the live state, on the game's thread.
pub(crate) unsafe fn open(l: L) {
    l.createtable(0, 0);
    l.setfield(REGISTRY, PATHS);
}

/// A bot's place in the registry's table of followed paths.
pub(crate) struct Slot {
    l: L,
    entindex: c_int,
}

impl Slot {
    /// The place of the bot player whose entity index is `entindex`.
    ///
    /// # Safety
    /// `l` is the live state; what is made of it is used on the game's thread, while it is open.
    pub(crate) unsafe fn of(l: L, entindex: usize) -> Slot {
        Slot {
            l,
            entindex: entindex as c_int,
        }
    }

    /// The same place, to keep the path at `index` of the running Lua function's stack.
    pub(crate) fn holding(self, index: c_int) -> Held {
        Held { slot: self, index }
    }

    /// Sets its place to the value at `index` of the stack, or to nothing.
    fn set(&mut self, index: Option<c_int>) {
        let l = self.l;
        // SAFETY: the state is live and on its own thread (`of`); the stack is left as found.
        unsafe {
            let top = l.gettop();
            l.getfield(REGISTRY, PATHS);
            match index {
                Some(index) => l.pushvalue(index),
                None => l.pushnil(),
            }
            l.rawseti(-2, self.entindex);
            l.settop(top);
        }
    }
}

impl Release for Slot {
    fn release(&mut self) {
        self.set(None);
    }
}

/// A bot's place, and the path on Lua's stack that goes in it.
pub(crate) struct Held {
    slot: Slot,
    index: c_int,
}

impl Release for Held {
    fn release(&mut self) {
        self.slot.release();
    }
}

impl Keeper for Held {
    fn keep(&mut self, _path: usize) {
        self.slot.set(Some(self.index));
    }
}

/// Where the path at `path` ends, or none for one its follower has let go of.
///
/// # Safety
/// `path` is a live PathFollower, as the registry keeps one (`update`), on the game's thread.
unsafe fn end_of(path: usize) -> Option<[f32; 3]> {
    let path = path as *const u8;
    // SAFETY: a PathFollower holds its segments' bytes from FIRST and their count at COUNT
    // (layout.toml's [path]), read here and written by nothing while it is.
    let count = path
        .add(path_segments::COUNT)
        .cast::<i32>()
        .read_unaligned();
    let memory = std::slice::from_raw_parts(path.add(path_segments::FIRST), path_segments::BYTES);
    path_segments::last_point(memory, count)
}

/// The path at `path` given up: its count of segments made none, as `Path::Invalidate` leaves
/// it, so its follower runs no more on it and Lua's `IsValid` answers false until it is computed
/// again.
///
/// # Safety
/// `path` is a live PathFollower the registry keeps (`update`), on the game's thread, not
/// computing.
pub(crate) unsafe fn give_up(path: usize) {
    // SAFETY: a PathFollower's count of segments is the int at COUNT (layout.toml's [path]),
    // held to the binary as every path is read (`path_segments`); nothing reads it meanwhile.
    (path as *mut u8)
        .add(path_segments::COUNT)
        .cast::<i32>()
        .write_unaligned(0);
}

/// What a run of the engine's follower did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Run {
    /// It was not run: the registry no longer keeps that path for the bot, or the build has no
    /// follower to call.
    Refused,
    /// It was, and its path is still under way.
    UnderWay,
    /// It was, on a path let go of before this run, which it left as it was.
    Idle,
    /// It was, and it let its path go, which ended at this point.
    LetGo([f32; 3]),
}

/// The engine's follower run once on `path` for the bot player at `entity`, whose entity index
/// is `entindex`: what that did ([`Run`]).
///
/// # Safety
/// `entity` is a live NextBot player, alive, on the game's thread, the binding open; nothing of
/// the binding's shared state is borrowed: the follower calls back into the bot's components and
/// its behaviour's events, which may run Lua.
pub(crate) unsafe fn update(entindex: usize, path: usize, entity: usize) -> Run {
    let Some(Ok(offset)) = UPDATE.get() else {
        return Run::Refused;
    };
    let l = binding().lua;
    let top = l.gettop();
    l.getfield(REGISTRY, PATHS);
    l.rawgeti(-1, entindex as c_int);
    // the object the registry keeps for this bot, as GMod's own methods read one: asked only of
    // a userdata, so nothing here can raise a Lua error outside a protected call
    let kept = (l.type_of(-1) == TUSERDATA)
        .then(|| path_at(l.gettop()).ok())
        .flatten()
        .filter(|kept| !kept.is_null());
    let ran = kept.is_some_and(|kept| kept as usize == path);
    let mut done = Run::Refused;
    if ran {
        let end = end_of(path);
        // SAFETY: `path` is the PathFollower the registry keeps for this bot, read back from it
        // just now and held on Lua's stack until the call returns, so nothing the call does can
        // have it collected under it. Its vtable's slot at `offset` is PathFollower::Update, as
        // GMod's own Path:Update calls it (`path_follow`), with the player's INextBot, which
        // that method passes it for a player too.
        let run: unsafe extern "C" fn(usize, usize) =
            std::mem::transmute(*(*(path as *const *const u8)).add(*offset).cast::<usize>());
        TIMERS.time(Span::Follow, || run(path, entity + PLAYER_INEXTBOT_OFFSET));
        done = match (end, end_of(path)) {
            (Some(end), None) => Run::LetGo(end),
            (None, None) => Run::Idle,
            _ => Run::UnderWay,
        };
    }
    l.settop(top);
    done
}
