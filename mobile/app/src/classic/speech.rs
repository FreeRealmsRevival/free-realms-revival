//! Somebody speaks (`dialog.gfx`, `queststart.gfx`): what they say in a pale bubble whose tip points to their
//! head, the quest it is about in a blue panel under the words, and the answers in a second bubble that lies
//! over the first one's lower edge. The name stands large over the head, as it does in the world.
use super::{cut, piece, window::plainly};
use crate::{
    fonts::Face,
    hud::{Color, GOLD, Rect, WHITE},
    icons::Icon,
    ui::{GAP, ROW, Ui},
};
use glam::{Vec2, vec2};
use std::ops::Range;

/// The ink on that paper, and the one of the words that count.
pub const INK: Color = [0.03, 0.17, 0.36, 1.0];
const MARK: Color = [0.80, 0.40, 0.03, 1.0];
/// The name over a head.
const NAME: Color = [0.62, 0.76, 0.93, 1.0];
/// (R) How large it is.
const NAMED: f32 = 30.0;
/// (R) Read at arm's length.
const WORDS: f32 = 16.0;
const LINE: f32 = WORDS * 1.3;

/// How an answer looks: a plain one, one that goes on, and one that refuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Plain,
    Yes,
    No,
}

pub struct Answer<'a> {
    pub label: &'a str,
    pub icon: Option<Icon>,
    pub tone: Tone,
    /// It can be chosen.
    pub on: bool,
}

/// What a quest pays or wants, a picture and a few words.
pub struct Part {
    pub icon: Option<Icon>,
    pub words: String,
}

/// The quest that is offered or done.
pub struct Quest<'a> {
    pub name: &'a str,
    /// The goals, as far as they are told.
    pub goals: &'a [String],
    /// What it pays.
    pub pay: &'a [Part],
    /// All of it shows, and of the words one line.
    pub open: bool,
}

pub struct Said<'a> {
    /// Who speaks, and the middle of their head on the screen. One who is not in sight has their name in the bubble.
    pub who: &'a str,
    pub head: Option<Vec2>,
    pub text: &'a str,
    /// The words that count, as ranges of the letters without the spaces.
    pub marks: &'a [Range<usize>],
    pub quest: Option<Quest<'a>>,
    pub answers: &'a [Answer<'a>],
    /// How far it still is on its way in from the left: 1 is all of it outside.
    pub aside: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    Answer(usize),
    /// Show or hide what the quest is about.
    Details,
}

/// The white bubble whose tip points to the right; the room for the words.
fn bubble(ui: &mut Ui, rect: Rect) -> Rect {
    ui.block(rect);
    let scale = 0.62;
    // The tip is in the middle of the height, so each half is stretched on its own.
    let (mut lower, half) = (rect, rect.size().y * 0.5);
    let upper = lower.top(half);
    let part = |from: f32, to: f32, edges| cut([512.0, 128.0], [1.0, from], [511.0, to], edges);
    let file = "img2745516048396003634.dds";
    let paper = [0.91, 0.93, 0.92, 1.0];
    piece(ui, upper, file, part(4.0, 59.0, [24.0, 20.0, 60.0, 31.0]), scale, paper);
    piece(ui, lower, file, part(59.0, 126.0, [24.0, 31.0, 60.0, 20.0]), scale, paper);
    Rect { min: rect.min + vec2(14.0, 9.0), max: rect.max - vec2(TIP + 12.0, 9.0) }
}

/// How far the tip of that bubble reaches out of it.
const TIP: f32 = 24.0;

