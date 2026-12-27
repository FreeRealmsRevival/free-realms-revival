//! The domino pieces of a house. A click fells a Yeti Domino, which knocks over the ones in front
//! of it, and so on. A finale block sends up fireworks for everybody near, at the end of a chain or
//! with a click.
//!
//! From the client: the texts of the items, and the yeti's moves. (R) How far a yeti reaches and how
//! long it falls (`dominos` in housing_settings.json), and that they stay down until somebody clicks
//! one that lies, which stands all of them up: the item for that, the Mass Domino Reset Button (2806),
//! has no model in the client. The finale's model has no movement and no effect of its own, so the
//! server names one of the client's composite effects (`finales`); (R) which one it was isn't known.
//!
//! What lies belongs to the house, not to a player, and isn't saved.
use super::*;
use crate::abilities::effect_packets::encode_play_composite_effect;
use crate::encounter::animation;
use crate::housing::FixtureTransform;
use crate::housing_service::{creative::Domino, fixture_actor_guid};
use std::{
    collections::BTreeSet,
    sync::{Mutex, MutexGuard, PoisonError},
};

/// (R) As long as the effect lasts.
const FINALE_REST_MS: u64 = 4_000;
const DOMINO_REST_MS: u64 = 1_500;
/// Half of the finale block's side (model bounds).
const FINALE_HALF_M: f32 = 1.7;
/// (R) A yeti is 2.4 m high; one on another floor stays up.
const STEP_M: f32 = 2.0;
/// `loc_stand`, `com_death_01`, `com_death_static_01` and `com_get_up`.
const STANDS: i32 = 1;
const FALLS: i32 = 1151;
const LIES: i32 = 1152;
const GETS_UP: i32 = 1403;

struct Dominos {
    /// House and actor.
    fallen: BTreeSet<(u64, u64)>,
    /// When, house and actor, and what everybody in the house is sent.
    due: Vec<(u64, (u64, u64), Vec<u8>)>,
    /// Houses in which no chain goes on.
    stopped: BTreeSet<u64>,
}

static DOMINOS: Mutex<Dominos> =
    Mutex::new(Dominos { fallen: BTreeSet::new(), due: Vec::new(), stopped: BTreeSet::new() });

fn dominos() -> MutexGuard<'static, Dominos> {
    DOMINOS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The packets whose time has come, each with its house.
pub fn due_dominos(now_ms: u64) -> Vec<(u64, Vec<u8>)> {
    let Dominos { fallen, due, stopped } = &mut *dominos();
    let stopped = std::mem::take(stopped);
    let (now, mut later): (Vec<_>, Vec<_>) =
        std::mem::take(due).into_iter().partition(|(at, ..)| *at <= now_ms);
    later.retain(|(_, piece, _)| {
        let stays = !stopped.contains(&piece.0);
        if !stays {
            fallen.remove(piece);
        }
        stays
    });
    *due = later;
    now.into_iter().map(|(_, (house, _), packet)| (house, packet)).collect()
}

struct Piece {
    actor: u64,
    at: [f32; 3],
    facing: [f32; 4],
    scale: f32,
    domino: Option<Domino>,
    finale: Option<i32>,
}

impl Piece {
    /// How long after this one `other` is hit, if it is a domino and that stands in front of it.
    fn knocks(&self, other: &Piece) -> Option<u64> {
        let domino = self.domino?;
        let [x, _, z, _] = self.facing;
        let level = x.hypot(z);
        if level < 0.1 {
            return None;
        }
        let [east, up, north] = [0, 1, 2].map(|axis| other.at[axis] - self.at[axis]);
        let ahead = (east * x + north * z) / level;
        let aside = (east * z - north * x).abs() / level;
        let edge = other.finale.map_or(0.0, |_| FINALE_HALF_M * other.scale);
        let hit = ahead > 0.0
            && ahead <= domino.reach * self.scale + edge
            && aside <= domino.width * self.scale + edge
            && up.abs() <= STEP_M * self.scale;
        hit.then_some(domino.delay_ms)
    }
}

/// Every piece the fall of `first` brings down, with the time after the click.
fn chain(mut standing: Vec<Piece>, first: u64) -> Vec<(u64, Piece)> {
    let mut falling: Vec<(u64, Piece)> =
        standing.extract_if(.., |piece| piece.actor == first).map(|piece| (0, piece)).collect();
    let mut next = 0;
    while let Some((after, piece)) = falling.get(next) {
        let hit: Vec<_> = standing
            .extract_if(.., |other| piece.knocks(other).is_some())
            .filter_map(|other| Some((after + piece.knocks(&other)?, other)))
            .collect();
        falling.extend(hit);
        next += 1;
    }
    falling
}

