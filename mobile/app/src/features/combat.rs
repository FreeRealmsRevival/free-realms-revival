//! Fighting, in the world and inside a battle: who is an enemy, the chosen target, the attack and the
//! abilities with their energy and rest, health, and what every blow did.
use crate::{
    feature::{Action, Feature, Game},
    fonts::Face,
    hud::{Color, GOLD, Rect, WHITE},
    icons::Icon,
    pad::Button,
    input::{Disc, Key, Mode, Screen},
    stage::{On, Shape},
    classic::{self, Socket, foes},
    ui::{Edge, GAP, ROW, Spot, Ui},
    worlds,
};
use super::talk::{REACH, left};
use freerealms_net::{
    ActorKind, Event, text,
    wire::{
        Op,
        combat::{self, Ability, Blow, Cursor, News},
        items::{self, Items},
        minigame,
        talk,
    },
};
use glam::{Vec2, Vec3};
use std::{
    collections::HashMap,
    f32::consts::{PI, TAU},
};

const RED: Color = [0.86, 0.16, 0.14, 1.0];
const HURT: Color = [1.0, 0.42, 0.36, 1.0];
const HEAL: Color = [0.55, 1.0, 0.55, 1.0];
const DULL: Color = [0.85, 0.85, 0.85, 1.0];

/// (R) The server measures an ability's range to the middle of the enemy, and says nothing to a plain
/// attack from farther away (`kits/cast.rs`). Both move, so the last bit is left out.
const SLACK: f32 = 0.4;
/// (R) How far the nearest enemy is looked for.
const LOOK: f32 = 25.0;
/// (R) The next enemy is taken by itself after a win, when it is this near.
const NEXT: f32 = 10.0;
/// (R) More enemies than any place has: a server must not fill the memory.
const MOST: usize = 512;
/// (R) A fight is over this long after the last blow.
const CALM_S: f32 = 8.0;
/// (R) Inside a battle it also goes on while an enemy is near, or while the next round is awaited, at most this long.
const ROUND_S: f32 = 20.0;
/// Global.Text of a refusal for want of a target, and for want of energy.
const NO_TARGET: i32 = 288;
const NO_ENERGY: i32 = 285;
/// The fighting job every player has from the start (the Brawler).
const FIRST_JOB: i32 = 43;
const JOB: &str = "job";
/// (R) Walking up to an enemy is given up after this long, or beyond this distance.
const WALK_S: f32 = 5.0;
const WALK_M: f32 = 30.0;
/// The plain attack rests this long where the table of abilities knows no better.
const BASIC_S: f32 = 0.65;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Foe {
    cursor: Cursor,
    /// Now and at most. Somebody who only starts a battle has none.
    health: Option<(i32, i32)>,
}

impl Foe {
    /// It can be fought here.
    fn fights(&self) -> bool {
        matches!(self.cursor, Cursor::Foe | Cursor::Opponent) && self.health.is_some_and(|(now, _)| now > 0)
    }

    /// A click on it opens the card of a battle.
    fn starts(&self) -> bool {
        self.cursor == Cursor::Foe && self.health.is_none()
    }
}

/// What a battle asks for.
#[derive(Default)]
struct Goals {
    /// The run they belong to: the card tells them again in the battle's place.
    run: i32,
    /// The main ones that are not met, with their names.
    open: Vec<(u32, i32)>,
    any: bool,
}

impl Goals {
    fn hear(&mut self, offer: &minigame::Offer) {
        /// A battle's own goals have category 0, those of a minigame 1; the rest is extra.
        const MAIN: u32 = 1;
        if offer.running && self.any && self.run == offer.key {
            return;
        }
        let main = offer.goals.iter().filter(|goal| goal.category <= MAIN);
        let open: Vec<_> = main.map(|goal| (goal.id, goal.name)).collect();
        *self = Self { run: offer.key, any: !open.is_empty(), open };
    }

    fn met(&self) -> bool {
        self.any && self.open.is_empty()
    }
}

/// The player walks up to an enemy to use a slot of the bar on it.
#[derive(Clone, Copy)]
struct Approach {
    guid: u64,
    slot: usize,
    until: f32,
}

/// A number that rises from where a blow fell.
struct Float {
    at: Vec3,
    text: String,
    color: Color,
    em: f32,
    age: f32,
    /// To which side it drifts, and how far out it began: -1 is a hand's breadth to the left.
    side: f32,
}

impl Float {
    /// How long it is there.
    const LASTS_S: f32 = 1.3;
    /// (R) As seen in recordings of the original: it comes large, shrinks while it rises, and drifts aside.
    fn look(&self) -> (Vec2, f32, f32) {
        let part = self.age / Self::LASTS_S;
        let size = 1.0 + 0.45 * (1.0 - self.age / 0.25).max(0.0) - 0.30 * part;
        let aside = self.side * (22.0 + 34.0 * part);
        (Vec2::new(aside, -22.0 - 52.0 * part), self.em * size, ((1.0 - part) * 3.0).clamp(0.0, 1.0))
    }
}

