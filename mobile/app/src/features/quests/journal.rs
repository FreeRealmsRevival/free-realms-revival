//! The journal: every quest of the player with what is left to do, the one to follow, and a way out.
use super::{
    goal_line,
    log::{Book, Now},
    opening, title, words,
};
use crate::{
    classic::window as old,
    fonts::Face,
    hud::{GOLD, Rect, WHITE},
    icons::Icon,
    ui::{FAINT, GAP, ROW, TEXT, Ui},
};
use freerealms_net::wire::quests::Quest;
use glam::Vec2;

/// The check of the original's journal, and its lamp, lit and not.
const DONE: &str = "img7106265726024010849.dds";
const LIT: &str = "img1030005640727038465.dds";
const UNLIT: &str = "img10152408431122037513.dds";

#[derive(Default)]
pub struct Journal {
    tab: usize,
    chosen: Option<i32>,
    /// The player pressed "Give up" and has not confirmed it.
    leaving: Option<i32>,
}

pub enum Wish {
    Track(i32),
    Drop(i32),
}

impl Journal {
    /// Come up with this quest.
    pub fn show(&mut self, quest: Option<i32>) {
        *self = Self { chosen: quest, ..Self::default() };
    }

    /// The window with the kinds at the left, the list, and the chosen quest on the card. The second value says
    /// whether the X was pressed.
    pub fn draw(&mut self, ui: &mut Ui, book: &Book) -> (Option<Wish>, bool) {
        ui.cover(Rect { min: Vec2::ZERO, max: ui.screen.size });
        let (frame, _) = old::place(ui, false);
        let (mut body, closed) = old::window(ui, frame, "Quests", None);
        let quests = Icon::file("icon_ui_gamedock_quests.dds");
        let kinds = [(quests.clone(), "Active"), (Icon::file(DONE), "Finished")];
        old::choose(ui, &mut body, "quests.kinds", &kinds, false, &mut self.tab);
        let card = old::beside(ui, &mut body);
        if self.tab == 1 {
            // The newest first: those of this visit, and what is done of the story.
            let names: Vec<_> = book.finished_names().collect();
            let rows = names.len();
            let text = if rows == 0 { "You haven't finished any quests yet." } else { "Well done!" };
            ui.empty(card, &quests, text);
            let list = old::sheet(ui, body, "Quest", "");
            let done = Icon::file(DONE);
            ui.list("quests.finished", list, rows, ROW, |ui, i, row| _ = ui.item(row, Some(&done), &title(names[i]), ""));
            return (None, closed);
        }
        let followed = match book.now() {
            Some(Now::Quest(quest)) => Some(quest.id),
            _ => None,
        };
        let shown = self.chosen.and_then(|id| book.get(id)).or_else(|| book.get(followed?)).or(book.quests.first());
        let wish = match shown {
            Some(quest) => self.details(ui, card, quest, followed == Some(quest.id)),
            None => {
                let next = book.next_stage().and_then(|stage| opening::person(stage.from));
                let line = match next {
                    Some((name, _)) => format!("You don't have any quests. {name} has something for you."),
                    None => "You don't have any quests. Look for people with a symbol over their heads.".into(),
                };
                ui.empty(card, &quests, &line);
                None
            }
        };
        let list = old::sheet(ui, body, "Quest", "Goals");
        let shown = shown.map(|quest| quest.id);
        ui.list("quests.active", list, book.quests.len(), ROW, |ui, i, row| {
            let one = &book.quests[i];
            let done = one.goals.iter().filter(|goal| goal.done()).count();
            if ui.choice(row, Some(&quests), &title(one.name), &format!("{done}/{}", one.goals.len()), Some(one.id) == shown) {
                (self.chosen, self.leaving) = (Some(one.id), None);
            }
            // The lamp burns at the quest that the way on the ground leads to.
            if followed == Some(one.id) {
                ui.icon(Rect::new(row.min + Vec2::new(30.0, 27.0), Vec2::splat(13.0)), &Icon::file(LIT));
            }
        });
        (wish, closed)
    }

    /// One quest in full, with what can be done with it.
    fn details(&mut self, ui: &mut Ui, mut body: Rect, quest: &Quest, followed: bool) -> Option<Wish> {
        let mut foot = body.bottom(ROW);
        body.bottom(GAP);
        let name = title(quest.name);
        for line in ui.hud.wrap(Face::Title, 17.0, &name, body.size().x).iter().take(3) {
            ui.line(body.top(21.0), Face::Title, 17.0, GOLD, line, 0.5);
        }
        ui.hud.rounded(body.top(5.0).bottom(1.0), 0.0, [0.45, 0.62, 0.86, 0.6]);
        body.top(4.0);
        const MARK: f32 = 22.0;
        let about = words(quest.about);
        let room = body.size().x - 8.0;
        let goals: Vec<_> = quest.goals.iter().map(|goal| (goal_line(goal), goal.done())).collect();
        let high = ui.measure(room, &about) + GAP + goals.iter().map(|(line, _)| ui.measure(room - MARK, line) + 6.0).sum::<f32>();
        ui.scroll("quests.details", body, high, |ui, mut content| {
            // What is to do comes first: on a small phone the story is below it.
            for (line, done) in &goals {
                let words = ui.measure(room - MARK, line);
                let mut row = content.top(words + 6.0);
                let mark = row.left(MARK).top(TEXT * 1.35);
                let light = if *done { DONE } else { UNLIT };
                let side = if *done { 19.0 } else { 14.0 };
                ui.icon(Rect::new(mark.min + Vec2::new(0.0, (mark.size().y - side) * 0.5), Vec2::splat(side)), &Icon::file(light));
                ui.paragraph(row, if *done { FAINT } else { GOLD }, line);
            }
            content.top(GAP);
            ui.paragraph(content, WHITE, &about);
        });

        let button = (foot.size().x - GAP) * 0.5;
        if self.leaving == Some(quest.id) {
            if old::green(ui, foot.left(button), "Keep it", true) {
                self.leaving = None;
            }
            foot.left(GAP);
            if old::red(ui, foot, "Yes, give up") {
                (self.leaving, self.chosen) = (None, None);
                return Some(Wish::Drop(quest.id));
            }
            return None;
        }
        let follow = foot.left(button);
        foot.left(GAP);
        // The opening story is everybody's: the server has no way out of it.
        if opening::stage_of(quest.id).is_none() && old::red(ui, foot, "Give up") {
            self.leaving = Some(quest.id);
        }
        if followed {
            old::held(ui, follow, "Following");
            return None;
        }
        old::green(ui, follow, "Follow", true).then_some(Wish::Track(quest.id))
    }
}
