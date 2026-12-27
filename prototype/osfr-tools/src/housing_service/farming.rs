//! Farming on a lot with a field (`farm.json`, `lots`). A bed is a placed topsoil fixture; its own
//! actor shows the crop with the model of the crop's stage. The client opens the seed browser only
//! for an actor that is a placed fixture (009e9060), so there is no second actor.
use super::*;
use crate::farm::{Deed, Farm, FarmContent, Work};

/// What a click or a seed did on a farm; the text is for the player.
#[derive(Default)]
pub struct FarmDone {
    pub outcome: ServiceOutcome,
    pub text: String,
    pub deed: Option<Deed>,
}

fn name_of(content: &FarmContent, crop: u32) -> &str {
    content.crop(crop).map_or("crop", |crop| &crop.name)
}

fn wait(seconds: u64) -> String {
    let (count, unit) = match seconds {
        0..60 => return "less than a minute".into(),
        60..3600 => (seconds.div_ceil(60), "minute"),
        _ => (seconds.div_ceil(3600), "hour"),
    };
    format!("{count} {unit}{}", if count == 1 { "" } else { "s" })
}

impl HousingService {
    pub fn with_farm(mut self, content: Option<FarmContent>) -> Self {
        self.farm = content.map(Arc::new);
        self
    }

    fn field(&self, lot: &LotSnapshot) -> Option<Arc<FarmContent>> {
        self.farm.clone().filter(|content| content.lots.contains(&lot.property_id))
    }

    /// The farm record of a lot with a field, as the client reads it.
    pub(super) fn farm_record(&self, lot: &LotSnapshot) -> Option<Vec<u8>> {
        let content = self.field(lot)?;
        let soils: Vec<_> = (lot.fixtures.iter())
            .filter(|fixture| fixture.fixture_definition_id == content.soil_fixture)
            .map(|fixture| (fixture.fixture_guid, fixture_actor_guid(fixture.fixture_guid)))
            .collect();
        Some(content.record(&lot.farm.clone().unwrap_or_default(), lot.lot_guid, &soils))
    }

    /// 188/1: the record again, after a bed changed.
    pub(super) fn farm_info(&self, lot: &LotSnapshot) -> Option<FixtureActor> {
        let record = self.farm_record(lot)?;
        let farm = lot.farm.clone().unwrap_or_default();
        Some(FixtureActor::Packet(self.farm.as_ref()?.info(&farm, &record)))
    }

    /// `farm_info`, when the piece just placed or taken away was topsoil.
    pub(super) fn soil_changed(&self, lot: &LotSnapshot, definition: i32) -> Option<FixtureActor> {
        (self.farm.as_ref()?.soil_fixture == definition).then(|| self.farm_info(lot))?
    }

    /// The model of what grows in this fixture.
    pub(super) fn crop_model(&self, placed: &PlacedFixture) -> Option<i32> {
        let farm = self.housing.farm(placed.house_guid)?;
        farm.model(self.farm.as_ref()?, placed.fixture_guid)
    }

    /// Whether this fixture is topsoil a harvest has used up.
    pub(super) fn used_up(&self, house: u64, fixture: u64) -> bool {
        self.housing.farm(house).and_then(|farm| farm.beds.get(&fixture)).is_some_and(|bed| bed.fallow)
    }

    /// Draw the bed again with its present model, and tell the client's farm record.
    fn redraw(&self, lot: &LotSnapshot, beds: &[u64]) -> Result<ServiceOutcome, ServiceError> {
        let mut outcome = ServiceOutcome { changed: true, ..ServiceOutcome::default() };
        for saved in lot.fixtures.iter().filter(|fixture| beds.contains(&fixture.fixture_guid)) {
            outcome.actors.push(FixtureActor::Remove(fixture_actor_guid(saved.fixture_guid)));
            let placed = placed_from_saved(saved);
            outcome.actors.push(self.fixture_actor(&placed, saved.fixture_definition_id)?);
        }
        outcome.actors.extend(self.farm_info(lot));
        Ok(outcome)
    }

