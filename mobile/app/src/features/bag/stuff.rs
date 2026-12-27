//! The bag in the original's own window: the kinds at the left, the list, and one item in full. What is worn stands
//! beside the player's figure, as in the original's window of the character.
use super::{BAR_SLOTS, Bag, CELL, FILTERS, MAIN, RARITY, STYLE_CARD, VEHICLES, note, thousands, words};
use crate::{
    classic::window as old,
    feature::Game,
    fonts::Face,
    hud::{GOLD, Rect, WHITE},
    icons::Icon,
    look,
    ui::{FAINT, GAP, ROW, TEXT, Ui},
};
use freerealms_net::{
    text,
    wire::items::{self, Definition, Stack, slot},
};
use glam::Vec2;

/// The pictures of [`FILTERS`].
fn kind(at: usize) -> Icon {
    match at {
        0 => Icon::file("icon_category_character_32.dds"),
        2 => Icon::file("icon_category_wearables_64.dds"),
        3 => Icon::file("icon_category_equipment_weapons_64.dds"),
        4 => Icon::file("icon_category_miscellanious_64.dds"),
        5 => Icon::file("icon_category_activateables_potions_64.dds"),
        _ => Icon::Image(super::ICON),
    }
}

impl Bag {
    pub(super) fn stuff(&mut self, game: &mut Game, ui: &mut Ui) {
        self.window(game, ui);
        ui.soft = look::FADE;
    }

    fn window(&mut self, game: &mut Game, ui: &mut Ui) {
        let all = Rect { min: Vec2::ZERO, max: ui.screen.size };
        ui.cover(all);
        let worn = self.filter == 0;
        let (mut free, mut frame) = (all, ui.safe());
        if worn {
            /// (R) So much of the screen the figure needs.
            const FIGURE: f32 = 0.25;
            frame.left(frame.size().x * FIGURE);
            free.max.x = frame.min.x;
            self.figure.show(game, ui, free);
        }
        // A tablet held upright: the picture has no more height than this for its width.
        let spare = (frame.size().y - frame.size().x * 0.85).max(0.0) * 0.5;
        frame.top(spare);
        frame.bottom(spare);
        let (mut body, closed) = old::window(ui, frame, if worn { "Character" } else { "Stuff" }, &thousands(self.items.coins));
        if closed {
            game.close(MAIN);
        }
        // Beside the figure only the pictures of the kinds have room.
        let wide = if worn { ROW + 8.0 } else { (body.size().x * 0.2).clamp(118.0, 190.0) };
        let kinds = old::kinds(ui, body.left(wide));
        body.left(5.0);
        let high = (kinds.size().y / FILTERS.len() as f32).clamp(ROW, 52.0);
        ui.soft = old::DEEP;
        ui.list("bag.kinds", kinds, FILTERS.len(), high, |ui, i, row| {
            if old::kind(ui, row, &kind(i), FILTERS[i], self.filter == i) {
                self.filter = i;
            }
        });
        ui.soft = look::FADE;
        let chosen = self.chosen.and_then(|id| self.items.stacks.get(&id)).copied();
        // Four places of the item bar stand side by side in it.
        let mut card = body.right((body.size().x * 0.37).clamp(204.0, 300.0));
        body.right(5.0);
        card.top(6.0);
        let card = old::card(ui, card);
        match chosen {
            Some(stack) => self.details(game, ui, card, stack),
            None => ui.empty(card, &kind(self.filter), "Choose something to see more of it."),
        }
        ui.soft = old::DEEP;
        if worn {
            let room = old::sheet(ui, body, "Name", "");
            return self.outfit(ui, room);
        }
        let room = old::sheet(ui, body, "Name", "#");
        let shown = self.list().to_vec();
        if shown.is_empty() {
            return ui.empty(room, &kind(self.filter), "There is nothing of this kind in your bag.");
        }
        ui.list(&format!("bag.{}", self.filter), room, shown.len(), ROW, |ui, i, row| {
            let Some(stack) = self.items.stacks.get(&shown[i]).copied() else { return };
            let count = Some(stack.at_hand().to_string());
            if self.row(ui, row, (i, stack.id), Some(stack), &self.items.name(stack.item), count) {
                self.chosen = Some(stack.id);
            }
        });
    }

    /// A row of the list: a check at what is worn, the picture, the name and how many.
    fn row(&self, ui: &mut Ui, rect: Rect, (at, id): (usize, i32), stack: Option<Stack>, name: &str, end: Option<String>) -> bool {
        ui.touch(rect, name, |ui, down| {
            old::shade(ui, rect, at % 2 == 0, self.chosen == Some(id), down);
            let mut rest = rect;
            let icon = rest.left(ROW).shrink(4.0);
            if let Some(stack) = stack {
                ui.icon(icon, &super::icon(&self.items, stack.item, stack.tint));
                if self.items.is_worn(stack.id) {
                    let check = Rect::new(icon.max - 15.0, Vec2::splat(17.0));
                    ui.icon(check, &Icon::file("img17786370408460389261.dds"));
                }
            }
            rest.left(GAP);
            if let Some(end) = end {
                ui.line(rest.right(ROW), Face::Title, 15.0, WHITE, &end, 0.5);
            }
            let color = if stack.is_some() { WHITE } else { FAINT };
            ui.two_lines(rest, Face::Title, 15.5, color, name);
        })
    }

