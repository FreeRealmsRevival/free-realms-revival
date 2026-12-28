//! Cheats in the player's own world, by touch: what the launcher's Cheats page does on a PC. Every button types one
//! `realm` command as the player's own character and shows what the server answers. Whether there are
//! cheats at all says `crate::cheats`; this menu is only there while they are on.
mod lists;

use super::{bag::thousands, shop::REST_S};
use crate::{
    app::OPEN_WORLD,
    cheats::{self, Standing},
    classic::window as old,
    feature::{Entry, Feature, Game, Open},
    fonts::Face,
    hud::{GOLD, Rect, WHITE},
    icons::Icon,
    ui::{FAINT, GAP, ROW, Ui},
    worlds,
};
use freerealms_net::{
    Event, text,
    wire::{Op, items::Items, mail},
};
use glam::Vec2;
use lists::{KINDS, Lists, Thing};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

const NAME: &str = "cheats";
const MAIN: &str = "main";
/// What the player reads before the first time.
const ASK: &str = "ask";
/// Opened by the switch, closed at once: only here is known whether God mode is still on.
const OFF: &str = "off";
/// (R) A server on the same device answers at once, and a battle that starts says nothing.
const PATIENCE_S: f32 = 4.0;
const SILENCE_S: f32 = 1.5;
const TOP_LEVEL: i32 = 20;
const GREEN: [f32; 4] = [0.6, 1.0, 0.6, 1.0];

/// A command on its way.
struct Asked {
    /// What it is about, in words.
    name: String,
    kind: Kind,
    left: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// The answer stands in the window.
    Stay,
    /// It takes the player somewhere: the window gives way to that.
    Away,
    /// The same, but silence means that there was nothing to leave.
    Leave,
    /// The menu's own question for the saved spots.
    Spots,
}

#[derive(Default)]
enum Table {
    #[default]
    None,
    Loading(Receiver<std::io::Result<Vec<Thing>>>),
    Ready(Vec<Thing>),
    Failed,
}

#[derive(Default)]
pub struct Cheats {
    items: Items,
    tab: usize,
    lists: Option<Lists>,
    asked: Option<Asked>,
    /// How long the buttons still rest after an answer.
    rest: f32,
    news: Option<(String, bool)>,
    god: bool,
    /// The switch is off, and God mode has to end first: how long that may take.
    ending: Option<f32>,
    told: Option<Standing>,
    /// 0 stands for the highest.
    level: i32,
    table: Table,
    kind: usize,
    kinds: bool,
    words: String,
    /// What `found` was looked for with.
    looked: Option<(usize, String)>,
    found: Vec<usize>,
    chosen: Option<usize>,
    count: u32,
    place: String,
    spot: String,
    spots: Option<Vec<String>>,
}

/// The switch in the settings. Nothing in somebody else's world.
pub(super) fn switch(game: &mut Game, ui: &mut Ui, mut row: Rect) {
    let Some(standing) = cheats::standing() else { return };
    let on = standing == Standing::On;
    let label = match standing {
        Standing::Turning => "...",
        _ if on => "On",
        _ => "Off",
    };
    if ui.button_if(standing != Standing::Turning, row.right(76.0), label) {
        if on || cheats::known() {
            if on {
                game.desk.screens.open(Open { owner: NAME, name: OFF, beside: false });
            } else {
                cheats::turn(true);
            }
        } else {
            game.desk.screens.open(Open { owner: NAME, name: ASK, beside: false });
        }
    }
    ui.text(row, WHITE, "Cheats");
}

impl Cheats {
    fn free(&self) -> bool {
        self.asked.is_none() && self.rest <= 0.0
    }

    /// Type one command. A second one waits for the first one's answer.
    fn run(&mut self, game: &Game, command: &str, name: &str, kind: Kind) {
        let Some(client) = game.client.filter(|_| self.free() && cheats::standing() == Some(Standing::On)) else { return };
        client.chat(&format!("realm {command}"));
        let left = if matches!(kind, Kind::Away | Kind::Leave) { SILENCE_S } else { PATIENCE_S };
        self.asked = Some(Asked { name: name.into(), kind, left });
        if kind != Kind::Spots {
            self.news = None;
        }
    }