#[derive(Default)]
pub struct Combat {
    foes: HashMap<u64, Foe>,
    bar: Vec<Option<Ability>>,
    /// When each slot can be used again, and how long it rests in all.
    rests: [(f32, f32); 8],
    /// The slot used last: a refusal is about it.
    last: usize,
    health: Option<(i32, i32)>,
    energy: Option<(i32, i32)>,
    boss: Option<u64>,
    /// For how long its bar has been there.
    boss_s: f32,
    floats: Vec<Float>,
    /// The fight goes on until then.
    until: f32,
    fighting: bool,
    /// When "too far" may be said again.
    hush: f32,
    approach: Option<Approach>,
    /// Inside a battle: how long no enemy has been standing. Most come in rounds, some seconds apart.
    lull: Option<f32>,
    goals: Goals,
    /// Something chosen that is no enemy: a cage, a chest, a door, somebody to talk to.
    thing: Option<u64>,
    /// The card of a battle came to somebody whose job does not fight.
    ask_job: bool,
    items: Items,
    /// How long the player has not hit back in a fight, and how often they did since the game began.
    idle: f32,
    strikes: u32,
}

impl Combat {
    fn foe(&self, guid: u64) -> Option<&Foe> {
        self.foes.get(&guid)
    }

    fn ability(&self, slot: usize) -> Option<Ability> {
        self.bar.get(slot).copied().flatten()
    }

    /// The enemies that can be fought, the nearest first.
    fn near(&self, game: &Game, reach: f32) -> Vec<u64> {
        let fights = self.foes.iter().filter(|(_, foe)| foe.fights());
        let mut near: Vec<_> = fights.filter_map(|(guid, _)| Some((game.distance(*guid)?, *guid))).collect();
        near.retain(|(away, _)| *away <= reach);
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.into_iter().map(|(_, guid)| guid).collect()
    }

    /// The chosen enemy.
    fn target(&self, game: &Game) -> Option<u64> {
        game.desk.selected.filter(|guid| self.foe(*guid).is_some_and(Foe::fights))
    }

    /// Choose the nearest enemy, or the one after the chosen one.
    fn next(&self, game: &mut Game) {
        let near = self.near(game, LOOK);
        let after = near.iter().position(|guid| Some(*guid) == game.desk.selected).map_or(0, |at| at + 1);
        match near.get(after).or(near.first()) {
            Some(guid) => game.desk.selected = Some(*guid),
            None => game.say("No enemies nearby."),
        }
    }

    fn engage(&mut self, game: &Game) {
        self.until = game.time + CALM_S;
    }

    /// Use a slot of the bar on the target.
    fn strike(&mut self, game: &mut Game, slot: usize) {
        if self.health.is_some_and(|(now, _)| now <= 0) || self.rests.get(slot).is_none_or(|(at, _)| game.time < *at) {
            return;
        }
        let Some(ability) = self.ability(slot) else {
            if slot == 0 {
                game.open_beside(JOB);
            }
            return;
        };
        // The plain attack looks for somebody and walks there; the others may need no enemy.
        let look = if slot == 0 { LOOK } else { ability.range - SLACK };
        // Whoever is in reach comes before one who is not.
        let reach = ability.range - SLACK;
        let far = |guid| game.distance(guid).is_none_or(|away| away > reach);
        if self.target(game).is_none_or(far)
            && let Some(guid) = self.near(game, look).first().copied()
            && (self.target(game).is_none() || !far(guid))
        {
            game.desk.selected = Some(guid);
        }
        let target = self.target(game);
        // What needs no enemy, such as healing, is the server's to know.
        if slot == 0 && target.is_none() {
            // Between two rounds of a battle the line at the top says it.
            if self.lull.is_none() {
                self.complain(game, "No enemies nearby.".into());
            }
            return;
        }
        let away = target.filter(|_| ability.range > 0.0).and_then(|guid| game.distance(guid));
        if away.is_some_and(|away| away > reach) {
            return self.walk_up(game, target, slot);
        }
        self.stop(game);
        if self.energy.is_some_and(|(now, _)| now < ability.energy) {
            return self.complain(game, label(NO_ENERGY, "Not enough energy."));
        }
        let person = target.and_then(|guid| game.person(guid));
        if let Some(way) = person.map(|person| person.feet - game.player.feet).filter(|way| way.length() > 0.1) {
            game.player.yaw = way.z.atan2(way.x);
        }
        game.send(&combat::attack(slot as i32, target.unwrap_or(0)));
        let rest = combat::rest_ms(ability.id).map_or(BASIC_S, |ms| ms as f32 / 1000.0);
        self.rests[slot] = (game.time + rest, rest);
        self.last = slot;
        (self.idle, self.strikes) = (0.0, self.strikes.saturating_add(1));
        self.engage(game);
    }