impl Gameplay {
    /// The dominos and finales of the house this player is in.
    fn domino_pieces(&self, house: u64) -> Vec<Piece> {
        let Some(session) = &self.housing else { return Vec::new() };
        let Ok(lot) = session.service.lot(house) else { return Vec::new() };
        let piece = |saved: &crate::housing::SavedFixture| {
            let row = (session.service.config().rows.iter())
                .find(|row| row.fixture_definition_id == saved.fixture_definition_id)?;
            let item = row.item_definition_id;
            let (domino, finale) = (session.service.domino(item), session.service.finale(item));
            (domino.is_some() || finale.is_some()).then(|| Piece {
                actor: fixture_actor_guid(saved.fixture_guid),
                at: saved.transform.position,
                facing: FixtureTransform::facing(saved.transform.rotation),
                scale: saved.transform.scale,
                domino,
                finale,
            })
        };
        lot.fixtures.iter().filter_map(piece).collect()
    }

    /// A click on a domino, or (R) on a finale block; `None` for every other target. The next tick
    /// shows it to everybody in the house (`due_dominos`). While a chain runs, nothing else starts.
    pub(super) fn domino_click(&mut self, target: u64, resting: bool, now_ms: u64) -> Option<Outcome> {
        let house = self.visiting_house()?;
        let (item, _) = self.lot_fixture(target)?;
        let service = &self.housing.as_ref()?.service;
        let rest = if service.domino(item).is_some() {
            DOMINO_REST_MS
        } else {
            service.finale(item)?;
            FINALE_REST_MS
        };
        let mut dominos = dominos();
        let mut out = Outcome::default();
        if resting {
            return Some(out);
        }
        if dominos.due.iter().any(|(_, (at, _), _)| *at == house) {
            out.replies.push(chat::system("Wait until the last domino has fallen."));
            return Some(out);
        }
        if dominos.fallen.contains(&(house, target)) {
            let lying: Vec<_> = dominos.fallen.extract_if((house, 0)..=(house, u64::MAX), |_| true).collect();
            for (_, actor) in lying {
                dominos.due.push((now_ms, (house, actor), animation(actor, STANDS, true)));
                dominos.due.push((now_ms, (house, actor), animation(actor, GETS_UP, false)));
            }
        } else {
            let mut pieces = self.domino_pieces(house);
            pieces.retain(|piece| !dominos.fallen.contains(&(house, piece.actor)));
            for (after, Piece { actor, at, finale, .. }) in chain(pieces, target) {
                let when = now_ms.saturating_add(after);
                if let Some(effect) = finale {
                    dominos.due.push((when, (house, actor), encode_play_composite_effect(actor, effect, at)));
                } else {
                    dominos.fallen.insert((house, actor));
                    dominos.due.push((when, (house, actor), animation(actor, LIES, true)));
                    dominos.due.push((when, (house, actor), animation(actor, FALLS, false)));
                }
            }
        }
        drop(dominos);
        self.achievement_session.one_shot_after = now_ms.saturating_add(rest);
        Some(out)
    }

    /// Somebody begins to decorate this house: a chain that still runs ends at the next tick.
    pub(super) fn stop_dominos(&self) {
        dominos().stopped.extend(self.visiting_house());
    }

    /// A domino that was taken away stands when it is put down again.
    pub(super) fn forget_dominos(&self, house: u64) {
        let Some(session) = &self.housing else { return };
        dominos()
            .fallen
            .retain(|&(at, actor)| at != house || session.service.place_of(house, actor).is_some());
    }

    /// What lies in the house just entered.
    pub(super) fn house_dominos(&self) -> Vec<Vec<u8>> {
        let Some(house) = self.visiting_house() else { return Vec::new() };
        self.forget_dominos(house);
        let dominos = dominos();
        (dominos.fallen.range((house, 0)..=(house, u64::MAX)))
            .map(|&(_, actor)| animation(actor, LIES, true))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn yeti(actor: u64, at: [f32; 3], yaw: f32) -> Piece {
        let domino = Some(Domino { reach: 3.0, width: 1.0, delay_ms: 700 });
        Piece { actor, at, facing: FixtureTransform::facing([yaw, 0.0, 0.0, 0.0]), scale: 1.0, domino, finale: None }
    }

    #[test]
    fn a_yeti_knocks_over_those_in_front_of_it_up_to_the_finale() {
        let east = std::f32::consts::FRAC_PI_2;
        let row = || {
            vec![
                yeti(1, [0.0, 0.0, 0.0], 0.0),
                yeti(2, [0.0, 0.0, 2.5], east),
                yeti(3, [2.5, 0.0, 2.5], east),
                yeti(4, [0.0, 0.0, -2.0], 0.0),  // behind the first
                yeti(5, [0.0, 0.0, 6.0], 0.0),   // too far from the second, which looks east
                yeti(6, [4.5, 4.0, 2.5], 0.0),   // on the floor above
                Piece { domino: None, finale: Some(5349), ..yeti(7, [7.0, 0.0, 2.5], 0.0) },
            ]
        };
        let hit = |first| chain(row(), first).iter().map(|(after, piece)| (*after, piece.actor)).collect::<Vec<_>>();
        assert_eq!(hit(1), [(0, 1), (700, 2), (1_400, 3), (2_100, 7)]);
        assert_eq!(hit(5), [(0, 5)]);
        assert_eq!(hit(7), [(0, 7)], "a finale knocks nothing over");
        assert!(hit(8).is_empty());
    }
}
