//! The doors of a house: a click opens one for everybody in the house, and the next click shuts it.
//!
//! The client has every plain door twice: `hsg_doubledoor_3x3` stands shut and is solid, and
//! `hsg_doubledoor_open_3x3` has its wings aside and a way through (its collision mesh). Both have the
//! moves and the sounds of opening and shutting. (R) How the original server changed one for the other
//! isn't known. A new model on the same actor (35/14) would lose the material of the door, as the
//! client takes only the model's name there (0096bd90). So the open door is an actor of its own, and
//! the shut one, which the client's fixture record names, waits far below it.
//!
//! What is open belongs to the house, not to a player, and isn't saved. While somebody decorates,
//! every door is shut, so that they can pick it up and move it.
use super::*;
use crate::abilities::effect_packets::encode_remove_gracefully;
use crate::housing_native::PositionUpdate;
use crate::housing_service::{FixtureActor, HousingReply, OPEN_DOORS};
use crate::startup_world::NpcSpawn;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Mutex, MutexGuard, PoisonError},
};

/// The wings take 1.5 seconds (`.adr`).
const REST_MS: u64 = 1_500;
/// (R)
const BELOW_M: f32 = 500.0;
/// `amb_oneshot_01`, `amb_oneshot_02` and `amb_loop_01`.
const OPENS: i32 = 2001;
const SHUTS: i32 = 2002;
const STANDS_OPEN: i32 = 2100;

struct Doors {
    /// House and the actor of the shut door -> the actor of the open one.
    open: BTreeMap<(u64, u64), u64>,
    /// Open doors so far: each gets an actor guid of its own.
    count: u64,
    decorated: BTreeSet<u64>,
    /// A house, and what everybody in it is sent at the next tick.
    due: Vec<(u64, Vec<u8>)>,
}

static DOORS: Mutex<Doors> =
    Mutex::new(Doors { open: BTreeMap::new(), count: 0, decorated: BTreeSet::new(), due: Vec::new() });

fn doors() -> MutexGuard<'static, Doors> {
    DOORS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The houses in which somebody decorates now.
pub fn note_decorated(houses: BTreeSet<u64>) {
    doors().decorated = houses;
}

/// The doors that open and shut now, each packet with its house.
pub fn due_doors() -> Vec<(u64, Vec<u8>)> {
    std::mem::take(&mut doors().due)
}

/// For who leaves this house: its open doors go with the furniture.
pub(super) fn left_open(house: u64) -> Vec<Vec<u8>> {
    let doors = doors();
    let open = doors.open.range((house, 0)..=(house, u64::MAX));
    open.map(|(_, open)| encode_remove_gracefully(*open, 0)).collect()
}

fn put(door: &NpcSpawn, lower: f32) -> io::Result<Vec<u8>> {
    let [x, y, z, w] = door.position;
    HousingReply::PositionUpdate(PositionUpdate {
        actor_guid: door.actor_id,
        position: [x, y - lower, z, w],
        orientation: door.tilt,
    })
    .encode_inner()
}

fn opened(door: &NpcSpawn, open_model: i32, open: u64) -> io::Result<Vec<Vec<u8>>> {
    let spawn = NpcSpawn { actor_id: open, model_id: open_model, ..door.clone() };
    Ok(vec![
        FixtureActor::Spawn(Box::new(spawn)).encode_inner()?,
        crate::encounter::animation(open, STANDS_OPEN, true),
        put(door, BELOW_M)?,
    ])
}

fn shut(door: &NpcSpawn, open: u64) -> io::Result<Vec<Vec<u8>>> {
    Ok(vec![put(door, 0.0)?, encode_remove_gracefully(open, 0)])
}

impl Gameplay {
    fn door(&self, house: u64, actor: u64) -> Option<(Box<NpcSpawn>, i32)> {
        self.housing.as_ref()?.service.door(house, actor)
    }

    /// A click on a door; `None` for every other target. The next tick shows it to everybody in the
    /// house, however far away (`due_doors`).
    pub(super) fn door_click(
        &mut self,
        target: u64,
        resting: bool,
        now_ms: u64,
    ) -> io::Result<Option<Outcome>> {
        let Some(house) = self.visiting_house() else { return Ok(None) };
        let mut doors = doors();
        let actor = (doors.open.range((house, 0)..=(house, u64::MAX)))
            .find(|(_, open)| **open == target)
            .map_or(target, |((_, actor), _)| *actor);
        let Some((door, open_model)) = self.door(house, actor) else { return Ok(None) };
        let mut out = Outcome::default();
        if resting {
            return Ok(Some(out));
        }
        if self.decorating() || doors.decorated.contains(&house) {
            out.replies.push(chat::system("The doors stay shut while somebody decorates this house."));
            return Ok(Some(out));
        }
        let packets = if let Some(open) = doors.open.remove(&(house, actor)) {
            let mut packets = shut(&door, open)?;
            packets.push(crate::encounter::animation(actor, SHUTS, false));
            packets
        } else {
            doors.count += 1;
            let open = OPEN_DOORS + doors.count;
            doors.open.insert((house, actor), open);
            let mut packets = opened(&door, open_model, open)?;
            packets.push(crate::encounter::animation(open, OPENS, false));
            packets
        };
        doors.due.extend(packets.into_iter().map(|packet| (house, packet)));
        drop(doors);
        self.achievement_session.one_shot_after = now_ms.saturating_add(REST_MS);
        Ok(Some(out))
    }

    /// Shut every door of the house this player begins to decorate. From now on they stay shut.
    pub(super) fn shut_doors(&self) -> io::Result<()> {
        let Some(house) = self.visiting_house() else { return Ok(()) };
        let mut doors = doors();
        doors.decorated.insert(house);
        let mut packets = Vec::new();
        doors.open.retain(|&(at, actor), open| {
            if at == house {
                packets.push(match self.door(house, actor) {
                    Some((door, _)) => shut(&door, *open),
                    None => Ok(vec![encode_remove_gracefully(*open, 0)]),
                });
            }
            at != house
        });
        let packets = packets.into_iter().collect::<io::Result<Vec<_>>>()?.concat();
        doors.due.extend(packets.into_iter().map(|packet| (house, packet)));
        Ok(())
    }

    /// The doors that stand open in the house just entered.
    pub(super) fn house_doors(&self) -> Vec<Vec<u8>> {
        let Some(house) = self.visiting_house() else { return Vec::new() };
        let doors = doors();
        (doors.open.range((house, 0)..=(house, u64::MAX)))
            .filter_map(|(&(_, actor), &open)| {
                let (door, open_model) = self.door(house, actor)?;
                opened(&door, open_model, open).ok()
            })
            .flatten()
            .collect()
    }
}
