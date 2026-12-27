//! Farming on the player's own lot: what grows in each bed, by the clock.
//!
//! The client ships the tables (`FactoryBlueprints.txt`, `FactoryBlueprintRanks.txt`,
//! `FactoryRanks.txt`); `farm.json` holds what the server needs of them. A growth point is one
//! second. No packets and no clock here: the caller passes the time.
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
    pub soil_model: i32,
    /// The farm points each farm level needs, from level 1.
    pub level_points: Vec<u32>,
    pub crops: Vec<Crop>,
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

    pub fn level(&self, farm_points: u32) -> u32 {
        self.level_points.iter().filter(|need| **need <= farm_points).count() as u32
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Bed {
    /// The crop's blueprint; 0 for an empty bed.
    pub crop: u32,
    pub points: u64,
    pub watered: bool,
}

/// One lot's farm, saved with the world.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Farm {
    pub farm_points: u32,
    /// When the beds last grew, in unix seconds.
    pub seen: u64,
    /// By the guid of the placed topsoil.
    pub beds: BTreeMap<u64, Bed>,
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

    /// The model of what stands in a bed; `None` for an empty one.
    pub fn model(&self, content: &FarmContent, bed: u64) -> Option<i32> {
        let bed = self.beds.get(&bed)?;
        let stages = &content.crop(bed.crop)?.stages;
        stages.iter().rfind(|stage| stage.points <= bed.points).map(|stage| stage.model)
    }

    pub fn plant(&mut self, content: &FarmContent, bed: u64, blueprint: u32) -> Result<(), &'static str> {
        let crop = content.crop(blueprint).ok_or("That can't be planted here.")?;
        if content.level(self.farm_points) < crop.farm_level {
            return Err("Your farm level is too low for this seed.");
        }
        let bed = self.beds.entry(bed).or_default();
        if bed.crop != 0 {
            return Err("Something is already growing here.");
        }
        *bed = Bed { crop: blueprint, ..Bed::default() };
        Ok(())
    }

    /// True when the bed was dry.
    pub fn water(&mut self, bed: u64) -> bool {
        let dry = self.beds.get_mut(&bed).filter(|bed| bed.crop != 0 && !bed.watered);
        dry.map(|bed| bed.watered = true).is_some()
    }

    /// Take a ripe crop and empty its bed.
    pub fn harvest(&mut self, content: &FarmContent, bed: u64) -> Option<Harvest> {
        let bed = self.beds.get_mut(&bed)?;
        let crop = content.crop(bed.crop).filter(|crop| bed.points >= crop.ripe_at())?;
        *bed = Bed::default();
        self.farm_points = self.farm_points.saturating_add(crop.harvest.farm_points);
        Some(crop.harvest)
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
        assert_eq!(farm.model(&content, BED), None);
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
