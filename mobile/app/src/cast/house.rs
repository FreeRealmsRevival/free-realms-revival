//! The furniture of a house has a room of its own among the actors: however much there is of it, it pushes out
//! nobody, and nobody pushes it out. Pieces that look the same share one body and are drawn together; one that
//! does something of its own, such as a domino that falls, has its own body until it stands still again.
use super::{MOST_GLOW, Person, Queue, REST_REACH, STAND, TAP_REACH};
use crate::{
    actor::{Character, Rig},
    effects::Standing,
    gpu::Gpu,
    library::Library,
    limits,
    scene::{Frustum, Instance, Skinned},
    solid::Piece,
    stage::On,
};
use fr_assets::effects::Row;
use freerealms_net::{Actor, ActorKind, wire::housing};
use glam::{Mat4, Vec3};
use std::{
    collections::{HashMap, HashSet},
    ops::Range,
    sync::Arc,
};

/// (R) As far as a look is loaded; it stays a quarter farther.
const REACH: f32 = 160.0;
/// (R) Different looks loaded at once. All furniture there is comes in about 1,400, from 580 models.
const LOOKS: usize = 1500;
/// (R) Pieces with a body of their own, the nearest first. The others stay as they are.
const BUSY: usize = 300;
/// (R) The nearest pieces, those that one can tap or use.
const NEAR: usize = 300;
/// (R) The nearest pieces that sound, and those that burn or smoke.
const SOUNDING: usize = 48;
const GLOWING: usize = 150;
/// (R) How far those are looked for.
const GLOW_REACH: f32 = 80.0;
pub(super) const EARSHOT: f32 = 60.0;
/// (R) Pieces of one look that show what goes with its clip, such as the spray of a fountain.
const TOGETHER: usize = 4;
/// Seconds until the nearest are chosen anew, and when something has changed.
const AGAIN_S: f32 = 0.3;
const SOON_S: f32 = 0.1;

/// What makes two pieces look the same.
#[derive(PartialEq, Eq, Hash)]
struct Wear {
    model: i32,
    texture: String,
    tint: String,
    tint_id: i32,
}

/// The body that pieces of one look share. It stands at the origin.
#[derive(Default)]
enum Shape {
    #[default]
    Unread,
    Coming,
    Here(Box<Character>),
    Broken,
}

impl Shape {
    fn body(&self) -> Option<&Character> {
        if let Self::Here(body) = self { Some(body) } else { None }
    }
}

struct Thing {
    person: Person,
    look: u32,
    /// The look it is seen in: the one before, until the new one is loaded.
    shown: Option<u32>,
    /// One gets around by it, so it comes before decoration.
    way: bool,
    busy: bool,
}

#[derive(Default)]
pub struct House {
    pieces: HashMap<u64, Thing>,
    numbers: HashMap<Wear, u32>,
    last: u32,
    looks: HashMap<u32, Shape>,
    /// Looks to load, the last one first, each with a piece that has it.
    wanted: Vec<(u32, u64)>,
    /// What the shared bodies draw, and which part of it belongs to which look.
    still: Vec<Instance>,
    herds: Vec<(u32, Range<usize>)>,
    /// Where everything stands, as long as nothing has changed.
    placed: Vec<Piece>,
    /// Those that move, or do something of their own.
    busy: Vec<u64>,
    near: Vec<u64>,
    sounding: Vec<u64>,
    glowing: Vec<Standing>,
    changed: bool,
    again: f32,
    /// Memory is short, until the player leaves.
    short: bool,
}

/// What a body does goes with particles: whose, which, and for how many seconds.
pub(super) type Due = (u64, Row, Option<f32>);

/// Whether an actor is furniture, and nothing but what the server makes of it: dressed ones are people.
pub(super) fn is_piece(actor: &Actor) -> bool {
    let bare = actor.head.is_empty() && actor.hair.is_empty() && actor.customization.is_empty() && actor.attachments.is_empty();
    actor.kind == ActorKind::Npc && housing::is_piece(actor.guid) && bare
}