    fn answered(&mut self, game: &mut Game, asked: Asked, line: &str) {
        // The feature for chat has said it too, over the world.
        let raw = mail::plain(line);
        game.desk.lines.retain(|(said, _)| *said != raw);
        if asked.kind == Kind::Spots {
            self.spots = Some(lists::spots(line));
            return;
        }
        self.rest = REST_S;
        let job = |id: i32| self.items.jobs.get(&id).and_then(|job| text(job.name));
        let (good, said) = lists::answer(line, &asked.name, job);
        if good && line.starts_with("Marked ") {
            self.spot.clear();
            self.spots = None;
        }
        if good && asked.kind == Kind::Away {
            game.close(MAIN);
            game.say(said);
        } else if !game.is_open(MAIN) {
            game.say(said);
        } else {
            self.news = Some((said, good));
        }
    }

    /// The table of all items, read once when it is first needed.
    fn load(&mut self) {
        match &self.table {
            Table::None => {
                let Some(config) = worlds::config() else { return };
                let (done, table) = channel();
                let read = move || drop(done.send(lists::things(&config.content)));
                let started = std::thread::Builder::new().name("items".into()).stack_size(crate::transfer::STACK).spawn(read);
                self.table = if started.is_ok() { Table::Loading(table) } else { Table::Failed };
            }
            Table::Loading(table) => match table.try_recv() {
                Ok(Ok(all)) => (self.table, self.looked) = (Table::Ready(all), None),
                Ok(Err(error)) => {
                    log::error!("the item table: {error}");
                    self.table = Table::Failed;
                }
                Err(TryRecvError::Disconnected) => self.table = Table::Failed,
                Err(TryRecvError::Empty) => {}
            },
            Table::Ready(_) | Table::Failed => {}
        }
    }

    // --- the pages ---

    fn quick(&mut self, game: &mut Game, ui: &mut Ui, body: Rect) {
        // All five rows at once where they fit with buttons for a thumb.
        let high = (body.size().y / 5.0).floor().clamp(ROW, ROW + 12.0);
        let mut run = None;
        let level = self.items.jobs.get(&self.items.job);
        let job = level.and_then(|job| text(job.name)).unwrap_or_else(|| "Your job".into());
        let now = level.map_or(1, |job| job.rank).max(1);
        ui.scroll("cheats.quick", body, high * 5.0, |ui, mut body| {
            body.right(2.0);
            // The names have the same room in the first three rows.
            let named = (body.size().x * 0.3).clamp(108.0, 190.0);
            for (name, icon, word) in [("Coins", Icon::file(old::COIN), "coins"), ("Station Cash", Icon::Image(797), "sc")] {
                let mut row = body.top(high);
                row.bottom(4.0);
                let mut head = row.left(named);
                ui.icon(head.left(30.0).shrink(2.0), &icon);
                head.left(6.0);
                ui.two_lines(head, Face::Title, 16.0, WHITE, name);
                let wide = row.size().x / 3.0;
                for amount in [1_000, 10_000, 100_000] {
                    let mut place = row.left(wide);
                    place.left(6.0);
                    if ui.button(place, &format!("+{}", thousands(amount))) {
                        run = Some((format!("{word} {amount}"), name));
                    }
                }
            }
            let mut row = body.top(high);
            row.bottom(4.0);
            let mut head = row.left(named);
            head.left(6.0);
            ui.two_lines(head, Face::Title, 16.0, WHITE, &format!("{job}, level {now}"));
            let mut wanted = if self.level == 0 { TOP_LEVEL } else { self.level };
            let wide = row.size().x / 3.0;
            let mut set = row.right(wide);
            set.left(6.0);
            row.left(6.0);
            wanted -= ui.repeating(row.left(ROW + 8.0), "-") as i32;
            wanted += ui.repeating(row.right(ROW + 8.0), "+") as i32;
            wanted = wanted.clamp(1, TOP_LEVEL);
            self.level = wanted;
            ui.line(row, Face::Bold, 18.0, GOLD, &wanted.to_string(), 0.5);
            if ui.button(set, "Set level") {
                run = Some((format!("level {wanted}"), "level"));
            }
            let god = if self.god { "God mode: On" } else { "God mode: Off" };
            for pair in [[("Heal me", "heal"), (god, "god")], [("Win this fight", "win"), ("Leave this activity", "exit")]] {
                let mut row = body.top(high);
                row.bottom(4.0);
                let half = (row.size().x - 6.0) * 0.5;
                for (label, word) in pair {
                    if ui.button(row.left(half), label) {
                        run = Some((word.into(), label));
                    }
                    row.left(6.0);
                }
            }
        });
        if let Some((command, name)) = run {
            let kind = match command.as_str() {
                "win" => Kind::Away,
                "exit" => Kind::Leave,
                _ => Kind::Stay,
            };
            self.run(game, &command, name, kind);
        }
    }