    /// Everything on this character's farm grows up to `now`; the beds that look different after it
    /// are drawn again. `None` while nothing changes.
    pub fn grow_farm(&mut self, actor: u64, now: u64) -> Option<ServiceOutcome> {
        let content = self.farm.clone()?;
        let house = self.house_of(actor).ok()?;
        // Look every ten seconds, as the client's crops do (`FactoryBlueprints.txt`).
        if self.housing.farm(house)?.seen.abs_diff(now) < 10 {
            return None;
        }
        let farm = self.housing.owner_farm(actor, house).ok()?;
        let models = |farm: &Farm| -> Vec<_> {
            farm.beds.keys().map(|&bed| (bed, farm.model(&content, bed))).collect()
        };
        let before = models(farm);
        farm.grow(&content, now);
        let after = models(farm);
        let grown: Vec<u64> = (before.iter().zip(&after))
            .filter(|(before, after)| before != after)
            .map(|(_, after)| after.0)
            .collect();
        if grown.is_empty() {
            return None;
        }
        self.redraw(&self.lot(house).ok()?, &grown).ok()
    }

    /// Let the farm of a lot catch up before the lot is entered.
    pub fn catch_up_farm(&mut self, actor: u64, house: u64, now: u64) {
        if let Some(content) = self.farm.clone()
            && self.housing.farm(house).is_some()
            && let Ok(farm) = self.housing.owner_farm(actor, house)
        {
            farm.grow(&content, now);
        }
    }

    /// The bed this fixture is, on the lot the character stands in.
    fn bed(&self, actor: u64, is: impl Fn(u64) -> bool) -> Option<(Arc<FarmContent>, LotSnapshot, u64)> {
        let lot = self.lot(self.house_of(actor).ok()?).ok()?;
        let content = self.field(&lot)?;
        let bed = (lot.fixtures.iter())
            .find(|f| f.fixture_definition_id == content.soil_fixture && is(f.fixture_guid))?
            .fixture_guid;
        Some((content, lot, bed))
    }

    /// A click on a bed: choose a seed, water, harvest, clear used-up soil or see how long it
    /// takes. `None` when the click meant something else. The text is for the player who clicked.
    pub fn click_bed(
        &mut self,
        actor: u64,
        target: u64,
        now: u64,
        stock: &mut dyn FurnitureStock,
    ) -> Option<Result<FarmDone, ServiceError>> {
        if self.edit_mode.contains_key(&actor) {
            return None;
        }
        let (content, lot, bed) = self.bed(actor, |guid| fixture_actor_guid(guid) == target)?;
        Some(self.use_bed(actor, &content, &lot, bed, now, stock))
    }