fn is_way(file: &str) -> bool {
    ["door", "gate", "teleport", "stair", "ramp", "ladder"].iter().any(|part| file.contains(part))
}

impl House {
    /// The next house. Bodies for this one may still be on their way, so no number of a look is used again.
    pub fn clear(&mut self) {
        *self = Self { last: self.last, ..Self::default() };
    }

    pub fn add(&mut self, mut person: Person, file: &str) {
        let Actor { guid, model, tint_id, .. } = person.actor;
        let wear = Wear { model, texture: person.actor.texture.clone(), tint: person.actor.tint.clone(), tint_id };
        let look = *self.numbers.entry(wear).or_insert_with(|| {
            self.last = self.last.wrapping_add(1);
            self.last
        });
        self.looks.entry(look).or_default();
        let old = self.pieces.remove(&guid);
        if let Some(old) = &old {
            (person.base, person.clear) = (old.person.base.clone(), old.person.clear);
        }
        let shown = old.as_ref().and_then(|old| old.shown);
        if shown == Some(look)
            && let Some(body) = self.looks.get(&look).and_then(Shape::body)
        {
            person.sized(body);
        }
        let busy = old.is_some_and(|old| old.busy);
        self.pieces.insert(guid, Thing { person, look, shown, way: is_way(file), busy });
        self.change();
        self.wake(guid);
    }

    /// Look anew at what is where, at the end of this frame.
    fn change(&mut self) {
        self.changed = true;
        self.again = self.again.min(SOON_S);
    }

    pub fn remove(&mut self, guid: u64) {
        if self.pieces.remove(&guid).is_some() {
            self.change();
        }
    }

    pub fn get(&self, guid: u64) -> Option<&Person> {
        self.pieces.get(&guid).map(|thing| &thing.person)
    }

    /// Somebody whom the caller gives something to do.
    pub fn stir(&mut self, guid: u64) -> Option<&mut Person> {
        self.wake(guid);
        self.pieces.get_mut(&guid).map(|thing| &mut thing.person)
    }

    fn wake(&mut self, guid: u64) {
        if let Some(thing) = self.pieces.get_mut(&guid).filter(|thing| !thing.busy) {
            thing.busy = true;
            self.busy.push(guid);
        }
    }

    /// Its own body, or the one it shares.
    pub fn body(&self, guid: u64) -> Option<&Character> {
        let thing = self.pieces.get(&guid)?;
        thing.person.body.as_ref().or_else(|| self.looks.get(&thing.shown?)?.body())
    }

    pub fn len(&self) -> usize {
        self.pieces.len()
    }

    /// Everything as something solid.
    pub fn placed(&self) -> impl Iterator<Item = Piece> {
        let (live, kept) = if self.changed { (usize::MAX, 0) } else { (0, usize::MAX) };
        self.pieces.values().take(live).map(|thing| thing.person.piece()).chain(self.placed.iter().take(kept).copied())
    }

    /// The nearest ones.
    pub fn near(&self) -> impl Iterator<Item = &Person> {
        self.near.iter().filter_map(|guid| self.get(*guid))
    }

    pub fn look(&mut self, mut look: impl FnMut(&mut Person)) {
        for guid in &self.near {
            if let Some(thing) = self.pieces.get_mut(guid) {
                look(&mut thing.person);
            }
        }
    }

    pub fn glowing(&self) -> &[Standing] {
        &self.glowing
    }

    pub fn sounding(&self) -> impl Iterator<Item = (u64, Vec3, &Character)> {
        self.sounding.iter().filter_map(|guid| Some((*guid, self.get(*guid)?.feet, self.body(*guid)?)))
    }

    /// The skeletons of all bodies, by address.
    pub fn rigs(&self) -> impl Iterator<Item = usize> {
        self.looks.values().filter_map(Shape::body).map(|body| Arc::as_ptr(&body.rig) as usize)
    }

