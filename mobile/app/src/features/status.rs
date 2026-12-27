//! The player at a glance, at the upper left as in the original: portrait, rank and job, health, energy, the way
//! to the next rank, and coins. The portrait opens what is worn, the rest the jobs.
use super::bag;
use crate::{
    feature::{Feature, Game, Open},
    fonts::Face,
    hud::{Color, GOLD, Rect, WHITE},
    icons::Icon,
    input::{Disc, Mode},
    look::{self, DARK},
    ui::{GAP, Ui},
};
use freerealms_net::wire::{
    Op,
    combat::{self, News},
    items::Items,
};
use glam::Vec2;

const HEALTH: Color = [0.86, 0.14, 0.12, 1.0];
const ENERGY: Color = [0.13, 0.42, 0.86, 1.0];
const LEARNED: Color = [0.96, 0.76, 0.16, 1.0];
/// (R) The health bar warns from this share down.
const LOW: f32 = 0.3;
const WANTS: [Op; Items::WANTS.len() + 2] = bag::with([Op::Kind(38, 1), Op::Kind(38, 13)]);

#[derive(Default)]
pub struct Status {
    items: Items,
    /// Now and at most.
    health: Option<(i32, i32)>,
    energy: Option<(i32, i32)>,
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
        if !matches!(game.desk.mode(), Mode::Walk | Mode::Fight) {
            return;
        }
        let big = if ui.compact() { 1.0 } else { 1.25 };
        let room = Rect::new(ui.safe().min, Vec2::new(190.0, 62.0) * big);
        ui.hold(room);
        let mut body = room;
        let head = body.left(62.0 * big);
        let disc = Disc { center: head.center(), radius: 30.0 * big };
        let picture = game.desk.portrait.clone();
        let worn = look::medal(ui, disc, false, "Character", |ui, inner| match &picture {
            Some(picture) => ui.hud.round_picture(inner, picture, WHITE),
            None => ui.icon(Rect::around(inner.center, Vec2::splat(inner.radius * 1.5)), &Icon::file("icon_UI_empty_portrait_64.dds")),
        });
        let open = |game: &mut Game, owner: &'static str| {
            game.desk.screens.open(Open { owner, name: "main", beside: false });
        };
        if worn {
            open(game, "bag");
        }
        body.left(6.0);
        let job = self.items.jobs.get(&self.items.job);
        let pressed = ui.touch(body, "Job", |ui, _| {
            let mut name = body.top(20.0 * big);
            if let Some(job) = job {
                ui.icon(name.left(20.0 * big), &Icon::Image(job.icon));
                name.left(4.0);
            }
            ui.line(name, Face::Title, 14.0 * big, WHITE, &game.desk.name, 0.0);
            body.top(1.0);
            let mut bar = |ui: &mut Ui, high: f32, value: Option<(i32, i32)>, color: Color| {
                let place = body.top(high * big);
                body.top(2.0);
                let (now, most) = value.filter(|(_, most)| *most > 0).unwrap_or((0, 1));
                let words = if value.is_some() { format!("{now}/{most}") } else { String::new() };
                ui.bar(place, now as f32 / most as f32, color, &words);
            };
            let low = self.health.is_some_and(|(now, most)| now > 0 && (now as f32) < most as f32 * LOW);
            let [r, g, b, a] = HEALTH;
            let light = if low { 1.0 + 0.45 * (game.time * 7.0).sin() } else { 1.0 };
            bar(ui, 15.0, self.health, [(r * light).min(1.0), g * light, b * light, a]);
            bar(ui, 12.0, self.energy, ENERGY);
            let percent = job.map_or(0, |job| job.percent.clamp(0, 100));
            ui.bar(body.top(7.0 * big), percent as f32 / 100.0, LEARNED, "");
        });
        if pressed {
            open(game, "jobs");
        }
        if let Some(job) = job {
            // On the rim of the portrait, as the medal of the original.
            let medal = Disc { center: disc.center + Vec2::splat(disc.radius * 0.74), radius: 10.5 * big };
            ui.hud.disc(Disc { radius: medal.radius + 1.5, ..medal }, [0.28, 0.16, 0.02, 0.9], 0.0);
            ui.hud.disc(medal, GOLD, 0.0);
            ui.hud.shadow = false;
            ui.line(Rect::around(medal.center, Vec2::splat(medal.radius * 2.0)), Face::Bold, 13.0 * big, DARK, &job.rank.to_string(), 0.5);
            ui.hud.shadow = true;
        }
        let mut coins = Rect::new(Vec2::new(room.min.x, room.max.y + GAP * 0.5), Vec2::new(110.0, 18.0) * big);
        ui.hold(coins);
        ui.icon(coins.left(18.0 * big), &Icon::file("ui_coin_icon_big.dds"));
        coins.left(4.0);
        ui.line(coins, Face::Bold, 13.0 * big, WHITE, &thousands(self.items.coins), 0.0);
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