    /// Walk to the enemy, and use the slot there.
    fn walk_up(&mut self, game: &mut Game, target: Option<u64>, slot: usize) {
        if let Some(approach) = &mut self.approach {
            return approach.slot = slot;
        }
        let guid = target.filter(|guid| game.distance(*guid).is_some_and(|away| away <= WALK_M));
        match guid.filter(|_| game.input.walk() == Vec2::ZERO && game.input.buttons()) {
            Some(guid) => self.approach = Some(Approach { guid, slot, until: game.time + WALK_S }),
            None => self.complain(game, "Too far away. Move closer.".into()),
        }
    }

    fn stop(&mut self, game: &mut Game) {
        if self.approach.take().is_some() {
            forward(game, false);
        }
    }

    /// One step of the way to an enemy. Who leads the player has the last word.
    fn approach(&mut self, game: &mut Game) {
        /// (R) How fast the camera turns to the enemy, in radians per second.
        const TURN: f32 = 7.0;
        let Some(Approach { guid, slot, until }) = self.approach else { return };
        let free = game.input.buttons() && !game.input.led() && self.health.is_none_or(|(now, _)| now > 0);
        let there = game.person(guid).map(|person| person.feet - game.player.feet);
        let (Some(way), Some(away)) = (there, game.distance(guid)) else { return self.stop(game) };
        if !free || self.target(game) != Some(guid) {
            return self.stop(game);
        }
        if game.time > until {
            self.stop(game);
            return self.complain(game, "You can't get there. Move closer.".into());
        }
        let reach = self.ability(slot).map_or(0.0, |ability| ability.range) - SLACK;
        // A little nearer than it must be: the enemy moves too.
        if away <= reach * 0.9 {
            self.stop(game);
            return self.strike(game, slot);
        }
        let yaw = &mut game.desk.follow.yaw;
        let off = (way.z.atan2(way.x) - *yaw + PI).rem_euclid(TAU) - PI;
        let turn = TURN * game.dt;
        *yaw += off.max(-turn).min(turn);
        forward(game, off.abs() < 0.5);
    }

    /// Say why nothing happens, but not at every press.
    fn complain(&mut self, game: &mut Game, line: String) {
        if game.time >= self.hush {
            self.hush = game.time + 2.0;
            game.say(line);
            game.hear("UI_Error");
        }
    }

    fn float(&mut self, game: &Game, on: u64, text: String, color: Color, large: bool) {
        /// More than this at once cannot be read.
        const MOST: usize = 24;
        let at = if on == game.me() {
            game.player.feet + Vec3::Y * 2.2
        } else {
            let Some(person) = game.person(on) else { return };
            person.top()
        };
        // Several at once go to different sides: what hurts the player to the left, what helps to the right.
        let near = self.floats.iter().filter(|other| other.age < 0.7 && other.at.distance(at) < 1.0);
        let out = near.filter(|other| other.color == color).count() as f32;
        let side = match () {
            () if color == HURT => -1.0 - out * 1.4,
            () if color == HEAL => 1.0 + out * 1.4,
            () => [0.0, 1.4, -1.4, 2.8, -2.8][out as usize % 5],
        };
        self.floats.push(Float { at, text, color, em: if large { 34.0 } else { 22.0 }, age: 0.0, side });
        if self.floats.len() > MOST {
            self.floats.remove(0);
        }
    }

    fn blow(&mut self, game: &mut Game, blow: Blow) {
        let me = game.me();
        if blow.attacker != me && blow.target != me {
            return;
        }
        self.engage(game);
        // A summoner is shielded while its helpers stand.
        let number = match blow.damage {
            0 => "Blocked".into(),
            damage => format!("-{damage}{}", if blow.critical { "!!" } else { "" }),
        };
        self.float(game, blow.target, number, if blow.target == me { HURT } else { GOLD }, blow.critical);
        if blow.target != me {
            self.wound(game, blow.target, blow.health, blow.most);
        } else if game.desk.free() {
            // Whoever attacks is answered, unless the player is busy with something else.
            game.desk.selected = Some(blow.attacker).filter(|guid| self.foe(*guid).is_some_and(Foe::fights));
        }
    }

    fn wound(&mut self, game: &Game, guid: u64, now: i32, most: i32) {
        // Word of one who is gone would leave a ghost.
        if !self.foes.contains_key(&guid) && (game.person(guid).is_none() || self.foes.len() >= MOST) {
            return;
        }
        let foe = self.foes.entry(guid).or_insert(Foe { cursor: Cursor::None, health: None });
        foe.health = Some((now.max(0), most.max(1)));
    }