/// The blue bubble of the answers, whose tip points down to the player; the room for them.
fn answers(ui: &mut Ui, rect: Rect) -> Rect {
    ui.block(rect);
    let (mut rest, scale) = (rect, 0.75);
    let top = rest.top(32.0 * scale);
    let low = rest.bottom(62.0 * scale);
    let pale = [0.74, 0.82, 0.90, 1.0];
    let blue = [0.21, 0.40, 0.57, 1.0];
    ui.hud.rect(Rect { min: vec2(rect.min.x + 1.0, top.max.y - 1.0), max: vec2(rect.max.x - 1.0, low.min.y + 1.0) }, pale);
    let ends = [22.0, 0.0, 22.0, 0.0];
    piece(ui, top, "img2426116007496615343.dds", cut([256.0, 32.0], [1.0, 1.0], [255.0, 32.0], ends), scale, pale);
    // The tip keeps its shape in the middle.
    let (mut far, near) = (low, low.size().x * 0.5);
    let left = far.left(near);
    let half = |from: f32, to: f32, edges| cut([256.0, 64.0], [from, 0.0], [to, 63.0], edges);
    piece(ui, left, "img6687986542690954033.dds", half(1.0, 128.0, [22.0, 0.0, 24.0, 0.0]), scale, pale);
    piece(ui, far, "img6687986542690954033.dds", half(128.0, 255.0, [24.0, 0.0, 22.0, 0.0]), scale, pale);
    let ground = Rect { min: rect.min + vec2(7.0, 9.0), max: vec2(rect.max.x - 7.0, low.min.y + 11.0) };
    ui.hud.fade(ground, blue, [0.55, 0.67, 0.80, 1.0]);
    ground
}

/// What the rims of the answers' bubble take of its height.
const RIMS: f32 = 9.0 + 62.0 * 0.75 - 11.0;

/// An answer: a wooden button, or a green one that goes on, with its picture at the left.
fn answer(ui: &mut Ui, rect: Rect, answer: &Answer) -> bool {
    let face = |ui: &mut Ui, down: bool| {
        let mut place = Rect { min: rect.min + vec2(3.0, 2.0), max: rect.max - vec2(3.0, 2.0) };
        if down {
            place = Rect { min: place.min + vec2(0.0, 1.5), max: place.max + vec2(0.0, 1.5) };
        }
        let color = match (answer.on, down) {
            (false, _) => [0.60, 0.62, 0.68, 0.7],
            _ => WHITE,
        };
        let (file, plain) = match (answer.tone, down) {
            (Tone::Yes, false) => ("ui_dialog_greenbuttonUp.dds", [0.38, 0.60, 0.05, 1.0]),
            (Tone::Yes, true) => ("ui_dialog_greenbuttonDown.dds", [0.44, 0.70, 0.05, 1.0]),
            (_, false) => ("ui_dialog_beigebuttonUp.dds", [0.86, 0.73, 0.55, 1.0]),
            (_, true) => ("ui_dialog_beigebuttonDown.dds", [0.66, 0.55, 0.42, 1.0]),
        };
        // The shine at the left, where the picture stands, keeps its shape.
        let whole = cut([256.0, 32.0], [1.0, 1.0], [255.0, 31.0], [54.0, 0.0, 16.0, 0.0]);
        match ui.picture(&Icon::file(file)) {
            Some(picture) => ui.hud.frame(place, &picture, whole, place.size().y / 30.0, color),
            None => ui.hud.rounded(place, 6.0, plain),
        }
        let mut words = place;
        words.left(8.0);
        let at = words.left(30.0).center();
        let icon = answer.icon.clone().or(match answer.tone {
            Tone::Yes => Some(Icon::Image(YES)),
            Tone::No => Some(Icon::Image(NO)),
            Tone::Plain => None,
        });
        if let Some(icon) = icon {
            ui.tinted(Rect::around(at, Vec2::splat(if down { 36.0 } else { 32.0 })), &icon, color);
        }
        words.left(GAP);
        words.right(8.0);
        ui.two_lines(words, Face::Title, 18.0, if answer.on { WHITE } else { [0.92, 0.94, 0.98, 0.8] }, answer.label);
    };
    if answer.on {
        return ui.touch(rect, answer.label, face);
    }
    face(ui, false);
    ui.cover(rect);
    false
}

/// Rows of `Images.txt`: the green check mark and the red cross.
const YES: i32 = 300;
const NO: i32 = 302;
/// A row of `ImageSets.txt`: the scroll of a quest.
const SCROLL: i32 = 454;