    fn things(&mut self, game: &mut Game, ui: &mut Ui, mut body: Rect) {
        self.load();
        let card = old::beside(ui, &mut body);
        let mut head = body.top(ROW);
        body.top(4.0);
        let half = (head.size().x * 0.5).min(230.0);
        if ui.pick(head.left(half), &format!("Kind: {}", KINDS[self.kind].0), self.kinds) {
            self.kinds = !self.kinds;
            ui.stop_writing();
        }
        head.left(6.0);
        ui.field("cheats.item", head, &mut self.words, "Find an item", 40);
        let Table::Ready(all) = &self.table else {
            let why = if matches!(self.table, Table::Failed) { "The list of items can't be read." } else { "Reading the list of items..." };
            return ui.empty(body, &Icon::file(CHEST), why);
        };
        if self.looked.as_ref().is_none_or(|(kind, words)| (*kind, words) != (self.kind, &self.words)) {
            self.found = lists::find(all, KINDS[self.kind].1, &self.words);
            self.looked = Some((self.kind, self.words.clone()));
        }
        let list = old::sheet(ui, body, if self.kinds { "Kind" } else { "Name" }, "");
        if self.kinds {
            let mut picked = None;
            ui.list("cheats.kinds", list, KINDS.len(), ROW, |ui, i, place| {
                if ui.choice(place, None, KINDS[i].0, "", i == self.kind) {
                    picked = Some(i);
                }
            });
            if let Some(kind) = picked {
                (self.kind, self.kinds, self.chosen) = (kind, false, None);
            }
        } else if self.found.is_empty() {
            ui.empty(list, &Icon::file(CHEST), "Nothing matches. Try a shorter name or another kind.");
        } else {
            // Another search begins at its top.
            let key = format!("cheats.items.{}.{}", self.kind, self.words);
            ui.list(&key, list, self.found.len(), ROW, |ui, i, place| {
                let at = self.found[i];
                if ui.choice(place, Some(&all[at].icon), &all[at].name, "", self.chosen == Some(at)) {
                    (self.chosen, self.count) = (Some(at), 1);
                }
            });
        }
        let mut card = card;
        let Some(thing) = self.chosen.and_then(|at| all.get(at)).cloned() else {
            let found = thousands(self.found.len() as u32);
            return ui.empty(card, &Icon::file(CHEST), &format!("{found} found. Choose an item."));
        };
        old::entitled(ui, &mut card, &thing.icon, (&thing.name, WHITE), &format!("Item number {}", thing.id));
        let give = old::green(ui, card.bottom(ROW), "Give", self.free());
        card.bottom(GAP);
        let mut row = card.bottom(ROW);
        let wide = (row.size().x - 44.0) / 3.0;
        for (i, (label, step)) in [("-", -1), ("+", 1), ("+10", 10)].into_iter().enumerate() {
            let times = ui.repeating(row.left(wide), label);
            self.count = (i64::from(self.count) + step * i64::from(times)).clamp(1, 999) as u32;
            if i == 0 {
                ui.line(row.left(44.0), Face::Bold, 17.0, WHITE, &self.count.to_string(), 0.5);
            }
        }
        if card.size().y > 20.0 {
            ui.line(card.bottom(20.0), Face::Body, 14.0, FAINT, "How many", 0.0);
        }
        if give {
            self.run(game, &format!("give {} {}", thing.id, self.count), &thing.name, Kind::Stay);
        }
    }

