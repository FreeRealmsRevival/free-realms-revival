//! Quests: what an NPC offers and thanks for, the signs over heads, and a small reminder on the main
//! screen of what comes next and how far it is.
mod journal;
mod log;
mod opening;
mod signs;

use crate::{
    classic::{
        self, Socket,
        speech::{self, Part, Press, Said, Tone},
        window::COIN,
    },
    feature::{Entry, Feature, Game},
    fonts::Face,
    hud::{GOLD, Rect, WHITE},
    icons::Icon,
    input::Mode,
    ui::{Edge, ROW, Spot, TEXT, Ui},
};
use freerealms_net::{
    Event, marked, text,
    wire::{
        Op,
        quests::{self, End, Goal, News, Offer, Quest},
        reward,
        talk,
    },
};
use glam::Vec2;
use journal::{Journal, Wish};
use log::{Book, Now};
use opening::Need;
use signs::Signs;
use std::collections::{HashMap, VecDeque};

const CARD: &str = "card";
/// How far the name and the arrow over the action button reach up from it.
const NAME: f32 = 47.0;
/// The gold star of the reward (`queststart.gfx`).
const STAR: &str = "img5766624566961974066.dds";
/// A quest begins, or a part of it is done.
const STARTED: &str = "UI_Quest_Started";
const JOURNAL: &str = "journal";
/// How long the window comes in from the left.
const SLIDE_S: f32 = 0.4;
const BANNER_S: f32 = 4.0;
/// (R) A quest that was accepted begins within a frame or two.
const BEGIN_S: f32 = 4.0;
/// (R) After a reward the next card waits, or it would hide the effect.
const REWARD_S: f32 = 2.5;
/// (R) Before a card shows in a new place.
const ARRIVED_S: f32 = 2.0;
/// More cards than this at once are not kept.
const MOST_CARDS: usize = 32;

/// Something to read and to answer, one after the other.
enum Card {
    Offer(Offer),
    /// A quest that began without an offer, as those of the opening story do.
    Started(Quest),
    End(End),
}

#[derive(Default)]
pub struct Quests {
    /// The reminder shows no more than a name.
    folded: bool,
    /// What it says, and for how many seconds it still says all of it.
    said: (String, f32),
    book: Book,
    journal: Journal,
    signs: Signs,
    cards: VecDeque<Card>,
    /// The first card is on the screen and waits for its answer.
    up: bool,
    /// It shows all that its quest is about.
    details: bool,
    /// For how many seconds it has been there.
    shown_s: f32,
    /// What it showed, and for how many seconds that has been on its way out.
    leaving: Option<(Told, f32)>,
    /// So many seconds the next card still waits.
    rest: f32,
    /// The quest whose offer was taken, which needs no other card, and the seconds it has waited.
    taken: Option<(u32, f32)>,
    /// News for a moment: a title, a line, and the seconds left.
    banners: VecDeque<(String, String, f32)>,
    /// The quest the server was asked to show the way for.
    led: Option<i32>,
    /// Number in the bag of the things the story wants worn.
    bag: HashMap<i32, i32>,
}

fn words(id: i32) -> String {
    text(id).unwrap_or_default()
}

fn title(id: i32) -> String {
    text(id).unwrap_or_else(|| "A quest".into())
}

fn goal_text(goal: &Goal) -> String {
    let words = text(goal.name).or_else(|| text(goal.about));
    words.map_or_else(|| "Continue the quest".into(), |words| by_touch(&words))
}

/// The server's own goals name menus of the original. Here a button under the quest does it.
fn by_touch(goal: &str) -> String {
    const MENUS: [&str; 5] = [
        " using the native Jobs menu.",
        " in the native Jobs menu.",
        " in the Jobs menu.",
        " in your Chef equipment screen.",
        " in the Chef equipment screen.",
    ];
    let what = MENUS.iter().find_map(|menu| goal.strip_suffix(menu));
    what.map_or_else(|| goal.into(), |what| format!("{what}. Tap the button under this quest on the main screen."))
}

