//! The recipe window: what the player can make, and whether the parts are in the bag. It opens at a
//! crafting station, and from the menu to look things up. The crafting games are the movies'.
use super::bag::{note, split, with};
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
        items::Items,
        minigame,
        recipes::{self, Recipe},
    },
};

const MAIN: &str = "main";
const WANTS: [Op; Items::WANTS.len() + 2] = with([recipes::LIST, recipes::OPENS]);
/// The stations, by their number in a recipe.
const STATIONS: [(u32, &str); 3] = [(10, "Cooking"), (9, "Smelting"), (12, "Forging")];

#[derive(Default)]
pub struct Recipes {
    items: Items,
    recipes: recipes::Recipes,
    tab: usize,
    chosen: Option<u32>,
    /// The station the player stands at.
    at: Option<u32>,
}

fn name(id: i32) -> String {
    text(id).unwrap_or_default()
}

fn enough(items: &Items, recipe: &Recipe) -> bool {
    recipe.parts.iter().all(|part| items.owned(part.item) >= part.count)
}

impl Feature for Recipes {
    fn name(&self) -> &'static str {
        "recipes"
    }

    fn wants(&self) -> &'static [Op] {
        &WANTS
    }

    fn packet(&mut self, game: &mut Game, packet: &[u8]) {
        if let Some(station) = recipes::opens(packet) {
            self.at = Some(station);
            self.tab = STATIONS.iter().position(|(id, _)| *id == station).unwrap_or(self.tab);
            self.chosen = None;
            game.open(MAIN);
        } else if !self.items.read(packet) {
            self.recipes.read(packet);
        }
    }

    fn reset(&mut self) {
        *self = Self::default();
    }

    fn menu(&self) -> Option<Entry> {
        // `icon_recipe_dwarftech_hammer`; the book of the collections is the rewards'.
        Some(Entry { label: "Recipes", icon: Icon::Image(4096), screen: MAIN })
    }

    fn closed(&mut self, _: &mut Game, _: &'static str) {
        self.at = None;
    }

    fn screen(&mut self, game: &mut Game, _: &'static str, ui: &mut Ui) {
        let tab = self.tab;
        // Each station has the picture of its first recipe.
        let picture = |station: u32| {
            let first = self.recipes.0.values().find(|recipe| recipe.station == station);
            first.map_or(Icon::Image(4096), |recipe| Icon::item(recipe.icon, recipe.tint, 0))
        };
        let kinds = STATIONS.map(|(station, name)| (picture(station), name));
        let (body, mut side, closed) = split(ui, "Recipes", self.items.coins, &kinds, &mut self.tab);
        if closed {
            game.close(MAIN);
        }
        if tab != self.tab {
            self.chosen = None;
        }
        let station = STATIONS[self.tab.min(2)].0;
        let rows: Vec<&Recipe> = self.recipes.0.values().filter(|recipe| recipe.station == station).collect();
        let list = old::sheet(ui, body, "Recipe", "");
        if self.chosen.is_none() {
            ui.empty(side, &Icon::Image(4096), "Pick a recipe to see what goes in it.");
        }
        if rows.is_empty() {
            return ui.empty(list, &Icon::Image(4096), "You haven't learned any recipes like this yet.");
        }
        if let Some(recipe) = self.chosen.and_then(|id| self.recipes.0.get(&id)) {
            old::entitled(ui, &mut side, &Icon::item(recipe.icon, recipe.tint, 0), (&name(recipe.name), GOLD), "");
            let here = self.at == Some(recipe.station);
            if old::green(ui, side.bottom(ROW), "Make it", here && enough(&self.items, recipe)) {
                game.send(&minigame::craft(recipe.id));
                game.close(MAIN);
            }
            let why = match (here, enough(&self.items, recipe)) {
                (false, _) => "Go to the right crafting station to make this.",
                (_, false) => "You're missing some ingredients.",
                _ => "",
            };
            if !why.is_empty() {
                note(ui, &mut side, GOLD, why);
            }
            side.bottom(GAP);
            ui.list("recipes.parts", side, recipe.parts.len(), ROW, |ui, i, place| {
                let part = recipe.parts[i];
                let have = format!("{} of {}", self.items.owned(part.item), part.count);
                ui.item(place, Some(&Icon::item(part.icon, part.tint, 0)), &name(part.name), &have);
            });
        }
        ui.list(&format!("recipes.{station}"), list, rows.len(), ROW, |ui, i, place| {
            let right = if enough(&self.items, rows[i]) { "ready" } else { "" };
            if ui.choice(place, Some(&Icon::item(rows[i].icon, rows[i].tint, 0)), &name(rows[i].name), right, self.chosen == Some(rows[i].id)) {
                self.chosen = Some(rows[i].id);
            }
        });
    }
}
