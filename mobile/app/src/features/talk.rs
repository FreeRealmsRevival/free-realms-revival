//! Talking to an NPC: the menu a click opens and the dialogue that follows, in a panel that lets the
//! player walk away.
use crate::{
    classic::{self, Glass, speech::{self, Press, Said, Tone}},
    cast::Person,
    feature::{Action, Desk, Feature, Game, Open},
    features::{combat::uses, games::ways::Names},
    ground,
    hud::{GOLD, Rect},
    icons::Icon,
    pad::Button,
    input::{Disc, Mode},
    stage::{On, Shape, Shot},
    ui::{ROW, Ui},
    worlds,
};
use freerealms_net::{
    ActorKind, Event, marked, text,
    wire::{
        Op,
        combat::{self, Cursor},
        effects, housing, mail, portal,
        quests::{self, News},
        server::name_filter::star,
        talk::{self, Choice, Dialogue, GOODBYE_CHOICE, Menu},
    },
};
use glam::{Vec2, Vec3};
use std::collections::{HashMap, HashSet};

/// (R) The server answers a click from up to 12 m.
pub(super) const REACH: f32 = 11.0;
/// (R) Whom one stands beside: the button offers them. Who has it keeps it a little farther.
const BESIDE: f32 = 7.5;
const KEEPS: f32 = 1.2;
/// (R) So much higher or lower somebody may stand, on a slope or a step.
const HIGH: f32 = 4.0;
/// (R) The solo server answers within a frame or two.
const ANSWER_S: f32 = 3.0;
/// (R) A quest step or a new thing in the bag within this time is what a click did; later it is something else.
/// Another world may be far away, so there it has as long as every answer.
const DID_S: f32 = 1.0;
/// (R) What follows a close comes with it or a frame later.
const FOLLOWS_S: f32 = 1.0;
/// (R) Whoever is nearer than this gets the action button when the player chose nobody.
const PANEL: &str = "panel";
/// The row "Talk" of a menu.
const TALK: i32 = 3300;
/// The row "Interact" of a thing that counts for a quest, such as the Hero's Journal. After its step it does no more.
const INTERACT: i32 = 432156;
const NOT_YET: &str = "(not on the phone yet)";
/// Lines of the server that are kept for the letter they belong to.
const MOST_LINES: usize = 32;
/// (R) More than any place has.
const MOST_PEOPLE: usize = 4096;
/// The row of `NotificationImages.txt` with the bag of coins, which every shop has.
const SHOP: i32 = 12;

#[derive(Debug, Clone, PartialEq)]
enum Answer {
    /// Send this to the server.
    Send(Vec<u8>),
    /// Pick a row of a menu: the request, and what the row is called.
    Pick(Vec<u8>, String),
    /// Send this after another question, because it cannot be undone.
    Sure(Vec<u8>),
    /// Back to what was there before that question.
    Back(Box<Panel>),
    /// A game that the phone cannot show.
    Undrawn,
    Close,
}

/// What the NPC said, with the answers to choose from.
#[derive(Debug, Clone, PartialEq, Default)]
struct Panel {
    title: String,
    text: String,
    /// The words that count, see [`Said::marks`].
    marks: Vec<std::ops::Range<usize>>,
    /// The last one ends the talk; it stays on the screen while the others are scrolled.
    answers: Vec<(String, Answer)>,
    /// The picture of each answer, a row of `Images.txt`, as far as there are any.
    icons: Vec<i32>,
}

#[derive(Debug, Clone, PartialEq)]
enum Reply {
    Show(Panel),
    Pick(Vec<u8>, String),
    Close,
}