/// The words from the top of `rect`.
fn passage(ui: &mut Ui, rect: Rect, lines: &[String], marks: &[Range<usize>]) {
    let mut at = 0;
    for (line, i) in lines.iter().zip(0u16..) {
        let mut place = rect.min + vec2(0.0, f32::from(i) * LINE);
        let marked = |at: usize| marks.iter().any(|mark| mark.contains(&at));
        let mut run = (String::new(), false);
        for letter in line.chars() {
            let blank = letter.is_whitespace();
            let now = if blank { run.1 } else { marked(at) };
            if now != run.1 {
                place.x += write(ui, place, &run);
                run = (String::new(), now);
            }
            run.0.push(letter);
            at += usize::from(!blank);
        }
        write(ui, place, &run);
    }
}

/// Some words in one colour; how wide they are.
fn write(ui: &mut Ui, at: Vec2, (words, marked): &(String, bool)) -> f32 {
    ui.hud.write(at, Face::Bold, WORDS, if *marked { MARK } else { INK }, words);
    ui.hud.width(Face::Bold, WORDS, words)
}

/// The blue panel with the quest: its name and what it pays, and open its goals too. Whether it was tapped.
fn about(ui: &mut Ui, rect: Rect, quest: &Quest) -> bool {
    let edges = [14.0, 40.0, 14.0, 40.0];
    piece(ui, rect, "img6355872096004233738.dds", cut([256.0, 128.0], [1.0, 1.0], [255.0, 126.0], edges), 0.6, [0.38, 0.50, 0.72, 1.0]);
    let mut body = Rect { min: rect.min + vec2(9.0, 5.0), max: rect.max - vec2(9.0, 8.0) };
    let mut strip = body.top(HEAD);
    ui.icon(Rect::around(strip.left(32.0).center(), Vec2::splat(32.0)), &Icon::Set(SCROLL));
    strip.left(6.0);
    let word = if quest.open { "Hide Details" } else { "Show Details" };
    let more = !quest.goals.is_empty() || quest.pay.len() > FEW;
    if more {
        let place = strip.right(ui.hud.width(Face::Bold, 12.0, word) + 4.0);
        ui.line(place, Face::Bold, 12.0, WHITE, word, 1.0);
    }
    ui.two_lines(strip, Face::Title, 17.0, GOLD, quest.name);
    ui.soft = [0.36, 0.52, 0.68, 1.0];
    // Where it doesn't fit, it can be scrolled under the name.
    ui.scroll("speech.about", body, about_high(ui, quest, rect.size().x) - RIM - HEAD, |ui, mut body| {
        if quest.open {
            for goal in quest.goals {
                let lines = goal_lines(ui, goal, rect.size().x);
                for (line, i) in lines.iter().zip(0..) {
                    let mut row = body.top(GOAL);
                    let dot = row.left(14.0);
                    if i == 0 {
                        ui.line(dot, Face::Bold, 14.0, GOLD, "-", 0.0);
                    }
                    ui.line(row, Face::Bold, 14.0, WHITE, line, 0.0);
                }
            }
        }
        let shown = if quest.open { quest.pay.len() } else { quest.pay.len().min(FEW) };
        for pair in quest.pay[..shown].chunks(FEW) {
            body.top(3.0);
            let mut row = body.top(PAY - 3.0);
            let wide = (row.size().x - 6.0 * (FEW as f32 - 1.0)) / FEW as f32;
            for part in pair {
                let mut pill = row.left(wide);
                row.left(6.0);
                // The dark pill with a golden rim.
                ui.hud.rounded(pill, pill.size().y * 0.5, [0.86, 0.72, 0.36, 1.0]);
                ui.hud.rounded(pill.shrink(1.5), pill.size().y * 0.5, [0.13, 0.25, 0.42, 1.0]);
                pill.left(6.0);
                if let Some(icon) = &part.icon {
                    ui.icon(Rect::around(pill.left(26.0).center(), Vec2::splat(26.0)), icon);
                }
                pill.left(4.0);
                pill.right(6.0);
                ui.two_lines(pill, Face::Bold, 14.0, WHITE, &part.words);
            }
        }
    });
    more && ui.touch(rect, word, |_, _| {})
}

