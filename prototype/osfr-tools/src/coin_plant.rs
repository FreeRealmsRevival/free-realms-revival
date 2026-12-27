//! The Jackpot Plant (item 4977), a little tree in a house that grows coins for 30 days when it is
//! watered every day. The Marketplace sells it for Station Cash, as it did until 2011 (stores.json).
//!
//! The rules and the sums are those of the players' wiki (freerealms.fandom.com, Jackpot Plant):
//! the water halves after 4 hours and is gone after 14; it buds 12 hours after planting or the last
//! harvest and blooms after 24. The wiki lets it wither after 24 hours without water, a size smaller.
//! (R) Ours withers after 36: at 24 it withered in the moment it bloomed, for whoever comes once a day.
//! (R) After how many harvests it grows is not written anywhere. No clock here: the caller passes the
//! time, in unix seconds.
use serde::{Deserialize, Serialize};

/// `coin_plant` in `farm.json`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlantContent {
    pub fixture: i32,
    /// What an old plant leaves behind.
    pub golden_item: i32,
    pub golden_model: i32,
    pub life: u64,
    pub half_empty: u64,
    pub empty: u64,
    /// (R) Later than `blooms`.
    pub withers: u64,
    pub buds: u64,
    pub blooms: u64,
    /// "You watered this plant in the last 15 minutes."
    pub rest: u64,
    /// (R)
    pub harvests_to_grow: u32,
    /// (R) So many plants of one player pay, over all their lots: the longest-standing ones. Station
    /// Cash costs nothing here, so more plants must not mean more coins.
    pub paying: usize,
    /// For a small, a medium and a large plant.
    pub coins: [u32; 3],
    /// By size, then bare, budding and blooming, then full, half full and empty.
    pub models: [[[i32; 3]; 3]; 3],
    /// Small and medium: a large plant that withers is a medium one.
    pub withered: [i32; 2],
}

impl PlantContent {
    pub fn sound(&self) -> bool {
        (1..=self.empty).contains(&self.half_empty)
            && self.empty <= self.withers
            && self.blooms < self.withers
            && self.buds <= self.blooms
            && self.blooms > 0
            && self.harvests_to_grow > 0
            && self.paying > 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Plant {
    pub planted: u64,
    pub watered: u64,
    /// The last harvest, the planting, or when it came back to life.
    pub since: u64,
    pub harvests: u32,
    /// 0 to 2.
    pub size: u8,
    /// What it looked like last.
    pub model: i32,
}

/// What a click of the owner did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Care {
    Watered,
    /// It had withered.
    Revived,
    Harvested(u32),
    /// Watered a moment ago; the seconds until it blooms.
    Waits(u64),
    /// Watered, but it is one too many to pay.
    Unpaid,
    /// Its 30 days are over.
    Golden,
}

impl Plant {
    pub fn new(content: &PlantContent, now: u64) -> Self {
        let mut plant = Self { planted: now, watered: now, since: now, harvests: 0, size: 0, model: 0 };
        plant.look(content, now);
        plant
    }

    /// The size that is left when it has gone without water too long; it loses one each time.
    fn withered(&self, content: &PlantContent, now: u64) -> Option<usize> {
        let times = now.saturating_sub(self.watered) / content.withers.max(1);
        let size = u64::from(self.size.min(2)).saturating_sub(times);
        (times > 0).then_some(size as usize)
    }

    pub fn over(&self, content: &PlantContent, now: u64) -> bool {
        now.saturating_sub(self.planted) >= content.life
    }

    /// True when it looks different from before.
    pub fn look(&mut self, content: &PlantContent, now: u64) -> bool {
        let model = if self.over(content, now) {
            content.golden_model
        } else if let Some(size) = self.withered(content, now) {
            content.withered[size.min(1)]
        } else {
            let grown = now.saturating_sub(self.since);
            let dry = now.saturating_sub(self.watered);
            let stage = usize::from(grown >= content.buds) + usize::from(grown >= content.blooms);
            let water = usize::from(dry >= content.half_empty) + usize::from(dry >= content.empty);
            content.models[usize::from(self.size.min(2))][stage][water]
        };
        std::mem::replace(&mut self.model, model) != model
    }