    fn travel(&mut self, game: &mut Game, ui: &mut Ui, mut body: Rect) {
        if self.spots.is_none() && self.free() {
            self.run(game, "marks", "", Kind::Spots);
        }
        let open = game.desk.zone.as_ref().is_some_and(|zone| zone.id == OPEN_WORLD);
        let mut card = old::beside(ui, &mut body);
        ui.field("cheats.place", body.top(ROW), &mut self.place, "Find a place", 40);
        body.top(4.0);
        if !open {
            super::bag::note(ui, &mut body, GOLD, "Travel works in the open world. Leave a house, game or battle first.");
        }
        let words = self.place.trim().to_lowercase();
        let lists = self.lists.get_or_insert_with(Lists::default);
        let places: Vec<_> = lists.places.iter().filter(|place| place.0.to_lowercase().contains(&words)).cloned().collect();
        let list = old::sheet(ui, body, "Place", "");
        if places.is_empty() {
            ui.empty(list, &Icon::file(GLOBE), "No places match that name.");
        }
        let mut run = None;
        ui.list(&format!("cheats.places.{words}"), list, places.len(), ROW, |ui, i, place| {
            if with_button(ui, place, &places[i].0, "Go", open) {
                run = Some((places[i].1.clone(), places[i].0.clone(), Kind::Away));
            }
        });
        ui.line(card.top(22.0), Face::Title, 17.0, GOLD, "Saved spots", 0.0);
        let spots = self.spots.clone().unwrap_or_default();
        let mut write = card.top(ROW);
        let save = write.right(64.0);
        write.right(6.0);
        ui.field("cheats.spot", write, &mut self.spot, "Name this spot", 24);
        if ui.button_if(open, save, "Save") {
            ui.stop_writing();
            let name = lists::spot_name(&self.spot, &spots);
            run = Some((format!("mark {name}"), name, Kind::Stay));
        }
        card.top(GAP);
        if spots.is_empty() {
            ui.paragraph(card, FAINT, "Saves the spot you're standing on, so you can come back.");
        }
        ui.list("cheats.spots", card, spots.len(), ROW, |ui, i, place| {
            if with_button(ui, place, &spots[i], "Return", open) {
                run = Some((format!("goto mark {}", spots[i]), format!("\"{}\"", spots[i]), Kind::Away));
            }
        });
        if let Some((command, name, kind)) = run {
            self.run(game, &command, &name, kind);
        }
    }

    fn events(&mut self, game: &mut Game, ui: &mut Ui, mut body: Rect) {
        let lists = self.lists.get_or_insert_with(Lists::default);
        let mut run = None;
        let half = (body.size().x - 5.0) * 0.46;
        let left = old::sheet(ui, body.left(half), "Battles", "");
        body.left(5.0);
        ui.list("cheats.battles", left, lists.battles.len(), ROW, |ui, i, place| {
            let (name, command) = &lists.battles[i];
            if with_button(ui, place, name, "Start", true) {
                run = Some((command.clone(), name.clone(), Kind::Away));
            }
        });
        let mut right = old::sheet(ui, body, "Seasonal events", "");
        ui.line(right.bottom(18.0), Face::Body, 13.0, FAINT, "\"By date\" follows the real calendar.", 0.0);
        const HIGH: f32 = ROW + 26.0;
        ui.list("cheats.events", right, lists.events.len(), HIGH, |ui, i, mut place| {
            let (name, command) = &lists.events[i];
            place.bottom(6.0);
            ui.line(place.top(20.0), Face::Title, 15.0, WHITE, name, 0.0);
            let wide = place.size().x / 3.0;
            for (label, mode) in [("On", "on"), ("Off", "off"), ("By date", "calendar")] {
                let mut button = place.left(wide);
                button.right(4.0);
                if ui.button(button, label) {
                    run = Some((format!("{command} {mode}"), name.clone(), Kind::Stay));
                }
            }
        });
        if let Some((command, name, kind)) = run {
            self.run(game, &command, &name, kind);
        }
    }

    fn main(&mut self, game: &mut Game, ui: &mut Ui) {
        ui.cover(Rect { min: Vec2::ZERO, max: ui.screen.size });
        let (frame, _) = old::place(ui, false);
        let (mut body, closed) = old::window(ui, frame, "Cheats", old::coins(&thousands(self.items.coins)));
        if closed {
            game.close(MAIN);
        }
        if cheats::standing() != Some(Standing::On) {
            return ui.empty(body, &Icon::file(WAND), "One moment...");
        }
        if self.lists.is_none() {
            self.lists = worlds::config().map(|config| Lists::load(&config.content));
        }
        let pages = [
            (Icon::file(WAND), "Quick"),
            (Icon::file(CHEST), "Items"),
            (Icon::file(GLOBE), "Travel"),
            (Icon::file(SWORDS), "Battles and events"),
        ];
        let narrow = body.size().x < 640.0;
        if old::choose(ui, &mut body, "cheats.pages", &pages, narrow, &mut self.tab) {
            ui.stop_writing();
            (self.news, self.kinds) = (None, false);
        }
        // Always in the same place: what the server answered.
        let line = body.bottom(30.0);
        let (words, color) = match &self.news {
            Some((news, good)) => (news.as_str(), if *good { GREEN } else { GOLD }),
            None if self.asked.as_ref().is_some_and(|asked| asked.kind != Kind::Spots) => ("One moment...", FAINT),
            None => ("Cheats work on your own character right away. You'll see the answer here.", FAINT),
        };
        ui.two_lines(Rect { min: line.min + Vec2::new(8.0, 2.0), ..line }, Face::Body, 15.0, color, words);
        match self.tab {
            0 => {
                let room = old::sunk(ui, body);
                self.quick(game, ui, room);
            }
            1 => self.things(game, ui, body),
            2 => self.travel(game, ui, body),
            _ => self.events(game, ui, body),
        }
    }
}

