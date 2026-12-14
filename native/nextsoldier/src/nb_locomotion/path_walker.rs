//! A path walker: a path strategy's model (`nextsoldier.locomotion.path_<name>`'s `WalkerModel(limits, bot)`) as a pricer of
//! NextBot2's paths. The model is read once into a `Model` (each field as it was given), and
//! becomes a `PathWalker` only whole: a model missing a number it needs, or giving one of another
//! kind, is refused with the field's name, so a walker that exists prices. Its price of a step
//! is its `Walker`'s (`walker`), whichever search asks it: NextBot2's path cost through
//! `nextbot2_api`'s `Price`, foundation's route search and calculator through foundation's.

use crate::nb_locomotion::walker::{Jump, Limits, Preference, Rooms, Step, Walker};
use foundation::meshsearch::pricer;
use nextbot2_api::nb_locomotion::path_pricer::{PathStep, Price};

/// A model's field that is a number when given.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Given {
    /// Not given (nil).
    Absent,
    /// A number.
    Number(f64),
    /// A value of another kind.
    Other,
}

impl Given {
    /// The number a model must give as `name`.
    fn required(self, name: &str) -> Result<f64, String> {
        match self {
            Given::Number(value) => Ok(value),
            _ => Err(format!("a walker model needs a number {name}")),
        }
    }

    /// The number a model may give as `name`.
    fn optional(self, name: &str) -> Result<Option<f64>, String> {
        match self {
            Given::Number(value) => Ok(Some(value)),
            Given::Absent => Ok(None),
            Given::Other => Err(format!("a walker model's {name} is a number when given")),
        }
    }
}

/// A walker model as it was given: its numbers as they were found, its switches by Lua's
/// truth.
#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    /// `stepHeight`, `jumpHeight`, `deathDropHeight`: the walker's limits.
    pub step_height: Given,
    /// See `step_height`.
    pub jump_height: Given,
    /// See `step_height`.
    pub death_drop_height: Given,
    /// `crouches`, `ladders`: whether it enters crouch areas and climbs ladders.
    pub crouches: bool,
    /// See `crouches`.
    pub ladders: bool,
    /// `jumpAdded`, `jumpScaled`: its jump rule, one of the two.
    pub jump_added: Given,
    /// See `jump_added`.
    pub jump_scaled: Given,
    /// `attributeRule`: whether an area's attributes refuse it.
    pub attribute_rule: bool,
    /// `rooms`, with `team` and `winners`: whether spawn rooms refuse it, and whose it enters.
    pub rooms: bool,
    /// See `rooms`.
    pub team: Given,
    /// See `rooms`.
    pub winners: bool,
    /// `scatter`, with `entIndex` and `now`: whether it favours areas of its own.
    pub scatter: bool,
    /// See `scatter`.
    pub ent_index: Given,
    /// See `scatter`.
    pub now: Given,
    /// `lanePenalty`: what a penalised step is scaled by.
    pub lane_penalty: Given,
    /// `penalized`: the ids of the areas a step into is penalised (none when not given); `None`
    /// for a value that is no table.
    pub penalized: Option<Vec<u32>>,
}

/// A strategy's walker as a path pricer.
pub struct PathWalker(Walker);

impl PathWalker {
    /// The walker `model` describes, or why it describes none, naming the field.
    pub fn from_model(model: &Model) -> Result<Self, String> {
        let limits = Limits {
            step_height: model.step_height.required("stepHeight")?,
            jump_height: model.jump_height.required("jumpHeight")?,
            death_drop_height: model.death_drop_height.required("deathDropHeight")?,
            crouches: model.crouches,
            ladders: model.ladders,
        };
        let jump = match (
            model.jump_added.optional("jumpAdded")?,
            model.jump_scaled.optional("jumpScaled")?,
        ) {
            (Some(added), None) => Jump::Added(added),
            (None, Some(scaled)) => Jump::Scaled(scaled),
            _ => return Err("a walker model has one of jumpAdded and jumpScaled".into()),
        };
        let rooms = if model.rooms {
            Some(Rooms {
                team: model.team.optional("team")?.map(|team| team as i32),
                winners: model.winners,
            })
        } else {
            None
        };
        let preference = if model.scatter {
            Preference::scatter(
                model.ent_index.required("entIndex")?,
                model.now.required("now")?,
            )
        } else {
            Preference::Even
        };
        Ok(PathWalker(Walker {
            limits,
            jump,
            attribute_rule: model.attribute_rule,
            rooms,
            preference,
            lane_penalty: model.lane_penalty.optional("lanePenalty")?,
            penalized: model
                .penalized
                .as_ref()
                .ok_or("a walker model's penalized is a table when given")?
                .iter()
                .copied()
                .collect(),
        }))
    }
}

