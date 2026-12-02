//! A bot player's `IBody`, as far as a driven soldier needs it: its posture. GMod's bot player
//! has the base `IBody`, whose `IsActualPosture` answers true whatever it is asked, and the
//! player's `PhysicsSimulate` presses `IN_DUCK` whenever `IsActualPosture(CROUCH)` answers
//! true: so with the base's a bot player always crouches. Answered here, it crouches when its
//! drive ducks and stands otherwise.

use crate::nb_player::component::Body;
use std::cell::Cell;

/// `PostureType`'s STAND (NextBotBodyInterface.h).
pub const STAND: i32 = 0;
/// `PostureType`'s CROUCH.
pub const CROUCH: i32 = 1;

/// What a driven soldier's body answers: `IsActualPosture`, standing or crouched as its drive
/// says.
#[derive(Debug, Default)]
pub struct PlayerPosture {
    crouched: Cell<bool>,
}

impl PlayerPosture {
    /// A body standing.
    pub fn new() -> PlayerPosture {
        PlayerPosture::default()
    }

    /// Crouched or not, from this tick on.
    pub fn set_crouched(&self, crouched: bool) {
        self.crouched.set(crouched);
    }
}

impl Body for PlayerPosture {
    fn answers(&self, name: &str) -> bool {
        name == "IsActualPosture"
    }

    fn is_actual_posture(&self, posture: i32) -> Option<bool> {
        let actual = if self.crouched.get() { CROUCH } else { STAND };
        Some(posture == actual)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nb_player::component::{Actor, Call, Reply};
    use std::rc::Rc;

    /// IBody's slot of IsActualPosture, as the binary's PhysicsSimulate calls it.
    const IS_ACTUAL_POSTURE: usize = 68;

    #[test]
    fn test_player_posture_stands_until_crouched_and_answers_nothing_else() {
        let body = Rc::new(PlayerPosture::new());
        let actor = Actor::Body(body.clone());
        assert!(actor.answers("IsActualPosture"));
        assert!(!actor.answers("GetActualPosture") && !actor.answers("AimHeadTowards"));
        let asked = |posture| actor.dispatch(IS_ACTUAL_POSTURE, Call::Int(posture));
        assert_eq!(asked(STAND), Some(Reply::Bool(true)), "standing");
        assert_eq!(asked(CROUCH), Some(Reply::Bool(false)), "so no IN_DUCK");
        body.set_crouched(true);
        assert_eq!(asked(CROUCH), Some(Reply::Bool(true)), "crouched");
        assert_eq!(asked(STAND), Some(Reply::Bool(false)));
        assert_eq!(asked(2), Some(Reply::Bool(false)), "never sitting");
    }
}
