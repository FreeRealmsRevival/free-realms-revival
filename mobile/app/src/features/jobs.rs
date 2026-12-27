//! The player's jobs: which there are, how far each has come, and changing between them. A
//! trainer teaches new ones, from the menu that a click on them opens.
use super::bag::{prose, split, with};
use crate::{
    classic::window as old,
    feature::{Entry, Feature, Game},
    hud::GOLD,
    icons::Icon,
    ui::{GAP, ROW, Ui},
};
use freerealms_net::{
    text,
    wire::{
        Op,
        items::{self, Items, Teachable},
    },
};

const MAIN: &str = "main";
const WANTS: [Op; Items::WANTS.len() + 1] = with([items::TEACHABLE]);

#[derive(Default)]
pub struct Jobs {
    items: Items,
    /// Those that trainers teach.
    teachable: Vec<Teachable>,
    tab: usize,
    chosen: Option<i32>,
}

impl Feature for Jobs {
    fn name(&self) -> &'static str {
        "jobs"
    }

    fn wants(&self) -> &'static [Op] {
        &WANTS
    }

    fn packet(&mut self, _: &mut Game, packet: &[u8]) {
        match items::teachable(packet) {
            Some(jobs) => self.teachable = jobs,
            None => {
                self.items.read(packet);
            }
        }
    }

    fn reset(&mut self) {
        *self = Self::default();
    }

    fn menu(&self) -> Option<Entry> {
        // `icon_ui_gamedock_profile`.
        Some(Entry { label: "Jobs", icon: Icon::Image(399), screen: MAIN })
    }

    fn screen(&mut self, game: &mut Game, _: &'static str, ui: &mut Ui) {
        let tab = self.tab;
        let kinds = [(Icon::Image(399), "My jobs"), (Icon::file("icon_UI_context_talk01_64.dds"), "Not learned")];
        let (body, mut side, closed) = split(ui, "Jobs", self.items.coins, &kinds, &mut self.tab);
        if closed {
            game.close(MAIN);
        }
        if tab != self.tab {
            self.chosen = None;
        }
        let name = |id: i32| text(id).unwrap_or_default();
        if self.tab == 1 {
            let new = self.teachable.iter().filter(|job| !self.items.jobs.contains_key(&job.job));
            let rows: Vec<&Teachable> = new.collect();
            match rows.iter().find(|job| Some(job.job) == self.chosen) {
                Some(job) => {
                    old::entitled(ui, &mut side, &Icon::Image(job.icon), (&name(job.title), GOLD), "");
                    prose(ui, "jobs.words", side, &name(job.description));
                }
                None => ui.empty(side, &Icon::Image(399), "Trainers in the world teach these."),
            }
            let list = old::sheet(ui, body, "Job", "");
            if rows.is_empty() {
                return ui.empty(list, &Icon::Image(399), "You've learned every job!");
            }
            return ui.list("jobs.new", list, rows.len(), ROW, |ui, i, place| {
                if ui.choice(place, Some(&Icon::Image(rows[i].icon)), &name(rows[i].title), "", self.chosen == Some(rows[i].job)) {
                    self.chosen = Some(rows[i].job);
                }
            });
        }
        let present = self.items.job;
        let chosen = self.chosen.unwrap_or(present);
        if let Some(job) = self.items.jobs.get(&chosen) {
            old::entitled(ui, &mut side, &Icon::Image(job.icon), (&name(job.name), GOLD), &format!("Rank {}", job.rank));
            ui.bar(side.top(20.0), job.percent as f32 / 100.0, [0.85, 0.55, 0.12, 1.0], &format!("{}% to the next rank", job.percent));
            side.top(GAP);
            let label = if chosen == present { "Your current job" } else { "Switch to this job" };
            if old::green(ui, side.bottom(ROW), label, chosen != present) {
                game.send(&items::change_job(chosen));
            }
            side.bottom(GAP);
            // Of most jobs the game has only "Chef description".
            let words = text(job.description).filter(|words| !words.to_lowercase().ends_with(" description"));
            let words = words.unwrap_or_default();
            prose(ui, "jobs.words", side, &words);
        }
        let rows: Vec<_> = self.items.jobs.values().collect();
        let list = old::sheet(ui, body, "Job", "Rank");
        ui.list("jobs.mine", list, rows.len(), ROW, |ui, i, place| {
            let job = rows[i];
            let right = if job.id == present { format!("now, {}", job.rank) } else { job.rank.to_string() };
            if ui.choice(place, Some(&Icon::Image(job.icon)), &name(job.name), &right, job.id == chosen) {
                self.chosen = Some(job.id);
            }
        });
    }
}
