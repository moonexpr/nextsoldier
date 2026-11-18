//! CTFBotScenarioMonitor (tf_bot_scenario_monitor.cpp), native, on the scenario registry
//! it reads directly (`scenarios.rs`). It runs what the chosen scenario names, starting
//! over when the choice changes, and suspends all of that for its interrupts: TF2's
//! "I've picked up the flag". What it runs and what its interrupts ask stay Lua.
//!
//! The choice (its `context(me)`, then each candidate's `active`, all Lua) is made again
//! only every `rechoose` seconds (ARCHITECTURE §8.3), its first wait phased by the action's
//! id so a wave does not choose on one tick; its interrupts are asked every update, as a
//! flag picked up must be heard at once.

/// What its Update does, in TF2's order.
#[derive(Debug, PartialEq)]
pub enum Step {
    /// The scenario chosen is no longer the one it started with.
    StartOver,
    /// Go on to its interrupts.
    Interrupts,
}

/// `was` and `now`: places in the compiled structure. No choice now (nothing active)
/// keeps what it runs.
pub fn step(was: Option<u32>, now: Option<u32>) -> Step {
    if now.is_some() && now != was {
        Step::StartOver
    } else {
        Step::Interrupts
    }
}

/// Seconds between choices when its config names none.
pub const RECHOOSE: f32 = 1.0;
/// How many phases a first wait is spread over.
const PHASES: u32 = 8;

/// What the action's state holds: the place it chose (none: 0), in its low half, and the
/// seconds until it chooses again, an `f32`, in its high half.
pub fn encode(place: Option<u32>, wait: f32) -> u64 {
    let place = place.map_or(0, |p| p as u64 + 1) & 0xFFFF_FFFF;
    place | (wait.to_bits() as u64) << 32
}

/// The place and the wait an action's state holds.
pub fn decode(state: u64) -> (Option<u32>, f32) {
    let place = (state & 0xFFFF_FFFF).checked_sub(1).map(|p| p as u32);
    (place, f32::from_bits((state >> 32) as u32))
}

/// After an update `interval` long: whether it chooses now, and its wait after.
pub fn due(wait: f32, interval: f32, rechoose: f32) -> (bool, f32) {
    let left = wait - interval;
    if left <= 0.0 {
        (true, rechoose)
    } else {
        (false, left)
    }
}

/// The first wait of the monitor with action id `id`: a whole wait and a phase of one, so
/// monitors started together choose on different updates.
pub fn first_wait(id: u32, rechoose: f32) -> f32 {
    rechoose * (1.0 + (id % PHASES) as f32 / PHASES as f32)
}

#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) use hooks::KIND;

#[cfg(all(windows, target_arch = "x86_64"))]
mod hooks {
    use super::{decode, due, encode, first_wait, step, Step, RECHOOSE};
    use crate::engine::{self, Kind};
    use crate::layout::*;
    use crate::outcome::{Made, Outcome, Reason};
    use crate::scenarios_bind::{self, CompiledData};
    use foundation::lua::{api, raise_where, string_at, L, TFUNCTION, TNUMBER, TTABLE};
    use foundation::userdata;
    use std::ffi::{c_int, c_void, CStr};
    use std::ptr::null_mut;

    const NAME: &CStr = c"ScenarioMonitor";

    pub(crate) const KIND: Kind = Kind {
        name: NAME,
        slots,
        init,
        constructor,
    };

    fn slots() -> Vec<(usize, usize)> {
        vec![
            (UPDATE, update as *const () as usize),
            (INITIAL_CONTAINED, initial_contained as *const () as usize),
        ]
    }

    /// The seconds between its choices: its config's `rechoose`, else RECHOOSE.
    unsafe fn rechoose(this: *mut LuaAction) -> f32 {
        engine::with_config(this, |l| {
            let api = api();
            (api.getfield)(l, -1, c"rechoose".as_ptr());
            let given = (api.tonumber)(l, -1) as f32;
            if (api.type_of)(l, -1) == TNUMBER && given > 0.0 {
                given
            } else {
                RECHOOSE
            }
        })
    }

    /// Chosen when it starts (InitialContainedAction).
    unsafe fn init(_l: L, _config: c_int) -> u64 {
        0
    }

