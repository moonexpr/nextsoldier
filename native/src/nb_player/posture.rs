//! A bot player's `IBody`, as far as a soldier whose VInputs are dispatched needs it: its posture
//! and its hull. GMod's bot player has the base `IBody`, whose `IsActualPosture` answers true
//! whatever it is asked, and the player's `PhysicsSimulate` presses `IN_DUCK` whenever
//! `IsActualPosture(CROUCH)` answers true: so with the base's a bot player always crouches.
//! Answered here, it crouches when its VInputs duck and stands otherwise.
//!
//! The base's hull is an NPC's (26 wide, 68 tall, stopped by `MASK_NPCSOLID`), which the
//! engine's `PathFollower` feels ahead with and the path's drops are laid for: a player's own
//! (the SDK's `PlayerBody`: `GetHullWidth`, `GetHullHeight`, `GetStandHullHeight`,
//! `GetCrouchHullHeight`, `GetSolidMask`) is answered from its [`Measures`].

use crate::nb_player::component::Body;
use crate::nb_player::measures::Measures;
use std::cell::Cell;

/// `PostureType`'s STAND (NextBotBodyInterface.h).
pub const STAND: i32 = 0;
/// `PostureType`'s CROUCH.
pub const CROUCH: i32 = 1;

/// The slots it answers: every other is the plain `IBody`'s.
const OWN: [&str; 6] = [
    "IsActualPosture",
    "GetHullWidth",
    "GetHullHeight",
    "GetStandHullHeight",
    "GetCrouchHullHeight",
    "GetSolidMask",
];

/// What the body of a soldier whose VInputs are dispatched answers: `IsActualPosture`, standing
/// or crouched as its VInputs say, and its hull.
#[derive(Debug, Default)]
pub struct PlayerPosture {
    crouched: Cell<bool>,
    measures: Cell<Measures>,
}

impl PlayerPosture {
    /// A body of these measures, standing.
    pub fn new(measures: Measures) -> PlayerPosture {
        PlayerPosture {
            crouched: Cell::new(false),
            measures: Cell::new(measures),
        }
    }

    /// Its measures from now on.
    pub fn set_measures(&self, measures: Measures) {
        self.measures.set(measures);
    }

    /// Its measures.
    pub fn measures(&self) -> Measures {
        self.measures.get()
    }

    /// How tall it stands.
    pub fn stand_height(&self) -> f32 {
        self.measures.get().stand_height()
    }

    /// Crouched or not, from this tick on.
    pub fn set_crouched(&self, crouched: bool) {
        self.crouched.set(crouched);
    }
}

impl Body for PlayerPosture {
    fn answers(&self, name: &str) -> bool {
        OWN.contains(&name)
    }

    fn hull_width(&self) -> Option<f32> {
        Some(self.measures.get().hull_width())
    }

    /// As the SDK's `PlayerBody`: its crouched height while it crouches.
    fn hull_height(&self) -> Option<f32> {
        let measures = self.measures.get();
        Some(if self.crouched.get() {
            measures.crouch_height()
        } else {
            measures.stand_height()
        })
    }

    fn stand_hull_height(&self) -> Option<f32> {
        Some(self.measures.get().stand_height())
    }

    fn crouch_hull_height(&self) -> Option<f32> {
        Some(self.measures.get().crouch_height())
    }

    fn solid_mask(&self) -> Option<i32> {
        Some(self.measures.get().solid_mask() as i32)
    }

    fn is_actual_posture(&self, posture: i32) -> Option<bool> {
        let actual = if self.crouched.get() { CROUCH } else { STAND };
        Some(posture == actual)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nb_player::component::{Call, Implementation, Reply};
    use std::rc::Rc;

    /// IBody's slot of IsActualPosture, as the binary's PhysicsSimulate calls it.
    const IS_ACTUAL_POSTURE: usize = 68;

    #[test]
    fn test_player_posture_answers_its_hull_from_its_measures() {
        let body = Rc::new(PlayerPosture::new(Measures::PLAYER));
        let implementation = Implementation::Body(body.clone());
        let asked = |slot| implementation.dispatch(slot, Call::Nothing);
        assert_eq!(asked(74), Some(Reply::Float(32.0)), "GetHullWidth");
        assert_eq!(
            asked(75),
            Some(Reply::Float(72.0)),
            "GetHullHeight, standing"
        );
        assert_eq!(asked(76), Some(Reply::Float(72.0)), "GetStandHullHeight");
        assert_eq!(asked(77), Some(Reply::Float(36.0)), "GetCrouchHullHeight");
        assert_eq!(asked(80), Some(Reply::Int(0x0201_400B)), "GetSolidMask");
        body.set_crouched(true);
        assert_eq!(
            asked(75),
            Some(Reply::Float(36.0)),
            "GetHullHeight, crouched"
        );
    }

    #[test]
    fn test_player_posture_stands_until_crouched_and_answers_no_other_posture() {
        let body = Rc::new(PlayerPosture::new(Measures::PLAYER));
        let implementation = Implementation::Body(body.clone());
        assert!(implementation.answers("IsActualPosture"));
        assert!(
            !implementation.answers("GetActualPosture")
                && !implementation.answers("AimHeadTowards")
        );
        let asked = |posture| implementation.dispatch(IS_ACTUAL_POSTURE, Call::Int(posture));
        assert_eq!(asked(STAND), Some(Reply::Bool(true)), "standing");
        assert_eq!(asked(CROUCH), Some(Reply::Bool(false)), "so no IN_DUCK");
        body.set_crouched(true);
        assert_eq!(asked(CROUCH), Some(Reply::Bool(true)), "crouched");
        assert_eq!(asked(STAND), Some(Reply::Bool(false)));
        assert_eq!(asked(2), Some(Reply::Bool(false)), "never sitting");
    }
}