/// So many things that a quest pays show without its details.
const FEW: usize = 2;
/// Over and under what is in the panel.
const RIM: f32 = 13.0;
const HEAD: f32 = 36.0;
const GOAL: f32 = 19.0;
const PAY: f32 = 35.0;

/// A goal in a panel so wide: beside the edges, the dash and the bar that shows where it scrolls. That bar may not
/// be there, but only the height, which these lines make, tells.
fn goal_lines(ui: &Ui, goal: &str, wide: f32) -> Vec<String> {
    ui.hud.wrap(Face::Bold, 14.0, goal, wide - 18.0 - 14.0 - 8.0)
}

fn about_high(ui: &Ui, quest: &Quest, wide: f32) -> f32 {
    let rows = |goal: &String| goal_lines(ui, goal, wide).len() as f32 * GOAL;
    let goals = if quest.open { quest.goals.iter().map(rows).sum() } else { 0.0 };
    let pay = if quest.open { quest.pay.len() } else { quest.pay.len().min(FEW) };
    RIM + HEAD + goals + pay.div_ceil(FEW) as f32 * PAY
}

/// The name over a head, and how large it is: on one line where the first bubble keeps `KEPT` of `room` beside it.
/// A longer one stands on two lines, and smaller to leave the bubble the `least` it should have.
fn over_head(ui: &Ui, who: &str, room: f32, least: f32) -> (Vec<String>, f32) {
    const KEPT: f32 = 300.0;
    /// (R) Smaller only where even the bubble's `KEPT` would be lost.
    const SMALL: f32 = 22.0;
    let width = |text: &str| ui.hud.width(Face::Title, NAMED, text);
    let whole = width(who);
    if whole <= room - KEPT {
        return (vec![who.into()], NAMED);
    }
    // The break that leaves the longer line the shortest.
    let breaks = who.match_indices(' ').map(|(at, _)| (&who[..at], &who[at + 1..]));
    let pair = breaks.map(|(a, b)| (width(a).max(width(b)), vec![a.into(), b.into()])).min_by(|a, b| a.0.total_cmp(&b.0));
    let (long, lines) = pair.unwrap_or_else(|| (whole, vec![who.into()]));
    let fits = |kept: f32| NAMED * ((room - kept) / long.max(1.0)).min(1.0);
    (lines, fits(least).max(SMALL).min(fits(KEPT)).max(1.0))
}

