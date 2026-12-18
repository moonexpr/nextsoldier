//! A bot player's climb of a nav ladder, as the SDK's `PlayerLocomotion` makes one
//! (`NextBotPlayerLocomotion.cpp`: `ClimbLadder`, `DescendLadder` and `TraverseLadder`'s states),
//! in plain values: each tick, where its feet and eyes are and whether the game holds it on a
//! ladder (`MOVETYPE_LADDER`) become where it goes, where it looks and whether it jumps, which its
//! VInputs turn into keys. GMod's player movement does the climbing: pushed into the ladder's face
//! it goes up, pulled away it goes down, and its jump key takes it off.
//!
//! Up: it walks to the ladder's foot, facing it, until the game holds it on the ladder; it looks up
//! the ladder and pushes into it until its feet pass the top; it walks onto the top toward where it
//! dismounts, looking level, jumping off forward while the game still holds it on the ladder there
//! (a ceiling over the top, as a vent's, stops the climb before the ladder lets it go). Down: it
//! walks over the top, looking down over it, until the game holds it on the ladder (GMod's movement
//! takes a player onto a ladder only along where it looks, so one walking level off the top falls
//! past it); it looks down and away and pushes that way until its feet are a step over the bottom;
//! it jumps off.
//! Where its feet stand already at the end it is sent to, it dismounts at once; a climb whose
//! ladder lets go of it on the way is over. A dismount lasts [`DISMOUNT_TIME`] at most.
//!
//! Not the SDK's: its descent's last step is a jump, where the SDK sets the player's move type to
//! a walk outright, and its dismount at the top ends within [`DISMOUNT_TOLERANCE`] of where it was
//! sent, the SDK's asking the area its feet last stood in as well; its approach to the top looks
//! down over it, where the SDK's faces its goal level. Its dismount at the top presses jump with
//! forward while the game holds it on the ladder, where the SDK's only walks toward its goal, and
//! looks level, where the SDK's looks up toward it: HL2's ladders let go of a player only on its
//! jump key, and take back one pressing forward within reach while it looks along the ladder
//! (`CheckLadderAutoMountCone`), so a bot looking up was put back on at each jump until its
//! [`DISMOUNT_TIME`] ran out.

use crate::memory::layout::{MOVETYPE_LADDER, MOVETYPE_NONE};
use crate::nb_locomotion::path_segments::LadderLeg;
use crate::nb_player::component::Vector;

/// Where a `CNavLadder` keeps its top and bottom (`m_top`, `m_bottom`): the SDK's first two
/// fields, a vector each. Its length follows them at [`LADDER_LENGTH`], where GMod's own path cost
/// reads it in both builds (`path_compute`'s `ladder_length`, held to each binary by its tests,
/// and to the running one as the engine is bound: where it differs, no path is followed): so
/// nothing else stands before them.
pub const LADDER_TOP: usize = 0;
/// See [`LADDER_TOP`].
pub const LADDER_BOTTOM: usize = 12;
/// `CNavLadder::m_length`, right after its bottom.
pub const LADDER_LENGTH: usize = LADDER_BOTTOM + 12;

/// How long a dismount may take, in seconds (the SDK's `m_ladderTimer`).
pub const DISMOUNT_TIME: f64 = 2.0;
/// How near where it dismounts to across the ground its dismount at the top is done.
pub const DISMOUNT_TOLERANCE: f32 = 10.0;
/// How near the point its path laid for a ladder, across the ground, a bot player sets out on the
/// climb itself where the engine's follower named no ladder. GMod's follower takes that point,
/// [`LAID_OUT`] from the ladder, as reached within its goal tolerance (25) before the ladder's
/// end is within `nb_ladder_align_range` (50), so it goes on to the next point without asking
/// `ClimbLadder` or `DescendLadder` (the probe's ladder up, 2026-12-17).
pub const MOUNT_REACH: f32 = 32.0;
/// How far ahead it is sent and looks along the ladder.
const AHEAD: f32 = 100.0;
/// How near the top it steps on its way down without turning (the SDK's `veryClose`).
const VERY_CLOSE: f32 = 10.0;
/// How far up (or down) it looks for every unit into (or out of) the ladder's face.
const STEEP: f32 = 2.0;
/// How far out from the ladder a path lays its point, in half a body's widths: the SDK's
/// `Path::Compute`, `ladder->GetNormal() * 2.0f * HalfHumanWidth`.
const LAID_OUT: f32 = 32.0;