    /// The bar of a boss at the top. Everybody else has theirs over the head, see `Desk::foes`.
    fn boss(&mut self, game: &Game, ui: &mut Ui) {
        /// It comes down from above the screen.
        const DOWN_S: f32 = 0.3;
        let known = self.boss.and_then(|guid| Some((self.foe(guid)?.health?, game.person(guid)?.actor.shown())));
        let Some(((now, most), name)) = known else {
            self.boss_s = 0.0;
            return;
        };
        self.boss_s += game.dt;
        let mut place = ui.slot(Edge::Top, foes::boss_size(ui.safe().size().x));
        let up = (1.0 - self.boss_s / DOWN_S).max(0.0) * place.max.y;
        (place.min.y, place.max.y) = (place.min.y - up, place.max.y - up);
        foes::boss(ui, place, now as f32 / most.max(1) as f32, &name);
    }

    /// Nothing hits by itself, unlike in other games: who stands still is knocked out.
    fn hint(&self, game: &Game, ui: &mut Ui) {
        /// (R) So many attacks show that somebody knows, and after so long without one they may not.
        const KNOWS: u32 = 4;
        const IDLE_S: f32 = 4.0;
        let alive = self.health.is_none_or(|(now, _)| now > 0);
        let new = self.strikes < KNOWS || self.idle > IDLE_S;
        if self.fighting && alive && new && game.input.buttons() && self.ability(0).is_some() && !self.near(game, LOOK).is_empty() {
            let hint = ui.pad().map_or("Keep tapping the weapon!".into(), |kind| format!("Hold {} to attack!", kind.name(PADS[0]).0));
            let place = ui.slot(Edge::Top, Vec2::new(ui.hud.width(Face::Bold, 13.0, &hint) + 16.0, 26.0));
            ui.hud.glass(place, 0.75);
            ui.line(place.shrink(4.0), Face::Bold, 13.0, GOLD, &hint, 0.5);
        }
    }

    /// The abilities under the thumb, in a fight and where one is near. Whether they are there.
    fn buttons(&mut self, game: &mut Game, ui: &mut Ui) -> bool {
        let near = self.near(game, LOOK);
        if !game.input.buttons() || self.bar.is_empty() || !self.fighting && near.is_empty() {
            return false;
        }
        if let Some(thing) = game.desk.selected.filter(|guid| self.usable(game, *guid) || self.asked_for(game, *guid)) {
            self.thing = Some(thing);
        }
        // It keeps its button for as long as it can be reached, whoever is fought meanwhile.
        let near_by = |guid: u64| self.usable(game, guid) && game.distance(guid).is_some_and(|away| away <= REACH);
        let stays = |guid: &u64| near_by(*guid) || self.asked_for(game, *guid);
        self.thing = self.thing.filter(stays);
        let (mut used, orb) = (None, self.orb());
        game.desk.high_buttons = (ROW_ONE..self.bar.len()).any(|slot| self.ability(slot).is_some());
        for (slot, disc) in discs(&ui.screen).into_iter().enumerate() {
            let Some(ability) = self.ability(slot) else { continue };
            let (ready, rest) = self.rests[slot];
            let wait = if slot == 0 { 0.0 } else { ((ready - game.time) / rest.max(0.1)).clamp(0.0, 1.0) };
            let poor = self.energy.is_some_and(|(now, _)| now < ability.energy);
            let name = label(ability.name, "Ability");
            let name = if slot == 0 { "Attack" } else { &name };
            let pressed = ui.ability(disc, orb, &Icon::Image(ability.icon), name, wait);
            if let Some(button) = PADS.get(slot) {
                ui.hint(disc, *button);
            }
            let rect = Rect::around(disc.center, Vec2::splat(disc.radius * 2.0));
            if poor && wait <= 0.0 {
                ui.hud.disc(disc, [0.0, 0.0, 0.0, 0.55], 0.0);
            }
            if wait > 0.0 {
                let left = (ready - game.time).ceil().to_string();
                ui.line(rect, Face::Bold, 18.0, WHITE, &left, 0.5);
            }
            // The plain attack goes on while the button is held.
            if pressed || slot == 0 && ui.held(rect) {
                used = Some(slot);
            }
        }
        // Before a fight the bar at the bottom needs the place, and a tap on an enemy chooses them.
        if self.fighting && (near.len() > 1 || self.target(game).is_none() && !near.is_empty()) {
            let disc = switch(&ui.screen);
            if ui.round(disc, None, "Next", 0.0) {
                self.next(game);
            }
        }
        if let Some(slot) = used {
            self.strike(game, slot);
        }
        // After the attack, which chooses an enemy.
        if let Some(thing) = self.thing
            && ui.round(uses(&ui.screen), None, "Use", 0.0)
        {
            self.stop(game);
            game.desk.selected = Some(thing);
            game.desk.uses = true;
        }
        true
    }

