//! The farm on the player's own lot: which seed goes into an empty bed, and which tool of the shed is in hand. Water,
//! harvest and clearing the soil are what the action button does on a bed, and the server says what happened.
use super::bag::{icon, with};
use crate::{
    classic::window as old,
    feature::{Feature, Game},
    icons::Icon,
    ui::{Edge, FAINT, ROW, Ui},
};
use freerealms_net::{
    Event, text,
    wire::{
        Op,
        farm::{self, Seeds, Tool},
        housing::{self, News},
        items::Items,
    },
};
use glam::Vec2;
use std::collections::HashMap;

const MAIN: &str = "seeds";
const SHED: &str = "tools";
const WANTS: [Op; Items::WANTS.len() + 5] = with([farm::SEEDS, farm::SHED, farm::TOOLS, farm::HOLD, housing::STATE]);

/// What the game's own tables say of a crop.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Crop {
    seed: i32,
    /// Until it is ripe, once it is watered.
    seconds: u64,
}

#[derive(Default)]
pub struct Farm {
    items: Items,
    crops: HashMap<u32, Crop>,
    open: Option<Seeds>,
    /// What is in the shed; `None` until the server has said it.
    tools: Option<Vec<Tool>>,
    /// The tool in hand, 0 for none.
    held: u32,
}

impl Farm {
    fn learn(&mut self, game: &Game) {
        if self.crops.is_empty() {
            let read = |name: &str| game.cast.library.read_loose(&format!("Resources/{name}.txt")).unwrap_or_default();
            self.crops = crops(&read("FactoryBlueprints"), &read("FactoryBlueprintRanks"));
        }
    }

    fn shed(&mut self, game: &mut Game, ui: &mut Ui) {
        let body = ui.window("Tool shed", Vec2::new(560.0, 400.0));
        let mut body = old::sunk(ui, body);
        let Some(tools) = &self.tools else { return ui.text(body.top(ROW), FAINT, "One moment…") };
        let mut taken = None;
        ui.list("farm.tools", body, tools.len(), ROW + 4.0, |ui, i, row| {
            let tool = &tools[i];
            let mut name = tool_name(tool);
            if tool.uses != 0 {
                name = format!("{name} ({})", self.items.owned(tool.uses));
            }
            let held = tool.id == self.held;
            let right = match (held, tool.usable) {
                (true, _) => "Put away",
                (_, true) => "Take",
                _ => "Needs a higher farm level",
            };
            if ui.choice(row, Some(&Icon::Image(tool.icon)), &name, right, held) {
                taken = Some(if held { 0 } else { tool.id });
            }
        });
        if let Some(tool) = taken {
            // The server says so when the level is too low.
            game.send(&farm::hold(tool));
            game.close(SHED);
        }
    }
}

fn tool_name(tool: &Tool) -> String {
    text(tool.name).unwrap_or_else(|| "Tool".into())
}

/// The seed of each crop (`ITEM_ID`), and its last stage that is complete and not withered.
fn crops(blueprints: &[u8], ranks: &[u8]) -> HashMap<u32, Crop> {
    let (blueprints, ranks) = (String::from_utf8_lossy(blueprints), String::from_utf8_lossy(ranks));
    let rows = |table: &str| -> Vec<Vec<u64>> {
        let rows = table.lines().filter(|line| !line.starts_with('#'));
        rows.map(|line| line.split('^').map(|field| field.parse().unwrap_or(0)).collect()).collect()
    };
    let mut all: HashMap<u32, Crop> = HashMap::new();
    for row in rows(&blueprints) {
        if let [id, seed, ..] = row[..] {
            all.insert(id as u32, Crop { seed: seed as i32, seconds: 0 });
        }
    }
    for row in rows(&ranks) {
        let (Some(id), Some(points), Some(1), Some(0)) = (row.first(), row.get(1), row.get(5), row.get(13)) else { continue };
        if let Some(crop) = all.get_mut(&(*id as u32)) {
            crop.seconds = crop.seconds.max(*points);
        }
    }
    all
}

fn ripe(seconds: u64) -> String {
    match seconds.div_ceil(60) {
        0 => String::new(),
        minutes @ 1..120 => format!("Ripe in {minutes} min"),
        minutes => format!("Ripe in {} hours", minutes.div_ceil(60)),
    }
}