/// A goal with how much of it is done, when that is more than once.
fn goal_line(goal: &Goal) -> String {
    let words = goal_text(goal);
    if goal.required > 1 { format!("{words} ({}/{})", goal.count.min(goal.required), goal.required) } else { words }
}

impl Quests {
    fn banner(&mut self, head: &str, line: impl Into<String>) {
        const MOST: usize = 5;
        // A new count takes the place of the one before.
        self.banners.retain(|(before, ..)| !before.is_empty());
        self.banners.push_back((head.into(), line.into(), BANNER_S));
        if self.banners.len() > MOST {
            self.banners.pop_front();
        }
    }

    fn show(&mut self, card: Card) {
        if self.cards.len() < MOST_CARDS {
            self.cards.push_back(card);
        }
    }

    fn news(&mut self, game: &mut Game, news: News) {
        self.book.hear(&news);
        match news {
            News::Offered(offer) => self.show(Card::Offer(offer)),
            News::Ended(end) => self.show(Card::End(end)),
            News::Added { quest, again: false, .. } => {
                if self.taken.take_if(|(taken, _)| i64::from(*taken) == i64::from(quest.id)).is_some() {
                    // What the player just chose is what they want to do now, before the story too.
                    self.book.track(quest.id);
                    self.banner("New quest", title(quest.name));
                    game.hear(STARTED);
                } else {
                    self.show(Card::Started(quest));
                }
            }
            News::Counted { quest, goal, .. } => {
                let goal = self.book.get(quest).and_then(|quest| quest.goals.iter().find(|one| one.id == goal));
                // The last one is told by `GoalDone`.
                if let Some(line) = goal.filter(|goal| !goal.done()).map(goal_line) {
                    self.banner("", line);
                }
            }
            News::GoalDone { quest, goal } => {
                let goal = self.book.get(quest).and_then(|quest| quest.goals.iter().find(|one| one.id == goal));
                if let Some(line) = goal.map(goal_text) {
                    self.banner("Done", line);
                    // The original has the same sound for both.
                    game.hear(STARTED);
                }
            }
            News::Finished(id) => {
                let name = self.book.finished.iter().find(|(one, _)| *one == id).map_or(0, |(_, name)| *name);
                self.banner("Quest complete!", title(name));
                game.hear("UI_Quest_Complete");
            }
            News::Dropped(_) => game.hear("UI_Quest_Abandonded"),
            News::Added { .. } => {}
        }
    }

    /// Answer the card on the screen. `yes` is the button that goes on.
    fn answer(&mut self, game: &mut Game, yes: bool) {
        self.up = false;
        match self.cards.pop_front() {
            Some(Card::Offer(offer)) => {
                self.taken = yes.then_some((offer.quest, 0.0));
                game.send(&talk::answer_quest(offer.quest, yes));
                // A later offer can come from nobody the player talked to.
                if !self.cards.iter().any(|card| matches!(card, Card::Offer(_))) {
                    game.desk.offers = None;
                }
            }
            // However it is closed, the reward is the player's.
            Some(Card::End(end)) => {
                self.rest = REWARD_S;
                game.send(&quests::thank(end.quest));
            }
            Some(Card::Started(_)) | None => {}
        }
    }

    /// The button that does what the story wants, where there is no place to go to.
    fn help(&self) -> Option<(String, Vec<u8>)> {
        match self.book.now()?.need()? {
            Need::At(_) => None,
            Need::Work(job) => Some((format!("Become {}", opening::job(job)), quests::change_job(job))),
            Need::Wear(item) => {
                let (job, slot) = opening::worn(item)?;
                Some(("Wear it".into(), quests::wear(*self.bag.get(&item)?, job, slot)))
            }
        }
    }