/// What another feature has of the player's attention: its newest screen, and whose the input is.
type Elsewhere = (Option<Open>, &'static str);

/// An answer that is awaited.
struct Asked {
    guid: u64,
    /// For so many seconds.
    waited: f32,
    /// The row of the menu that was picked; none for a click.
    row: Option<String>,
    /// What the server said meanwhile: a refusal, what the click did, or a letter whose dialogue is
    /// still to come.
    lines: Vec<String>,
    /// Nothing else has to follow: they said something in a speech bubble, it was a goodbye, or the click
    /// did what it is for ([`did`]).
    enough: bool,
    /// What was there when it was asked. Anything else is the answer of another feature.
    before: Elsewhere,
}

#[derive(Default)]
pub struct Talk {
    asked: Option<Asked>,
    /// With whom, and what they said.
    open: Option<(u64, Panel)>,
    /// With whom the server closed a talk, and how many seconds ago: it closes before it shows
    /// something new, as the original's window is only filled while it is hidden.
    closed: Option<(u64, f32)>,
    /// To tell the games in a menu.
    names: Option<Names>,
    /// The cursor that the original shows over somebody, which tells what one does with them.
    cursors: HashMap<u64, u8>,
    /// Over whose heads the server puts the sign of a shop.
    shops: HashSet<u64>,
    /// Whom the button was about in the last frame.
    held: Option<u64>,
    /// Whom the camera was turned to for a talk.
    seen: Option<u64>,
}

impl Talk {
    fn end(&mut self, game: &mut Game) {
        self.open = None;
        game.close(PANEL);
    }

    /// Whom an answer of the server is about. The same messages also come unasked, on arrival for
    /// example; those are about nobody.
    fn with(&self) -> Option<u64> {
        let asked = self.asked.as_ref().map(|asked| asked.guid);
        asked.or(self.open.as_ref().map(|(guid, _)| *guid)).or(self.closed.map(|(guid, _)| guid))
    }

    /// The request that an answer belongs to. A close answers none: what was asked for is still to come.
    fn answered(&mut self, with: u64, close: bool) -> Option<Asked> {
        self.closed = close.then_some((with, 0.0));
        if close { None } else { self.asked.take() }
    }

    /// Furniture answers by what it does: a domino falls, a finale block sends up fireworks, a bed is planted. People move unasked.
    fn stirs(&mut self, guid: u64) {
        if let Some(asked) = self.asked.as_mut().filter(|asked| asked.guid == guid && housing::is_piece(guid)) {
            asked.enough = true;
        }
    }

    fn ask(&mut self, game: &Game, guid: u64, request: &[u8], row: Option<String>) {
        game.send(request);
        self.asked = Some(Asked { guid, waited: 0.0, row, lines: Vec::new(), enough: false, before: elsewhere(game.desk) });
    }
}

/// Those the player stands beside, the one the button is for first: near and in front counts, and who had it
/// already keeps it until somebody else is clearly meant. A smaller number is better.
fn beside(game: &Game, held: Option<u64>) -> Vec<(f32, u64)> {
    let ahead = Vec2::from_angle(game.player.yaw);
    let near = |person: &Person| {
        let guid = person.actor.guid;
        let way = person.feet - game.player.feet;
        let flat = Vec2::new(way.x, way.z);
        let reach = BESIDE * if held == Some(guid) { KEEPS } else { 1.0 };
        let known = person.actor.interactable && person.actor.kind != ActorKind::Player;
        (known && flat.length() <= reach && way.y.abs() <= HIGH).then(|| (rank(flat, ahead, person.clear, held == Some(guid)), guid))
    };
    let mut all: Vec<_> = game.cast.people().filter_map(near).collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all
}

/// How little somebody is meant who stands there, seen from the player who looks `ahead`.
fn rank(way: Vec2, ahead: Vec2, clear: bool, held: bool) -> f32 {
    // Behind the back counts as twice as far.
    let turned = 1.5 - 0.5 * way.normalize_or_zero().dot(ahead);
    (way.length() + 0.5) * turned * if clear { 1.0 } else { 2.0 } * if held { 0.7 } else { 1.0 }
}

/// What one does with it, and the original's picture for that.
fn deed(cursor: Option<u8>, name: &str) -> (&'static str, &'static str) {
    const PEOPLE: (&str, &str) = ("Talk", "talk01");
    const THING: (&str, &str) = ("Use", "use01");
    let name = name.to_lowercase();
    let is = |words: &[&str]| words.iter().any(|word| name.contains(word));
    match cursor {
        // Rows of `Cursors.txt`.
        Some(1 | 11 | 12) => ("Fight", "fight01"),
        Some(5 | 13 | 14) => PEOPLE,
        Some(15 | 16) => ("Cook", "use01"),
        Some(18) => ("Gather", "collect01"),
        Some(19) => ("Look", "examine01"),
        Some(20) => ("Mine", "collect01"),
        Some(21) => ("Race", "minigame01"),
        Some(22) => ("Forge", "use01"),
        Some(23) => ("Play", "minigame01"),
        Some(24) => ("Pet", "use01"),
        _ if is(&["chest", "crate", "barrel"]) => ("Open", "toggle01"),
        _ if is(&["warpstone", "portal"]) => ("Travel", "use01"),
        _ if is(&["postbox", "mailbox"]) => ("Mail", "use01"),
        _ if is(&["dig site"]) => ("Dig", "use01"),
        _ if is(&["coin"]) => ("Pick up", "collect01"),
        // Ore, a chest and other things without a name do not talk.
        _ if name.is_empty() => THING,
        Some(17) if is(&["table", "stand", "board", "sign", "cannon", "door", "gate", "machine"]) => THING,
        _ => PEOPLE,
    }
}

/// Of the one the player tapped and the one they stand beside, both with how far they are, whom the button is about.
/// The `tap` itself is always about the one that was tapped.
fn pick(tap: bool, chosen: Option<(u64, f32)>, near: Option<(u64, f32)>) -> Option<u64> {
    let who = match (chosen, near) {
        (Some(_), _) if tap => chosen,
        // (R) Two steps away from the chosen one, and at somebody else.
        (Some((_, from)), Some((_, other))) if from > 4.0 && other < from * 0.6 => near,
        (Some((_, from)), None) if from > 2.0 * REACH => None,
        _ => chosen.or(near),
    };
    who.map(|(guid, _)| guid)
}

/// Those beside the player among whom one can choose: who stands farther off than another would lose the button to
/// them at once.
fn in_turn(game: &Game) -> Vec<u64> {
    let all: Vec<_> = beside(game, None).into_iter().filter_map(|(_, guid)| Some((guid, away(game, guid)?))).collect();
    keep(&all)
}

fn keep(all: &[(u64, f32)]) -> Vec<u64> {
    let keeps = |one: &&(u64, f32)| all.iter().all(|other| pick(false, Some(**one), Some(*other)) == Some(one.0));
    all.iter().filter(keeps).map(|(guid, _)| *guid).collect()
}

/// Whether the player went away from the one they tapped, to somebody else or far enough.
pub(super) fn left(game: &Game, chosen: u64) -> bool {
    let near = beside(game, None).first().map(|(_, guid)| *guid);
    let with = |guid: u64| Some((guid, away(game, guid)?));
    pick(false, with(chosen), near.and_then(with)) != Some(chosen)
}

/// How far off somebody stands, on the ground; `None` for what is out of reach above or below, like the shut door of
/// a house while the open one stands in its place.
fn away(game: &Game, guid: u64) -> Option<f32> {
    let way = game.person(guid)?.feet - game.player.feet;
    (way.y.abs() <= REACH).then(|| Vec2::new(way.x, way.z).length())
}

impl Talk {
    /// Whom the action button is about, or the `tap`: the one the player tapped, unless they went on to somebody else.
    fn meant(&self, game: &Game, tap: bool) -> Option<u64> {
        let walks = game.desk.mode() == Mode::Walk && !game.desk.goals;
        let near = if walks { beside(game, self.held).first().map(|(_, guid)| *guid) } else { None };
        let chosen = game.desk.selected.filter(|guid| game.person(*guid).is_some_and(|person| person.actor.interactable));
        let with = |guid: Option<u64>| guid.and_then(|guid| Some((guid, away(game, guid)?)));
        pick(tap, with(chosen), with(near))
    }

    /// Ask the server for whom the button or the `tap` is about.
    fn address(&mut self, game: &mut Game, tap: bool) -> bool {
        let Some(guid) = self.meant(game, tap) else { return false };
        if game.desk.selected.is_none() {
            (game.desk.selected, game.desk.offered) = (Some(guid), Some(guid));
        }
        let Some(person) = game.person(guid) else { return false };
        let (guid, name, way) = (person.actor.guid, person.actor.shown(), person.feet - game.player.feet);
        if !person.actor.interactable {
            game.say(silent(game, guid));
        } else if way.length() > REACH {
            game.say(format!("{name} is too far away. Move closer."));
        } else if game.client.is_some() {
            self.ask(game, guid, &talk::interact(guid), None);
            game.player.yaw = way.z.atan2(way.x);
        }
        true
    }

    /// The next one of several who stand together.
    fn next(&mut self, game: &mut Game) {
        let mut all = in_turn(game);
        all.sort_unstable();
        let after = self.held.and_then(|held| all.iter().position(|guid| *guid == held)).map_or(0, |at| at + 1);
        if let Some(guid) = all.get(after).or(all.first()) {
            (game.desk.selected, game.desk.offered) = (Some(*guid), Some(*guid));
        }
    }
}

impl Feature for Talk {
    fn name(&self) -> &'static str {
        "talk"
    }

    fn wants(&self) -> &'static [Op] {
        &[combat::CURSORS, talk::MENU, talk::DIALOGUE, talk::CLOSE, quests::SIGNS, quests::NO_SIGNS, quests::QUESTS, quests::GAINED, quests::COUNTED, quests::FULL, portal::REFUSED, effects::PLAY]
    }

    fn packet(&mut self, game: &mut Game, packet: &[u8]) {
        if combat::CURSORS.matches(packet) {
            let Some(combat::News::Cursors(rows)) = combat::read(packet) else { return };
            for (guid, cursor) in rows {
                let cursor = match cursor {
                    Cursor::Foe => 1,
                    Cursor::Opponent => 11,
                    Cursor::Other(cursor) => cursor,
                    Cursor::None => 0,
                };
                if self.cursors.len() < MOST_PEOPLE || self.cursors.contains_key(&guid) {
                    self.cursors.insert(guid, cursor);
                }
            }
            return;
        }
        if let Some(signs) = quests::signs(packet) {
            for sign in signs {
                // Who also has something to say about a quest has the sign for that.
                if sign.image != SHOP {
                    self.shops.remove(&sign.guid);
                } else if self.shops.len() < MOST_PEOPLE {
                    self.shops.insert(sign.guid);
                }
            }
            return;
        }
        if let Some(gone) = quests::no_signs(packet) {
            gone.iter().for_each(|guid| _ = self.shops.remove(guid));
            return;
        }
        if quests::FULL.matches(packet) || portal::REFUSED.matches(packet) {
            // The quests or the games say why nothing follows.
            self.asked = None;
            return;
        }
        if effects::PLAY.matches(packet) {
            effects::play(packet).into_iter().for_each(|play| self.stirs(play.guid));
            return;
        }
        let did_s = if worlds::visiting().is_some() { ANSWER_S } else { DID_S };
        if let Some(asked) = self.asked.as_mut().filter(|asked| asked.waited < did_s && did(packet)) {
            asked.enough = true;
        }
        let undrawn = |row: &Choice| {
            self.names.as_ref().and_then(|names| names.way(row)).is_some_and(|way| !way.drawn())
        };
        let Some(with) = self.with() else { return };
        let name = game.person(with).map_or_else(String::new, |person| person.actor.shown());
        let Some(reply) = reply(packet, with, &name, undrawn) else { return };
        if talk::QUEST_OFFER.matches(packet) {
            game.desk.offers = Some(with);
        }
        // Its card may wait until a fight is over.
        if let Some(asked) = self.asked.as_mut().filter(|_| card(packet)) {
            asked.enough = true;
        }
        let asked = self.answered(with, reply == Reply::Close);
        match reply {
            Reply::Show(mut panel) => {
                let letter = talk::dialogue(packet).is_some_and(|said| mail::letter(&said).is_some());
                if let Some(asked) = asked.filter(|asked| letter && !asked.lines.is_empty()) {
                    (panel.text, panel.marks) = (asked.lines.join("\n"), Vec::new());
                }
                // A menu that comes back in the same talk says nothing new.
                if !panel.text.is_empty() || self.open.is_none() {
                    game.cast.speak(with);
                }
                self.open = Some((with, panel));
                game.open_beside(PANEL);
            }
            Reply::Pick(request, row) => self.ask(game, with, &request, Some(row)),
            Reply::Close => self.end(game),
        }
    }

    fn event(&mut self, _: &mut Game, event: &Event) {
        match event {
            Event::Zone(_) => {
                self.reset();
                self.cursors.clear();
                self.shops.clear();
            }
            Event::Chat { speaker, .. } => {
                if let Some(asked) = self.asked.as_mut().filter(|asked| asked.guid == *speaker) {
                    asked.enough = true;
                }
            }
            // It was picked up, or it brought the player somewhere.
            Event::Removed { guid } => {
                self.cursors.remove(guid);
                self.shops.remove(guid);
                if let Some(asked) = self.asked.as_mut().filter(|asked| asked.guid == *guid) {
                    asked.enough = true;
                }
            }
            Event::Animated { guid, .. } | Event::Changed { guid, .. } => self.stirs(*guid),
            Event::SelfMoved { .. } => {
                if let Some(asked) = &mut self.asked {
                    asked.enough = true;
                }
            }
            Event::System(line) => {
                if let Some(asked) = self.asked.as_mut().filter(|asked| asked.lines.len() < MOST_LINES) {
                    asked.lines.push(star(&mail::plain(line)));
                }
            }
            _ => {}
        }
    }

    fn reset(&mut self) {
        (self.asked, self.open, self.closed) = (None, None, None);
    }

    fn update(&mut self, game: &mut Game) {
        if self.names.is_none() {
            self.names = Some(Names::load(&game.cast.library));
        }
        self.asked.take_if(|asked| elsewhere(game.desk) != asked.before);
        if let Some(asked) = &mut self.asked {
            asked.waited += game.dt;
        }
        if let Some((_, ago)) = &mut self.closed {
            *ago += game.dt;
        }
        self.closed.take_if(|(_, ago)| *ago > FOLLOWS_S);
        if let Some(asked) = self.asked.take_if(|asked| asked.waited > ANSWER_S)
            && asked.lines.is_empty()
            && !asked.enough
        {
            let line = match asked.row {
                Some(row) if ![TALK, INTERACT].map(label).contains(&row) => format!("\"{row}\" isn't on the phone yet."),
                _ => silent(game, asked.guid),
            };
            if !line.is_empty() {
                game.say(line);
            }
        }
        self.look(game);
        self.held = self.meant(game, false);
        game.desk.meant = self.held.filter(|_| game.desk.mode() == Mode::Walk);
        match game.desk.meant {
            Some(guid) => game.mark("meant", On::Actor(guid), Shape::Ring(0.75, GOLD)),
            None => game.unmark("meant"),
        }
        // Walking away ends a talk.
        let far = |guid: u64| game.distance(guid).is_none_or(|away| away > REACH + 2.0);
        if self.open.as_ref().is_some_and(|(guid, _)| far(*guid)) {
            self.end(game);
        }
    }

    fn action(&self, game: &Game) -> Option<Action> {
        let person = game.person(self.meant(game, false)?)?;
        let (guid, name) = (person.actor.guid, person.actor.shown());
        let shop = self.shops.contains(&guid);
        let (word, icon) = if shop { ("Shop", "merchant01") } else { deed(self.cursors.get(&guid).copied(), &name) };
        Some(Action { word: word.into(), icon: Some(Icon::file(&format!("icon_UI_context_{icon}_64.dds"))), name, who: Some(guid) })
    }

    /// A tap on somebody in reach does what the button does.
    fn tap(&mut self, game: &mut Game, _: Vec2, actor: Option<u64>) -> bool {
        let Some(guid) = actor.filter(|_| game.desk.mode() == Mode::Walk && !game.desk.goals) else { return false };
        let person = game.person(guid);
        let known = person.is_some_and(|person| person.actor.interactable && person.actor.kind != ActorKind::Player);
        if !known || game.distance(guid).is_none_or(|away| away > REACH) {
            return false;
        }
        (game.desk.selected, game.desk.offered) = (Some(guid), None);
        self.address(game, true)
    }

    fn hud(&mut self, game: &mut Game, ui: &mut Ui) {
        let walks = game.desk.mode() == Mode::Walk && !game.desk.goals && game.input.buttons();
        // With an enemy near, the attack is in the action button's place: a finger taps the person, and a controller
        // chooses them with this, also a single one.
        let armed = game.desk.armed;
        let least = if armed { 1 } else { 2 };
        if !walks || armed && ui.pad().is_none() || self.held.is_none() || in_turn(game).len() < least {
            return;
        }
        // Beside the name over the action button, or beside the button that a fight has for it.
        let (act, uses) = (ui.screen.act(), uses(&ui.screen));
        let over = act.center + Vec2::new(44.0, -act.radius - 29.0);
        let center = if armed { uses.center - Vec2::new(uses.radius + 24.0, 0.0) } else { over };
        let place = Rect::around(center, Vec2::splat(ROW));
        let pressed = ui.touch(place, "Next", |ui, down| {
            ui.hud.gem(Disc { center: place.center(), radius: 17.0 }, Glass::Violet.colors(), down);
            classic::arrow(ui, place, true, down);
        });
        ui.hint(Disc { center: place.center(), radius: 17.0 }, Button::LeftShoulder);
        if pressed {
            self.next(game);
        }
    }

    fn act(&mut self, game: &mut Game) -> bool {
        self.address(game, false)
    }

    fn screen(&mut self, game: &mut Game, _: &'static str, ui: &mut Ui) {
        let Some((with, panel)) = &self.open else { return };
        let icon = |i: usize| panel.icons.get(i).map(|&id| Icon::Image(id)).filter(Icon::named);
        let answers = panel.answers.iter().enumerate().map(|(i, (label, answer))| {
            let on = *answer != Answer::Undrawn;
            let ends = *answer == Answer::Close || *answer == Answer::Send(talk::answer(GOODBYE_CHOICE));
            speech::Answer { label, icon: icon(i), tone: if ends { Tone::No } else { Tone::Plain }, on }
        });
        let answers: Vec<_> = answers.collect();
        // A menu alone has no words of its own.
        let said = Said {
            who: &panel.title,
            head: game.head(*with),
            text: if panel.text.is_empty() { "What would you like to do?" } else { &panel.text },
            marks: &panel.marks,
            quest: None,
            answers: &answers,
            aside: 0.0,
        };
        let press = speech::said(ui, "talk", &said);
        let chosen = press.and_then(|press| match press {
            Press::Answer(at) => Some((*with, panel.answers.get(at)?.1.clone())),
            Press::Details => None,
        });
        let Some((with, answer)) = chosen else { return };
        match answer {
            Answer::Sure(request) => {
                if let Some((_, panel)) = &mut self.open {
                    *panel = sure(std::mem::take(panel), request);
                }
                return;
            }
            Answer::Back(before) => {
                self.open = Some((with, *before));
                return;
            }
            _ => {}
        }
        self.end(game);
        match answer {
            Answer::Send(request) => {
                self.ask(game, with, &request, None);
                if let Some(asked) = self.asked.as_mut().filter(|_| request == talk::answer(GOODBYE_CHOICE)) {
                    asked.enough = true;
                }
            }
            Answer::Pick(request, row) => self.ask(game, with, &request, Some(row)),
            Answer::Sure(_) | Answer::Back(_) | Answer::Undrawn | Answer::Close => {}
        }
    }

    fn closed(&mut self, game: &mut Game, _: &'static str) {
        // A panel that opened again at once stays.
        if !game.is_open(PANEL) {
            self.open = None;
        }
    }
}