    /// The disc of the present job.
    fn orb(&self) -> Socket {
        let job = self.items.jobs.get(&self.items.job).and_then(|job| text(job.name));
        classic::orb(&job.unwrap_or_default())
    }

    /// Its part of the bar at the bottom: the first abilities of the job while they do not lie under the thumb,
    /// and what of the bag is at hand. Empty places show where there is room, as in the original.
    fn tray(&mut self, game: &mut Game, ui: &mut Ui, arc: bool) {
        /// The abilities that the original's bar has.
        const FIRST: usize = 4;
        if !game.desk.bars() {
            return;
        }
        let calm = !arc && game.desk.mode() == Mode::Walk;
        let orb = self.orb();
        // The pet and the shop yield to these, and only the empty places to them: else the two would change turns.
        let own = |spot| matches!(spot, Spot::Ability(..) | Spot::Thing(_));
        let room = ui.dock_left(|spot| own(spot) || matches!(spot, Spot::Pet | Spot::Shop));
        let filled = self.items.bar.iter().filter(|slot| !slot.is_empty()).count();
        let known = (0..FIRST).filter(|slot| self.ability(*slot).is_some()).count();
        let orbs = if calm { FIRST.min(room.saturating_sub(filled)).max(known) } else { 0 };
        let mut used = None;
        // Between two fights a healing one is always at hand.
        let heals = (0..self.bar.len()).find(|slot| self.ability(*slot).is_some_and(|ability| combat::heals(ability.id)));
        let extra = heals.filter(|slot| calm && *slot >= orbs);
        let mut spare = ui.dock_left(own).saturating_sub(orbs + usize::from(extra.is_some()) + filled);
        for slot in (0..orbs).chain(extra) {
            let ability = self.ability(slot);
            let name = ability.map_or("No ability yet".into(), |ability| label(ability.name, "Ability"));
            let icon = ability.map(|ability| Icon::Image(ability.icon));
            if ui.dock(Spot::Ability(slot as u8, heals == Some(slot)), &name, (orb, icon.as_ref()), (0, 0.0)) && ability.is_some() {
                used = Some(slot);
            }
        }
        let mut request = None;
        for ((at, slot), spot) in self.items.bar.iter().enumerate().zip(0u8..) {
            if slot.is_empty() {
                if spare > 0 {
                    spare -= 1;
                    ui.dock(Spot::Thing(spot), "Empty slot", (Socket::Ring, None), (0, 0.0));
                }
                continue;
            }
            // What the server has switched off looks like one that still waits.
            let wait = if slot.enabled { slot.wait() } else { 1.0 };
            let name = text(slot.name).unwrap_or_default();
            let icon = Icon::item(slot.icon, slot.tint, 0);
            let pressed = ui.dock(Spot::Thing(spot), &name, (Socket::Ring, Some(&icon)), (0, wait));
            if slot.count > 1 {
                let place = ui.last_spot();
                ui.count(place, slot.count as u32);
            }
            if pressed && wait == 0.0 {
                request = Some(items::use_bar(at, game.me()));
            }
        }
        if let Some(request) = request {
            game.send(&request);
        }
        if let Some(slot) = used {
            self.strike(game, slot);
        }
    }

    /// The action button is for it, and not the attack.
    fn usable(&self, game: &Game, guid: u64) -> bool {
        let fought = self.foe(guid).is_some_and(|foe| foe.fights() || foe.starts());
        !fought && game.person(guid).is_some_and(|person| person.actor.interactable)
    }

    /// While they are chosen it is also for who starts a battle, and in somebody else's world for a player however
    /// far away.
    fn asked_for(&self, game: &Game, guid: u64) -> bool {
        let fought = || self.foe(guid).is_some_and(Foe::fights);
        let player = || !fought() && game.person(guid).is_some_and(|person| person.actor.kind == ActorKind::Player);
        let starts = || self.foe(guid).is_some_and(Foe::starts) && !left(game, guid);
        game.desk.selected == Some(guid) && (starts() || worlds::visiting().is_some() && player())
    }
}

/// Hold the key that walks ahead, and leave the controls of the screen as they are.
fn forward(game: &mut Game, on: bool) {
    let touched = game.input.touched;
    game.input.key(Key::Forward, on);
    game.input.touched = touched;
}

/// What a controller uses the first abilities with.
const PADS: [Button; 5] = [Button::West, Button::North, Button::RightShoulder, Button::RightTrigger, Button::RightStick];