/// Both bubbles with all that is in them, beside the head of who speaks or in the middle.
pub fn said(ui: &mut Ui, key: &str, said: &Said) -> Option<Press> {
    /// So far the second bubble lies over the first one.
    const OVER: f32 = 10.0;
    /// From the tip to the middle of the head.
    const BESIDE: f32 = 40.0;
    ui.cover(Rect { min: Vec2::ZERO, max: ui.screen.size });
    let safe = ui.safe();
    let size = safe.size();
    let head = said.head.filter(|at| at.x > safe.min.x + 340.0 && at.x < safe.max.x);
    let width = |ui: &Ui, face, em, text: &str| ui.hud.width(face, em, text);
    // The name has its place at the right of the words, where the head is.
    let least: f32 = if said.quest.is_some() { 400.0 } else { 300.0 };
    let (over, em) = over_head(ui, said.who, size.x - 8.0, least);
    let called = over.iter().map(|line| width(ui, Face::Title, em, line)).fold(0.0, f32::max);
    let right = head.map_or(safe.center().x + 210.0, |at| (at.x - BESIDE).min(safe.max.x - called - 8.0));
    let labels = said.answers.iter().map(|answer| width(ui, Face::Title, 18.0, answer.label)).fold(0.0, f32::max) + 78.0;
    let (rims, named) = (14.0 + TIP + 12.0, head.is_none() && !said.who.is_empty());
    let long = said.text.lines().map(|line| width(ui, Face::Bold, WORDS, line)).fold(0.0, f32::max);
    let long = if named { long.max(width(ui, Face::Title, 20.0, said.who)) } else { long } + rims + 4.0;
    let wide = long.max(labels + 24.0).min(420.0_f32.max(size.x * 0.46)).max(least).min(right - safe.min.x);
    let inner = wide - rims;
    let mut lines = ui.hud.wrap(Face::Bold, WORDS, said.text, inner - 8.0);
    let open = said.quest.as_ref().is_some_and(|quest| quest.open);
    if open && lines.len() > 1 {
        // Of the words the first line stays, as in the original.
        lines = ui.hud.wrap(Face::Bold, WORDS, said.text, inner - 26.0);
        lines.truncate(1);
        lines[0].push_str("...");
    }
    let words = lines.len() as f32 * LINE;
    let panel = said.quest.as_ref().map_or(0.0, |quest| about_high(ui, quest, inner + 8.0) + 6.0);
    let title = if named { 26.0 } else { 0.0 };
    let (above, rows) = (18.0 + OVER + title, said.answers.len() as f32);
    let least = rows.min(2.0) * ROW + RIMS;
    let panel = panel.min((size.y + OVER - least - above - LINE).max(RIM + HEAD + PAY));
    let (upper, lower) = (above + words.max(LINE) + panel, rows * ROW + RIMS);
    // Where not all of it fits, the words keep a few lines and the answers two rows; both can be scrolled.
    let few = upper.min(above + words.min(2.6 * LINE).max(LINE) + panel);
    let lower = lower.min((size.y - few + OVER).max(least));
    let upper = upper.min(size.y - lower + OVER);
    let name = Rect::around(vec2(0.0, 0.0), vec2(called, em * 1.2 * over.len() as f32));
    let mut min = vec2(right - wide, safe.center().y - (upper + lower - OVER) * 0.5);
    if let Some(at) = head {
        // The tip, in the middle of the first bubble's height, is beside the head.
        min.y = at.y - upper * 0.5;
        // The name over the head, all of it on the screen, and clear of the words.
        let mut place = vec2(at.x.min(safe.max.x - name.size().x * 0.5), (at.y - 68.0 - name.size().y * 0.5).max(safe.min.y + name.size().y * 0.5));
        place.x = place.x.max(right + name.size().x * 0.5 + 6.0).min(safe.max.x - name.size().x * 0.5);
        let mut room = Rect::around(place, name.size() + vec2(2.0, 0.0));
        for line in &over {
            ui.line(room.top(em * 1.2), Face::Title, em, NAME, line, 0.5);
        }
    }
    min.y = min.y.min(safe.max.y - (upper + lower - OVER)).max(safe.min.y);
    min.x -= said.aside * (min.x + wide);
    let first = Rect::new(min, vec2(wide, upper));
    let mut press = None;
    let mut body = bubble(ui, first);
    body.max.y -= OVER;
    if named {
        plainly(ui, |ui| ui.line(body.top(title), Face::Title, 20.0, INK, said.who, 0.0));
    }
    if let Some(quest) = &said.quest {
        let mut place = body.bottom(panel);
        place.top(6.0);
        place = Rect { min: place.min - vec2(6.0, 0.0), max: place.max + vec2(6.0, 0.0) };
        if about(ui, place, quest) {
            press = Some(Press::Details);
        }
    }
    ui.word(said.text);
    ui.soft = [0.91, 0.93, 0.92, 1.0];
    plainly(ui, |ui| ui.scroll(key, body, words, |ui, content| passage(ui, content, &lines, said.marks)));
    // A little to the left of the first one, and no wider than it needs.
    let second = Rect::new(vec2(first.min.x - 8.0, first.max.y - OVER), vec2(labels.max(270.0).min(wide - TIP), lower));
    let second = Rect { min: vec2(if said.aside > 0.0 { second.min.x } else { second.min.x.max(safe.min.x) }, second.min.y), ..second };
    let mut body = answers(ui, second);
    // The last one ends the talk: it stays on the screen while the others are scrolled.
    let (last, others) = said.answers.split_last()?;
    if answer(ui, body.bottom(ROW), last) {
        press = Some(Press::Answer(others.len()));
    }
    ui.soft = [0.36, 0.52, 0.68, 1.0];
    ui.list(&format!("{key}.answers"), body, others.len(), ROW, |ui, i, row| {
        if answer(ui, row, &others[i]) {
            press = Some(Press::Answer(i));
        }
    });
    press
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{fonts::Fonts, gpu::{Gpu, Options}, hud::Hud, input::Screen, library::Library, scene::Layouts, surface, ui::Memory};
    use serde_json::Value;
    use std::{cell::RefCell, collections::BTreeSet, path::{Path, PathBuf}, rc::Rc, sync::Arc};

    /// Every name in the server's files: of people, and of all else that has one.
    fn names(value: &Value, out: &mut BTreeSet<String>) {
        match value {
            Value::Array(all) => all.iter().for_each(|one| names(one, out)),
            Value::Object(all) => for (key, value) in all {
                match (key.as_str(), value) {
                    ("name_id" | "name_string_id", Value::Number(id)) => {
                        out.extend(id.as_i64().and_then(|id| freerealms_net::text(i32::try_from(id).ok()?)));
                    }
                    ("name", Value::String(name)) => drop(out.insert(name.clone())),
                    _ => names(value, out),
                }
            },
            _ => {}
        }
    }

    fn read(folder: &Path, out: &mut BTreeSet<String>) {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                read(&path, out);
            } else if path.extension().is_some_and(|end| end == "json") {
                names(&serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap(), out);
            }
        }
    }

    /// A name wider than its place once ended the talk with a panic. Needs `FREEREALMS_GAME`, the folder of an
    /// installed game, for its letters and names, and skips without.
    #[test]
    fn every_name_leaves_the_words_their_room() {
        let Some(game) = std::env::var_os("FREEREALMS_GAME").map(PathBuf::from) else {
            return eprintln!("skipped: FREEREALMS_GAME is not set");
        };
        freerealms_net::load_names(&game.join("client")).unwrap();
        let mut all = BTreeSet::from(["W".repeat(60), "Wide ".repeat(30), String::new()]);
        read(&game.join("server/content"), &mut all);
        let mut people = BTreeSet::new();
        read(&game.join("server/content/npcs"), &mut people);
        assert!(people.len() > 500 && people.contains("Sasparilla Brewmaster Wugawump"), "{}", people.len());

        let gpu = Arc::new(Gpu::new(&surface::instance(), None, Options::default()).unwrap());
        let layouts = Arc::new(Layouts::new(&gpu.device));
        let library = Library::new(fr_assets::Packs::open(&game.join("client")).unwrap(), gpu.clone(), layouts.clone());
        let fonts = Rc::new(RefCell::new(Fonts::new(gpu, &layouts)));
        fonts.borrow_mut().load(&library);
        let screen = |x, y, insets| Screen { size: vec2(x, y), insets, scale: 1.0 };
        let screens = [
            screen(568.0, 320.0, [0.0; 4]),
            screen(667.0, 375.0, [0.0; 4]),
            screen(874.0, 402.0, [62.0, 0.0, 62.0, 21.0]),
            screen(1180.0, 820.0, [0.0, 24.0, 0.0, 20.0]),
        ];
        let answers = [Answer { label: "Goodbye", icon: None, tone: Tone::No, on: true }];
        for who in &all {
            for (screen, quest) in screens.iter().flat_map(|screen| [(*screen, false), (*screen, true)]) {
                let mut memory = Memory::default();
                fonts.borrow_mut().tidy();
                let mut ui = Ui::new(screen, Hud::new(1.0, fonts.clone()), None, &mut memory, 0.0);
                let quest = quest.then_some(Quest { name: "A quest", goals: &[], pay: &[], open: false });
                let head = Some(screen.size * vec2(0.73, 0.4));
                said(&mut ui, "test", &Said { who, head, text: "Hello!", marks: &[], quest, answers: &answers, aside: 0.0 });
                let (lines, em) = over_head(&ui, who, ui.safe().size().x - 8.0, 300.0);
                let called = lines.iter().map(|line| ui.hud.width(Face::Title, em, line)).fold(0.0, f32::max);
                assert!(called <= ui.safe().size().x - 307.9, "{who}: {called} at {}", screen.size);
                // One row of the files names several people at once.
                assert!(!people.contains(who) || who.contains(',') || em >= 20.0, "{who}: {em} at {}", screen.size);
            }
        }
    }
}