impl Talk {
    /// While a talk goes on, the camera shows who speaks at the right, beside what they say.
    fn look(&mut self, game: &mut Game) {
        // The server closes a text before it shows the next one.
        let between = self.closed.as_ref().map(|(guid, _)| *guid);
        let between = between.or_else(|| Some(self.asked.as_ref().filter(|asked| !asked.enough)?.guid));
        let with = self.open.as_ref().map(|(guid, _)| *guid).or(game.desk.speaker);
        let with = with.or(between.filter(|guid| self.seen == Some(*guid)));
        if with.is_some() && with == self.seen {
            return;
        }
        self.seen = with;
        match with.and_then(|guid| portrait(game, guid)) {
            Some(shot) => game.shoot(shot),
            None => game.unshoot(),
        }
    }
}

/// A camera on somebody who speaks, from the side of the player and past them; none where walls leave
/// no place for it.
fn portrait(game: &Game, guid: u64) -> Option<Shot> {
    /// (R) How far it stands from them, in their heights, and at the least and the most.
    const AWAY: (f32, f32, f32) = (0.95, 2.4, 12.0);
    /// (R) How far right they stand: 0 is the middle of the screen and 1 its edge.
    const RIGHT: f32 = 0.46;
    const FOV: f32 = 1.0;
    let person = game.person(guid)?;
    let tall = person.top().y - person.feet.y;
    let chest = person.feet + Vec3::Y * tall * 0.64;
    let to_me = (game.player.feet - person.feet).with_y(0.0).try_normalize()?;
    // Not everybody turns to who talks to them: then it stands where their face is.
    let ahead = person.ahead();
    let to_me = if ahead.dot(to_me) < 0.3 { ahead } else { to_me };
    let away = (tall * AWAY.0).clamp(AWAY.1, AWAY.2);
    let grounds = game.world?.regions().map(|region| &region.ground);
    // Turned this way the player stands at the left of the picture; else the other way.
    let way = [0.6, 0.9, 0.3, -0.6, -0.9].into_iter().map(|turn: f32| {
        (glam::Quat::from_rotation_y(turn) * to_me + Vec3::Y * 0.12).normalize()
    });
    let way = way.into_iter().find(|way| ground::clear(grounds.clone(), chest, *way, away + 0.4) > away + 0.3)?;
    let aspect = game.view.size.x / game.view.size.y.max(1.0);
    let right = (-way).cross(Vec3::Y).normalize();
    let target = chest - right * (RIGHT * (FOV * 0.5).tan() * aspect * away);
    Some(Shot { eye: chest + way * away, target, fov_y: FOV, alone: None })
}

