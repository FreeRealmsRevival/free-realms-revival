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
//! every door is shut, so that they can pick it up and move it. A shut door is a solid block, and
//! whoever stands in it can't walk, so no door shuts on somebody: a click then only says so, and for
//! decorating it shuts once the doorway is free.
use super::*;
use crate::abilities::effect_packets::encode_remove_gracefully;
use crate::housing_native::PositionUpdate;
use crate::housing_service::{FixtureActor, HousingReply, OPEN_DOORS, creative::Door};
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
/// Half the thickness of the shut door (both `.cdt`), and (R) of a player.
const HALF_DEPTH_M: f32 = 0.25 + 0.4;
/// The height of the shut door, and (R) how far below it feet still count.
const HEIGHT_M: f32 = 3.0;
const BELOW_FEET_M: f32 = 0.5;

struct OpenDoor {
    actor: u64,
    /// The shut one, where it stood when it was opened.
    shut: Box<NpcSpawn>,
    half_width: f32,
}

impl OpenDoor {
    /// Whether somebody stands in the opening. (R) A door that lies flat has none.
    fn taken(&self, players: &[[f32; 3]]) -> bool {
        let NpcSpawn { position, rotation: [x, _, z, _], scale, .. } = *self.shut;
        let level = x.hypot(z);
        level >= 0.1
            && players.iter().any(|at| {
                let [east, up, north] = [0, 1, 2].map(|axis| at[axis] - position[axis]);
                let through = (east * x + north * z).abs() / level;
                let aside = (east * z - north * x).abs() / level;
                aside < self.half_width * scale
                    && through < HALF_DEPTH_M * scale.max(1.0)
                    && (-BELOW_FEET_M..HEIGHT_M * scale).contains(&up)
            })
    }
}

struct Doors {
    /// House and the actor of the shut door.
    open: BTreeMap<(u64, u64), OpenDoor>,
    /// Open doors so far: each gets an actor guid of its own.
    count: u64,
    decorated: BTreeSet<u64>,
    /// Where the players of each house stand.
    players: BTreeMap<u64, Vec<[f32; 3]>>,
    /// A house, and what everybody in it is sent at the next tick.
    due: Vec<(u64, Vec<u8>)>,
}

static DOORS: Mutex<Doors> =
    Mutex::new(Doors {
        open: BTreeMap::new(),
        count: 0,
        decorated: BTreeSet::new(),
        players: BTreeMap::new(),
        due: Vec::new(),
    });

impl Doors {
    /// Shut the doors of the houses in which somebody decorates, but for those with somebody in them.
    fn shut_for_decorating(&mut self) {
        let Self { open, decorated, players, due, .. } = self;
        open.retain(|(house, _), door| {
            let stays = !decorated.contains(house)
                || players.get(house).is_some_and(|players| door.taken(players));
            if !stays && let Ok(packets) = shut(door) {
                due.extend(packets.into_iter().map(|packet| (*house, packet)));
            }
            stays
        });
    }
}

fn doors() -> MutexGuard<'static, Doors> {
    DOORS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The houses in which somebody decorates now, and where the players of each house stand.
pub fn note_houses(decorated: BTreeSet<u64>, players: BTreeMap<u64, Vec<[f32; 3]>>) {
    let mut doors = doors();
    (doors.decorated, doors.players) = (decorated, players);
    doors.shut_for_decorating();
}

/// The doors that open and shut now, each packet with its house.
pub fn due_doors() -> Vec<(u64, Vec<u8>)> {
    std::mem::take(&mut doors().due)
}

/// For who leaves this house: its open doors go with the furniture.
pub(super) fn left_open(house: u64) -> Vec<Vec<u8>> {
    let doors = doors();
    let open = doors.open.range((house, 0)..=(house, u64::MAX));
    open.map(|(_, open)| encode_remove_gracefully(open.actor, 0)).collect()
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

fn shut(door: &OpenDoor) -> io::Result<Vec<Vec<u8>>> {
    Ok(vec![put(&door.shut, 0.0)?, encode_remove_gracefully(door.actor, 0)])
}

impl Gameplay {
    fn door(&self, house: u64, actor: u64) -> Option<(Box<NpcSpawn>, Door)> {
        self.housing.as_ref()?.service.door(house, actor)
    }

    /// A click on a door; `None` for every other target. The next tick shows it to everybody in the
    /// house, however far away (`due_doors`).
    pub(super) fn door_click(
        &mut self,
        target: u64,
        position: [f32; 3],
        resting: bool,
        now_ms: u64,
    ) -> io::Result<Option<Outcome>> {
        let Some(house) = self.visiting_house() else { return Ok(None) };
        let mut guard = doors();
        let doors = &mut *guard;
        let actor = (doors.open.range((house, 0)..=(house, u64::MAX)))
            .find(|(_, open)| open.actor == target)
            .map_or(target, |((_, actor), _)| *actor);
        let Some((door, Door { open_model, half_width })) = self.door(house, actor) else {
            return Ok(None);
        };
        let mut out = Outcome::default();
        if resting {
            return Ok(Some(out));
        }
        let packets = if let Some(open) = doors.open.get(&(house, actor)) {
            let others = doors.players.get(&house).map_or(&[][..], Vec::as_slice);
            if open.taken(&[position]) || open.taken(others) {
                out.replies.push(chat::system("Someone is standing in the doorway."));
                return Ok(Some(out));
            }
            let mut packets = shut(open)?;
            doors.open.remove(&(house, actor));
            packets.push(crate::encounter::animation(actor, SHUTS, false));
            packets
        } else if self.decorating() || doors.decorated.contains(&house) {
            out.replies.push(chat::system("The doors stay shut while somebody decorates this house."));
            return Ok(Some(out));
        } else {
            doors.count += 1;
            let open = OPEN_DOORS + doors.count;
            let mut packets = opened(&door, open_model, open)?;
            doors.open.insert((house, actor), OpenDoor { actor: open, shut: door, half_width });
            packets.push(crate::encounter::animation(open, OPENS, false));
            packets
        };
        doors.due.extend(packets.into_iter().map(|packet| (house, packet)));
        drop(guard);
        self.achievement_session.one_shot_after = now_ms.saturating_add(REST_MS);
        Ok(Some(out))
    }

    /// Shut the doors of the house this player begins to decorate. From now on they stay shut.
    pub(super) fn shut_doors(&self) {
        let Some(house) = self.visiting_house() else { return };
        let mut doors = doors();
        doors.decorated.insert(house);
        doors.shut_for_decorating();
    }

    /// An open door that was picked up or moved goes; the shut one is where the player put it.
    pub(super) fn forget_doors(&self, house: u64) {
        let Doors { open, due, .. } = &mut *doors();
        open.retain(|&(at, actor), door| {
            let stays = at != house
                || self.door(at, actor).is_some_and(|(now, _)| {
                    (now.position, now.tilt, now.scale) == (door.shut.position, door.shut.tilt, door.shut.scale)
                });
            if !stays {
                due.push((house, encode_remove_gracefully(door.actor, 0)));
            }
            stays
        });
    }

    /// The doors that stand open in the house just entered.
    pub(super) fn house_doors(&self) -> Vec<Vec<u8>> {
        let Some(house) = self.visiting_house() else { return Vec::new() };
        let doors = doors();
        (doors.open.range((house, 0)..=(house, u64::MAX)))
            .filter_map(|(&(_, actor), open)| {
                let (door, Door { open_model, .. }) = self.door(house, actor)?;
                opened(&door, open_model, open.actor).ok()
            })
            .flatten()
            .collect()
    }
}
