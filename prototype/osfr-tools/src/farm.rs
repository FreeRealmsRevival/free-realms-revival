//! Farming on the player's own lot: what grows in each bed, by the clock.
//!
//! The client ships the tables (`FactoryBlueprints.txt`, `FactoryBlueprintRanks.txt`,
//! `FactoryRanks.txt`); `farm.json` holds what the server needs of them. A growth point is one
//! second. No clock here: the caller passes the time. The packets (client family 188, dispatcher
//! 009e9d40) are at the end.
use crate::coin_plant::{Plant, PlantContent};
use crate::farm_tool::ToolShed;
use crate::gameplay::GameplayState;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, io, path::Path};

fn invalid(error: impl ToString) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error.to_string())
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Stage {
    pub points: u64,
    pub model: i32,
}

/// What one ripe crop gives.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Harvest {
    pub crops: u32,
    pub farm_points: u32,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Crop {
    /// The client's row of `FactoryBlueprints.txt`.
    pub blueprint: u32,
    pub name: String,
    pub seed_item: i32,
    /// What the harvest puts into the bag.
    pub item: i32,
    pub farm_level: u32,
    /// By rising points; the last one is ripe.
    pub stages: Vec<Stage>,
    pub harvest: Harvest,
}

impl Crop {
    fn ripe_at(&self) -> u64 {
        self.stages.last().map_or(0, |stage| stage.points)
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct FarmContent {
    pub schema_version: u32,
    pub source: String,
    /// The lots (`houses.json` property ids) with a field.
    pub lots: Vec<i32>,
    /// The field's row of the client's `FactoryPlots.txt`.
    pub plot_id: u32,
    pub foundation_id: u32,
    /// The housing fixture that is a bed (`FIXTURE_ID` of `FactoryFoundations.txt`).
    pub soil_fixture: i32,
    /// The pieces of topsoil one character's lots may hold together, so that the save has room for
    /// everything else. A farm above it still loads.
    pub soil_limit: usize,
    /// The model of used-up topsoil (`DEPLETED_MODEL_ID`).
    pub fallow_model: i32,
    /// The farm points each farm level needs, from level 1.
    pub level_points: Vec<u32>,
    pub crops: Vec<Crop>,
    /// The Jackpot Plant, which grows in every house.
    #[serde(default)]
    pub coin_plant: Option<PlantContent>,
    #[serde(default)]
    pub tool_shed: Option<ToolShed>,
}

impl FarmContent {
    /// `None` when the content has no farm table.
    pub fn load(directory: &Path) -> io::Result<Option<Self>> {
        let path = directory.join("farm.json");
        if !path.is_file() {
            return Ok(None);
        }
        let content: Self = serde_json::from_slice(&std::fs::read(path)?).map_err(invalid)?;
        let rising = |points: &mut dyn Iterator<Item = u64>| {
            let points: Vec<u64> = points.collect();
            points.first() == Some(&0) && points.is_sorted_by(|a, b| a < b)
        };
        if content.schema_version != 1
            || content.coin_plant.as_ref().is_some_and(|plant| !plant.sound())
            || content.tool_shed.as_ref().is_some_and(|shed| !shed.sound())
            || !rising(&mut content.level_points.iter().map(|p| u64::from(*p)))
            || (content.crops.iter()).any(|crop| !rising(&mut crop.stages.iter().map(|s| s.points)))
        {
            return Err(invalid("farm.json: the points must start at 0 and rise"));
        }
        Ok(Some(content))
    }

    pub fn crop(&self, blueprint: u32) -> Option<&Crop> {
        self.crops.iter().find(|crop| crop.blueprint == blueprint)
    }

    pub fn crop_of_seed(&self, item: i32) -> Option<&Crop> {
        self.crops.iter().find(|crop| crop.seed_item == item)
    }

    pub fn level(&self, farm_points: u32) -> u32 {
        self.level_points.iter().filter(|need| **need <= farm_points).count() as u32
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bed {
    /// The crop's blueprint; 0 for an empty bed.
    pub crop: u32,
    pub points: u64,
    pub watered: bool,
    /// Used up by a harvest: nothing grows here until it is cleared away.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fallow: bool,
}

/// One lot's farm, saved with the world.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Farm {
    pub farm_points: u32,
    /// When the beds last grew, in unix seconds.
    pub seen: u64,
    /// By the guid of the placed topsoil.
    pub beds: BTreeMap<u64, Bed>,
    /// The Jackpot Plants, by the guid of the piece. A note of its own (`stow`): 0.8.0 reads the
    /// farm's note and would drop them from it.
    #[serde(skip)]
    pub plants: BTreeMap<u64, Plant>,
    /// The teleporters of the lot in the order in which they were put down, a note too. Those from
    /// before 0.8.1, or put down with an older release, are not in it.
    #[serde(skip)]
    pub pads: Vec<u64>,
}

impl Farm {
    /// Let everything grow up to `now`. A clock set back stops nothing: the farm goes on from there.
    pub fn grow(&mut self, content: &FarmContent, now: u64) {
        let passed = now.saturating_sub(self.seen);
        self.seen = now;
        for bed in self.beds.values_mut().filter(|bed| bed.watered) {
            let ripe = content.crop(bed.crop).map_or(0, Crop::ripe_at);
            bed.points = bed.points.saturating_add(passed).min(ripe);
        }
    }

    /// The model of what stands in a bed; `None` for fresh soil.
    pub fn model(&self, content: &FarmContent, bed: u64) -> Option<i32> {
        if let Some(plant) = self.plants.get(&bed) {
            return Some(plant.model);
        }
        let bed = self.beds.get(&bed)?;
        if bed.fallow {
            return Some(content.fallow_model);
        }
        let stages = &content.crop(bed.crop)?.stages;
        stages.iter().rfind(|stage| stage.points <= bed.points).map(|stage| stage.model)
    }

    pub fn plant(&mut self, content: &FarmContent, bed: u64, blueprint: u32) -> Result<(), &'static str> {
        let crop = content.crop(blueprint).ok_or("That can't be planted here.")?;
        if content.level(self.farm_points) < crop.farm_level {
            return Err("Your farm level is too low for this seed.");
        }
        let bed = self.beds.entry(bed).or_default();
        if bed.crop != 0 || bed.fallow {
            return Err("This topsoil is in use.");
        }
        *bed = Bed { crop: blueprint, ..Bed::default() };
        Ok(())
    }

    /// Seconds until a watered crop is ripe.
    pub fn time_left(&self, content: &FarmContent, bed: u64) -> u64 {
        let bed = self.beds.get(&bed).copied().unwrap_or_default();
        content.crop(bed.crop).map_or(0, |crop| crop.ripe_at().saturating_sub(bed.points))
    }

    /// True when the bed was dry.
    pub fn water(&mut self, bed: u64) -> bool {
        let dry = self.beds.get_mut(&bed).filter(|bed| bed.crop != 0 && !bed.watered);
        dry.map(|bed| bed.watered = true).is_some()
    }

    /// Take a ripe crop; its topsoil is used up.
    pub fn harvest(&mut self, content: &FarmContent, bed: u64) -> Option<Harvest> {
        let bed = self.beds.get_mut(&bed)?;
        let crop = content.crop(bed.crop).filter(|crop| bed.points >= crop.ripe_at())?;
        *bed = Bed { fallow: true, ..Bed::default() };
        self.farm_points = self.farm_points.saturating_add(crop.harvest.farm_points);
        Some(crop.harvest)
    }
}

/// The key of a lot's farm among the notes of a save; the farm itself follows as JSON.
fn note(lot: u64) -> String {
    format!("farm:{lot}:")
}

fn pads_note(lot: u64) -> String {
    format!("teleporters:{lot}:")
}

fn plants_note(lot: u64) -> String {
    format!("coin-plants:{lot}:")
}

/// Before a save: write each lot's farm as a note that older releases pass through.
pub(crate) fn stow(game: &mut GameplayState) {
    let lots = game.housing.iter().flat_map(|housing| &housing.lots);
    let farms = lots.filter_map(|lot| {
        let farm = serde_json::to_string(lot.farm.as_ref()?).ok()?;
        Some((note(lot.lot_guid) + &farm, 1))
    });
    let lots = game.housing.iter().flat_map(|housing| &housing.lots);
    let plants = lots.filter_map(|lot| {
        let plants = &lot.farm.as_ref()?.plants;
        let text = serde_json::to_string(plants).ok().filter(|_| !plants.is_empty())?;
        Some((plants_note(lot.lot_guid) + &text, 1))
    });
    let lots = game.housing.iter().flat_map(|housing| &housing.lots);
    let pads = lots.filter_map(|lot| {
        let pads = &lot.farm.as_ref()?.pads;
        let text = serde_json::to_string(pads).ok().filter(|_| !pads.is_empty())?;
        Some((pads_note(lot.lot_guid) + &text, 1))
    });
    let farms: Vec<(String, u32)> = farms.chain(plants).chain(pads).collect();
    if !farms.is_empty() {
        game.progression_extras.get_or_insert_default().notes().extend(farms);
    }
}

/// After a load: give each lot its farm back. A note that can't be read stays where it is.
pub(crate) fn unstow(game: &mut GameplayState) {
    let (Some(housing), Some(extras)) = (&mut game.housing, &mut game.progression_extras) else {
        return;
    };
    for lot in &mut housing.lots {
        let key = note(lot.lot_guid);
        extras.notes().retain(|saved, _| {
            let farm = saved.strip_prefix(&key).and_then(|farm| serde_json::from_str(farm).ok());
            let read = farm.is_some();
            lot.farm = farm.or(lot.farm.take());
            !read
        });
        // After the farm, which would take their place.
        let key = plants_note(lot.lot_guid);
        extras.notes().retain(|saved, _| {
            let plants = saved.strip_prefix(&key).and_then(|text| serde_json::from_str(text).ok());
            let read = plants.is_some();
            if let Some(plants) = plants {
                lot.farm.get_or_insert_default().plants = plants;
            }
            !read
        });
        let key = pads_note(lot.lot_guid);
        extras.notes().retain(|saved, _| {
            let pads = saved.strip_prefix(&key).and_then(|text| serde_json::from_str(text).ok());
            let read = pads.is_some();
            if let Some(pads) = pads {
                lot.farm.get_or_insert_default().pads = pads;
            }
            !read
        });
    }
}

/// One Basic Topsoil, a local item (`item-table-supplement.json`).
pub const TOPSOIL: i32 = 911_400;

/// What a bought item becomes in the bag: a lot of topsoil is that many pieces (client texts
/// 5103095, 5103097 and 5103099).
pub fn bought(item: i32) -> (i32, u32) {
    match item {
        78_660 => (TOPSOIL, 100),
        78_661 => (TOPSOIL, 500),
        78_662 => (TOPSOIL, 1_000),
        _ => (item, 1),
    }
}

/// The steps of farming a quest can ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Work {
    PlaceSoil,
    Plant,
    Water,
    Harvest,
    ClearSoil,
}

/// One step done; `seed_item` is the crop's seed, 0 for work on the soil alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Deed {
    pub work: Work,
    pub seed_item: i32,
}

