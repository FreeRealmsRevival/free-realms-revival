//! Farming on a lot with a field (`farm.json`, `lots`). A bed is a placed topsoil fixture; its own
//! actor shows the crop with the model of the crop's stage. The client opens the seed browser only
//! for an actor that is a placed fixture (009e9060), so there is no second actor.
use super::*;
use crate::coin_plant::{Care, Plant, PlantContent};
use crate::farm::{Deed, Farm, FarmContent, Work};

/// A packet for the player who clicked alone, most often a window: `outcome` also goes to the
/// visitors.
pub struct FarmWindow {
    /// Every seed it lists. The client must know them all first, or it shows none.
    pub seeds: Vec<i32>,
    pub packet: Vec<u8>,
}

/// What a click or a seed did on a farm; the text is for the player.
#[derive(Default)]
pub struct FarmDone {
    pub outcome: ServiceOutcome,
    pub text: String,
    pub deed: Option<Deed>,
    /// Coins for the player who clicked.
    pub coins: u32,
    pub window: Option<FarmWindow>,
}

pub(super) fn name_of(content: &FarmContent, crop: u32) -> &str {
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

    pub(super) fn field(&self, lot: &LotSnapshot) -> Option<Arc<FarmContent>> {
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

    /// What beds look like now, then the client's farm record. The actor stays and gets the model as
    /// its temporary appearance: the client drops an actor that is removed and spawned again under
    /// the same guid, and takes a new base model (35/49) only once (009653c0 sets +0x1b0, which
    /// only the constructor clears). A client that comes later gets the model with the spawn.
    pub(super) fn show(&self, lot: &LotSnapshot, beds: &[u64]) -> Vec<FixtureActor> {
        let model = |&bed: &u64| {
            let model = lot.farm.as_ref()?.model(self.farm.as_ref()?, bed)?;
            Some(FixtureActor::Model(fixture_actor_guid(bed), model))
        };
        beds.iter().filter_map(model).chain(self.farm_info(lot)).collect()
    }

    /// Everything on a farm grows up to `now`; the beds that look different after it.
    fn grow(&mut self, actor: u64, house: u64, now: u64) -> Result<Vec<u64>, ServiceError> {
        let Some(content) = self.farm.clone() else { return Ok(Vec::new()) };
        let farm = self.housing.owner_farm(actor, house)?;
        let models = |farm: &Farm| -> Vec<_> {
            farm.beds.keys().map(|&bed| (bed, farm.model(&content, bed))).collect()
        };
        let before = models(farm);
        farm.grow(&content, now);
        let after = models(farm);
        let mut grown: Vec<u64> =
            before.iter().zip(&after).filter(|(old, new)| old != new).map(|(old, _)| old.0).collect();
        if let Some(rules) = &content.coin_plant {
            for (&guid, plant) in &mut farm.plants {
                plant.catch_up(now);
                if plant.look(rules, now) {
                    grown.push(guid);
                }
            }
        }
        Ok(grown)
    }

    /// The farm of the lot the character stands in grows; `None` while nothing looks different.
    pub fn grow_farm(&mut self, actor: u64, now: u64) -> Option<ServiceOutcome> {
        let house = self.house_of(actor).ok()?;
        // Look every ten seconds, as the client's crops do (`FactoryBlueprints.txt`).
        if self.housing.farm(house)?.seen.abs_diff(now) < 10 {
            return None;
        }
        let grown = self.grow(actor, house, now).ok()?;
        if grown.is_empty() {
            return None;
        }
        let actors = self.show(&self.lot(house).ok()?, &grown);
        self.show_tool_again(actor);
        Some(ServiceOutcome { actors, changed: true, ..ServiceOutcome::default() })
    }

    /// Let the farm of a lot catch up before the lot is entered.
    pub fn catch_up_farm(&mut self, actor: u64, house: u64, now: u64) {
        if let Some(content) = self.farm.clone()
            && self.housing.farm(house).is_some()
            && let Ok(farm) = self.housing.owner_farm(actor, house)
        {
            farm.grow(&content, now);
            if let Some(rules) = &content.coin_plant {
                for plant in farm.plants.values_mut() {
                    plant.catch_up(now);
                    plant.look(rules, now);
                }
            }
        }
    }

    /// The Jackpot Plants that the owner has put down begin to live. A free piece of the creative
    /// catalog stays an ornament.
    pub fn start_plants(&mut self, actor: u64, house: u64, now: u64) {
        self.housing.drop_stale_notes(house);
        let Some(content) = self.farm.clone() else { return };
        let Some(rules) = &content.coin_plant else { return };
        let Some((fixtures, _)) = self.housing.visit_fixtures(actor, house) else { return };
        let known = self.housing.farm(house).map(|farm| &farm.plants);
        let new: Vec<u64> = (fixtures.values())
            .filter(|f| f.fixture_definition_id == rules.fixture && !creative::is_placed_id(f.item_instance_id))
            .map(|f| f.fixture_guid)
            .filter(|guid| known.is_none_or(|plants| !plants.contains_key(guid)))
            .collect();
        if !new.is_empty() && let Ok(farm) = self.housing.owner_farm(actor, house) {
            farm.plants.extend(new.into_iter().map(|guid| (guid, Plant::new(rules, now))));
        }
    }

    /// A living Jackpot Plant can be moved, but not taken back into the bag.
    pub(super) fn is_plant(&self, house: u64, fixture: u64) -> bool {
        self.housing.farm(house).is_some_and(|farm| farm.plants.contains_key(&fixture))
    }

    /// A click on a Jackpot Plant: harvest its coins, water it, or take the golden one it became.
    /// `None` when the click meant something else.
    pub fn click_plant(
        &mut self,
        actor: u64,
        target: u64,
        now: u64,
        stock: &mut dyn FurnitureStock,
    ) -> Option<Result<FarmDone, ServiceError>> {
        if self.edit_mode.contains_key(&actor) {
            return None;
        }
        let house = self.house_of(actor).ok()?;
        let plants = &self.housing.farm(house)?.plants;
        let guid = *plants.keys().find(|guid| fixture_actor_guid(**guid) == target)?;
        Some(self.tend_plant(actor, house, guid, now, stock))
    }

    /// Whether this plant is one of the longest-standing of its owner, over all their lots. One whose
    /// days are over makes room for the next.
    fn pays(&self, actor: u64, guid: u64, rules: &PlantContent, now: u64) -> bool {
        let mut living: Vec<(u64, u64)> = (self.housing.plants_of(actor))
            .filter(|(_, plant)| !plant.over(rules, now))
            .map(|(guid, plant)| (plant.planted, guid))
            .collect();
        living.sort_unstable();
        living.iter().take(rules.paying).any(|(_, paying)| *paying == guid)
    }

    fn tend_plant(
        &mut self,
        actor: u64,
        house: u64,
        guid: u64,
        now: u64,
        stock: &mut dyn FurnitureStock,
    ) -> Result<FarmDone, ServiceError> {
        let content = self.farm.clone();
        let rules = (content.as_ref().and_then(|content| content.coin_plant.as_ref()))
            .ok_or(ServiceError::Refused("This plant doesn't grow here."))?;
        let pays = self.pays(actor, guid, rules, now);
        let farm = (self.housing.owner_farm(actor, house))
            .map_err(|_| ServiceError::Refused("Only its owner can take care of this plant."))?;
        let plant = farm.plants.get_mut(&guid).ok_or(HousingError::UnknownFixture)?;
        plant.catch_up(now);
        let care = if pays { plant.click(rules, now) } else { plant.click_unpaid(rules, now) };
        let (text, coins) = match care {
            Care::Unpaid => {
                (format!("Only {} of your Jackpot Plants pay coins, and this one doesn't.", rules.paying), 0)
            }
            Care::Watered => ("You water your Jackpot Plant.".to_owned(), 0),
            Care::Revived => ("You water your Jackpot Plant, and it comes back to life.".to_owned(), 0),
            Care::Harvested(coins) => (format!("You harvest {coins} coins from your Jackpot Plant."), coins),
            Care::Waits(seconds) => {
                let text = format!("You just watered this plant. It will bloom in {}.", wait(seconds));
                return Ok(FarmDone { text, ..FarmDone::default() });
            }
            Care::Golden => return self.take_golden_plant(actor, house, guid, rules.golden_item, stock),
        };
        let look = FixtureActor::Model(fixture_actor_guid(guid), plant.model);
        let outcome = ServiceOutcome { actors: vec![look], changed: true, ..ServiceOutcome::default() };
        Ok(FarmDone { outcome, text, coins, ..FarmDone::default() })
    }

    fn take_golden_plant(
        &mut self,
        actor: u64,
        house: u64,
        guid: u64,
        item: i32,
        stock: &mut dyn FurnitureStock,
    ) -> Result<FarmDone, ServiceError> {
        stock.return_instance(item, 0)?;
        self.housing.clear_soil(actor, house, guid)?;
        self.show_tool_again(actor);
        let lot = self.lot(house)?;
        let outcome = ServiceOutcome {
            replies: vec![
                HousingReply::FixtureRemove(FixtureRemove { fixture_guid: guid }),
                HousingReply::HouseInfo(self.house_info(actor, &lot)),
            ],
            actors: vec![FixtureActor::Remove(fixture_actor_guid(guid))],
            changed: true,
            ..ServiceOutcome::default()
        };
        let text = "Your Jackpot Plant turned to gold. It's in your bag now.".to_owned();
        Ok(FarmDone { outcome, text, ..FarmDone::default() })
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
        Some(self.after_growing(actor, lot.lot_guid, now, |service| {
            match service.tool_in_hand(actor, &content) {
                Some(tool) => service.use_tool(actor, &content, &lot, tool, bed, stock),
                None => service.use_bed(actor, &content, &lot, bed, stock),
            }
        }))
    }

    /// The farm grows, then `work` is done on it; a bed that grew looks so to the client too.
    fn after_growing(
        &mut self,
        actor: u64,
        house: u64,
        now: u64,
        work: impl FnOnce(&mut Self) -> Result<FarmDone, ServiceError>,
    ) -> Result<FarmDone, ServiceError> {
        let grown = self.grow(actor, house, now)?;
        let shown = self.show(&self.lot(house)?, &grown);
        let mut done = work(self)?;
        self.show_tool_again(actor);
        if !grown.is_empty() {
            done.outcome.actors.splice(0..0, shown);
            done.outcome.changed = true;
        }
        Ok(done)
    }

    pub(super) fn use_bed(
        &mut self,
        actor: u64,
        content: &FarmContent,
        lot: &LotSnapshot,
        bed: u64,
        stock: &mut dyn FurnitureStock,
    ) -> Result<FarmDone, ServiceError> {
        let farm = self.housing.owner_farm(actor, lot.lot_guid)?;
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
                text: "You clear away the used-up topsoil.".into(),
                deed: Some(Deed { work: Work::ClearSoil, seed_item: 0 }),
                ..FarmDone::default()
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
            let (seeds, packet) = (content.seeds().collect(), content.seed_browser(bed, count));
            let window = Some(FarmWindow { seeds, packet });
            return Ok(FarmDone { window, ..FarmDone::default() });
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
            let text = format!("The {name} will be ripe in {}.", wait(left));
            return Ok(FarmDone { text, ..FarmDone::default() });
        };
        let seed_item = content.crop(crop).map_or(0, |crop| crop.seed_item);
        // Water does not change the look.
        let harvested: Vec<u64> = matches!(work, Work::Harvest).then_some(bed).into_iter().collect();
        let actors = self.show(&self.lot(lot.lot_guid)?, &harvested);
        let outcome = ServiceOutcome { actors, changed: true, ..ServiceOutcome::default() };
        Ok(FarmDone { outcome, text, deed: Some(Deed { work, seed_item }), ..FarmDone::default() })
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
        let refused = ServiceError::Refused;
        let (content, lot, bed) = self
            .bed(actor, |guid| guid == bed)
            .ok_or(refused("Seeds only grow in topsoil on a farm."))?;
        let crop = content.crop_of_seed(seed_item).ok_or(refused("That can't be planted here."))?;
        let seed = (stock.instances().into_iter())
            .find(|instance| instance.definition_id == seed_item)
            .ok_or(refused("You don't have that seed."))?;
        self.after_growing(actor, lot.lot_guid, now, |service| {
            let farm = service.housing.owner_farm(actor, lot.lot_guid)?;
            farm.plant(&content, bed, crop.blueprint).map_err(refused)?;
            stock.consume(seed.instance_id, 1)?;
            // A fresh seed looks like the bare soil: the client's own first stage.
            let actors = service.show(&service.lot(lot.lot_guid)?, &[]);
            Ok(FarmDone {
                outcome: ServiceOutcome { actors, changed: true, ..ServiceOutcome::default() },
                text: format!("You plant a {} seed. Now it needs water.", crop.name),
                deed: Some(Deed { work: Work::Plant, seed_item }),
                ..FarmDone::default()
            })
        })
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