    fn banners(&mut self, ui: &mut Ui, dt: f32) {
        const SHOWN: usize = 2;
        for (head, line, left) in self.banners.iter_mut().take(SHOWN) {
            *left -= dt;
            let wide = ui.hud.width(Face::Bold, 16.0, head).max(ui.hud.width(Face::Body, TEXT, line)) + 32.0;
            let high = if head.is_empty() { 28.0 } else { 46.0 };
            let mut rect = ui.slot(Edge::Top, Vec2::new(wide.min(ui.safe().size().x * 0.5), high));
            ui.hud.glass(rect, 0.8);
            rect = rect.shrink(4.0);
            if !head.is_empty() {
                ui.line(rect.top(19.0), Face::Title, 18.0, GOLD, head, 0.5);
            }
            ui.line(rect, Face::Body, TEXT, WHITE, line, 0.5);
        }
        self.banners.retain(|(.., left)| *left > 0.0);
    }

    /// What comes next, at the right edge.
    fn reminder(&mut self, game: &mut Game, ui: &mut Ui) {
        let Some(now) = self.book.now() else { return };
        let (name, line) = match &now {
            Now::Next(stage) => {
                let guide = opening::person(stage.from).map_or("the guide", |(name, _)| name);
                (title(stage.name), format!("Talk to {guide}"))
            }
            Now::Quest(quest) => {
                let goal = quest.goals.iter().find(|goal| !goal.done()).map(goal_line);
                let back = || match now.need() {
                    Some(Need::At(who)) => opening::person(who).map_or(String::new(), |(name, _)| format!("Go to {name}")),
                    _ => "All done! Go tell them.".into(),
                };
                (title(quest.name), goal.unwrap_or_else(back))
            }
        };
        let way = self.signs.target.map(|target| way(game, target.place));
        let wide = if ui.compact() { 200.0 } else { 240.0 };
        // All of it stands in the journal, which a tap opens.
        /// (R) Long enough to read it.
        const OPEN_S: f32 = 10.0;
        if self.said.0 != line {
            (self.said, self.folded) = ((line.clone(), OPEN_S), false);
        }
        // On a phone the buttons of a fight need the room under the title. What is not seen is not read.
        let armed = game.desk.armed && ui.compact();
        self.said.1 -= if armed { 0.0 } else { game.dt };
        self.folded |= self.said.1 < 0.0;
        let folded = self.folded || armed;
        let most = if ui.compact() { 2 } else { 4 };
        let mut rows = ui.hud.wrap(Face::Body, TEXT, &line, wide - 46.0);
        if rows.len() > most {
            rows.truncate(most);
            rows[most - 1].push_str("...");
        }
        let line = rows.join("\n");
        let words = ui.measure(wide - 28.0, &line);
        let far = if way.is_some() { 18.0 } else { 0.0 };
        let high = |rows: f32| classic::HEAD + classic::LIP + if rows > 0.0 { rows + 2.0 } else { 0.0 };
        // On a phone two lines of a goal leave no room for the way under them: it takes the title's place,
        // or the panel would lie on the name over the action button.
        let act = ui.screen.act();
        let above = act.center.y - act.radius - NAME;
        let tight = !folded && above - ui.next_right() < high(words + far);
        let far = if tight { 0.0 } else { far };
        let high = high(if folded { 0.0 } else { words + far });
        let rect = ui.slot(Edge::Right, Vec2::new(wide, high));
        // On a small phone a question of another player reaches this far, and its "Yes" must stay free.
        if ui.is_under_panel(rect) {
            return;
        }
        ui.cover(rect);
        let (head, mut body) = classic::side_panel(ui, rect, &Icon::file("icon_ui_gamedock_quests.dds"));
        // Folded it says only where to go, and a tap opens it again.
        let go = |ui: &mut Ui, mut row: Rect, color, (words, side): &(String, f32)| {
            classic::pointer(ui, row.left(23.0).center() - Vec2::new(2.0, 0.0), *side);
            ui.line(row, Face::Bold, 13.0, color, words, 0.0);
        };
        match &way {
            // Beside the picture in the bump.
            Some(way) if folded || tight => go(ui, Rect { min: head.min + Vec2::new(24.0, 0.0), ..head }, WHITE, way),
            _ => classic::title(ui, head, &name),
        }
        if !folded {
            ui.paragraph(body.top(words + 2.0), WHITE, &line);
            if let Some(way) = way.as_ref().filter(|_| !tight) {
                go(ui, body, GOLD, way);
            }
        }
        let tapped = ui.tapped(rect);
        if tapped && folded && !armed {
            (self.folded, self.said.1) = (false, OPEN_S);
        } else if tapped {
            let quest = match now {
                Now::Quest(quest) => Some(quest.id),
                Now::Next(_) => None,
            };
            self.journal.show(quest);
            return game.open(JOURNAL);
        }
        if let Some((label, request)) = self.help() {
            let place = ui.slot(Edge::Right, Vec2::new(wide, ROW));
            if ui.button(place, &label) {
                game.send(&request);
            }
        }
    }

