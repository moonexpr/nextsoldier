//! A bot player's measures: what its `ILocomotion` and `IBody` answer the engine of its legs and
//! its hull (how high it steps and jumps, how far it falls, how wide and tall it stands), which
//! the engine's `PathFollower` plans and feels by. The base components answer none of them (a
//! step, a jump and a drop of 0, an NPC's hull and mask), so a path laid for a bot player was
//! laid for another body. They are given once a life, read from the player (`engine.SetBodyMeasures`,
//! which `base_nextbot_player` calls for its class); until then they are a GMod player's.

use std::fmt;

/// `MASK_PLAYERSOLID`: what stops a player (`CONTENTS_SOLID | MOVEABLE | PLAYERCLIP | WINDOW |
/// MONSTER | GRATE`).
pub const MASK_PLAYERSOLID: u32 = 0x0201_400B;

/// Why a set of measures is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeasuresError {
    /// The measure named is not a length above nothing.
    NotALength(&'static str),
    /// It crouches taller than it stands.
    CrouchAboveStand,
    /// Its solid mask names no contents.
    NoMask,
}

impl fmt::Display for MeasuresError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MeasuresError::NotALength(name) => write!(f, "{name} is not a length above 0"),
            MeasuresError::CrouchAboveStand => write!(f, "crouchHeight is above standHeight"),
            MeasuresError::NoMask => write!(f, "solidMask names no contents"),
        }
    }
}

impl std::error::Error for MeasuresError {}

/// The measures as they come from outside, unchecked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RawMeasures {
    /// The highest step it walks up.
    pub step_height: f32,
    /// The highest ledge it jumps onto.
    pub max_jump_height: f32,
    /// The deepest drop its paths take.
    pub death_drop_height: f32,
    /// Its hull's width.
    pub hull_width: f32,
    /// Its hull's height standing.
    pub stand_height: f32,
    /// Its hull's height crouched.
    pub crouch_height: f32,
    /// What stops it (a contents mask).
    pub solid_mask: u32,
    /// Whether it jumps up to ledges.
    pub climbs: bool,
    /// Whether it jumps across gaps.
    pub jumps_gaps: bool,
}

/// A bot player's measures, each a length above nothing: see the module.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measures(RawMeasures);

impl Measures {
    /// A GMod player's: the SDK's `PlayerLocomotion` (a step of 18, a jump of 57, a drop of 200)
    /// and GMod's default hulls (32 wide, 72 standing, 36 crouched).
    pub const PLAYER: Measures = Measures(RawMeasures {
        step_height: 18.0,
        max_jump_height: 57.0,
        death_drop_height: 200.0,
        hull_width: 32.0,
        stand_height: 72.0,
        crouch_height: 36.0,
        solid_mask: MASK_PLAYERSOLID,
        climbs: true,
        jumps_gaps: true,
    });

    /// These measures, or why they are none.
    pub fn new(raw: RawMeasures) -> Result<Measures, MeasuresError> {
        let lengths = [
            ("stepHeight", raw.step_height),
            ("maxJumpHeight", raw.max_jump_height),
            ("deathDropHeight", raw.death_drop_height),
            ("hullWidth", raw.hull_width),
            ("standHeight", raw.stand_height),
            ("crouchHeight", raw.crouch_height),
        ];
        for (name, length) in lengths {
            if !(length.is_finite() && length > 0.0) {
                return Err(MeasuresError::NotALength(name));
            }
        }
        if raw.crouch_height > raw.stand_height {
            return Err(MeasuresError::CrouchAboveStand);
        }
        if raw.solid_mask == 0 {
            return Err(MeasuresError::NoMask);
        }
        Ok(Measures(raw))
    }

    /// The highest step it walks up.
    pub fn step_height(&self) -> f32 {
        self.0.step_height
    }

    /// The highest ledge it jumps onto.
    pub fn max_jump_height(&self) -> f32 {
        self.0.max_jump_height
    }

    /// The deepest drop its paths take.
    pub fn death_drop_height(&self) -> f32 {
        self.0.death_drop_height
    }

    /// Its hull's width.
    pub fn hull_width(&self) -> f32 {
        self.0.hull_width
    }

    /// Its hull's height standing.
    pub fn stand_height(&self) -> f32 {
        self.0.stand_height
    }

    /// Its hull's height crouched.
    pub fn crouch_height(&self) -> f32 {
        self.0.crouch_height
    }

    /// What stops it.
    pub fn solid_mask(&self) -> u32 {
        self.0.solid_mask
    }

    /// Whether it jumps up to ledges.
    pub fn climbs(&self) -> bool {
        self.0.climbs
    }

    /// Whether it jumps across gaps.
    pub fn jumps_gaps(&self) -> bool {
        self.0.jumps_gaps
    }
}

impl Default for Measures {
    fn default() -> Measures {
        Measures::PLAYER
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw() -> RawMeasures {
        Measures::PLAYER.0
    }

    #[test]
    fn test_new_takes_a_players_own() {
        assert_eq!(Measures::new(raw()), Ok(Measures::PLAYER));
    }

    #[test]
    fn test_new_refuses_a_measure_that_is_nothing_or_no_number() {
        let cases = [
            RawMeasures {
                step_height: 0.0,
                ..raw()
            },
            RawMeasures {
                max_jump_height: -1.0,
                ..raw()
            },
            RawMeasures {
                death_drop_height: f32::NAN,
                ..raw()
            },
            RawMeasures {
                hull_width: f32::INFINITY,
                ..raw()
            },
            RawMeasures {
                stand_height: 0.0,
                ..raw()
            },
            RawMeasures {
                crouch_height: -3.0,
                ..raw()
            },
        ];
        let names = [
            "stepHeight",
            "maxJumpHeight",
            "deathDropHeight",
            "hullWidth",
            "standHeight",
            "crouchHeight",
        ];
        for (case, name) in cases.into_iter().zip(names) {
            assert_eq!(Measures::new(case), Err(MeasuresError::NotALength(name)));
        }
    }

    #[test]
    fn test_new_refuses_a_crouch_taller_than_it_stands_and_an_empty_mask() {
        let tall = RawMeasures {
            crouch_height: 80.0,
            ..raw()
        };
        assert_eq!(Measures::new(tall), Err(MeasuresError::CrouchAboveStand));
        let unstopped = RawMeasures {
            solid_mask: 0,
            ..raw()
        };
        assert_eq!(Measures::new(unstopped), Err(MeasuresError::NoMask));
    }

    #[test]
    fn test_error_names_the_field_as_lua_gives_it() {
        let why = MeasuresError::NotALength("hullWidth").to_string();
        assert_eq!(why, "hullWidth is not a length above 0");
    }
}
