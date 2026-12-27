//! The tool shed of a farm and the tools in it (`tool_shed` in farm.json, by the client's
//! `FactoryTools.txt`, field 58). A click on the shed opens the client's own window, the window
//! asks for the list, and with a tool in hand a click on a bed does that tool's work alone.
//! Left out are the tools that would have nothing to do here: nothing withers, no pest, mould, rock
//! or tree comes to a farm, and no shop sells fertilizer.
use crate::farm::{ints, packet};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Task {
    /// Water the bed that was clicked, then the nearest dry ones, up to `beds` in all.
    Water,
    /// Fresh topsoil from the bag in the place of a used-up piece.
    Till,
    /// Take away a crop that isn't ripe. Its seed is lost.
    Cut,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Tool {
    /// The client's row of `FactoryTools.txt`: the client looks up the tool it is told to hold.
    pub id: u32,
    pub name: String,
    pub name_id: u32,
    pub icon_id: u32,
    pub tooltip_id: u32,
    pub farm_level: u32,
    pub task: Task,
    /// How many beds one click may water.
    #[serde(default)]
    pub beds: usize,
    /// The item the tool uses up. The window shows how many the player has.
    #[serde(default)]
    pub consumable: u32,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct ToolShed {
    pub name_id: i32,
    /// Outside the fence, where nothing can be placed.
    pub position: [f32; 3],
    pub heading: f32,
    /// By the lot's property id.
    pub models: BTreeMap<i32, i32>,
    pub tools: Vec<Tool>,
}

/// The client's field for both farms (`HOUSING_INSTANCE_ID` of `FactoryTools.txt`).
const FIELD: u32 = 58;
const CATEGORY: &[u8] = b"FARMING";

fn text(out: &mut Vec<u8>, value: &[u8]) {
    ints(out, &[value.len() as u32]);
    out.extend(value);
}

impl ToolShed {
    /// Tool 0 is the empty hand, and a watering tool that waters nothing is a mistake.
    pub fn sound(&self) -> bool {
        let numbers = self.position.iter().chain([&self.heading]).all(|value| value.is_finite());
        let tool = |tool: &Tool| tool.id != 0 && (tool.task != Task::Water || tool.beds > 0);
        numbers && self.tools.iter().all(tool)
    }

    pub fn tool(&self, id: u32) -> Option<&Tool> {
        self.tools.iter().find(|tool| tool.id == id)
    }

    /// 188/22 (reader 009e7100, one tool 009e1010): the columns of `FactoryTools.txt` in their
    /// order, then whether the player may use the tool now. The columns that the window doesn't
    /// read are zero.
    pub fn list(&self, farm_level: u32) -> Vec<u8> {
        let mut out = packet(22);
        ints(&mut out, &[self.tools.len() as u32]);
        for tool in &self.tools {
            ints(&mut out, &[tool.id, tool.id, FIELD, tool.name_id, tool.icon_id]);
            // Requirement, composite effect, tool item; then what it uses up and its description.
            ints(&mut out, &[0, 0, 0, tool.consumable, tool.tooltip_id]);
            out.push(0);
            ints(&mut out, &[0]);
            out.push(0);
            text(&mut out, CATEGORY);
            ints(&mut out, &[0]);
            out.extend([0, 0, u8::from(farm_level >= tool.farm_level)]);
        }
        out
    }
}

/// 188/26 (reader 009e05b0): open the window with the tools.
pub fn open() -> Vec<u8> {
    let mut out = packet(26);
    text(&mut out, CATEGORY);
    out
}

/// 188/23 (reader 009e04a0): the tool the player holds from now on, 0 for none.
pub fn hold(tool: u32) -> Vec<u8> {
    let mut out = packet(23);
    out.push(1);
    ints(&mut out, &[tool]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::farm::FarmContent;
    use std::path::Path;

    #[test]
    fn the_shipped_tools_are_the_clients_and_open_by_farm_level() {
        let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/content");
        let content = FarmContent::load(&directory).unwrap().unwrap();
        let shed = content.tool_shed.unwrap();
        assert!(content.lots.iter().all(|lot| shed.models.contains_key(lot)));
        assert_eq!(shed.tools.iter().map(|tool| tool.id).collect::<Vec<_>>(), [1, 15, 5, 11, 12]);
        // Key, nine numbers, flag, number, flag, text, number, three flags.
        let row = 4 + 36 + 1 + 4 + 1 + (4 + CATEGORY.len()) + 4 + 3;
        let usable = |level| {
            let list = shed.list(level);
            assert_eq!(list.len(), 8 + row * shed.tools.len());
            list[8..].chunks(row).filter(|tool| tool[row - 1] == 1).count()
        };
        assert_eq!([1, 9, 10, 12, 20].map(usable), [2, 2, 3, 4, 5]);
        assert_eq!(hold(5), [188, 0, 23, 0, 1, 5, 0, 0, 0]);
    }
}