/// Which way a ladder is climbed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// From its bottom to its top (`ClimbLadder`).
    Up,
    /// From its top to its bottom (`DescendLadder`).
    Down,
}

/// A nav ladder as a climb needs it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ladder {
    /// Its top, on its face (`CNavLadder::m_top`).
    pub top: Vector,
    /// Its bottom (`m_bottom`).
    pub bottom: Vector,
    /// Out of its face across the ground, of length 1: the side it is climbed from.
    pub normal: [f32; 2],
    /// Where it is left for: the point its path goes on to.
    pub dismount: Vector,
    /// Whether the area it is left for at its top is one a body crouches in (`NAV_MESH_CROUCH`):
    /// the climb crouches from the moment the ladder holds it until it has dismounted there.
    pub crouch_top: bool,
}

fn flat(from: Vector, to: Vector) -> [f32; 2] {
    [to.0[0] - from.0[0], to.0[1] - from.0[1]]
}

fn unit(v: [f32; 2]) -> Option<([f32; 2], f32)> {
    let length = v[0].hypot(v[1]);
    (length > f32::EPSILON).then(|| ([v[0] / length, v[1] / length], length))
}

fn ahead(from: Vector, across: [f32; 2], up: f32) -> Vector {
    Vector([
        from.0[0] + AHEAD * across[0],
        from.0[1] + AHEAD * across[1],
        from.0[2] + AHEAD * up,
    ])
}

impl Ladder {
    /// The ladder of `top` and `bottom` its path laid its point `laid` for, climbed `way`, left
    /// for `dismount`: its face's normal read from that point, which the SDK's path lays
    /// [`LAID_OUT`] from the bottom along it for a climb and as far in from the top for a
    /// descent. None where the point stands on the ladder's line, which has no side.
    pub fn laid(
        top: Vector,
        bottom: Vector,
        way: Way,
        laid: Vector,
        dismount: Vector,
    ) -> Option<Ladder> {
        let out = match way {
            Way::Up => flat(bottom, laid),
            Way::Down => flat(laid, top),
        };
        let (normal, _) = unit(out)?;
        Some(Ladder {
            top,
            bottom,
            normal,
            dismount,
            crouch_top: false,
        })
    }

    /// Where a path that ends on its ladder leaves it: [`LAID_OUT`] past its top into the wall
    /// for a climb, as far out from its bottom for a descent.
    pub fn end_of(top: Vector, bottom: Vector, way: Way, normal: [f32; 2]) -> Vector {
        let (from, out) = match way {
            Way::Up => (top, -LAID_OUT),
            Way::Down => (bottom, LAID_OUT),
        };
        Vector([
            from.0[0] + out * normal[0],
            from.0[1] + out * normal[1],
            from.0[2],
        ])
    }
}

/// Whether a bot player whose VInputs are dispatched presses jump to come off a ladder: its climb
/// asks it to (`let_go`), or the game holds it on one (`held`) while it uses none (`using`, the
/// SDK's `IsUsingLadder`): its path, its commands or their end leave the ladder to it, and pushed
/// toward its next point it would only climb (the SDK's `TraverseLadder` sets such a player
/// walking). The game's ladder move lets go of a player whose jump key is down.
pub fn jumps_off(held: bool, using: bool, let_go: bool) -> bool {
    let_go || (held && !using)
}

/// How the game holds a player by a ladder, read from its move type. GMod's ladders are HL2's
/// useable ones (`CHL2GameMovement`): a player is moved onto a ladder or off it by a forced move
/// (`MOVETYPE_NONE`), and held on one (`MOVETYPE_LADDER`) for as long as its ladder is set, its
/// move type put back each tick. So writing a walk over it frees nobody: only the ladder's own
/// move lets go, on its jump key (`CHL2GameMovement::LadderMove`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// Held on a ladder (`MOVETYPE_LADDER`).
    Held,
    /// Moved onto a ladder or off it by the game (`MOVETYPE_NONE`).
    Forced,
    /// Neither.
    Free,
}