const FAMILY: u16 = 188;

/// What a farm packet from the client asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Request {
    /// 188/2 (writer 009e7020): plant this seed item in this bed.
    Plant { seed_item: i32, bed: u64 },
    /// 188/6: the window with the tools asks what is in it.
    Tools,
    /// 188/7 (writer 009e7090): take this tool in hand, 0 to put it away.
    Hold { tool: u32 },
    /// Tooltips and the seed machine aren't served yet.
    Other,
}

/// `None` when the packet isn't of the farm family or is malformed.
pub fn decode(inner: &[u8]) -> Option<Request> {
    let body = inner.strip_prefix(&FAMILY.to_le_bytes())?;
    match body.get(..2)? {
        [2, 0] => {}
        [6, 0] => return Some(Request::Tools),
        [7, 0] => return Some(Request::Hold { tool: crate::le::u32(body, 2)? }),
        _ => return Some(Request::Other),
    }
    let seed_item = i32::try_from(crate::le::u32(body, 2)?).ok()?;
    Some(Request::Plant { seed_item, bed: crate::le::u64(body, 6)? })
}

pub(crate) fn packet(subtype: u16) -> Vec<u8> {
    [FAMILY.to_le_bytes(), subtype.to_le_bytes()].concat()
}

/// Its tree grows on another lot, but the browser asks for its definition all the same.
const BRIARAPPLE_SEED: i32 = 14_261;