impl Feature for Farm {
    fn name(&self) -> &'static str {
        "farm"
    }

    fn wants(&self) -> &'static [Op] {
        &WANTS
    }

    fn packet(&mut self, game: &mut Game, packet: &[u8]) {
        if let Some(seeds) = farm::seeds(packet) {
            self.learn(game);
            self.open = Some(seeds);
            game.open(MAIN);
        } else if farm::SHED.matches(packet) {
            game.send(&farm::ask_tools());
            game.open(SHED);
        } else if let Some(tools) = farm::tools(packet) {
            self.tools = Some(tools);
        } else if let Some(tool) = farm::held(packet) {
            self.held = tool;
        } else if let Some(News::State { editing, .. }) = housing::read(packet) {
            // The server puts the tool away and leaves it to the game to know that.
            if editing {
                self.held = 0;
            }
        } else {
            self.items.read(packet);
        }
    }

    /// Nobody takes a tool along from one place to the next.
    fn event(&mut self, _game: &mut Game, event: &Event) {
        if let Event::Zone(_) = event {
            self.held = 0;
        }
    }

    fn reset(&mut self) {
        *self = Self { crops: std::mem::take(&mut self.crops), ..Self::default() };
    }

    /// Whoever holds a tool can't harvest, so putting it away is always in reach where the server hears of it: in
    /// houses and on farms. As in the original, the tool is only seen here and not in the player's hand.
    fn hud(&mut self, game: &mut Game, ui: &mut Ui) {
        if self.held == 0 || !game.desk.housed {
            return;
        }
        let mut button = ui.slot(Edge::Right, Vec2::new(84.0 + ROW, ROW));
        let picture = button.left(ROW).shrink(3.0);
        if let Some(tool) = self.tools.iter().flatten().find(|tool| tool.id == self.held) {
            ui.icon(picture, &Icon::Image(tool.icon));
        }
        if ui.button(button, "Put away") {
            game.send(&farm::hold(0));
        }
    }

    fn screen(&mut self, game: &mut Game, screen: &'static str, ui: &mut Ui) {
        if screen == SHED {
            return self.shed(game, ui);
        }
        let Some(seeds) = &self.open else { return game.close(screen) };
        let body = ui.window("Pick a seed", Vec2::new(560.0, 400.0));
        let body = old::sunk(ui, body);
        let known = |(crop, owned): &(u32, u32)| Some((*self.crops.get(crop)?, *owned)).filter(|(_, owned)| *owned > 0);
        let rows: Vec<(Crop, u32)> = seeds.crops.iter().filter_map(known).collect();
        if rows.is_empty() {
            return ui.empty(body, &Icon::Image(397), "You don't have any seeds. Farmers sell them.");
        }
        let mut planted = None;
        ui.list("farm.seeds", body, rows.len(), ROW + 4.0, |ui, i, row| {
            let (crop, owned) = rows[i];
            let name = format!("{} ({owned})", self.items.name(crop.seed));
            if ui.item(row, Some(&icon(&self.items, crop.seed, 0)), &name, &ripe(crop.seconds)) {
                planted = Some(crop.seed);
            }
        });
        if let Some(seed) = planted {
            // A level that is too low, or a bed that is taken by now: the server says so.
            game.send(&farm::plant(seed, seeds.bed));
            self.open = None;
            game.close(screen);
        }
    }

    fn closed(&mut self, game: &mut Game, screen: &'static str) {
        if !game.is_open(screen) {
            self.open = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crop_is_ripe_at_its_last_stage_that_is_not_withered() {
        let blueprints = b"#ID^ITEM_ID^\n2^38715^FARMING^1^\nbroken\n";
        let ranks = b"#ID^\n2^225^0^3452^1.0^1^4215^0^0^1^0^0^0^1^4^\n2^225^1^3446^1.0^0^0^0^0^1^1^0^0^0^4^\n2^300^1^3445^1.0^1^4196^0^0^1^0^0^15743^0^5^\n2^900^0^1^1.0^1^0^0^0^1^0^0^0^1^6^\n";
        assert_eq!(crops(blueprints, ranks).get(&2), Some(&Crop { seed: 38715, seconds: 300 }));
        assert_eq!((ripe(300), ripe(7200)), ("Ripe in 5 min".into(), "Ripe in 2 hours".into()));
    }
}