/// What a packet means for a talk; `None` when it cannot be read.
fn reply(packet: &[u8], with: u64, name: &str, undrawn: impl Fn(&Choice) -> bool) -> Option<Reply> {
    if let Some(list) = talk::menu(packet) {
        // "Meet" asks for the menu of a player, which is not for the talk.
        (list.guid == with).then(|| menu(&list, name, undrawn))
    } else if let Some(said) = talk::dialogue(packet) {
        Some(Reply::Show(dialogue(&said, name, undrawn)))
    } else {
        (talk::CLOSE.matches(packet) || card(packet)).then_some(Reply::Close)
    }
}

/// An offer and an end are cards of the quests.
fn card(packet: &[u8]) -> bool {
    [talk::QUEST_OFFER, quests::QUEST_END].iter().any(|op| op.matches(packet))
}

/// Whether a message tells what a click did without a word of its own: a step of a quest, or something
/// more or less in the bag. The quests and the bag show it.
fn did(packet: &[u8]) -> bool {
    let step = quests::news(packet).is_some_and(|news| {
        matches!(news, News::Added { .. } | News::Counted { .. } | News::GoalDone { .. } | News::Finished(_))
    });
    step || [quests::GAINED, quests::COUNTED].iter().any(|op| op.matches(packet))
}

