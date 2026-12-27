//! Races between the checkpoints of a house (items 9118, 10398 and 10357): "When your track is
//! ready, click the first checkpoint to race." A Circular Checkpoint course ends where it began.
//! (R) The client has only that text and the models. The order is that of the pieces' item ids, so
//! a piece taken from a stack comes after all that stand already; the messages, the time limit and
//! the reach of an arch are ours. Not here yet: a race of a group against each other.
use super::*;
use crate::housing_service::{Checkpoint, fixture_actor_guid};

/// (R) Nobody races longer; a player who forgot the race isn't timed for ever.
const LONGEST_MS: u64 = 600_000;
/// `hsg_checkpoint_01_lod0.dme` is 6.3 m wide and 5 m high, with its middle at the ground.
const HALF_WIDTH: f32 = 3.2;
const HEIGHT: f32 = 5.0;
/// (R) A longer step is a teleporter, and doesn't pass what lies between.
const LONGEST_STEP: f32 = 25.0;

#[derive(Clone)]
pub(super) struct Race {
    house: u64,
    course: Vec<Checkpoint>,
    /// The index in `course` of the next arch.
    next: usize,
    started_ms: u64,
    at: [f32; 3],
}

/// Whether the way from `from` to `to` goes through the arch.
fn passes(arch: &Checkpoint, from: [f32; 3], to: [f32; 3]) -> bool {
    let ([x, y, z], scale) = (arch.position, arch.scale);
    let from = if flat_distance(from, to) > LONGEST_STEP { to } else { from };
    let (dx, dz) = (to[0] - from[0], to[2] - from[2]);
    let length = dx * dx + dz * dz;
    let along = if length > 0.0 {
        (((x - from[0]) * dx + (z - from[2]) * dz) / length).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let near = [from[0] + along * dx, from[1] + along * (to[1] - from[1]), from[2] + along * dz];
    flat_distance(near, arch.position) <= HALF_WIDTH * scale
        && (-1.5..=HEIGHT * scale + 1.0).contains(&(near[1] - y))
}

fn seconds(ms: u64) -> String {
    format!("{}.{}", ms / 1000, ms % 1000 / 100)
}

fn tell(out: &mut Outcome, text: &str) {
    out.replies.push(chat::broadcast(text));
}

impl Gameplay {
    /// A click on a checkpoint; `None` for every other target and for who is decorating.
    pub(super) fn checkpoint_click(
        &mut self,
        target: u64,
        character: &CharacterState,
        now_ms: u64,
    ) -> Option<Outcome> {
        let house = self.visiting_house()?;
        let mut course = self.housing.as_ref()?.service.course(character.guid, house, target)?;
        let number = course.iter().position(|arch| fixture_actor_guid(arch.fixture) == target)? + 1;
        let mut out = Outcome::default();
        if self.busy_outside_housing() {
            return Some(out);
        }
        if course.len() < 2 {
            tell(&mut out, "A race needs at least two checkpoints.");
        } else if number > 1 {
            let count = course.len();
            tell(&mut out, &format!("This is checkpoint {number} of {count}. The race starts at checkpoint 1."));
        } else {
            if course[0].circular {
                course.push(course[0]);
            }
            self.house_race =
                Some(Race { house, course, next: 1, started_ms: now_ms, at: character.position });
            tell(&mut out, "Go! Run through every checkpoint.");
        }
        Some(out)
    }

    /// One accepted step of a player in a house.
    pub(super) fn run_house_race(&mut self, c: &CharacterState, now_ms: u64, out: &mut Outcome) {
        let house = self.visiting_house();
        let Some(race) = &mut self.house_race else { return };
        let time = now_ms.saturating_sub(race.started_ms);
        if house != Some(race.house) || time > LONGEST_MS {
            self.house_race = None;
            tell(out, "The race is over.");
            return;
        }
        let service = self.housing.as_ref().map(|session| &session.service);
        if !service.is_some_and(|service| service.course_stands(c.guid, race.house, &race.course)) {
            self.house_race = None;
            tell(out, "The race is over because a checkpoint was moved.");
            return;
        }
        let from = std::mem::replace(&mut race.at, c.position);
        let Some(arch) = race.course.get(race.next) else { return };
        if !passes(arch, from, c.position) {
            return;
        }
        race.next += 1;
        let (passed, last) = (race.next - 1, race.course.len() - 1);
        if passed == last {
            self.house_race = None;
            tell(out, &format!("You finished the race in {} seconds!", seconds(time)));
        } else {
            tell(out, &format!("Checkpoint {passed} of {last}: {} seconds", seconds(time)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_arch_counts_when_the_way_goes_through_it() {
        let arch =
            Checkpoint { fixture: 1, order: 1, circular: false, position: [10.0, 0.0, 0.0], scale: 1.0 };
        assert!(passes(&arch, [10.0, 0.2, -8.0], [10.0, 0.2, 8.0]), "past it between two reports");
        assert!(!passes(&arch, [15.0, 0.2, -8.0], [15.0, 0.2, 8.0]), "beside it");
        assert!(!passes(&arch, [10.0, 9.0, -8.0], [10.0, 9.0, 8.0]), "over it");
        assert!(!passes(&arch, [10.0, 0.2, -40.0], [10.0, 0.2, 40.0]), "with a teleporter");
        assert!(passes(&arch, [10.0, 0.2, 1.0], [10.0, 0.2, 1.0]), "standing in it");
    }
}