/// The plain attack in place of the action button, the abilities in an arc over it and the jump. The last
/// three, which few have, make a second row: further to the left they would cover the player on a small phone.
fn discs(screen: &Screen) -> [Disc; 8] {
    let [_, _, right, bottom] = screen.insets;
    let at = |x: f32, y: f32, radius: f32| Disc { center: screen.size - Vec2::new(right + x, bottom + y), radius };
    [
        Disc { radius: 34.0, ..screen.act() },
        at(162.0, 134.0, 28.0),
        at(98.0, 170.0, 28.0),
        at(34.0, 170.0, 24.0),
        at(226.0, 170.0, 24.0),
        at(34.0, 220.0, 22.0),
        at(98.0, 220.0, 22.0),
        at(162.0, 220.0, 22.0),
    ]
}

/// How many abilities the first row holds.
const ROW_ONE: usize = 5;

/// The action button while the attack lies in its place: beside it, for the same thumb.
pub(super) fn uses(screen: &Screen) -> Disc {
    let [_, _, right, bottom] = screen.insets;
    Disc { center: screen.size - Vec2::new(right + 226.0, bottom + 110.0), radius: 28.0 }
}

/// The button for another target.
fn switch(screen: &Screen) -> Disc {
    let [_, _, right, bottom] = screen.insets;
    Disc { center: screen.size - Vec2::new(right + 228.0, bottom + 42.0), radius: 24.0 }
}

fn label(id: i32, otherwise: &str) -> String {
    text(id).filter(|text| !text.is_empty()).unwrap_or_else(|| otherwise.into())
}