    fn use_bed(
        &mut self,
        actor: u64,
        content: &FarmContent,
        lot: &LotSnapshot,
        bed: u64,
        now: u64,
        stock: &mut dyn FurnitureStock,
    ) -> Result<FarmDone, ServiceError> {
        let farm = self.housing.owner_farm(actor, lot.lot_guid)?;
        farm.grow(content, now);
        let state = farm.beds.get(&bed).copied().unwrap_or_default();
        if state.fallow {
            self.housing.clear_soil(actor, lot.lot_guid, bed)?;
            let lot = self.lot(lot.lot_guid)?;
            let outcome = ServiceOutcome {
                replies: vec![
                    HousingReply::FixtureRemove(FixtureRemove { fixture_guid: bed }),
                    HousingReply::HouseInfo(self.house_info(actor, &lot)),
                ],
                actors: std::iter::once(FixtureActor::Remove(fixture_actor_guid(bed)))
                    .chain(self.farm_info(&lot))
                    .collect(),
                changed: true,
                ..ServiceOutcome::default()
            };
            return Ok(FarmDone {
                outcome,
                text: "You clear the used-up topsoil away.".into(),
                deed: Some(Deed { work: Work::ClearSoil, seed_item: 0 }),
            });
        }
        let crop = state.crop;
        let name = name_of(content, crop);
        if crop == 0 {
            let owned = stock.instances();
            let count = |item| {
                let stacks = owned.iter().filter(|instance| instance.definition_id == item);
                stacks.map(|instance| instance.count).sum()
            };
            let browser = FixtureActor::Packet(content.seed_browser(bed, count));
            let outcome = ServiceOutcome { actors: vec![browser], ..ServiceOutcome::default() };
            return Ok(FarmDone { outcome, ..FarmDone::default() });
        }
        let (work, text) = if farm.water(bed) {
            (Work::Water, format!("You water the {name}."))
        } else if let Some(harvest) = farm.harvest(content, bed) {
            let item = content.crop(crop).map_or(0, |crop| crop.item);
            stock.return_instances(&vec![(item, 0); harvest.crops as usize])?;
            let (crops, points) = (harvest.crops, harvest.farm_points);
            (Work::Harvest, format!("You harvest {crops} {name} and earn {points} farm points."))
        } else {
            let left = farm.time_left(content, bed);
            let text = format!("The {name} is ripe in {}.", wait(left));
            return Ok(FarmDone { text, ..FarmDone::default() });
        };
        let seed_item = content.crop(crop).map_or(0, |crop| crop.seed_item);
        let outcome = self.redraw(&self.lot(lot.lot_guid)?, &[bed])?;
        Ok(FarmDone { outcome, text, deed: Some(Deed { work, seed_item }) })
    }

    /// 188/2: plant one seed of the bag.
    pub fn plant(
        &mut self,
        actor: u64,
        seed_item: i32,
        bed: u64,
        now: u64,
        stock: &mut dyn FurnitureStock,
    ) -> Result<FarmDone, ServiceError> {
        let refused = ServiceError::Farm;
        let (content, lot, bed) = self
            .bed(actor, |guid| guid == bed)
            .ok_or(refused("Seeds grow only in topsoil on a farm."))?;
        let crop = content.crop_of_seed(seed_item).ok_or(refused("That can't be planted here."))?;
        let seed = (stock.instances().into_iter())
            .find(|instance| instance.definition_id == seed_item)
            .ok_or(refused("You don't have that seed."))?;
        let farm = self.housing.owner_farm(actor, lot.lot_guid)?;
        farm.grow(&content, now);
        farm.plant(&content, bed, crop.blueprint).map_err(refused)?;
        stock.consume(seed.instance_id, 1)?;
        let text = format!("You plant a {} seed. Now it needs water.", crop.name);
        let outcome = self.redraw(&self.lot(lot.lot_guid)?, &[bed])?;
        Ok(FarmDone { outcome, text, deed: Some(Deed { work: Work::Plant, seed_item }) })
    }

    /// Refuse a piece of topsoil above `soil_limit`, before anything is taken from the bag.
    pub(super) fn room_for(&self, definition: i32) -> Result<(), ServiceError> {
        let Some(content) = self.farm.as_ref().filter(|farm| farm.soil_fixture == definition) else {
            return Ok(());
        };
        let lots = self.housing.snapshot_lots();
        let pieces = lots.iter().flat_map(|lot| &lot.fixtures);
        if pieces.filter(|f| f.fixture_definition_id == definition).count() < content.soil_limit {
            return Ok(());
        }
        Err(ServiceError::Farm("You can't lay any more topsoil. Take some away first."))
    }

    /// The pieces of topsoil on the farm the character stands on.
    pub fn soil_count(&self, actor: u64) -> usize {
        let Some(lot) = self.house_of(actor).ok().and_then(|house| self.lot(house).ok()) else {
            return 0;
        };
        self.field(&lot).map_or(0, |content| {
            lot.fixtures.iter().filter(|f| f.fixture_definition_id == content.soil_fixture).count()
        })
    }
}