    fn told(&self, card: &Card, game: &Game) -> Told {
        let part = |icon, words: String| Part { icon, words };
        let (name, (text, marks), goals, reward, answers): (_, _, _, _, &'static [_]) = match card {
            Card::Offer(offer) => {
                let said = marked(offer.intro).or_else(|| marked(offer.about)).unwrap_or_default();
                // What the quest is about, where that is more than what they say.
                let about = words(offer.about);
                let goals: Vec<String> = Some(about).filter(|about| !about.is_empty() && *about != said.0).into_iter().collect();
                (title(offer.name), said, goals, Some(&offer.reward), &[("Yes, I accept!", Tone::Yes), ("No! I decline.", Tone::No)])
            }
            Card::Started(quest) => {
                let goals = quest.goals.iter().map(goal_line).collect();
                (title(quest.name), marked(quest.about).unwrap_or_default(), goals, None, &[("Let's go!", Tone::Yes)])
            }
            Card::End(end) => {
                let name = i32::try_from(end.quest).ok().and_then(|id| self.book.get(id)).map_or(0, |quest| quest.name);
                (title(name), marked(end.text).unwrap_or_default(), Vec::new(), Some(&end.reward), &[("Thanks!", Tone::Yes)])
            }
        };
        let mut pay = Vec::new();
        if let Some(reward) = reward {
            if reward.coins > 0 {
                pay.push(part(Some(Icon::file(COIN)), format!("{} coins", reward.coins)));
            }
            if reward.stars > 0 {
                pay.push(part(Some(Icon::file(STAR)), format!("{} stars", reward.stars)));
            }
            pay.extend(reward.prizes.iter().map(|prize| {
                let name = freerealms_net::text(prize.name).unwrap_or_else(|| "Something".into());
                let words = if prize.count > 1 { format!("{} x {name}", prize.count) } else { name };
                part((prize.icon > 0).then_some(Icon::Set(prize.icon)), words)
            }));
        }
        let speaker = game.desk.speaker;
        let who = speaker.and_then(|guid| game.person(guid)).map_or_else(String::new, |person| person.actor.shown());
        Told { who, head: speaker.and_then(|guid| game.head(guid)), text, marks, name, goals, pay, answers, open: self.details }
    }

    /// The first card. What the player answered: whether to go on.
    fn card(&mut self, game: &Game, ui: &mut Ui) -> Option<bool> {
        let told = self.told(self.cards.front()?, game);
        let press = told.draw(ui, (1.0 - self.shown_s / SLIDE_S).max(0.0).powi(2));
        self.shown_s += game.dt;
        // The camera leaves at once, so their name no longer stands over a head.
        self.leaving = Some((Told { who: String::new(), ..told }, 0.0));
        match press? {
            Press::Answer(at) => return Some(at == 0),
            Press::Details => self.details = !self.details,
        }
        None
    }