    /// engine.ScenarioMonitor{ scenarios, context, behaviors, sides, interrupts } -> the
    /// monitor, as a TacticalMonitor's `scenario`: `scenarios` a compiled
    /// wartactics.scenarios, `context(me)` what it chooses by, `behaviors` name -> a
    /// function of the soldier making what a scenario's monitor names, `sides(me)` what
    /// it runs for a scenario naming none, `interrupts` a list, in order, of
    /// { when(me), action(me), reason }, and `rechoose`, the seconds between its choices
    /// (RECHOOSE when none).
    unsafe extern "C-unwind" fn constructor(l: L) -> c_int {
        let api = api();
        (api.settop)(l, 1);
        (api.checktype)(l, 1, TTABLE);
        (api.getfield)(l, 1, c"scenarios".as_ptr());
        userdata::check::<CompiledData>(l, -1);
        (api.getfield)(l, 1, c"context".as_ptr());
        if (api.type_of)(l, -1) != TFUNCTION {
            raise_where(
                l,
                "ScenarioMonitor needs context(me), what it chooses by".into(),
            );
        }
        (api.settop)(l, 1);
        engine::mark_config(l, NAME);
        1
    }

    /// choose(config, me) -> the place of the entry active for context(me), or nil: a C
    /// function, so that what it calls of Lua runs protected.
    unsafe extern "C-unwind" fn choose(l: L) -> c_int {
        let api = api();
        (api.settop)(l, 2);
        (api.getfield)(l, 1, c"scenarios".as_ptr());
        let compiled = (api.gettop)(l);
        (api.getfield)(l, 1, c"context".as_ptr());
        (api.pushvalue)(l, 2);
        (api.call)(l, 1, 1);
        match scenarios_bind::choose(l, compiled, -1) {
            Some(place) => (api.pushnumber)(l, place as f64),
            None => (api.pushnil)(l),
        }
        1
    }

    /// Its rechoose, read only on the update that chooses: none of its config is read between.
    unsafe fn rechoose_when(this: *mut LuaAction, wait: f32, interval: f32) -> f32 {
        if wait - interval <= 0.0 {
            rechoose(this)
        } else {
            RECHOOSE
        }
    }

    /// The place chosen now; nil and a failure alike are none.
    unsafe fn chosen(this: *mut LuaAction) -> Option<u32> {
        engine::with_config(this, |l| {
            let api = api();
            let config = (api.gettop)(l);
            (api.pushcclosure)(l, choose, 0);
            let called = engine::call_with_config(l, this, config);
            (called && (api.type_of)(l, -1) == TNUMBER).then(|| (api.tonumber)(l, -1) as u32)
        })
    }

    /// What the entry at `place` runs: the behaviour its monitor names, else the sides.
    unsafe extern "win64" fn initial_contained(
        this: *mut LuaAction,
        _me: *mut c_void,
    ) -> *mut Action {
        engine::guarded(
            "ScenarioMonitor initial_contained",
            || initial_contained_body(this, _me),
            null_mut,
        )
    }

    unsafe fn initial_contained_body(this: *mut LuaAction, _me: *mut c_void) -> *mut Action {
        let place = chosen(this);
        engine::tail(this).state = encode(place, first_wait(engine::tail(this).id, rechoose(this)));
        engine::with_config(this, |l| {
            let api = api();
            let config = (api.gettop)(l);
            if let Some(place) = place {
                (api.getfield)(l, config, c"scenarios".as_ptr());
                let compiled = (api.gettop)(l);
                scenarios_bind::push_monitor(l, compiled, place);
                if string_at(l, -1).is_some() {
                    let monitor = (api.gettop)(l);
                    (api.getfield)(l, config, c"behaviors".as_ptr());
                    if (api.type_of)(l, -1) == TTABLE {
                        (api.pushvalue)(l, monitor);
                        (api.rawget)(l, -2);
                        return engine::made_by(l, this);
                    }
                    return null_mut();
                }
            }
            (api.getfield)(l, config, c"sides".as_ptr());
            engine::made_by(l, this)
        })
    }

    /// The first interrupt whose `when` holds: its action, and its reason.
    unsafe fn interrupted(this: *mut LuaAction) -> Option<(Made, Reason)> {
        engine::with_config(this, |l| {
            let api = api();
            (api.getfield)(l, -1, c"interrupts".as_ptr());
            let list = (api.gettop)(l);
            if (api.type_of)(l, list) != TTABLE {
                return None;
            }
            let mut i = 1;
            loop {
                (api.settop)(l, list);
                (api.rawgeti)(l, list, i);
                let interrupt = (api.gettop)(l);
                if (api.type_of)(l, interrupt) != TTABLE {
                    return None;
                }
                (api.getfield)(l, interrupt, c"when".as_ptr());
                if engine::call_with_me(l, this, |_| 0) && (api.toboolean)(l, -1) != 0 {
                    (api.getfield)(l, interrupt, c"action".as_ptr());
                    let made = Made::new(engine::made_by(l, this))?;
                    (api.getfield)(l, interrupt, c"reason".as_ptr());
                    let reason = string_at(l, -1).map_or(Reason::NONE, engine::interned);
                    return Some((made, reason));
                }
                i += 1;
            }
        })
    }

