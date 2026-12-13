//! EventProbe: an act that answers every hook and only notes which it heard, for a live run
//! that checks each hook's slot is the event it is named for (`.workbench/bin/run_srcds_smoke.sh`).
//! Built only with the `probe` feature: no shipped binary has it.

use crate::nb_intention::act::{Act, Answer, Decision, Hindrance, Hook, MoveFailure, Response};
use crate::utils::types::{ActionRef, Entity, Vector};
use nextbot2_api::memory::action_layout::HOOKS;
use std::convert::Infallible;
use std::ffi::CStr;

/// Where the probe notes what it heard.
pub trait ProbePort {
    fn heard(&mut self, hook: &str);
}

/// The probe. It makes nothing, keeps nothing, and answers each hook as the engine's own
/// Action would.
pub struct EventProbe;

/// Each responder: notes its hook's name, and sustains.
macro_rules! noted {
    ($( fn $method:ident ( $($arg:ident : $ty:ty),* ) => $name:literal; )*) => {$(
        fn $method(_: (), port: &mut Self::Port, $($arg: $ty),*) -> ((), Response<Infallible>) {
            let _ = ($($arg),*);
            port.heard($name);
            ((), Response::sustain())
        }
    )*};
}

impl Act for EventProbe {
    const NAME: &'static CStr = c"EventProbe";
    const HOOKS: &'static [Hook] = &HOOKS;
    type Port = dyn ProbePort;
    type State = ();
    type Make = Infallible;

    fn initial(port: &mut Self::Port) -> ((), Option<Infallible>) {
        port.heard("InitialContainedAction");
        ((), None)
    }

    fn on_start(_: (), port: &mut Self::Port, _: Option<ActionRef>) -> ((), Decision<Infallible>) {
        port.heard("OnStart");
        ((), Decision::Continue)
    }

    fn update(_: (), port: &mut Self::Port, _: f32) -> ((), Decision<Infallible>) {
        port.heard("Update");
        ((), Decision::Continue)
    }

    fn on_end(_: (), port: &mut Self::Port, _: Option<ActionRef>) {
        port.heard("OnEnd");
    }

    fn on_suspend(
        _: (),
        port: &mut Self::Port,
        _: Option<ActionRef>,
    ) -> ((), Decision<Infallible>) {
        port.heard("OnSuspend");
        ((), Decision::Continue)
    }

    fn on_resume(_: (), port: &mut Self::Port, _: Option<ActionRef>) -> ((), Decision<Infallible>) {
        port.heard("OnResume");
        ((), Decision::Continue)
    }

    noted! {
        fn on_leave_ground(ground: Option<Entity>) => "OnLeaveGround";
        fn on_land_on_ground(ground: Option<Entity>) => "OnLandOnGround";
        fn on_contact(other: Option<Entity>) => "OnContact";
        fn on_move_to_success() => "OnMoveToSuccess";
        fn on_move_to_failure(reason: MoveFailure) => "OnMoveToFailure";
        fn on_stuck() => "OnStuck";
        fn on_un_stuck() => "OnUnStuck";
        fn on_ignite() => "OnIgnite";
        fn on_injured() => "OnInjured";
        fn on_killed() => "OnKilled";
        fn on_other_killed(victim: Option<Entity>) => "OnOtherKilled";
        fn on_sight(subject: Option<Entity>) => "OnSight";
        fn on_lost_sight(subject: Option<Entity>) => "OnLostSight";
        fn on_sound(source: Option<Entity>, at: Vector) => "OnSound";
        fn on_weapon_fired(shooter: Option<Entity>, weapon: Option<Entity>) => "OnWeaponFired";
        fn on_nav_area_changed() => "OnNavAreaChanged";
        fn on_pick_up(item: Option<Entity>, giver: Option<Entity>) => "OnPickUp";
        fn on_drop(item: Option<Entity>) => "OnDrop";
        fn on_command_string(command: &CStr) => "OnCommandString";
    }

    fn should_hurry(_: (), port: &mut Self::Port) -> Answer {
        port.heard("ShouldHurry");
        Answer::Undefined
    }

    fn should_retreat(_: (), port: &mut Self::Port) -> Answer {
        port.heard("ShouldRetreat");
        Answer::Undefined
    }

    fn is_hindrance(_: (), port: &mut Self::Port, _: Hindrance) -> Answer {
        port.heard("IsHindrance");
        Answer::Undefined
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Notes(Vec<String>);

    impl ProbePort for Notes {
        fn heard(&mut self, hook: &str) {
            self.0.push(hook.to_owned());
        }
    }

    /// The name the engine knows each hook by, as `Hook`'s variants are named.
    fn engine_name(hook: Hook) -> String {
        match hook {
            Hook::InitialContained => "InitialContainedAction".into(),
            other => format!("{other:?}"),
        }
    }

    #[test]
    fn test_event_probe_answers_every_hook() {
        assert_eq!(EventProbe::HOOKS, &HOOKS);
    }

    #[test]
    fn test_event_probe_notes_each_hook_by_its_own_name() {
        let (n, e, v) = (&mut Notes::default(), None, Vector([0.0; 3]));
        EventProbe::initial(n);
        EventProbe::on_start((), n, None);
        EventProbe::update((), n, 0.1);
        EventProbe::on_end((), n, None);
        EventProbe::on_suspend((), n, None);
        EventProbe::on_resume((), n, None);
        EventProbe::on_leave_ground((), n, e);
        EventProbe::on_land_on_ground((), n, e);
        EventProbe::on_contact((), n, e);
        EventProbe::on_move_to_success((), n);
        EventProbe::on_move_to_failure((), n, MoveFailure::Stuck);
        EventProbe::on_stuck((), n);
        EventProbe::on_un_stuck((), n);
        EventProbe::on_ignite((), n);
        EventProbe::on_injured((), n);
        EventProbe::on_killed((), n);
        EventProbe::on_other_killed((), n, e);
        EventProbe::on_sight((), n, e);
        EventProbe::on_lost_sight((), n, e);
        EventProbe::on_sound((), n, e, v);
        EventProbe::on_weapon_fired((), n, e, e);
        EventProbe::on_nav_area_changed((), n);
        EventProbe::on_pick_up((), n, e, e);
        EventProbe::on_drop((), n, e);
        EventProbe::on_command_string((), n, c"go");
        EventProbe::should_hurry((), n);
        EventProbe::should_retreat((), n);
        EventProbe::is_hindrance((), n, Hindrance::Any);
        let expected: Vec<String> = HOOKS.iter().map(|h| engine_name(*h)).collect();
        assert_eq!(
            n.0, expected,
            "one note a hook, in Hook's order, each its own name"
        );
    }
}