impl Feature for Combat {
    fn name(&self) -> &'static str {
        "combat"
    }

    fn wants(&self) -> &'static [Op] {
        const OWN: usize = combat::NEWS.len();
        const ALL: [Op; OWN + 2 + Items::WANTS.len()] = {
            let mut all = [minigame::BATTLE_CARD; OWN + 2 + Items::WANTS.len()];
            let mut i = 0;
            while i < all.len() {
                if i < OWN {
                    all[i] = combat::NEWS[i];
                } else if i == OWN + 1 {
                    all[i] = minigame::GOALS;
                } else if i > OWN {
                    all[i] = Items::WANTS[i - OWN - 2];
                }
                i += 1;
            }
            all
        };
        &ALL
    }

    fn packet(&mut self, game: &mut Game, packet: &[u8]) {
        let me = game.me();
        let coins = self.items.coins;
        if self.items.read(packet) {
            // What a beaten enemy leaves.
            if self.fighting && self.items.coins > coins {
                self.float(game, me, format!("+{} coins", self.items.coins - coins), GOLD, false);
            }
            return;
        }
        if let Some(minigame::News::Offer(offer)) = minigame::news(packet) {
            self.ask_job = !offer.running && self.bar.iter().all(Option::is_none);
            self.goals.hear(&offer);
        } else if let Some(minigame::News::GoalMet(id)) = minigame::news(packet) {
            self.goals.open.retain(|goal| goal.0 != id);
        }
        let Some(news) = combat::read(packet) else { return };
        match news {
            News::Health { now, most } => self.health = Some((now, most)),
            News::Energy { now, most } => self.energy = Some((now, most)),
            News::Theirs { guid, now, most } if guid != me => self.wound(game, guid, now, most),
            News::Theirs { .. } | News::Lives { .. } | News::State { .. } | News::Cast { .. } => {}
            News::Changed { source, target, show, now, most, by, critical } => {
                if target != me && most > 0 {
                    self.wound(game, target, now, most);
                }
                if show && by != 0 && (source == me || target == me) {
                    let color = if by > 0 { HEAL } else if target == me { HURT } else { GOLD };
                    let number = if by > 0 { format!("+{by}") } else { format!("{by}{}", if critical { "!!" } else { "" }) };
                    self.float(game, target, number, color, critical);
                    if by < 0 {
                        let shake = if target == me { 0.8 } else { 0.35 };
                        game.desk.shake = game.desk.shake.max(shake);
                    }
                }
            }
            News::Cursors(rows) => {
                for (guid, cursor) in rows.into_iter().filter(|(guid, _)| *guid != me) {
                    if self.foes.len() >= MOST && !self.foes.contains_key(&guid) {
                        continue;
                    }
                    let known = self.foes.entry(guid).or_insert(Foe { cursor, health: None });
                    known.cursor = cursor;
                    if cursor == Cursor::Opponent {
                        self.lull.get_or_insert(0.0);
                    }
                }
            }
            News::Blow(blow) => self.blow(game, blow),
            News::Missed { attacker, target } => {
                if attacker == me || target == me {
                    self.engage(game);
                    self.float(game, target, if target == me { "Dodged" } else { "Miss" }.into(), DULL, false);
                }
            }
            News::Boss { guid, on } => self.boss = on.then_some(guid),
            News::Refused(why) => {
                // Nothing was used, so nothing rests.
                if let Some((at, _)) = self.rests.get_mut(self.last) {
                    *at = game.time + 0.5;
                }
                let line = if why == NO_TARGET { "Pick an enemy first.".into() } else { label(why, "Not now.") };
                self.complain(game, line);
            }
            News::Bar(bar) => {
                if self.bar != bar {
                    self.rests = Default::default();
                }
                self.bar = bar;
            }
        }
    }

    fn event(&mut self, game: &mut Game, event: &Event) {
        match event {
            Event::Zone(_) => {
                self.stop(game);
                (self.boss, self.until, self.fighting, self.lull) = (None, 0.0, false, None);
                self.thing = None;
                self.foes.clear();
                self.floats.clear();
            }
            Event::Removed { guid } => {
                let beaten = self.foes.remove(guid).is_some_and(|foe| foe.health.is_some_and(|(now, _)| now <= 0));
                self.boss = self.boss.filter(|boss| boss != guid);
                // After a win the next one in reach is the target.
                if beaten && self.fighting && game.desk.selected.is_none_or(|chosen| chosen == *guid) {
                    game.desk.selected = self.near(game, NEXT).first().copied();
                }
            }
            _ => {}
        }
    }

    fn reset(&mut self) {
        *self = Self { strikes: self.strikes, ..Self::default() };
    }

    fn update(&mut self, game: &mut Game) {
        for float in &mut self.floats {
            float.age += game.dt;
        }
        self.floats.retain(|float| float.age < Float::LASTS_S);
        // The other one of a duel: the server first tells their health with the first hit, and may name them as the
        // opponent before they are seen.
        for (guid, foe) in &mut self.foes {
            if foe.cursor == Cursor::Opponent && foe.health.is_none()
                && game.person(*guid).is_some_and(|person| person.actor.kind == ActorKind::Player)
            {
                foe.health = Some((1, 1));
            }
        }
        let rounds = self.fighting
            && !self.goals.met()
            && self.lull.is_some_and(|lull| lull > 0.0 && lull < ROUND_S || !self.near(game, LOOK).is_empty());
        let fighting = game.time < self.until || self.boss.is_some() || rounds;
        if fighting != std::mem::replace(&mut self.fighting, fighting) {
            if fighting { game.take(Mode::Fight) } else { game.leave() }
        }
        game.desk.foes.clear();
        game.desk.boss = self.boss;
        let shown = self.foes.iter().filter(|(guid, foe)| self.boss != Some(**guid) && foe.fights());
        game.desk.foes.extend(shown.filter_map(|(guid, foe)| {
            let (now, most) = foe.health?;
            // Somebody nobody has hurt has a bar only in a fight.
            (self.fighting || now < most).then_some((*guid, now as f32 / most.max(1) as f32))
        }));
        self.approach(game);
        self.idle = if self.fighting && self.approach.is_none() { self.idle + game.dt } else { 0.0 };
        let standing = self.foes.values().any(Foe::fights);
        if let Some(lull) = &mut self.lull {
            *lull = if standing { 0.0 } else { *lull + game.dt };
        }
        // Over the card, which opens after this feature has heard of it.
        if std::mem::take(&mut self.ask_job) {
            game.open_beside(JOB);
        }
        match self.target(game) {
            Some(guid) => {
                let reach = self.ability(0).map_or(0.0, |ability| ability.range) - SLACK;
                let near = game.distance(guid).is_some_and(|away| away <= reach);
                game.mark("target", On::Actor(guid), Shape::Ring(1.1, if near { RED } else { DULL }));
            }
            None => game.unmark("target"),
        }
        for key in game.pressed {
            if let Key::Number(number @ 1..=8) = key
                && game.input.buttons()
                // Without a job that fights, the first one asks for it.
                && (self.ability(usize::from(*number) - 1).is_some() || *number == 1 && !self.near(game, LOOK).is_empty())
            {
                self.strike(game, usize::from(*number) - 1);
            }
        }
    }

    fn tap(&mut self, game: &mut Game, _: Vec2, actor: Option<u64>) -> bool {
        // A second tap on the chosen enemy attacks it.
        let Some(guid) = actor.filter(|guid| self.foe(*guid).is_some_and(|foe| foe.fights() || foe.starts())) else {
            return false;
        };
        if game.desk.selected.replace(guid) == Some(guid) {
            self.act(game);
        }
        true
    }

    fn action(&self, game: &Game) -> Option<Action> {
        let chosen = game.desk.selected.and_then(|guid| self.foe(guid));
        let fight = || Action { word: "Fight".into(), icon: Some(Icon::file("icon_UI_context_fight01_64.dds")), ..Action::default() };
        let gone = game.desk.selected.is_some_and(|guid| left(game, guid));
        if chosen.is_some_and(Foe::starts) && !gone {
            let person = game.desk.selected.and_then(|guid| game.person(guid));
            let name = person.map_or_else(String::new, |person| person.actor.shown());
            return Some(Action { name, who: game.desk.selected, ..fight() });
        }
        let ready = chosen.is_some_and(Foe::fights) || game.desk.selected.is_none() && !self.near(game, LOOK).is_empty();
        // The button with the picture of the attack lies over it.
        ready.then(|| if self.ability(0).is_some() { Action::default() } else { fight() })
    }

    fn act(&mut self, game: &mut Game) -> bool {
        if self.action(game).is_none() {
            return false;
        }
        match game.desk.selected.filter(|guid| self.foe(*guid).is_some_and(Foe::starts)) {
            // The card of the battle answers, see `movie::lifecycle`.
            Some(guid) => {
                /// (R) The server answers a click from up to 8 m.
                const CLICK: f32 = 8.0;
                if game.distance(guid).is_some_and(|away| away > CLICK) {
                    self.complain(game, "Too far away. Move closer.".into());
                } else {
                    game.send(&talk::interact(guid));
                }
            }
            None => self.strike(game, 0),
        }
        true
    }

    fn hud(&mut self, game: &mut Game, ui: &mut Ui) {
        self.boss(game, ui);
        self.hint(game, ui);
        // (R) The result of a won battle comes sooner than this.
        if self.lull.is_some_and(|lull| lull > 2.5) {
            let place = ui.slot(Edge::Top, Vec2::new((ui.safe().size().x * 0.4).min(320.0), 24.0));
            let done = self.goals.met();
            // Some places are left through a door, and pay only then. What else is to be done is not
            // always a fight.
            let next = self.goals.open.first().map(|goal| format!("Next: {}", label(goal.1, "your goal")));
            if let Some(line) = if done { Some("Nice work! Now head to the exit.".into()) } else { next } {
                ui.line(place, Face::Title, 17.0, WHITE, &line, 0.5);
            }
        }
        let arc = self.buttons(game, ui);
        game.desk.armed = arc;
        self.tray(game, ui, arc);
        for float in &self.floats {
            let Some(at) = game.view.point(float.at) else { continue };
            let ([r, g, b, _], (way, em, shown)) = (float.color, float.look());
            let place = Rect::around(at + way, Vec2::new(170.0, 44.0));
            let shade = Rect { min: place.min + 1.5, max: place.max + 1.5 };
            ui.line(shade, Face::Title, em, [0.0, 0.0, 0.0, shown * 0.7], &float.text, 0.5);
            ui.line(place, Face::Title, em, [r, g, b, shown], &float.text, 0.5);
        }
    }

    /// Somebody whose job does not fight wants to.
    fn screen(&mut self, game: &mut Game, _: &'static str, ui: &mut Ui) {
        if !self.bar.iter().all(Option::is_none) {
            return game.close(JOB);
        }
        const SAID: &str = "Your job can't fight. Become a Brawler?";
        let safe = ui.safe();
        let frame = Rect::around(safe.center(), Vec2::new(safe.size().x.min(400.0), 122.0));
        ui.panel(frame);
        let mut body = frame.shrink(14.0);
        let mut buttons = body.bottom(ROW);
        ui.line(body, Face::Body, 16.0, WHITE, SAID, 0.5);
        let half = (buttons.size().x - GAP) * 0.5;
        if ui.main(buttons.left(half), "Become a Brawler") {
            game.send(&combat::job(FIRST_JOB));
        }
        buttons.left(GAP);
        if ui.button(buttons, "Not now") {
            game.close(JOB);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_buttons_of_a_fight_stay_on_the_screen_and_apart() {
        let phone = Screen { size: Vec2::new(874.0, 402.0), insets: [62.0, 0.0, 62.0, 21.0], scale: 3.0 };
        let small = Screen { size: Vec2::new(568.0, 320.0), insets: [0.0; 4], scale: 2.0 };
        for screen in [phone, small] {
            let mut all = discs(&screen).to_vec();
            all.extend([screen.jump(), switch(&screen), uses(&screen)]);
            for (i, a) in all.iter().enumerate() {
                assert!(a.radius >= 22.0 && a.center.x + a.radius <= screen.size.x - screen.insets[2]);
                assert!(a.center.y - a.radius >= 0.0);
                // Where the player stands.
                assert!(a.center.x - a.radius >= screen.size.x * 0.5 + 25.0);
                for b in &all[..i] {
                    assert!(a.center.distance(b.center) >= a.radius + b.radius, "{a:?} {b:?}");
                }
            }
        }
    }
}
