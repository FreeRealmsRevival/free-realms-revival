//! The dance floors, the Jukebox, the Stereo, the pianos and the train set of a house: a click
//! starts the next of the model's own loops, and after the last one the piece is still again
//! (`click_loops` in housing_settings.json). What plays belongs to the house, not to a player:
//! everybody in it changes the same song, and who comes in later gets it with the furniture.
//! It isn't saved. While a Mega Dance Floor runs, everybody on it dances (`dance_floors`).
//! (R) No table of the client says how the original server went through the songs.
use super::*;
use std::{
    collections::BTreeMap,
    sync::{Mutex, MutexGuard, PoisonError},
};

/// (R) A short rest: a player looking for a song clicks up to seven times.
const REST_MS: u64 = 1_000;

/// The Mega Dance Floor (client `Models.txt`).
const DANCE_FLOOR: i32 = 1839;

struct Playing {
    animation: i32,
    /// Where a dance floor lies, and its scale; `None` for the other pieces.
    floor: Option<([f32; 3], f32)>,
}

/// House and actor -> what runs there, for the houses of this world.
static PLAYING: Mutex<BTreeMap<(u64, u64), Playing>> = Mutex::new(BTreeMap::new());

fn playing() -> MutexGuard<'static, BTreeMap<(u64, u64), Playing>> {
    PLAYING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// As the piece's base animation, so it goes on until the next one.
fn play(actor: u64, animation: i32) -> Vec<u8> {
    crate::encounter::animation(actor, animation, true)
}

/// The dance floors that run now: house, actor, and place with scale.
pub fn dance_floors() -> Vec<(u64, u64, ([f32; 3], f32))> {
    let running = playing();
    running.iter().filter_map(|(&(house, actor), now)| Some((house, actor, now.floor?))).collect()
}

impl Gameplay {
    /// A click on such a piece, shown to everyone near; `None` for every other target. A player who
    /// is resting changes nothing.
    pub(super) fn song_click(&mut self, target: u64, resting: bool, now_ms: u64) -> Option<Outcome> {
        let house = self.visiting_house()?;
        let (_, model) = self.lot_fixture(target)?;
        let loops = self.housing.as_ref()?.service.click_loops(model);
        let first = *loops.first()?;
        let place = self.housing.as_ref()?.service.place_of(house, target);
        let mut out = Outcome::default();
        if resting {
            return Some(out);
        }
        let mut playing = playing();
        let now = (playing.get(&(house, target)))
            .and_then(|now| loops.iter().position(|id| *id == now.animation));
        let next = now.and_then(|at| loops.get(at + 1)).copied().unwrap_or(first);
        if Some(&next) == loops.last() {
            playing.remove(&(house, target)); // The last one is the piece standing still.
        } else {
            let floor = place.filter(|_| model == DANCE_FLOOR);
            playing.insert((house, target), Playing { animation: next, floor });
        }
        drop(playing);
        self.achievement_session.one_shot_after = now_ms.saturating_add(REST_MS);
        out.nearby.push(play(target, next));
        out.replies.push(play(target, next));
        Some(out)
    }

    /// A piece that was taken away and is put down again starts with its first song. A dance floor
    /// that was moved goes on in its new place.
    pub(super) fn forget_songs(&self, house: u64) {
        let Some(session) = &self.housing else { return };
        playing().retain(|&(at, actor), now| {
            let place = if at == house { session.service.place_of(house, actor) } else { return true };
            now.floor = now.floor.and(place);
            place.is_some()
        });
    }

    /// What plays in the house just entered.
    pub(super) fn house_songs(&self) -> Vec<Vec<u8>> {
        let Some(house) = self.visiting_house() else { return Vec::new() };
        self.forget_songs(house);
        let playing = playing();
        (playing.range((house, 0)..=(house, u64::MAX)))
            .map(|(&(_, actor), now)| play(actor, now.animation))
            .collect()
    }
}