/// What the pages and the menu's button show.
const CHEST: &str = "icon_category_equipment_chest_128.dds";
const GLOBE: &str = "icon_ui_gamedock_atlas.dds";
const WAND: &str = "icon_abil_wizard_illuminate_128.dds";
const SWORDS: &str = "icon_category_battle_items_128.dds";

/// A row of a list with one button at its end.
fn with_button(ui: &mut Ui, place: Rect, name: &str, label: &str, on: bool) -> bool {
    let mut row = place.shrink(1.0);
    let button = row.right(76.0);
    row.left(6.0);
    row.right(6.0);
    ui.two_lines(row, Face::Title, 15.5, WHITE, name);
    ui.button_if(on, button, label)
}

impl Feature for Cheats {
    fn name(&self) -> &'static str {
        NAME
    }

    fn wants(&self) -> &'static [Op] {
        &Items::WANTS
    }

    fn packet(&mut self, _: &mut Game, packet: &[u8]) {
        self.items.read(packet);
    }

    fn event(&mut self, game: &mut Game, event: &Event) {
        match event {
            Event::System(line) => {
                if let Some(on) = line.strip_prefix("God mode ") {
                    self.god = on.starts_with("on");
                }
                // Station Cash is announced like any that comes in; the answer to the command follows.
                if !line.starts_with("You received ")
                    && let Some(asked) = self.asked.take()
                {
                    self.answered(game, asked, line);
                }
            }
            // The window is gone with the place, and what is still said is said over the new one.
            Event::Zone(_) => {
                self.asked = self.asked.take().filter(|asked| !matches!(asked.kind, Kind::Away | Kind::Leave));
                (self.news, self.rest) = (None, REST_S);
            }
            _ => {}
        }
    }

    fn reset(&mut self) {
        self.items.reset();
        (self.asked, self.rest, self.news, self.god, self.spots, self.level) = (None, 0.0, None, false, None, 0);
        if self.ending.take().is_some() {
            cheats::turn(false);
        }
    }

    fn update(&mut self, game: &mut Game) {
        self.rest = (self.rest - game.dt).max(0.0);
        if let Some(asked) = &mut self.asked {
            asked.left -= game.dt;
            if asked.left <= 0.0 {
                let kind = asked.kind;
                (self.asked, self.rest) = (None, REST_S);
                match kind {
                    Kind::Away => game.close(MAIN),
                    Kind::Leave => self.news = Some(("There's nothing to leave here.".into(), false)),
                    Kind::Spots => self.spots = Some(Vec::new()),
                    Kind::Stay => self.news = Some(("Your world didn't answer. Check the game before you try again.".into(), false)),
                }
            }
        }
        if let Some(left) = &mut self.ending {
            *left -= game.dt;
            if !self.god || *left <= 0.0 {
                self.ending = None;
                cheats::turn(false);
            }
        }
        let standing = cheats::standing();
        if standing != self.told {
            if let Some(Standing::Failed(why)) = &standing {
                game.close(MAIN);
                game.say(why.clone());
            } else if !matches!(standing, Some(Standing::On | Standing::Turning)) {
                game.close(MAIN);
            }
            self.told = standing;
        }
    }

    fn menu(&self) -> Option<Entry> {
        (cheats::standing() == Some(Standing::On)).then(|| Entry { label: "Cheats", icon: Icon::file(WAND), screen: MAIN })
    }

    fn screen(&mut self, game: &mut Game, screen: &'static str, ui: &mut Ui) {
        match screen {
            OFF => {
                game.close(OFF);
                self.ending = Some(SILENCE_S);
                if let Some(client) = game.client.filter(|_| self.god) {
                    client.chat("realm god");
                }
            }
            ASK => {
                let mut body = ui.window("Cheats", Vec2::new(440.0, 230.0));
                let mut buttons = body.bottom(ROW);
                ui.paragraph(body, WHITE, "Cheats change your own world, and characters that use them are marked for good.");
                let half = (buttons.size().x - GAP) * 0.5;
                if ui.button(buttons.left(half), "Not now") {
                    game.close(ASK);
                }
                buttons.left(GAP);
                if ui.main(buttons, "Turn on") {
                    // Also the settings under it: what a cheat does is to be seen.
                    game.desk.screens.clear();
                    cheats::turn(true);
                    game.open(MAIN);
                }
            }
            _ => self.main(game, ui),
        }
    }
}