/// What a bot player whose VInputs stopped being dispatched does for a ladder each tick after: see
/// [`Hold::let_go`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LetGo {
    /// It presses jump, which the ladder's move lets go of it on.
    Jump,
    /// It waits for the game's forced move to end: on the ladder, or off it.
    Wait,
    /// It is off: its keys are its own.
    Done,
}

impl Hold {
    /// The hold of a player whose move type is `move_type` (`MoveType_t`).
    pub fn of(move_type: u8) -> Hold {
        match move_type {
            MOVETYPE_LADDER => Hold::Held,
            MOVETYPE_NONE => Hold::Forced,
            _ => Hold::Free,
        }
    }

    /// What a bot player whose VInputs stopped being dispatched by a ladder does this tick: it
    /// jumps off while the ladder holds it, as dispatched VInputs do (`jumps_off`), waits out a
    /// forced move, and is done once free.
    pub fn let_go(self) -> LetGo {
        match self {
            Hold::Held => LetGo::Jump,
            Hold::Forced => LetGo::Wait,
            Hold::Free => LetGo::Done,
        }
    }
}

/// The ladder leg of `legs` a bot player with its feet at `feet` sets out on by itself: the first
/// from the place `from` on, where its feet are within [`MOUNT_REACH`] of its laid point across
/// the ground and within `height` (its jump) of it up or down. None while that leg is farther.
pub fn due(legs: &[LadderLeg], from: usize, feet: Vector, height: f32) -> Option<&LadderLeg> {
    let leg = legs.iter().find(|leg| leg.index >= from)?;
    let laid = Vector(leg.laid);
    let near = unit(flat(feet, laid)).map_or(0.0, |(_, range)| range) < MOUNT_REACH;
    (near && (feet.0[2] - laid.0[2]).abs() < height).then_some(leg)
}

/// How far under the top of its hull a player's eyes are: GMod's player stands 72 tall with its
/// eyes at 64, and crouches 36 tall with them at 28.
pub const EYES_UNDER_TOP: f32 = 8.0;

/// Where the feet of a player are, its eyes at `eye`, `stand` tall standing and `crouch` tall
/// crouched: under its eyes by its hull as the game has it (`ducked`, m_fFlags' FL_DUCKING), not by
/// the keys it pressed, since a bot already crouched as its VInputs are dispatched (left in a
/// crouch area, as the vent at a ladder's top) presses none yet. What its climb measures a ladder's
/// ends against.
pub fn feet_under(eye: [f32; 3], stand: f32, crouch: f32, ducked: bool) -> Vector {
    let height = if ducked { crouch } else { stand };
    Vector([eye[0], eye[1], eye[2] - (height - EYES_UNDER_TOP)])
}

/// What a bot player on a climb is and has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    /// Its feet.
    pub feet: Vector,
    /// Its eyes.
    pub eye: Vector,
    /// Whether the game holds it on a ladder.
    pub on_ladder: bool,
    /// How high it steps.
    pub step_height: f32,
    /// How high it jumps.
    pub max_jump_height: f32,
}

/// What a climb asks of a tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Step {
    /// Where it goes, or nowhere.
    pub goal: Option<Vector>,
    /// Where it looks, or anywhere.
    pub face: Option<Vector>,
    /// Whether it looks at that point itself, up or down (the SDK's `AimHeadTowards`, which
    /// nothing else it looks at outranks); else only that way across the ground (`FaceTowards`).
    pub pitched: bool,
    /// Whether it presses jump: off the ladder.
    pub jump: bool,
    /// Whether it crouches: up into a crouch area.
    pub crouch: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    ApproachUp,
    ApproachDown,
    Ascend,
    Descend,
    DismountTop { until: f64 },
    DismountBottom { until: f64 },
}

/// A climb under way, from `ClimbLadder` or `DescendLadder` until it is over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Climb {
    ladder: Ladder,
    state: State,
}