pub(crate) fn ints(out: &mut Vec<u8>, values: &[u32]) {
    out.extend(values.iter().flat_map(|value| value.to_le_bytes()));
}

fn longs(out: &mut Vec<u8>, values: &[u64]) {
    out.extend(values.iter().flat_map(|value| value.to_le_bytes()));
}

impl FarmContent {
    /// The farm record of a lot (reader 009e9640), at the end of the house's 127/28 and in 188/1.
    /// `soils` are the placed topsoil: fixture and actor guid. A bed's guid is its fixture's (R).
    /// The fields without a known meaning are zero.
    pub fn record(&self, farm: &Farm, lot: u64, soils: &[(u64, u64)]) -> Vec<u8> {
        let mut out = Vec::new();
        // Experience by category: key, name, points, level (R: the order of the last two).
        ints(&mut out, &[1, 1, 7]);
        out.extend(b"FARMING");
        ints(&mut out, &[farm.farm_points, self.level(farm.farm_points)]);
        longs(&mut out, &[lot]);
        // One plot (009e7880): its key, its row, then the beds (009e6f00).
        ints(&mut out, &[1, self.plot_id, self.plot_id, soils.len() as u32]);
        for &(fixture, actor) in soils {
            let bed = farm.beds.get(&fixture).copied().unwrap_or_default();
            longs(&mut out, &[fixture, fixture]);
            // The bed's row, then the crop (009e6690).
            ints(&mut out, &[self.foundation_id, bed.crop, bed.points.min(u64::from(u32::MAX)) as u32]);
            longs(&mut out, &[0; 3]);
            out.push(0);
            longs(&mut out, &[0; 4]);
            ints(&mut out, &[0; 3]);
            longs(&mut out, &[fixture, actor]);
            out.push(u8::from(bed.fallow));
        }
        // No misfortunes, a u64, no placed objects, two u32 and a flag; then no placements.
        ints(&mut out, &[0]);
        longs(&mut out, &[0]);
        ints(&mut out, &[0; 3]);
        out.push(0);
        ints(&mut out, &[0]);
        out.push(0);
        out
    }