/// What is open and who has the input, apart from the talk's own panel.
fn elsewhere(desk: &Desk) -> Elsewhere {
    let newest = desk.screens.shown().into_iter().rfind(|open| open.name != PANEL);
    (newest, desk.modes.now().0)
}

/// What to say of somebody or something that does not answer; nothing of what is gone meanwhile, as a shut door that
/// made room for the open one.
fn silent(game: &Game, guid: u64) -> String {
    /// How near the server wants the player to a teleporter, `Teleporters::travel`.
    const PAD: f32 = 5.0;
    let Some(person) = game.person(guid).filter(|_| away(game, guid).is_some()) else { return String::new() };
    let file = game.cast.file(person.actor.model);
    if file.starts_with("hsg_teleport_") && game.distance(guid).is_some_and(|away| away > PAD) {
        return "Move closer.".into();
    }
    unanswered(&person.actor.shown(), file)
}

/// Scenery has no answer in the original either: the boxes beside the houses are not those with the
/// player's mail, and a sign only has its words.
fn unanswered(name: &str, file: &str) -> String {
    /// (R) How the files of scenery begin; those of people and animals begin with what they are.
    const SCENERY: [&str; 6] = ["sg_", "sh_", "gw_", "hsg_", "evnt_", "env_"];
    if name.is_empty() {
        return "Nothing happens.".into();
    }
    match SCENERY.iter().any(|start| file.starts_with(start)) {
        true if file.contains("_mailbox") => {
            "This mailbox belongs to someone else. You can read your mail at the mailboxes in town.".into()
        }
        true if file.contains("_sign") => format!("The sign says \"{name}\"."),
        true => format!("{name}: nothing happens."),
        false => format!("{name} has nothing to say."),
    }
}