    unsafe extern "win64" fn update(
        this: *mut LuaAction,
        ret: *mut ActionResult,
        _me: *mut u8,
        interval: f32,
    ) -> *mut ActionResult {
        engine::guarded(
            "ScenarioMonitor update",
            || update_body(this, ret, _me, interval),
            || {
                ret.write(Outcome::Continue.action_result());
                ret
            },
        )
    }

    unsafe fn update_body(
        this: *mut LuaAction,
        ret: *mut ActionResult,
        _me: *mut u8,
        interval: f32,
    ) -> *mut ActionResult {
        let (was, wait) = decode(engine::tail(this).state);
        let (choose, wait) = due(wait, interval, rechoose_when(this, wait, interval));
        // between choices, what it chose stands: only its interrupts are asked
        let now = if choose { chosen(this) } else { was };
        engine::tail(this).state = encode(was, wait);
        let outcome = match step(was, now) {
            Step::StartOver => Made::new(engine::same_again(this))
                .map_or(Outcome::Continue, |made| {
                    Outcome::ChangeTo(made, Reason::of(c"scenario changed"))
                }),
            Step::Interrupts => interrupted(this).map_or(Outcome::Continue, |(made, reason)| {
                Outcome::SuspendFor(made, reason)
            }),
        };
        ret.write(outcome.action_result());
        ret
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_choice_changing_starts_it_over() {
        assert_eq!(step(Some(1), Some(2)), Step::StartOver);
        assert_eq!(
            step(None, Some(0)),
            Step::StartOver,
            "nothing chosen before"
        );
    }

    #[test]
    fn the_same_choice_goes_on_to_its_interrupts() {
        assert_eq!(step(Some(2), Some(2)), Step::Interrupts);
    }

    #[test]
    fn nothing_chosen_now_keeps_what_it_runs() {
        assert_eq!(step(Some(2), None), Step::Interrupts);
        assert_eq!(step(None, None), Step::Interrupts);
    }

    #[test]
    fn a_place_survives_the_state_it_is_kept_in() {
        assert_eq!(decode(encode(Some(0), 0.0)).0, Some(0));
        assert_eq!(decode(encode(Some(7), 0.0)).0, Some(7));
        assert_eq!(decode(encode(None, 0.0)).0, None);
    }

    #[test]
    fn test_encode_keeps_the_wait_beside_the_place() {
        assert_eq!(decode(encode(Some(3), 0.75)), (Some(3), 0.75));
        assert_eq!(decode(encode(None, 1.5)), (None, 1.5));
        assert_eq!(
            decode(0),
            (None, 0.0),
            "a fresh action's state chooses at once"
        );
    }

    #[test]
    fn test_due_chooses_once_its_wait_is_out() {
        assert_eq!(due(1.0, 0.1, 1.0), (false, 0.9));
        assert_eq!(due(0.1, 0.1, 1.0), (true, 1.0), "out exactly");
        assert_eq!(
            due(0.05, 0.1, 2.0),
            (true, 2.0),
            "a wait passed starts again whole"
        );
    }

    #[test]
    fn test_due_at_the_engines_rate_chooses_about_once_a_rechoose() {
        let (mut wait, mut chose) = (RECHOOSE, 0);
        for _ in 0..90 {
            let (now, left) = due(wait, 0.1, RECHOOSE);
            wait = left;
            chose += now as u32;
        }
        assert!(
            (8..=9).contains(&chose),
            "9 s at 0.1 s updates: {chose} choices, was 90"
        );
    }

    #[test]
    fn test_first_wait_spreads_a_wave_over_its_phases() {
        let waits: Vec<f32> = (0..8).map(|id| first_wait(id, 1.0)).collect();
        assert_eq!(waits[0], 1.0);
        assert!(waits.windows(2).all(|w| w[0] < w[1]), "{waits:?}");
        assert_eq!(first_wait(8, 1.0), 1.0, "the phases come round");
    }
}