    /// The one that was answered goes out to the left again.
    fn leave(&mut self, ui: &mut Ui, dt: f32) {
        if let Some((told, age)) = &mut self.leaving {
            *age += dt;
            let aside = (*age / SLIDE_S).min(1.0).powi(2);
            ui.only_seen(|ui| {
                told.draw(ui, aside);
            });
        }
        self.leaving.take_if(|(_, age)| *age >= SLIDE_S);
    }
}

/// What a card shows.
struct Told {
    who: String,
    head: Option<Vec2>,
    text: String,
    marks: Vec<std::ops::Range<usize>>,
    name: String,
    goals: Vec<String>,
    pay: Vec<Part>,
    answers: &'static [(&'static str, Tone)],
    open: bool,
}

impl Told {
    fn draw(&self, ui: &mut Ui, aside: f32) -> Option<Press> {
        let answers: Vec<_> = self.answers.iter().map(|&(label, tone)| speech::Answer { label, icon: None, tone, on: true }).collect();
        speech::said(ui, "quests.card", &Said {
            who: &self.who,
            head: self.head,
            text: &self.text,
            marks: &self.marks,
            quest: Some(speech::Quest { name: &self.name, goals: &self.goals, pay: &self.pay, open: self.open }),
            answers: &answers,
            aside,
        })
    }
}

/// How far a place is, and on which side of the picture the way there begins: that is where the marks on the
/// ground and the map lead, and it can be another side than the place itself. The side also as an angle on the screen: 0 is right, up is ahead.
fn way(game: &Game, place: glam::Vec3) -> (String, f32) {
    let far = place.distance(game.player.feet);
    let metres = format!("{far:.0} m");
    let by = game.desk.ahead.unwrap_or(place) - game.player.feet;
    let side = (by.z.atan2(by.x) - game.desk.follow.yaw).sin();
    let ahead = (by.z.atan2(by.x) - game.desk.follow.yaw).cos();
    let words = if far < 4.0 {
        "Here".into()
    } else if ahead > 0.85 {
        format!("{metres} ahead")
    } else if ahead < -0.7 {
        format!("{metres} behind you")
    } else if side > 0.0 {
        format!("{metres} to the right")
    } else {
        format!("{metres} to the left")
    };
    (words, (-ahead).atan2(side))
}