fn label(id: i32) -> String {
    text(id).filter(|text| !text.is_empty()).unwrap_or_else(|| "...".into())
}

/// Every row is the server's to answer; one alone needs no question. A game that the phone cannot show
/// is not asked for: the server would keep the player in it.
fn menu(menu: &Menu, name: &str, undrawn: impl Fn(&Choice) -> bool) -> Reply {
    let pick = |choice: &Choice| (talk::select(menu.guid, choice.id), label(choice.text));
    if let [only] = &menu.choices[..]
        && !undrawn(only)
    {
        let (request, row) = pick(only);
        return Reply::Pick(request, row);
    }
    let answer = |choice: &Choice| {
        let (request, row) = pick(choice);
        if undrawn(choice) { (format!("{row} {NOT_YET}"), Answer::Undrawn) } else { (row.clone(), Answer::Pick(request, row)) }
    };
    let mut answers: Vec<_> = menu.choices.iter().map(answer).collect();
    answers.push(("Goodbye".into(), Answer::Close));
    let icons = menu.choices.iter().map(|choice| choice.icon).collect();
    Reply::Show(Panel { title: name.into(), text: String::new(), marks: Vec::new(), answers, icons })
}

/// The question before something that cannot be undone. "Keep it" stands where the finger was.
fn sure(before: Panel, request: Vec<u8>) -> Panel {
    let title = before.title.clone();
    let keep = ("Keep it".into(), Answer::Back(Box::new(before)));
    Panel { title, text: "Delete this letter?".into(), marks: Vec::new(), answers: vec![keep, ("Delete it".into(), Answer::Send(request))], icons: Vec::new() }
}