    fn outfit(&mut self, ui: &mut Ui, body: Rect) {
        let slots: Vec<i32> = slot::ALL.filter(|slot| slot::name(*slot) != 0).collect();
        ui.list("bag.outfit", body, slots.len(), ROW, |ui, i, row| {
            let worn = self.items.worn(slots[i]).copied();
            let place = text(slot::name(slots[i])).unwrap_or_default();
            // An empty place says which one it is.
            let name = worn.map_or(place, |stack| self.items.name(stack.item));
            if self.row(ui, row, (i, worn.map_or(-1, |stack| stack.id)), worn, &name, None) && worn.is_some() {
                self.chosen = worn.map(|stack| stack.id);
            }
        });
    }

    /// One item in full, with what can be done with it.
    fn details(&mut self, game: &mut Game, ui: &mut Ui, mut body: Rect, stack: Stack) {
        let Some(what) = self.items.definitions.get(&stack.item).cloned() else {
            return ui.text(body.top(ROW), FAINT, "Nothing is known about this item yet.");
        };
        let picture = body.top(if ui.compact() { 58.0 } else { 90.0 });
        old::slot(ui, Rect::around(picture.center(), Vec2::splat(picture.size().y)), &Icon::item(what.icon, stack.tint, what.icon_tint));
        let color = RARITY[usize::try_from(what.rarity).unwrap_or(0).min(3)];
        self.title(ui, &mut body, color, &what);
        self.deeds(game, ui, &mut body, stack, &what);
        let rank = (what.min_rank > 1).then(|| what.min_rank.to_string());
        let power = (what.power > 0).then(|| what.power.to_string());
        let facts = [("Goes on", text(slot::name(what.slot))), ("Rank Required", rank), ("Power", power)];
        for (name, value) in facts {
            let Some(value) = value.filter(|_| body.size().y > 18.0) else { continue };
            let mut line = body.top(17.0);
            let name = format!("{name}: ");
            ui.line(line.left(ui.hud.width(Face::Bold, 12.5, &name)), Face::Bold, 12.5, GOLD, &name, 0.0);
            ui.line(line, Face::Bold, 12.5, WHITE, &value, 0.0);
        }
        body.top(3.0);
        words(ui, "bag.words", body, &what);
    }

    fn title(&self, ui: &mut Ui, body: &mut Rect, color: [f32; 4], what: &Definition) {
        let name = self.items.name(what.id);
        let lines = ui.hud.wrap(Face::Title, TEXT, &name, body.size().x);
        for line in lines.iter().take(2) {
            ui.line(body.top(18.0), Face::Title, TEXT, color, line, 0.5);
        }
        ui.hud.rounded(body.top(5.0).bottom(1.0), 0.0, [0.45, 0.62, 0.86, 0.6]);
        body.top(3.0);
    }

    /// The buttons, at the lower end.
    fn deeds(&mut self, game: &mut Game, ui: &mut Ui, body: &mut Rect, stack: Stack, what: &Definition) {
        let job = self.items.job;
        let row = body.bottom(ROW);
        body.bottom(4.0);
        if what.usable() {
            let mut row = body.bottom(48.0);
            let side = (row.size().x / BAR_SLOTS as f32).min(CELL);
            for place in 0..BAR_SLOTS {
                let slot = self.items.bar[place];
                let here = !slot.is_empty() && slot.name == what.name && self.placed_here(place, what);
                let picture = (!slot.is_empty()).then_some(Icon::item(slot.icon, slot.tint, 0));
                let cell = row.left(side).shrink(1.0);
                if ui.tile(cell, picture.as_ref(), slot.count.max(0) as u32, here, &format!("Bar {}", place + 1)) {
                    game.send(&items::put_in_bar(place, if here { 0 } else { stack.id }));
                    self.placed[place] = (!here).then_some(what.id);
                }
            }
            ui.line(body.bottom(17.0), Face::Bold, 12.5, GOLD, "Tap a place in the item bar", 0.0);
        }
        let button = Rect { min: Vec2::new(row.max.x - 96.0, row.min.y), ..row };
        if what.slot != 0 && !VEHICLES.contains(&what.kind) {
            if !self.items.is_worn(stack.id) {
                let why = self.items.cannot_wear(stack.item);
                if old::green(ui, button, "Wear", why.is_none()) {
                    game.send(&items::wear(stack.id, job, what.slot));
                }
                if let Some(why) = why {
                    note(ui, body, GOLD, &why);
                }
            } else if slot::may_be_empty(what.slot) {
                if old::green(ui, button, "Take off", true) {
                    game.send(&items::take_off(what.slot, job));
                }
            } else {
                old::green(ui, button, "Wearing", false);
                note(ui, body, FAINT, "Wear another one to change this.");
            }
        } else if (what.kind == STYLE_CARD || what.usable()) && old::green(ui, button, "Use", true) {
            let card = what.kind == STYLE_CARD;
            game.send(&if card { items::use_card(stack.id) } else { items::ask_use(stack.id) });
        }
    }
}