impl Feature for Quests {
    fn name(&self) -> &'static str {
        "quests"
    }

    fn wants(&self) -> &'static [Op] {
        &[quests::QUESTS, quests::SELF, quests::PIN, quests::SIGNS, quests::NO_SIGNS, quests::GAINED, quests::FULL, reward::PAID]
    }

    fn packet(&mut self, game: &mut Game, packet: &[u8]) {
        if quests::FULL.matches(packet) {
            self.taken = None;
            game.say("Your quest log is full. Finish or give up a quest first.");
            return;
        }
        if let Some(news) = quests::news(packet) {
            self.news(game, news);
        } else if let Some(own) = quests::own(packet) {
            self.book.arrive(quests::log(&own));
            let items = own.inventory.items.iter().map(|item| (item.definition_id, item.id));
            self.bag = items.filter(|(item, _)| opening::worn(*item).is_some()).collect();
        } else if let Some(pin) = quests::pin(packet) {
            self.book.pin = pin;
        } else if let Some(signs) = quests::signs(packet) {
            self.signs.put(signs);
        } else if let Some(gone) = quests::no_signs(packet) {
            gone.into_iter().for_each(|guid| self.signs.take_away(guid));
        } else if let Some((item, number)) = quests::gained(packet) {
            if opening::worn(item).is_some() {
                self.bag.insert(item, number);
            }
        } else if let Some(paid) = reward::paid(packet).filter(|paid| !paid.is_empty()) {
            self.banner("You got", paid.words());
            game.hear("UI_Notification");
        }
    }

    fn event(&mut self, _: &mut Game, event: &Event) {
        match event {
            Event::Zone(_) => {
                self.signs.clear();
                self.leaving = None;
                // The window is gone with the place. What it told is still news in the next one.
                if matches!(self.cards.front(), Some(Card::Started(_))) {
                    self.up = false;
                }
                // Until the place has said whether it is a battle.
                self.rest = self.rest.max(ARRIVED_S);
            }
            Event::Removed { guid } => self.signs.take_away(*guid),
            _ => {}
        }
    }

    fn reset(&mut self) {
        *self = Self::default();
    }

    fn update(&mut self, game: &mut Game) {
        if let Some((_, waited)) = &mut self.taken {
            *waited += game.dt;
        }
        if self.taken.take_if(|(_, waited)| *waited > BEGIN_S).is_some() {
            game.say("The quest didn't start. Talk to them again.");
        }
        // The server sends the place of a goal only for the quest it was told, and the story has its own.
        let shown = match self.book.now() {
            Some(Now::Quest(quest)) if opening::stage_of(quest.id).is_none() => Some(quest.id),
            _ => None,
        };
        if shown != self.led {
            self.led = shown;
            if let Some(quest) = shown {
                game.send(&quests::track(quest));
            }
        }
        self.signs.update(game, &self.book);
        // A fight or a ride is not disturbed, and neither is another window.
        let free = game.desk.screens.window().is_none() && matches!(game.desk.mode(), Mode::Walk) && !game.desk.goals;
        self.rest -= game.dt;
        if !self.up && free && self.rest <= 0.0 && !self.cards.is_empty() {
            (self.up, self.details, self.shown_s) = (true, false, 0.0);
            game.open(CARD);
            if matches!(self.cards.front(), Some(Card::Started(_))) {
                game.hear(STARTED);
            }
        }
        // Whoever gives thanks is known; who offers was mostly just talked to.
        let who = match self.cards.front().filter(|_| self.up) {
            Some(Card::End(end)) => Some(end.actor),
            Some(Card::Offer(offer)) => offer.actor.filter(|guid| game.person(*guid).is_some()).or(game.desk.offers),
            _ => None,
        };
        if let Some(who) = who.filter(|_| who != game.desk.speaker) {
            game.cast.speak(who);
        }
        game.desk.speaker = who;
        // The next one, or another talk, takes its place.
        if self.up || game.desk.talks() {
            self.leaving = None;
        }
    }

    fn hud(&mut self, game: &mut Game, ui: &mut Ui) {
        self.banners(ui, game.dt);
        self.leave(ui, game.dt);
        // A talk stands in the middle and needs the place.
        if game.desk.calm() {
            if ui.dock(Spot::Quests, "Quests", (Socket::Bare, Some(&Icon::file("img6663258873037278659.dds"))), (0, 0.0)) {
                self.journal.show(None);
                game.open(JOURNAL);
            }
            self.reminder(game, ui);
        }
    }

    fn screen(&mut self, game: &mut Game, screen: &'static str, ui: &mut Ui) {
        if screen == JOURNAL {
            let (wish, closed) = self.journal.draw(ui, &self.book);
            if closed {
                game.close(JOURNAL);
            }
            match wish {
                Some(Wish::Track(quest)) => self.book.track(quest),
                Some(Wish::Drop(quest)) => game.send(&quests::drop_quest(quest)),
                None => {}
            }
            return;
        }
        // A window with nothing in it would only take the buttons away.
        if self.cards.is_empty() {
            game.close(CARD);
        } else if let Some(yes) = self.card(game, ui) {
            self.answer(game, yes);
            game.close(CARD);
        }
    }

    fn closed(&mut self, game: &mut Game, screen: &'static str) {
        if screen == CARD && std::mem::take(&mut self.up) {
            self.answer(game, false);
        }
    }

    fn menu(&self) -> Option<Entry> {
        Some(Entry { label: "Quests", icon: Icon::file("icon_ui_gamedock_quests.dds"), screen: JOURNAL })
    }
}
