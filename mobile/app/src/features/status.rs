//! The player at a glance, as in the original: at the upper left the portrait with the job, its rank and the coins,
//! at the bottom health and energy on the bar. The portrait opens what is worn, the plate the jobs.
use super::bag;
use crate::{
    classic,
    feature::{Feature, Game, Open},
    fonts::Face,
    hud::{Rect, WHITE},
    icons::Icon,
    input::Mode,
    ui::{ROW, Ui},
};
use freerealms_net::{
    text,
    wire::{
        Op,
        combat::{self, News},
        items::{self, Items},
    },
};
use glam::Vec2;

/// (R) From one change of the job to the next.
const CHANGE_S: f32 = 0.8;
const WANTS: [Op; Items::WANTS.len() + 2] = bag::with([Op::Kind(38, 1), Op::Kind(38, 13)]);

#[derive(Default)]
pub struct Status {
    items: Items,
    /// Now and at most.
    health: Option<(i32, i32)>,
    energy: Option<(i32, i32)>,
    wait: f32,
}

impl Feature for Status {
    fn name(&self) -> &'static str {
        "status"
    }

    fn wants(&self) -> &'static [Op] {
        &WANTS
    }

    fn packet(&mut self, _: &mut Game, packet: &[u8]) {
        if self.items.read(packet) {
            return;
        }
        match combat::read(packet) {
            Some(News::Health { now, most }) => self.health = Some((now, most)),
            Some(News::Energy { now, most }) => self.energy = Some((now, most)),
            _ => {}
        }
    }

    fn reset(&mut self) {
        *self = Self::default();
    }

    fn hud(&mut self, game: &mut Game, ui: &mut Ui) {
        self.wait = (self.wait - game.dt).max(0.0);
        if !game.desk.bars() {
            return;
        }
        let calm = game.desk.calm();
        // Both frames lie under the buttons that the others put into them.
        let (dock, _) = ui.dock_place();
        let (top, _) = ui.top_place();
        ui.hold_bars(Some(dock), calm.then_some(top));
        classic::dock(ui, dock, self.health, self.energy, game.desk.mode() == Mode::Fight);
        if calm {
            classic::top_bar(ui, top);
        }
        self.who(game, ui, calm);
    }
}

impl Status {
    /// The portrait, and beside it the job with its rank and the arrows to the player's other jobs.
    fn who(&mut self, game: &mut Game, ui: &mut Ui, calm: bool) {
        let big = if ui.compact() { 1.0 } else { 1.2 };
        let from = ui.safe().min - Vec2::new(6.0, 5.0);
        let head = Rect::new(from, Vec2::splat(58.0) * big);
        let side = Rect::new(Vec2::new(head.max.x + 4.0, from.y), Vec2::new(138.0, 60.0) * big);
        ui.hold(Rect { min: head.min, max: side.max });
        let picture = game.desk.portrait.clone();
        if ui.touch(head, "Character", |ui, _| classic::portrait(ui, head, picture.as_ref())) {
            game.desk.screens.open(Open { owner: "bag", name: "main", beside: false });
        }
        let mut coins = Rect::new(Vec2::new(head.min.x + 2.0, head.max.y + 3.0), Vec2::new(110.0, 20.0) * big);
        ui.hold(coins);
        ui.icon(coins.left(20.0 * big), &Icon::file("ui_coin_icon_big.dds"));
        coins.left(3.0);
        ui.line(coins, Face::Bold, 13.0 * big, WHITE, &thousands(self.items.coins), 0.0);
        let Some(job) = self.items.jobs.get(&self.items.job) else { return };
        let name = text(job.name).unwrap_or_default();
        let mut body = side;
        let mut row = body.top(37.0 * big);
        // Before the job's own place, which lies under them and would take the tap.
        // A server that is slow to answer is not asked for one job after the other.
        let known: Vec<i32> = self.items.jobs.keys().copied().collect();
        let at = known.iter().position(|id| *id == self.items.job).unwrap_or(0);
        let mut next = None;
        if calm && known.len() > 1 {
            for (place, right, label) in [(row.left(38.0 * big), false, "Previous job"), (row.right(38.0 * big), true, "Next job")] {
                // Over the edge of the job's plate, or a finger would miss it.
                let least = Vec2::splat(ROW).max(place.size());
                let reach = Rect::new(Vec2::new(if right { place.max.x - least.x } else { place.min.x }, place.min.y), least);
                if ui.touch(reach, label, |ui, down| classic::arrow(ui, place, right, down)) && self.wait == 0.0 {
                    let step = if right { 1 } else { known.len() - 1 };
                    next = Some(known[(at + step) % known.len()]);
                }
            }
        }
        let pressed = ui.touch(side, "Job", |ui, _| {
            ui.icon(Rect::around(row.center(), Vec2::splat(36.0 * big)), &Icon::Image(job.icon));
            let plate = Rect { min: body.min + Vec2::new(17.0, 1.0) * big, max: body.max - Vec2::new(0.0, 1.0) * big };
            classic::plate(ui, plate, job.percent as f32 / 100.0, &name);
            let medal = Vec2::splat(26.0 * big);
            classic::medal(ui, Rect::around(Vec2::new(plate.min.x - 1.0, plate.center().y), medal), job.rank);
        });
        if let Some(job) = next {
            self.wait = CHANGE_S;
            game.send(&items::change_job(job));
        } else if pressed {
            game.desk.screens.open(Open { owner: "jobs", name: "main", beside: false });
        }
    }
}

/// 12345 as 12,345.
fn thousands(number: u32) -> String {
    let digits = number.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn coins_have_a_comma_for_each_thousand() {
        assert_eq!([0, 999, 1000, 1234567].map(super::thousands), ["0", "999", "1,000", "1,234,567"]);
    }
}