impl Climb {
    /// A climb of `ladder` the way `way`, starting at its approach.
    pub fn new(ladder: Ladder, way: Way) -> Climb {
        let state = match way {
            Way::Up => State::ApproachUp,
            Way::Down => State::ApproachDown,
        };
        Climb { ladder, state }
    }

    /// The ladder climbed.
    pub fn ladder(&self) -> Ladder {
        self.ladder
    }

    /// Whether it is on the ladder itself, climbing up or down
    /// (`IsAscendingOrDescendingLadder`).
    pub fn on_the_ladder(&self) -> bool {
        matches!(self.state, State::Ascend | State::Descend)
    }

    /// A tick at `now` of a bot standing as `body` says: what it asks, or none once the climb is
    /// over (the SDK's `NO_LADDER`). A tick that only moves the climb on asks nothing.
    pub fn step(&mut self, now: f64, body: &Body) -> Option<Step> {
        let ladder = self.ladder;
        let feet = body.feet;
        let inward = [-ladder.normal[0], -ladder.normal[1]];
        match self.state {
            State::ApproachUp => {
                if feet.0[2] >= ladder.top.0[2] - body.step_height {
                    self.state = State::DismountTop {
                        until: now + DISMOUNT_TIME,
                    };
                    return Some(Step::default());
                }
                if feet.0[2] <= ladder.bottom.0[2] - body.max_jump_height {
                    return None;
                }
                if body.on_ladder {
                    self.state = State::Ascend;
                }
                Some(Step {
                    goal: Some(ladder.bottom),
                    face: Some(ladder.bottom),
                    ..Step::default()
                })
            }
            State::ApproachDown => {
                if feet.0[2] <= ladder.bottom.0[2] + body.max_jump_height {
                    self.state = State::DismountBottom {
                        until: now + DISMOUNT_TIME,
                    };
                    return Some(Step::default());
                }
                // over the top it looks down over it, out from the face: GMod's movement takes
                // a player onto a ladder below it only as it moves down into it (its ladder
                // trace runs along where it looks), never walking level off the top
                let over = (ahead(feet, ladder.normal, 0.0), true);
                let (goal, pitched) = match unit(flat(feet, ladder.top)) {
                    // right at it: on over the top, out from the face, until the ladder holds it
                    Some((_, range)) if range < VERY_CLOSE => over,
                    None => over,
                    // from in front of it, around to its face, level; from behind, over its top
                    Some((to, _)) if to[0] * ladder.normal[0] + to[1] * ladder.normal[1] < 0.0 => {
                        (ahead(ladder.top, inward, 0.0), false)
                    }
                    Some(_) => (ahead(ladder.top, ladder.normal, 0.0), true),
                };
                if body.on_ladder {
                    self.state = State::Descend;
                }
                let face = if pitched {
                    ahead(ladder.top, ladder.normal, -STEEP)
                } else {
                    goal
                };
                Some(Step {
                    goal: Some(goal),
                    face: Some(face),
                    pitched,
                    ..Step::default()
                })
            }
            State::Ascend => {
                if !body.on_ladder {
                    return None;
                }
                if feet.0[2] >= ladder.top.0[2] {
                    self.state = State::DismountTop {
                        until: now + DISMOUNT_TIME,
                    };
                    return Some(Step {
                        crouch: ladder.crouch_top,
                        ..Step::default()
                    });
                }
                let up = ahead(feet, inward, STEEP);
                Some(Step {
                    goal: Some(up),
                    face: Some(up),
                    pitched: true,
                    crouch: ladder.crouch_top,
                    ..Step::default()
                })
            }
            State::Descend => {
                if !body.on_ladder {
                    return None;
                }
                if feet.0[2] <= ladder.bottom.0[2] + body.step_height {
                    self.state = State::DismountBottom {
                        until: now + DISMOUNT_TIME,
                    };
                    return Some(Step::default());
                }
                let down = ahead(feet, ladder.normal, -STEEP);
                Some(Step {
                    goal: Some(down),
                    face: Some(down),
                    pitched: true,
                    ..Step::default()
                })
            }
            State::DismountTop { until } => {
                if now >= until {
                    return None;
                }
                let (toward, range) = unit(flat(feet, ladder.dismount)).unwrap_or((inward, 0.0));
                if range < DISMOUNT_TOLERANCE {
                    return None;
                }
                // still held on the ladder over its top (a ceiling stops the climb): pushed into
                // the face it would only climb, so it jumps off forward. It looks level, held or
                // not: HL2's ladders put a player pressing forward within reach back on one it
                // looks along (CheckLadderAutoMountCone), as one looking up does
                Some(Step {
                    goal: Some(ahead(feet, toward, 0.0)),
                    face: Some(ahead(body.eye, toward, 0.0)),
                    pitched: true,
                    jump: body.on_ladder,
                    crouch: ladder.crouch_top,
                })
            }
            State::DismountBottom { until } => {
                // still held on the ladder near its bottom: let go of it
                (now < until && body.on_ladder).then_some(Step {
                    jump: true,
                    ..Step::default()
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::layout::MOVETYPE_WALK;

    /// gm_construct's ladder: its face to the south (-y), 79 tall.
    const TOP: Vector = Vector([-2920.0, -1058.0, -16.0]);
    const BOTTOM: Vector = Vector([-2920.0, -1058.0, -95.0]);
    const SOUTH: [f32; 2] = [0.0, -1.0];
    const DISMOUNT: Vector = Vector([-2920.0, -1042.0, -16.0]);

    fn ladder() -> Ladder {
        Ladder {
            top: TOP,
            bottom: BOTTOM,
            normal: SOUTH,
            dismount: DISMOUNT,
            crouch_top: false,
        }
    }

    fn body(feet: [f32; 3], on_ladder: bool) -> Body {
        Body {
            feet: Vector(feet),
            eye: Vector([feet[0], feet[1], feet[2] + 64.0]),
            on_ladder,
            step_height: 18.0,
            max_jump_height: 58.0,
        }
    }

    fn near(a: Vector, b: [f32; 3]) -> bool {
        (0..3).all(|i| (a.0[i] - b[i]).abs() < 0.01)
    }

    fn leg(index: usize, up: bool, laid: [f32; 3]) -> LadderLeg {
        LadderLeg {
            index,
            ladder: 0x1000,
            up,
            laid,
            area: 0x2000,
            next: None,
        }
    }

    #[test]
    fn test_hold_of_reads_the_ladder_the_forced_move_and_the_rest_from_the_move_type() {
        assert_eq!(Hold::of(MOVETYPE_LADDER), Hold::Held);
        assert_eq!(Hold::of(MOVETYPE_NONE), Hold::Forced);
        assert_eq!(Hold::of(MOVETYPE_WALK), Hold::Free);
    }

    #[test]
    fn test_let_go_jumps_while_held_waits_out_a_forced_move_and_is_done_once_free() {
        assert_eq!(Hold::Held.let_go(), LetGo::Jump);
        assert_eq!(Hold::Forced.let_go(), LetGo::Wait);
        assert_eq!(Hold::Free.let_go(), LetGo::Done);
    }

    #[test]
    fn test_feet_under_its_eyes_by_how_its_hull_stands_not_by_its_keys() {
        let eye = [-2920.0, -1042.0, 12.0];
        // crouched in the vent, its eyes 28 over its feet: the game's word, whatever it pressed
        assert_eq!(
            feet_under(eye, 72.0, 36.0, true).0,
            [-2920.0, -1042.0, -16.0]
        );
        assert_eq!(
            feet_under([0.0, 0.0, 64.0], 72.0, 36.0, false).0,
            [0.0, 0.0, 0.0]
        );
    }

    #[test]
    fn test_jumps_off_a_ladder_it_is_held_on_and_uses_none() {
        assert!(
            jumps_off(true, false, false),
            "held, its walk on the ground: off"
        );
        assert!(!jumps_off(true, true, false), "held, climbing: on");
        assert!(jumps_off(true, true, true), "its climb's own let go");
        assert!(!jumps_off(false, false, false), "on the ground");
    }

    #[test]
    fn test_due_is_the_next_leg_once_its_feet_are_near_its_point() {
        let legs = [
            leg(1, true, [-2920.0, -1090.0, -95.0]),
            leg(4, false, [-2920.0, -1026.0, -16.0]),
        ];
        let feet = |x: f32, y: f32, z: f32| Vector([x, y, z]);
        assert_eq!(
            due(&legs, 0, feet(-2935.0, -1124.0, -96.0), 58.0),
            None,
            "36 away"
        );
        assert_eq!(
            due(&legs, 0, feet(-2930.0, -1110.0, -96.0), 58.0),
            Some(&legs[0]),
            "22 away"
        );
        assert_eq!(
            due(&legs, 2, feet(-2920.0, -1090.0, -96.0), 58.0),
            None,
            "climbed: the next is the leg down, far from here"
        );
        assert_eq!(
            due(&legs, 2, feet(-2920.0, -1030.0, -16.0), 58.0),
            Some(&legs[1])
        );
        assert_eq!(
            due(&legs, 0, feet(-2920.0, -1090.0, -170.0), 58.0),
            None,
            "far below it"
        );
        assert_eq!(
            due(&legs, 5, feet(-2920.0, -1030.0, -16.0), 58.0),
            None,
            "every leg climbed"
        );
    }

    #[test]
    fn test_climb_up_into_a_crouch_area_crouches_from_the_ladder_to_its_dismount(
    ) -> Result<(), String> {
        let mut climb = Climb::new(
            Ladder {
                crouch_top: true,
                ..ladder()
            },
            Way::Up,
        );
        let step = climb
            .step(0.0, &body([-2920.0, -1100.0, -96.0], false))
            .ok_or("approach")?;
        assert!(!step.crouch, "on its way to the foot it stands");
        climb.step(0.1, &body([-2920.0, -1076.0, -96.0], true));
        let step = climb
            .step(0.2, &body([-2920.0, -1076.0, -60.0], true))
            .ok_or("climbing")?;
        assert!(step.crouch, "up the ladder");
        let step = climb
            .step(0.3, &body([-2920.0, -1076.0, -15.0], true))
            .ok_or("over the top")?;
        assert!(step.crouch);
        let step = climb
            .step(0.4, &body([-2920.0, -1070.0, -15.0], false))
            .ok_or("dismounting")?;
        assert!(step.crouch, "and on into the area");
        Ok(())
    }

    #[test]
    fn test_climb_up_into_a_standing_area_never_crouches() -> Result<(), String> {
        let mut climb = Climb::new(ladder(), Way::Up);
        climb.step(0.0, &body([-2920.0, -1076.0, -96.0], true));
        let step = climb
            .step(0.1, &body([-2920.0, -1076.0, -60.0], true))
            .ok_or("climbing")?;
        assert!(!step.crouch);
        Ok(())
    }

    #[test]
    fn test_laid_reads_the_face_from_the_paths_point_either_way() -> Result<(), String> {
        // the probe's: LADDER_UP laid at -2920 -1090 -95, 32 out from the bottom
        let up = Ladder::laid(
            TOP,
            BOTTOM,
            Way::Up,
            Vector([-2920.0, -1090.0, -95.0]),
            DISMOUNT,
        )
        .ok_or("a side")?;
        assert!(near(
            Vector([up.normal[0], up.normal[1], 0.0]),
            [0.0, -1.0, 0.0]
        ));
        let down = Ladder::laid(
            TOP,
            BOTTOM,
            Way::Down,
            Vector([-2920.0, -1026.0, -16.0]),
            BOTTOM,
        )
        .ok_or("a side")?;
        assert_eq!(down.normal, up.normal, "in from the top: the same face");
        Ok(())
    }

    #[test]
    fn test_laid_a_point_on_the_ladders_line_has_no_side() {
        assert_eq!(Ladder::laid(TOP, BOTTOM, Way::Up, BOTTOM, DISMOUNT), None);
    }

    #[test]
    fn test_end_of_a_path_on_its_ladder_is_past_the_top_or_out_from_the_bottom() {
        assert!(near(
            Ladder::end_of(TOP, BOTTOM, Way::Up, SOUTH),
            [-2920.0, -1026.0, -16.0]
        ));
        assert!(near(
            Ladder::end_of(TOP, BOTTOM, Way::Down, SOUTH),
            [-2920.0, -1090.0, -95.0]
        ));
    }

    #[test]
    fn test_climb_up_walks_to_the_foot_facing_it_until_the_ladder_holds_it() -> Result<(), String> {
        let mut climb = Climb::new(ladder(), Way::Up);
        let step = climb
            .step(0.0, &body([-2920.0, -1100.0, -96.0], false))
            .ok_or("under way")?;
        assert_eq!(
            (step.goal, step.face, step.pitched),
            (Some(BOTTOM), Some(BOTTOM), false)
        );
        assert!(!climb.on_the_ladder());
        climb.step(0.1, &body([-2920.0, -1076.0, -96.0], true));
        assert!(climb.on_the_ladder(), "held: it climbs");
        Ok(())
    }

    #[test]
    fn test_climb_up_pushes_into_the_face_looking_up_until_its_feet_pass_the_top(
    ) -> Result<(), String> {
        let mut climb = Climb::new(ladder(), Way::Up);
        climb.step(0.0, &body([-2920.0, -1076.0, -96.0], true));
        let step = climb
            .step(0.1, &body([-2920.0, -1076.0, -60.0], true))
            .ok_or("climbing")?;
        // into the wall (north) and twice as far up
        let up = [-2920.0, -976.0, 140.0];
        assert!(step.goal.is_some_and(|goal| near(goal, up)), "{step:?}");
        assert!(step.face.is_some_and(|face| near(face, up)) && step.pitched);
        assert_eq!(
            climb.step(0.2, &body([-2920.0, -1076.0, -15.0], true)),
            Some(Step::default())
        );
        assert!(!climb.on_the_ladder(), "over the top: it dismounts");
        Ok(())
    }

    #[test]
    fn test_climb_up_dismounts_toward_its_dismount_and_is_over_there() -> Result<(), String> {
        let mut climb = Climb::new(ladder(), Way::Up);
        climb.step(0.0, &body([-2920.0, -1076.0, -96.0], true));
        climb.step(0.1, &body([-2920.0, -1076.0, -15.0], true));
        let step = climb
            .step(0.2, &body([-2920.0, -1070.0, -14.0], false))
            .ok_or("dismounting")?;
        assert!(step
            .goal
            .is_some_and(|goal| near(goal, [-2920.0, -970.0, -14.0])));
        assert!(step
            .face
            .is_some_and(|face| near(face, [-2920.0, -970.0, 50.0])));
        assert_eq!(
            climb.step(0.3, &body([-2920.0, -1045.0, -16.0], false)),
            None,
            "there"
        );
        Ok(())
    }

    #[test]
    fn test_climb_up_held_at_the_top_jumps_off_toward_its_dismount_looking_level(
    ) -> Result<(), String> {
        // gm_construct's vent: the ceiling stops the climb with its feet over the top while the
        // game still holds it on the ladder; only a jump, forward and crouched, takes it in (the
        // ladder probe, 2026-12-18)
        let mut climb = Climb::new(
            Ladder {
                crouch_top: true,
                ..ladder()
            },
            Way::Up,
        );
        climb.step(0.0, &body([-2920.0, -1076.0, -96.0], true));
        climb.step(0.1, &body([-2920.0, -1076.0, -9.0], true));
        let held = climb
            .step(0.2, &body([-2920.0, -1076.0, -9.0], true))
            .ok_or("held at the top")?;
        assert!(held.jump && held.crouch, "{held:?}");
        assert!(
            held.goal
                .is_some_and(|goal| near(goal, [-2920.0, -976.0, -9.0])),
            "{held:?}"
        );
        assert!(
            held.face
                .is_some_and(|face| near(face, [-2920.0, -976.0, 55.0])),
            "level: {held:?}"
        );
        let off = climb
            .step(0.3, &body([-2920.0, -1060.0, -12.0], false))
            .ok_or("off, on its way in")?;
        assert!(
            !off.jump && off.crouch,
            "off the ladder it walks in: {off:?}"
        );
        Ok(())
    }

    #[test]
    fn test_climb_dismount_is_over_after_its_time() {
        let mut climb = Climb::new(ladder(), Way::Up);
        climb.step(0.0, &body([-2920.0, -1076.0, -15.0], false));
        let far = body([-2920.0, -1500.0, -14.0], false);
        assert!(climb.step(DISMOUNT_TIME - 0.1, &far).is_some());
        assert_eq!(climb.step(DISMOUNT_TIME, &far), None);
    }

    #[test]
    fn test_climb_slipped_off_the_ladder_is_over() {
        let mut climb = Climb::new(ladder(), Way::Up);
        climb.step(0.0, &body([-2920.0, -1076.0, -96.0], true));
        assert_eq!(
            climb.step(0.1, &body([-2920.0, -1076.0, -50.0], false)),
            None
        );
    }

    #[test]
    fn test_climb_up_far_below_the_ladder_is_over() {
        let mut climb = Climb::new(ladder(), Way::Up);
        assert_eq!(
            climb.step(0.0, &body([-2920.0, -1100.0, -160.0], false)),
            None
        );
    }

    #[test]
    fn test_climb_down_goes_over_the_top_from_behind_and_looks_down_and_away() -> Result<(), String>
    {
        let mut climb = Climb::new(ladder(), Way::Down);
        // on the top area, behind the face (north of it): over the top, looking down over it, as
        // GMod's movement takes a player onto a ladder below it only moving down into it
        let step = climb
            .step(0.0, &body([-2920.0, -1030.0, -16.0], false))
            .ok_or("approach")?;
        assert!(
            step.goal
                .is_some_and(|goal| near(goal, [-2920.0, -1158.0, -16.0])),
            "{step:?}"
        );
        let over = [-2920.0, -1158.0, -216.0];
        assert!(
            step.face.is_some_and(|face| near(face, over)) && step.pitched,
            "{step:?}"
        );
        // right at the top, the same
        let step = climb
            .step(0.05, &body([-2920.0, -1062.0, -16.0], false))
            .ok_or("at the top")?;
        assert!(
            step.face.is_some_and(|face| near(face, over)) && step.pitched,
            "{step:?}"
        );
        climb.step(0.1, &body([-2920.0, -1060.0, -20.0], true));
        assert!(climb.on_the_ladder());
        let step = climb
            .step(0.2, &body([-2920.0, -1076.0, -50.0], true))
            .ok_or("down")?;
        let down = [-2920.0, -1176.0, -250.0];
        assert!(step.goal.is_some_and(|goal| near(goal, down)), "{step:?}");
        assert!(step.face.is_some_and(|face| near(face, down)) && step.pitched);
        Ok(())
    }

    #[test]
    fn test_climb_down_from_in_front_goes_round_to_its_face() -> Result<(), String> {
        let mut climb = Climb::new(ladder(), Way::Down);
        let step = climb
            .step(0.0, &body([-2920.0, -1200.0, -16.0], false))
            .ok_or("approach")?;
        assert!(
            step.goal
                .is_some_and(|goal| near(goal, [-2920.0, -958.0, -16.0])),
            "{step:?}"
        );
        assert!(!step.pitched, "on its way round, level: {step:?}");
        Ok(())
    }

    #[test]
    fn test_climb_down_jumps_off_near_the_bottom_while_the_ladder_holds_it() {
        let mut climb = Climb::new(ladder(), Way::Down);
        climb.step(0.0, &body([-2920.0, -1060.0, -20.0], true));
        assert_eq!(
            climb.step(0.1, &body([-2920.0, -1076.0, -80.0], true)),
            Some(Step::default())
        );
        let off = Step {
            jump: true,
            ..Step::default()
        };
        assert_eq!(
            climb.step(0.2, &body([-2920.0, -1076.0, -82.0], true)),
            Some(off)
        );
        assert_eq!(
            climb.step(0.3, &body([-2920.0, -1090.0, -95.0], false)),
            None,
            "off"
        );
    }

    #[test]
    fn test_climb_down_already_at_the_bottom_dismounts_at_once() {
        let mut climb = Climb::new(ladder(), Way::Down);
        assert_eq!(
            climb.step(0.0, &body([-2920.0, -1090.0, -95.0], false)),
            Some(Step::default())
        );
        assert_eq!(
            climb.step(0.1, &body([-2920.0, -1090.0, -95.0], false)),
            None
        );
    }
}