fn dialogue(dialogue: &Dialogue, name: &str, undrawn: impl Fn(&Choice) -> bool) -> Panel {
    let answer = |choice: &Choice| {
        let (words, request) = (label(choice.text), talk::answer(choice.id));
        match () {
            () if undrawn(choice) => (format!("{words} {NOT_YET}"), Answer::Undrawn),
            () if mail::deletes(choice.id) => (words, Answer::Sure(request)),
            () => (words, Answer::Send(request)),
        }
    };
    let (goodbye, others): (Vec<_>, Vec<_>) = dialogue.choices.iter().partition(|choice| choice.id == GOODBYE_CHOICE);
    let icons = others.iter().map(|choice: &&Choice| choice.icon).collect();
    let mut answers: Vec<_> = others.into_iter().chain(goodbye.iter().copied()).map(answer).collect();
    if goodbye.is_empty() {
        answers.push(("Goodbye".into(), Answer::Close));
    }
    let (text, marks) = marked(dialogue.text).unwrap_or_else(|| (format!("{name} has nothing to say."), Vec::new()));
    Panel { title: name.into(), text, marks, answers, icons }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn somebody_tapped_long_ago_does_not_keep_the_button_from_who_is_near() {
        // Tapped, then walked on to another one: that one gets it. Alone, far away: nobody.
        assert_eq!(pick(false, Some((1, 60.0)), Some((2, 4.0))), Some(2));
        assert_eq!(pick(false, Some((1, 60.0)), None), None);
        // Tapped among others who stand together, or a little out of reach.
        assert_eq!(pick(false, Some((1, 3.0)), Some((2, 1.0))), Some(1));
        assert_eq!(pick(false, Some((1, 14.0)), None), Some(1));
        assert_eq!(pick(false, None, Some((2, 4.0))), Some(2));
        // A tap a few steps away isn't about who stands beside the player.
        assert_eq!([false, true].map(|tap| pick(tap, Some((1, 5.0)), Some((2, 1.0)))), [Some(2), Some(1)]);
        // The arrow leaves out who would lose the button at once.
        assert_eq!(keep(&[(1, 0.9), (2, 2.5), (3, 6.0)]), [1, 2]);
        assert_eq!(keep(&[(1, 5.0), (3, 6.0)]), [1, 3]);
        // Two at the same distance: the one ahead, and who has it keeps it.
        let (ahead, side) = (Vec2::X, Vec2::new(0.0, 3.0));
        assert!(rank(Vec2::new(3.0, 0.0), ahead, true, false) < rank(side, ahead, true, false));
        assert!(rank(Vec2::new(2.6, 1.5), ahead, true, true) < rank(Vec2::new(3.0, 0.0), ahead, true, false));
    }

    #[test]
    fn every_row_is_picked_with_the_servers_number() {
        let (talk, shop) = (Choice { id: 4, icon: 138, text: 3300 }, Choice { id: 1, icon: 453, text: 30139 });
        let race = Choice { id: 2, icon: 7567, text: 17958 };
        let menu = |choices| menu(&Menu { guid: 7, choices }, "Majorie", |row| *row == race);
        let select = |id| vec![26, 0, 10, 0, 7, 0, 0, 0, 0, 0, 0, 0, id, 0, 0, 0];
        assert!(matches!(menu(vec![talk]), Reply::Pick(request, _) if request == select(4)));
        let Reply::Show(panel) = menu(vec![shop, talk]) else { panic!("no panel") };
        for (at, id) in [(0, 1), (1, 4)] {
            assert!(matches!(&panel.answers[at].1, Answer::Pick(request, _) if *request == select(id)));
        }
        assert_eq!(panel.answers[2].1, Answer::Close);
        let Reply::Show(panel) = menu(vec![race]) else { panic!("a game that nobody draws was picked") };
        assert_eq!((&panel.answers[0].1, &panel.answers[1].1), (&Answer::Undrawn, &Answer::Close));
    }

    /// A postbox answers with a close and then its window (`osfr_tools::mail::chat`), and an NPC may
    /// say something before.
    #[test]
    fn a_close_before_the_answer_ends_nothing() {
        let desk = Desk::new(crate::feature::Follow { yaw: 0.0, pitch: 0.0, distance: 5.0 });
        let asked = Asked { guid: 7, waited: 0.0, row: None, lines: Vec::new(), enough: false, before: elsewhere(&desk) };
        let close = vec![26, 0, 4, 0];
        assert_eq!(reply(&close, 7, "Mailbox", |_| false), Some(Reply::Close));
        // The menu of somebody else, whom "Meet" asked about.
        let wheel = |guid: u64| [&[26, 0, 9, 0][..], &guid.to_le_bytes(), &[0; 5]].concat();
        assert!(reply(&wheel(7), 7, "Mailbox", |_| false).is_some());
        assert_eq!(reply(&wheel(8), 7, "Mailbox", |_| false), None);
        let mut talk = Talk { asked: Some(asked), ..Talk::default() };
        assert!(talk.answered(7, true).is_none());
        assert_eq!(talk.with(), Some(7));
        assert!(talk.answered(7, false).is_some_and(|asked| asked.guid == 7));
        assert_eq!(talk.with(), None);
        // The server itself puts a new window in the place of an open one.
        talk.open = Some((8, Panel::default()));
        assert!(talk.answered(8, true).is_none());
        talk.open = None;
        assert_eq!(talk.with(), Some(8));
        talk.answered(8, false);
        assert_eq!(talk.with(), None);
    }

    /// A yeti domino falls without a word; an NPC that waves has not answered yet.
    #[test]
    fn furniture_that_moves_has_answered() {
        let domino = osfr_tools::housing_service::fixture_actor_guid(0x7f00_0000_0000_0001);
        for (guid, moves, enough) in [(domino, domino, true), (domino, domino + 1, false), (7, 7, false)] {
            let before = elsewhere(&Desk::new(crate::feature::Follow { yaw: 0.0, pitch: 0.0, distance: 5.0 }));
            let asked = Asked { guid, waited: 0.0, row: None, lines: Vec::new(), enough: false, before };
            let mut talk = Talk { asked: Some(asked), ..Talk::default() };
            talk.stirs(moves);
            assert_eq!(talk.asked.unwrap().enough, enough);
        }
    }

    /// The Hero's Journal counts for its quest without a word; an unknown message tells nothing.
    #[test]
    fn a_step_of_a_quest_is_an_answer() {
        let quest = |kind: u32, body: &[i32]| -> Vec<u8> {
            let body = body.iter().flat_map(|v| v.to_le_bytes());
            [49, 0].into_iter().chain(kind.to_le_bytes()).chain(body).collect()
        };
        let more = vec![38, 0, 3, 0, 1, 0, 0, 0];
        for step in [quest(9, &[910001, 91000102, 1]), quest(10, &[910001, 91000102]), quest(4, &[910001]), more] {
            assert!(did(&step) && Talk::default().wants().iter().any(|op| op.matches(&step)), "{step:?}");
        }
        for other in [quest(6, &[910001]), quest(9, &[1]), vec![26, 0, 4, 0]] {
            assert!(!did(&other), "{other:?}");
        }
    }

    #[test]
    fn a_screen_of_another_feature_is_an_answer() {
        let mut desk = Desk::new(crate::feature::Follow { yaw: 0.0, pitch: 0.0, distance: 5.0 });
        let before = elsewhere(&desk);
        desk.screens.open(Open { owner: "talk", name: PANEL, beside: true });
        assert_eq!(elsewhere(&desk), before);
        desk.screens.open(Open { owner: "shop", name: "main", beside: false });
        assert_ne!(elsewhere(&desk), before);
    }

    #[test]
    fn the_way_out_is_the_last_answer() {
        let said = |ids: &[i32]| {
            let choices = ids.iter().map(|&id| Choice { id, icon: 0, text: 3300 }).collect();
            dialogue(&Dialogue { text: 0, choices }, "Majorie", |_| false).answers
        };
        assert_eq!(said(&[5, 6]).last().map(|(_, answer)| answer.clone()), Some(Answer::Close));
        let goodbye = Answer::Send(talk::answer(GOODBYE_CHOICE));
        assert_eq!(said(&[5, GOODBYE_CHOICE, 6]).last().map(|(_, answer)| answer.clone()), Some(goodbye));
    }
}
