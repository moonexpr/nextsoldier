//! The bodies every bot's vision may look at, kept as Lua says they come, change and go
//! (`engine.AddVisibleBody`, `engine.RemoveVisibleBody`), and read each game tick in Rust: each one's eye
//! position and eye angles from the engine, its centre and true eyes as offsets from that eye
//! position, which Lua refreshes now and then (a NextBot's engine eye position is its hips),
//! and its team, which is its mode's to say. Lua no longer walks every body every tick.

use crate::engine::component_world::Body;
use crate::nb_player::component::{Entity, Vector};
use std::collections::HashMap;

/// What the engine says of a body this tick: where its eyes are by `EyePosition`, and where it
/// looks by `EyeAngles` (pitch below the horizon positive, as Source's), in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    pub eye: [f32; 3],
    pub pitch: f32,
    pub yaw: f32,
}

#[derive(Clone, Copy, Debug)]
struct Kept {
    who: Entity,
    /// Its true eyes, less its engine eye position.
    eyes: [f32; 3],
    /// Its centre, less its engine eye position.
    center: [f32; 3],
    team: i32,
}

/// The kept bodies, in the order they were kept (a body that leaves takes the last one's place).
#[derive(Debug, Default)]
pub struct Roster {
    kept: Vec<Kept>,
    places: HashMap<Entity, usize>,
}

fn plus(a: [f32; 3], b: [f32; 3]) -> Vector {
    Vector([a[0] + b[0], a[1] + b[1], a[2] + b[2]])
}

/// The unit vector of a look `pitch` below the horizon and `yaw` round from +x, in degrees.
fn facing(pitch: f32, yaw: f32) -> Vector {
    let (pitch, yaw) = (pitch.to_radians(), yaw.to_radians());
    Vector([
        pitch.cos() * yaw.cos(),
        pitch.cos() * yaw.sin(),
        -pitch.sin(),
    ])
}

impl Roster {
    pub fn new() -> Roster {
        Roster::default()
    }

    /// `who` is a body, its eyes and centre `eyes` and `center` from its engine eye position, on
    /// `team`: kept, or its offsets and team brought up to date.
    pub fn keep(&mut self, who: Entity, eyes: [f32; 3], center: [f32; 3], team: i32) {
        let kept = Kept {
            who,
            eyes,
            center,
            team,
        };
        match self.places.get(&who) {
            Some(&place) => self.kept[place] = kept,
            None => {
                self.places.insert(who, self.kept.len());
                self.kept.push(kept);
            }
        }
    }

    /// `who` is a body no more.
    pub fn leave(&mut self, who: Entity) {
        let Some(place) = self.places.remove(&who) else {
            return;
        };
        self.kept.swap_remove(place);
        if let Some(moved) = self.kept.get(place) {
            self.places.insert(moved.who, place);
        }
    }

    /// How many are kept.
    pub fn len(&self) -> usize {
        self.kept.len()
    }

    /// Whether none is kept.
    pub fn is_empty(&self) -> bool {
        self.kept.is_empty()
    }

    /// This tick's bodies: each kept one `read` reads (none for one that may not be looked at
    /// now: dead, not to be targeted), its eyes and centre from its reading and its offsets.
    pub fn bodies(&self, read: impl Fn(Entity) -> Option<Reading>) -> Vec<Body> {
        self.kept
            .iter()
            .filter_map(|kept| {
                let reading = read(kept.who)?;
                Some(Body {
                    who: kept.who,
                    center: plus(reading.eye, kept.center),
                    eyes: plus(reading.eye, kept.eyes),
                    facing: facing(reading.pitch, reading.yaw),
                    team: kept.team,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn who(n: usize) -> Entity {
        Entity::from_raw(n).expect("a nonzero handle")
    }

    fn level(eye: [f32; 3], yaw: f32) -> Option<Reading> {
        Some(Reading {
            eye,
            pitch: 0.0,
            yaw,
        })
    }

    fn close(a: Vector, b: [f32; 3]) -> bool {
        (0..3).all(|i| (a.0[i] - b[i]).abs() < 1e-4)
    }

    #[test]
    fn test_bodies_a_kept_body_is_its_reading_and_its_offsets() {
        let mut roster = Roster::new();
        roster.keep(who(2), [0.0, 0.0, 30.0], [0.0, 0.0, -20.0], 3);
        let bodies = roster.bodies(|_| level([100.0, 0.0, 40.0], 0.0));
        assert_eq!(bodies.len(), 1);
        assert!(close(bodies[0].eyes, [100.0, 0.0, 70.0]), "its true eyes");
        assert!(close(bodies[0].center, [100.0, 0.0, 20.0]), "its centre");
        assert_eq!(bodies[0].team, 3);
    }

    #[test]
    fn test_bodies_it_faces_as_its_eye_angles_say() {
        let mut roster = Roster::new();
        roster.keep(who(2), [0.0; 3], [0.0; 3], 0);
        let ahead = roster.bodies(|_| level([0.0; 3], 90.0));
        assert!(close(ahead[0].facing, [0.0, 1.0, 0.0]), "round to +y");
        let down = roster.bodies(|_| {
            Some(Reading {
                eye: [0.0; 3],
                pitch: 90.0,
                yaw: 0.0,
            })
        });
        assert!(close(down[0].facing, [0.0, 0.0, -1.0]), "pitched down");
    }

    #[test]
    fn test_bodies_one_that_cannot_be_read_is_left_out() {
        let mut roster = Roster::new();
        roster.keep(who(2), [0.0; 3], [0.0; 3], 0);
        roster.keep(who(3), [0.0; 3], [0.0; 3], 0);
        let bodies = roster.bodies(|w| {
            if w == who(2) {
                None
            } else {
                level([0.0; 3], 0.0)
            }
        });
        assert_eq!(bodies.len(), 1);
        assert_eq!(bodies[0].who, who(3));
    }

    #[test]
    fn test_keep_again_brings_its_offsets_and_team_up_to_date() {
        let mut roster = Roster::new();
        roster.keep(who(2), [0.0; 3], [0.0; 3], 0);
        roster.keep(who(2), [0.0, 0.0, 5.0], [0.0; 3], 2);
        assert_eq!(roster.len(), 1, "kept once");
        let bodies = roster.bodies(|_| level([0.0; 3], 0.0));
        assert!(close(bodies[0].eyes, [0.0, 0.0, 5.0]));
        assert_eq!(bodies[0].team, 2);
    }

    #[test]
    fn test_leave_drops_it_and_keeps_the_rest_whole() {
        let mut roster = Roster::new();
        for n in 2..=4 {
            roster.keep(who(n), [0.0; 3], [0.0; 3], n as i32);
        }
        roster.leave(who(2));
        roster.leave(who(9));
        let teams: Vec<i32> = roster
            .bodies(|_| level([0.0; 3], 0.0))
            .iter()
            .map(|b| b.team)
            .collect();
        assert_eq!(roster.len(), 2);
        assert!(teams.contains(&3) && teams.contains(&4));
        roster.leave(who(4));
        roster.keep(who(4), [0.0; 3], [0.0; 3], 4);
        assert_eq!(roster.len(), 2, "back again, once");
    }
}