    /// Keep only the looks of what is near until the player leaves.
    pub fn rest(&mut self) {
        (self.short, self.again) = (true, 0.0);
    }

    /// A shared body has come; `None` when it cannot be loaded.
    pub fn dressed(&mut self, look: u32, body: Option<Character>, gpu: &Gpu) {
        if let Some(shape) = self.looks.get_mut(&look) {
            *shape = body.map_or(Shape::Broken, |body| {
                body.place(gpu, Mat4::IDENTITY);
                Shape::Here(Box::new(body))
            });
            self.change();
        }
    }

    pub fn update(&mut self, dt: f32, eye: Vec3, library: &Library, want: &mut impl FnMut(&Arc<Rig>, &str)) -> Vec<Due> {
        if self.pieces.len() > limits::PIECES {
            self.prune(eye);
        }
        let due = self.advance(dt, library, want);
        self.again -= dt;
        if self.again <= 0.0 {
            self.again = AGAIN_S;
            self.choose(eye);
        }
        if std::mem::take(&mut self.changed) {
            self.gather();
        }
        due
    }

    /// A server sent more than any house has: the nearest stay, and of all others those one gets around by.
    fn prune(&mut self, eye: Vec3) {
        let mut all: Vec<_> = self.pieces.iter().map(|(guid, t)| (!t.way, t.person.feet.distance(eye), *guid)).collect();
        all.select_nth_unstable_by(limits::PIECES, |a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        for (.., guid) in &all[limits::PIECES..] {
            self.pieces.remove(guid);
        }
        self.change();
    }

    fn advance(&mut self, dt: f32, library: &Library, want: &mut impl FnMut(&Arc<Rig>, &str)) -> Vec<Due> {
        let (mut due, mut together) = (Vec::new(), HashMap::new());
        for (look, shape) in &mut self.looks {
            if let Shape::Here(body) = shape {
                body.advance(dt);
                let rows: Vec<_> = body.due(dt).map(|(row, seconds)| (row.clone(), seconds)).collect();
                if !rows.is_empty() {
                    together.insert(*look, (rows, TOGETHER));
                }
            }
        }
        if !together.is_empty() {
            for guid in &self.near {
                let Some(thing) = self.pieces.get(guid).filter(|thing| thing.person.body.is_none()) else { continue };
                if let Some((rows, left)) = thing.shown.and_then(|look| together.get_mut(&look)).filter(|(_, left)| *left > 0) {
                    *left -= 1;
                    due.extend(rows.iter().map(|(row, seconds)| (*guid, row.clone(), *seconds)));
                }
            }
        }
        let Self { pieces, looks, busy, changed, .. } = self;
        let mut bodies = 0;
        // Who went and came back meanwhile is in the list twice.
        let mut seen = HashSet::new();
        busy.retain(|guid| {
            if !seen.insert(*guid) {
                return false;
            }
            let Some(thing) = pieces.get_mut(guid) else { return false };
            let (person, shape) = (&mut thing.person, looks.get(&thing.look));
            if let Some(shared) = shape.and_then(Shape::body) {
                // What its body does not know it cannot do.
                person.once.take_if(|slot| !shared.rig.has(slot));
                if !shared.rig.has(&person.base) {
                    person.base = STAND.into();
                }
            }
            let rests = |person: &Person| person.once.is_none() && person.base == STAND;
            let had = person.body.is_some();
            if bodies >= BUSY {
                person.body = None;
            } else if !had && !rests(person) {
                person.body = shape.and_then(Shape::body).map(|shared| shared.twin(library));
            }
            person.advance(dt, want);
            if rests(person) {
                person.body.take_if(|body| body.slot() == STAND && body.settled());
            }
            if let Some(body) = &person.body {
                bodies += 1;
                due.extend(body.due(dt).map(|(row, seconds)| (*guid, row.clone(), seconds)));
            }
            let glides = person.elapsed < person.length;
            *changed |= glides || had != person.body.is_some();
            thing.busy = glides || !rests(person) || person.body.is_some();
            // The last step of the way counts too.
            *changed |= !thing.busy;
            thing.busy
        });
        due
    }

    /// Which looks are loaded, and which pieces one can use, hears and sees burning.
    fn choose(&mut self, eye: Vec3) {
        let away = |(guid, thing): (&u64, &Thing)| (thing.person.feet.distance(eye), *guid);
        let mut order: Vec<_> = self.pieces.iter().map(away).collect();
        order.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let within = |reach: f32| order.iter().take_while(move |(away, _)| *away < reach).map(|(_, guid)| *guid);
        let reach = if self.short { REST_REACH } else { REACH };

        let (mut chosen, mut wanted) = (HashSet::new(), Vec::new());
        let ways = order.iter().filter(|(_, guid)| self.pieces[guid].way);
        for (away, guid) in ways.chain(&order).filter(|(away, _)| *away < reach * 1.25) {
            let Thing { look, shown, .. } = self.pieces[guid];
            for look in [Some(look), shown].into_iter().flatten() {
                if chosen.len() < LOOKS && chosen.insert(look) && *away < reach && matches!(self.looks.get(&look), Some(Shape::Unread)) {
                    wanted.push((look, *guid));
                }
            }
        }
        wanted.reverse();
        let known: HashSet<u32> = self.pieces.values().flat_map(|thing| [Some(thing.look), thing.shown]).flatten().collect();
        self.looks.retain(|look, _| known.contains(look));
        self.numbers.retain(|_, look| self.looks.contains_key(look));
        for (look, shape) in &mut self.looks {
            if !chosen.contains(look) && matches!(shape, Shape::Here(_)) {
                *shape = Shape::Unread;
                self.changed = true;
            }
        }

        let near: Vec<u64> = within(TAP_REACH).take(NEAR).collect();
        let sounds = |guid: &u64| self.body(*guid).is_some_and(|body| body.sounds.any());
        let sounding = within(EARSHOT).filter(sounds).take(SOUNDING).collect();
        let glow = |guid: u64| {
            // What burns on it belongs to this look.
            let key = guid ^ u64::from(self.pieces.get(&guid)?.shown?) << 24;
            let body = self.body(guid).filter(|body| !body.standing.is_empty())?;
            let rows = body.standing.iter().take(MOST_GLOW).cloned().collect();
            Some(Standing { key, place: self.get(guid)?.place(), rows, on: Some(On::Actor(guid)) })
        };
        let glowing = within(GLOW_REACH).filter_map(glow).take(GLOWING).collect();
        // Those with bodies of their own come nearest first, too.
        let ranks: HashMap<u64, usize> = if self.busy.len() > BUSY {
            order.iter().enumerate().map(|(rank, (_, guid))| (*guid, rank)).collect()
        } else {
            HashMap::new()
        };
        self.busy.sort_by_key(|guid| ranks.get(guid).copied());
        (self.wanted, self.near, self.sounding, self.glowing) = (wanted, near, sounding, glowing);
    }

    /// Have the next looks loaded. Half of the queue stays for people.
    pub fn ask(&mut self, jobs: &Queue) {
        while jobs.waiting() < limits::LOADS / 2
            && let Some((look, guid)) = self.wanted.pop()
        {
            if let (Some(shape @ Shape::Unread), Some(thing)) = (self.looks.get_mut(&look), self.pieces.get(&guid))
                && thing.look == look
            {
                jobs.dress(super::Whom::Look(look), 0, &thing.person.actor, &[STAND]);
                *shape = Shape::Coming;
            }
        }
    }

    fn gather(&mut self) {
        let mut herds: HashMap<u32, Vec<Mat4>> = HashMap::new();
        self.placed.clear();
        for thing in self.pieces.values_mut() {
            let person = &mut thing.person;
            self.placed.push(person.piece());
            if thing.shown != Some(thing.look)
                && let Some(body) = self.looks.get(&thing.look).and_then(Shape::body)
            {
                thing.shown = Some(thing.look);
                person.sized(body);
            }
            if let Some(look) = thing.shown.filter(|_| person.body.is_none()) {
                herds.entry(look).or_default().push(person.place());
            }
        }
        (self.still.clear(), self.herds.clear());
        for (look, places) in herds {
            let Some(body) = self.looks.get(&look).and_then(Shape::body) else { continue };
            let from = self.still.len();
            for skin in body.skins() {
                self.still.extend(places.iter().map(|place| Instance::of(skin.model.clone(), *place, Some(skin.clone()))));
            }
            self.herds.push((look, from..self.still.len()));
        }
    }

    /// Everything that does nothing of its own.
    pub fn still(&self) -> &[Instance] {
        &self.still
    }

    /// Pose what is in view, and give the bodies of those that do something of their own.
    pub fn draw<'a>(&'a self, gpu: &Gpu, frustum: &Frustum) -> impl Iterator<Item = &'a Skinned> {
        for (look, those) in &self.herds {
            let Some(body) = self.looks.get(look).and_then(Shape::body).filter(|body| body.moves()) else { continue };
            if self.still[those.clone()].iter().any(|one| frustum.sees(&one.bounds)) {
                body.place(gpu, Mat4::IDENTITY);
            }
        }
        let busy = self.busy.iter().filter_map(|guid| self.get(*guid)).filter(|person| frustum.sees(&person.room()));
        busy.filter_map(|person| person.body.as_ref().map(|body| (body, person.place()))).flat_map(|(body, place)| {
            body.place(gpu, place);
            body.pieces()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn actor(guid: u64, model: i32, x: f32) -> Actor {
        Actor { guid, kind: ActorKind::Npc, model, position: [x, 0.0, 0.0], attachments: Vec::new(), head: String::new(),
            hair: String::new(), ..super::super::tests::actor() }
    }

    const PIECE: u64 = 0x7f80_0000_0000_0000;

    /// More than a house may have: the nearest stay, and the way through it before all decoration. Nobody but
    /// furniture is in this room.
    #[test]
    fn a_house_too_full_keeps_its_doors_and_what_is_near() {
        let mut house = House::default();
        for i in 0..limits::PIECES as u64 + 500 {
            let file = if i % 2000 == 499 { "hsg_door_01.adr" } else { "hsg_chair_01.adr" };
            house.add(Person::new(actor(PIECE + i, (i % 2000) as i32, i as f32 * 0.01), None), file);
        }
        house.prune(Vec3::ZERO);
        assert_eq!(house.len(), limits::PIECES);
        let last = limits::PIECES as u64 - 1;
        assert!((0..last).all(|i| house.get(PIECE + i).is_some()) && house.get(PIECE + last).is_none());
        assert!(house.get(PIECE + last + 500).is_some(), "the farthest is a door");
        // Doors are loaded first, then the nearest.
        house.choose(Vec3::ZERO);
        let next: Vec<i32> = house.wanted.iter().rev().map(|(_, guid)| house.get(*guid).unwrap().actor.model).collect();
        assert_eq!((next.len(), &next[..4]), (LOOKS, &[499, 0, 1, 2][..]));

        // A body that comes late from the last house fits nothing in the next one.
        let old: HashSet<u32> = house.looks.keys().copied().collect();
        house.clear();
        house.add(Person::new(actor(PIECE, 7, 0.0), None), "hsg_chair_01.adr");
        assert!(house.looks.len() == 1 && house.looks.keys().all(|look| !old.contains(look)));

        assert!(is_piece(&actor(osfr_tools::housing_service::fixture_actor_guid(0x7f00_0000_0000_0001), 1, 0.0)));
        let others = [ActorKind::Player, ActorKind::Npc].map(|kind| Actor { kind, ..super::super::tests::actor() });
        assert!(!others.iter().any(is_piece) && !is_piece(&actor(0x5255_5354_0000_0002, 1, 0.0)));
    }
}