    /// 188/1 (reader 009e9a70): replaces the client's whole farm record.
    pub fn info(&self, farm: &Farm, record: &[u8]) -> Vec<u8> {
        let mut out = packet(1);
        out.extend(record);
        ints(&mut out, &[farm.farm_points, self.level(farm.farm_points)]);
        out
    }

    /// Every seed the client's browser goes through (`FactoryBlueprints.txt`), the Briarapple too.
    pub fn seeds(&self) -> impl Iterator<Item = i32> {
        self.crops.iter().map(|crop| crop.seed_item).chain([BRIARAPPLE_SEED])
    }

    /// 188/24 (reader 009e6620): open the seed browser on an empty bed. `owned` counts the seeds by
    /// crop (R: the meaning of that table); the crops of the second table stay out of the list.
    pub fn seed_browser(&self, bed: u64, owned: impl Fn(i32) -> u32) -> Vec<u8> {
        let mut out = packet(24);
        longs(&mut out, &[bed]);
        ints(&mut out, &[self.crops.len() as u32]);
        for crop in &self.crops {
            ints(&mut out, &[crop.blueprint, owned(crop.seed_item)]);
        }
        // The Briarapple grows on another lot only.
        ints(&mut out, &[1, 1, 0]);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BED: u64 = 7;
    const BUMBLEBERRY: u32 = 2;

    fn planted() -> (FarmContent, Farm) {
        let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/content");
        let content = FarmContent::load(&directory).unwrap().unwrap();
        let mut farm = Farm { seen: 1_000, ..Farm::default() };
        farm.plant(&content, BED, BUMBLEBERRY).unwrap();
        (content, farm)
    }

    #[test]
    fn a_watered_crop_grows_while_the_world_is_closed_and_is_harvested_once() {
        let (content, mut farm) = planted();
        farm.grow(&content, 2_000);
        assert_eq!(farm.beds[&BED].points, 0, "a dry seed waits");
        assert!(farm.water(BED));
        assert_eq!(farm.harvest(&content, BED), None);
        let saved = serde_json::to_vec(&farm).unwrap();
        let mut farm: Farm = serde_json::from_slice(&saved).unwrap();
        farm.grow(&content, 2_080);
        assert_eq!(farm.model(&content, BED), Some(3562), "a sprout");
        farm.grow(&content, 900_000);
        assert_eq!(farm.model(&content, BED), Some(3445), "ripe");
        assert!(farm.harvest(&content, BED).is_some());
        assert_eq!(farm.harvest(&content, BED), None);
        assert_eq!(farm.model(&content, BED), Some(3453), "used-up soil");
        assert!(farm.plant(&content, BED, BUMBLEBERRY).is_err());
    }

    #[test]
    fn a_changed_clock_neither_stops_nor_harms_a_farm() {
        let (content, mut farm) = planted();
        farm.water(BED);
        farm.grow(&content, 1_100);
        farm.grow(&content, 10);
        assert_eq!(farm.beds[&BED].points, 100);
        farm.grow(&content, 60);
        assert_eq!(farm.beds[&BED].points, 150);
        farm.grow(&content, u64::MAX);
        farm.grow(&content, 60);
        assert!(farm.harvest(&content, BED).is_some());
    }
}