    pub fn click(&mut self, content: &PlantContent, now: u64) -> Care {
        let grown = now.saturating_sub(self.since);
        let care = if self.over(content, now) {
            Care::Golden
        } else if let Some(size) = self.withered(content, now) {
            (self.size, self.since, self.watered) = (size as u8, now, now);
            Care::Revived
        } else if grown >= content.blooms {
            let coins = content.coins[usize::from(self.size.min(2))];
            self.since = now;
            self.harvests = self.harvests.saturating_add(1);
            if self.harvests.is_multiple_of(content.harvests_to_grow) {
                self.size = (self.size + 1).min(2);
            }
            Care::Harvested(coins)
        } else if now.saturating_sub(self.watered) >= content.rest {
            self.watered = now;
            Care::Watered
        } else {
            Care::Waits(content.blooms - grown)
        };
        self.look(content, now);
        care
    }

    /// A click on a plant beyond the paying ones: it lives on, and its coins stay on it.
    pub fn click_unpaid(&mut self, content: &PlantContent, now: u64) -> Care {
        if self.over(content, now) {
            return self.click(content, now);
        }
        if let Some(size) = self.withered(content, now) {
            (self.size, self.since) = (size as u8, now);
        }
        if now.saturating_sub(self.watered) >= content.rest {
            self.watered = now;
        }
        self.look(content, now);
        Care::Unpaid
    }

    /// After the clock was set back it goes on from there.
    pub fn catch_up(&mut self, now: u64) {
        for time in [&mut self.planted, &mut self.watered, &mut self.since] {
            *time = (*time).min(now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    const HOUR: u64 = 3_600;
    const START: u64 = 1_000_000;

    fn content() -> PlantContent {
        let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/content");
        crate::farm::FarmContent::load(&directory).unwrap().unwrap().coin_plant.unwrap()
    }

    #[test]
    fn a_plant_that_is_watered_every_day_pays_every_day_and_grows() {
        let content = content();
        let mut plant = Plant::new(&content, START);
        assert_eq!(plant.model, 2173, "small, bare, full of water");
        let mut paid = Vec::new();
        for day in 1..30 {
            let now = START + day * 24 * HOUR;
            assert_eq!(plant.click(&content, now - 12 * HOUR), Care::Watered);
            if let Care::Harvested(coins) = plant.click(&content, now) {
                paid.push(coins);
            }
            assert_eq!(plant.click(&content, now), Care::Watered);
        }
        assert_eq!(paid.len(), 29);
        assert_eq!((paid[0], paid[7], paid[14]), (500, 700, 1_000));
        assert_eq!(plant.click(&content, START + 30 * 24 * HOUR), Care::Golden);
        assert_eq!(plant.model, content.golden_model);
    }

    #[test]
    fn a_plant_shows_its_water_its_buds_and_its_blooms_and_withers_without_water() {
        let content = content();
        let mut plant = Plant { size: 2, ..Plant::new(&content, START) };
        let mut at = |hours: u64| {
            plant.look(&content, START + hours * HOUR);
            plant.model
        };
        assert_eq!([0, 4, 12, 14].map(&mut at), [2160, 2161, 2165, 2195]);
        assert_eq!([24, 36, 72, 108].map(&mut at), [2196, 2172, 2179, 2179]);
        assert_eq!(plant.click(&content, START + 37 * HOUR), Care::Revived);
        assert_eq!((plant.size, plant.model), (1, 2166));
        assert!(matches!(plant.click(&content, START + 37 * HOUR + 60), Care::Waits(_)));
        assert_eq!(plant.click(&content, START + 38 * HOUR), Care::Watered);
    }

    #[test]
    fn who_comes_once_a_day_at_the_same_time_gets_the_coins() {
        let content = content();
        let mut plant = Plant::new(&content, START);
        for day in 1..30 {
            let now = START + day * 24 * HOUR;
            assert!(matches!(plant.click(&content, now), Care::Harvested(_)), "day {day}");
            assert_eq!(plant.click(&content, now), Care::Watered);
        }
        assert_eq!(plant.size, 2);
    }

    #[test]
    fn a_plant_that_does_not_pay_is_watered_and_turns_to_gold() {
        let content = content();
        let mut plant = Plant::new(&content, START);
        assert_eq!(plant.click_unpaid(&content, START + 24 * HOUR), Care::Unpaid);
        assert_eq!((plant.watered, plant.since, plant.harvests), (START + 24 * HOUR, START, 0));
        assert_eq!(plant.click(&content, START + 25 * HOUR), Care::Harvested(500), "once it pays");
        assert_eq!(plant.click_unpaid(&content, START + 30 * 24 * HOUR), Care::Golden);
    }

    #[test]
    fn a_clock_set_back_does_not_hold_a_plant_up() {
        let content = content();
        let mut plant = Plant::new(&content, START);
        plant.catch_up(100);
        assert_eq!((plant.planted, plant.watered, plant.since), (100, 100, 100));
    }
}
