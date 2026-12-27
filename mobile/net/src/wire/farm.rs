//! The farm on the player's own lot (188): the seeds for an empty bed, and the tools of the shed. Water, harvest and
//! clearing the soil are clicks on the bed; with a tool in hand a click does that tool's work. Layouts:
//! `osfr_tools::farm` and `farm_tool`.
use super::{Op, Reader, Writer};

const FAMILY: u16 = 188;
/// A click on an empty bed asks for a seed.
pub const SEEDS: Op = Op::Kind(FAMILY, 24);
/// What is in the shed, the answer to [`ask_tools`].
pub const TOOLS: Op = Op::Kind(FAMILY, 22);
/// The tool in the player's hand from now on.
pub const HOLD: Op = Op::Kind(FAMILY, 23);
/// A click on the shed opens its window.
pub const SHED: Op = Op::Kind(FAMILY, 26);
/// (R) The server has twenty crops and five tools.
const MOST: u32 = 256;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seeds {
    pub bed: u64,
    /// The crop, a row of `FactoryBlueprints.txt`, and how many of its seeds are in the bag.
    pub crops: Vec<(u32, u32)>,
}

pub fn seeds(message: &[u8]) -> Option<Seeds> {
    if !SEEDS.matches(message) {
        return None;
    }
    let mut r = Reader(&message[4..]);
    let bed = r.u64()?;
    let count = r.u32().filter(|count| *count <= MOST)?;
    let crops = (0..count).map(|_| Some((r.u32()?, r.u32()?))).collect::<Option<_>>()?;
    Some(Seeds { bed, crops })
}

/// Plant this seed, an item, in this bed.
pub fn plant(seed: i32, bed: u64) -> Vec<u8> {
    Writer::new(FAMILY, 2).i32(seed).u64(bed).done()
}

/// A row of `FactoryTools.txt`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tool {
    pub id: u32,
    pub name: i32,
    pub icon: i32,
    /// The item that it uses up, 0 for none.
    pub uses: i32,
    pub about: i32,
    /// The farm's level is high enough.
    pub usable: bool,
}

pub fn tools(message: &[u8]) -> Option<Vec<Tool>> {
    if !TOOLS.matches(message) {
        return None;
    }
    let mut r = Reader(&message[4..]);
    let count = r.u32().filter(|count| *count <= MOST)?;
    let mut tool = || {
        // The key and the id are the same number; then the field.
        let (_, id, _) = (r.u32()?, r.u32()?, r.u32()?);
        let (name, icon) = (r.i32()?, r.i32()?);
        // Requirement, effect and item.
        r.skip(12)?;
        let (uses, about) = (r.i32()?, r.i32()?);
        r.skip(1 + 4 + 1)?;
        r.text()?;
        r.skip(4 + 2)?;
        Some(Tool { id, name, icon, uses, about, usable: r.take(1)? != [0] })
    };
    (0..count).map(|_| tool()).collect()
}

/// 0 is the empty hand.
pub fn held(message: &[u8]) -> Option<u32> {
    let mut r = Reader(message.get(4..).filter(|_| HOLD.matches(message))?);
    r.skip(1)?;
    r.u32()
}

pub fn ask_tools() -> Vec<u8> {
    Writer::new(FAMILY, 6).done()
}

/// Take this tool in hand, or put it away with 0.
pub fn hold(tool: u32) -> Vec<u8> {
    Writer::new(FAMILY, 7).u32(tool).done()
}

#[cfg(test)]
mod tests {
    use super::*;
    use osfr_tools::{
        farm::{FarmContent, Request, decode},
        farm_tool,
    };

    #[test]
    fn the_seeds_are_read_whole_and_the_server_reads_the_answer() {
        let content = concat!(env!("CARGO_MANIFEST_DIR"), "/../../prototype/osfr-tools/data/content");
        let content = FarmContent::load(content.as_ref()).unwrap().unwrap();
        let sent = content.seed_browser(7, |seed| u32::from(seed == content.crops[1].seed_item) * 3);
        let read = seeds(&sent).unwrap();
        assert_eq!((read.bed, read.crops.len()), (7, content.crops.len()));
        assert_eq!(read.crops[..2], [(content.crops[0].blueprint, 0), (content.crops[1].blueprint, 3)]);
        assert_eq!(seeds(&sent[..30]), None);
        assert_eq!(decode(&plant(38_715, 7)), Some(Request::Plant { seed_item: 38_715, bed: 7 }));
    }
    #[test]
    fn the_shed_is_read_whole_and_the_server_reads_the_choice() {
        let content = concat!(env!("CARGO_MANIFEST_DIR"), "/../../prototype/osfr-tools/data/content");
        let shed = FarmContent::load(content.as_ref()).unwrap().unwrap().tool_shed.unwrap();
        let sent = shed.list(1);
        let read = tools(&sent).unwrap();
        let same = |(read, tool): (&Tool, &farm_tool::Tool)| {
            let numbers = [tool.id, tool.name_id, tool.icon_id, tool.consumable, tool.tooltip_id];
            [read.id, read.name as u32, read.icon as u32, read.uses as u32, read.about as u32] == numbers
                && read.usable == (tool.farm_level <= 1)
        };
        assert!(read.len() == shed.tools.len() && read.iter().zip(&shed.tools).all(same), "{read:?}");
        assert_eq!(tools(&sent[..sent.len() - 1]), None);
        assert!(SHED.matches(&farm_tool::open()));
        assert_eq!((held(&farm_tool::hold(5)), held(&farm_tool::hold(0)), held(&sent)), (Some(5), Some(0), None));
        assert_eq!(decode(&ask_tools()), Some(Request::Tools));
        assert_eq!(decode(&hold(5)), Some(Request::Hold { tool: 5 }));
    }
}