impl Price for PathWalker {
    fn reads_attributes(&self) -> bool {
        self.0.attribute_rule
    }

    fn price(&self, step: &PathStep) -> f64 {
        self.0.price(&Step {
            traversable: step.traversable,
            room: step.room,
            attributes: step.attributes,
            distance: step.distance,
            rise: step.rise,
            so_far: step.so_far,
            area_id: step.area_id,
            ladder: step.ladder,
        })
    }
}

impl pricer::Price for PathWalker {
    fn price(&self, step: &pricer::Step) -> f64 {
        self.0.price(&Step {
            traversable: step.traversable,
            // what a search is told of an area is, for a walker, its spawn room's team
            room: step.mark,
            attributes: step.attributes,
            distance: step.distance,
            rise: step.rise,
            so_far: step.so_far,
            area_id: step.area_id,
            ladder: step.ladder,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nextbot2_api::nb_locomotion::path_pricer::{IMPASSABLE, NO_ROOM};

    /// HL2's soldier as its strategy's model gives it, on team 2.
    fn soldier() -> Model {
        Model {
            step_height: Given::Number(18.0),
            jump_height: Given::Number(72.0),
            death_drop_height: Given::Number(1000.0),
            crouches: true,
            ladders: true,
            jump_added: Given::Absent,
            jump_scaled: Given::Number(2.0),
            attribute_rule: true,
            rooms: true,
            team: Given::Number(2.0),
            winners: false,
            scatter: false,
            ent_index: Given::Absent,
            now: Given::Absent,
            lane_penalty: Given::Absent,
            penalized: Some(Vec::new()),
        }
    }

    fn step() -> PathStep {
        PathStep {
            so_far: 50.0,
            distance: 100.0,
            rise: 0.0,
            room: NO_ROOM,
            attributes: 0,
            area_id: 7,
            traversable: true,
            ladder: false,
        }
    }

    fn walker(model: &Model) -> PathWalker {
        PathWalker::from_model(model).unwrap_or_else(|why| panic!("{why}"))
    }

    fn refusal(model: &Model) -> String {
        match PathWalker::from_model(model) {
            Ok(_) => panic!("the model made a walker"),
            Err(why) => why,
        }
    }

    #[test]
    fn test_price_is_the_walkers_price_of_the_step() {
        let soldier = walker(&soldier());
        assert_eq!(soldier.price(&step()), 150.0);
        let up = PathStep {
            rise: 18.0,
            ..step()
        };
        assert_eq!(soldier.price(&up), 250.0, "a jump up");
        let high = PathStep {
            rise: 72.0,
            ..step()
        };
        assert_eq!(soldier.price(&high), IMPASSABLE, "past its jump");
        let theirs = PathStep { room: 3, ..step() };
        assert_eq!(soldier.price(&theirs), IMPASSABLE, "their room");
        let ours = PathStep { room: 2, ..step() };
        assert_eq!(soldier.price(&ours), 150.0, "its own room");
    }

    fn search_step() -> pricer::Step {
        pricer::Step {
            so_far: 50.0,
            distance: 100.0,
            rise: 0.0,
            mark: pricer::NO_MARK,
            attributes: 0,
            area_id: 7,
            traversable: true,
            ladder: false,
        }
    }

    #[test]
    fn test_search_price_is_the_walkers_too_an_areas_mark_its_spawn_room() {
        let soldier = walker(&soldier());
        assert_eq!(pricer::Price::price(&soldier, &search_step()), 150.0);
        let theirs = pricer::Step {
            mark: 3,
            ..search_step()
        };
        assert_eq!(pricer::Price::price(&soldier, &theirs), IMPASSABLE);
        let crouch = pricer::Step {
            attributes: 1,
            ..search_step()
        };
        let upright = Model {
            crouches: false,
            ..super::tests::soldier()
        };
        assert_eq!(pricer::Price::price(&walker(&upright), &crouch), IMPASSABLE);
    }

    #[test]
    fn test_price_scales_a_step_into_a_penalised_area_by_the_lanes_penalty() {
        let planner = Model {
            lane_penalty: Given::Number(4.0),
            penalized: Some(vec![7, 11]),
            ..soldier()
        };
        let planner = walker(&planner);
        assert_eq!(
            pricer::Price::price(&planner, &search_step()),
            50.0 + 100.0 * 4.0
        );
        let off = pricer::Step {
            area_id: 8,
            ..search_step()
        };
        assert_eq!(pricer::Price::price(&planner, &off), 150.0);
        assert_eq!(planner.price(&step()), 50.0 + 100.0 * 4.0, "a path's too");
    }

    #[test]
    fn test_price_climbs_a_ladder_only_for_a_walker_that_climbs() {
        let ladder = PathStep {
            ladder: true,
            distance: 120.0,
            ..step()
        };
        assert_eq!(walker(&soldier()).price(&ladder), 170.0);
        let grounded = Model {
            ladders: false,
            ..soldier()
        };
        assert_eq!(walker(&grounded).price(&ladder), IMPASSABLE);
    }

    #[test]
    fn test_reads_attributes_only_under_the_attribute_rule() {
        assert!(walker(&soldier()).reads_attributes());
        let ground = Model {
            attribute_rule: false,
            ..soldier()
        };
        assert!(!walker(&ground).reads_attributes());
        let crouch = PathStep {
            attributes: 1,
            ..step()
        };
        let upright = Model {
            crouches: false,
            ..soldier()
        };
        assert_eq!(walker(&upright).price(&crouch), IMPASSABLE);
        assert_eq!(walker(&soldier()).price(&crouch), 150.0);
    }

    #[test]
    fn test_from_model_refuses_a_missing_limit_by_name() {
        for (name, model) in [
            (
                "stepHeight",
                Model {
                    step_height: Given::Absent,
                    ..soldier()
                },
            ),
            (
                "jumpHeight",
                Model {
                    jump_height: Given::Other,
                    ..soldier()
                },
            ),
            (
                "deathDropHeight",
                Model {
                    death_drop_height: Given::Absent,
                    ..soldier()
                },
            ),
        ] {
            let why = refusal(&model);
            assert!(why.contains(name), "{why}");
        }
    }

    #[test]
    fn test_from_model_takes_one_jump_rule() {
        let neither = Model {
            jump_scaled: Given::Absent,
            ..soldier()
        };
        assert!(refusal(&neither).contains("jumpScaled"));
        let both = Model {
            jump_added: Given::Number(5.0),
            ..soldier()
        };
        assert!(refusal(&both).contains("jumpAdded"));
        let added = Model {
            jump_added: Given::Number(5.0),
            jump_scaled: Given::Absent,
            ..soldier()
        };
        let up = PathStep {
            rise: 18.0,
            ..step()
        };
        assert_eq!(walker(&added).price(&up), 50.0 + 100.0 + 5.0 * 100.0);
    }

    #[test]
    fn test_from_model_refuses_an_optional_number_of_another_kind_by_name() {
        let team = Model {
            team: Given::Other,
            ..soldier()
        };
        assert!(refusal(&team).contains("team"));
        let penalty = Model {
            lane_penalty: Given::Other,
            ..soldier()
        };
        assert!(refusal(&penalty).contains("lanePenalty"));
        let areas = Model {
            penalized: None,
            ..soldier()
        };
        assert!(refusal(&areas).contains("penalized"));
        let roomless = Model {
            rooms: false,
            team: Given::Other,
            ..soldier()
        };
        assert!(
            PathWalker::from_model(&roomless).is_ok(),
            "a team no rooms read"
        );
    }

    #[test]
    fn test_from_model_needs_a_scatterers_index_and_time() {
        let scatter = Model {
            scatter: true,
            ..soldier()
        };
        assert!(refusal(&scatter).contains("entIndex"));
        let timeless = Model {
            scatter: true,
            ent_index: Given::Number(3.0),
            ..soldier()
        };
        assert!(refusal(&timeless).contains("now"));
        let whole = Model {
            scatter: true,
            ent_index: Given::Number(3.0),
            now: Given::Number(25.0),
            ..soldier()
        };
        assert!(
            walker(&whole).price(&step()) >= 150.0,
            "weighted, never cheaper"
        );
    }
}
