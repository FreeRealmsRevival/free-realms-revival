//! A duel, seen by one player's gameplay session.
use super::*;
use crate::encounter::kits::{GLEAM_STRENGTH, GLOAM_POWER};
use crate::encounter::{DuelArena, Duelist};

/// The calendar event in which Gleam Strength and Gloam Power work.
pub(super) const HERO_MONTH: &str = "herorealms";
/// The day of the last win for a side, among the achievement counters.
const HERO_DAY: &str = "hero_day";
/// The calendar keys of the daily quest, one for each region.
pub(super) const SIDES: &str = "sides_";

/// Why a player can't duel right now.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NoDuel {
    NoCombatJob,
    Busy,
}

impl Gameplay {
    /// Free to be in a duel: standing in the world, on their feet, in a combat job, nothing else going on.
    pub fn can_duel(&self, character: &CharacterState) -> Result<(), NoDuel> {
        let (Some(profiles), Some(abilities), Some(encounter)) =
            (&self.profiles, &self.abilities, &self.encounter)
        else {
            return Err(NoDuel::Busy);
        };
        if self.activity_busy() || encounter.state().active.is_some() || encounter.state().player_health == 0
            || !encounter.supports_location(character)
        {
            return Err(NoDuel::Busy);
        }
        // (R) The original refuses here (16997, 16998); it does not switch jobs by itself.
        abilities.supports_basic(profiles.active()).then_some(()).ok_or(NoDuel::NoCombatJob)
    }
}

/// One duelist's own run (`encounter/duel.rs`).
impl Gameplay {
    pub fn duelist(&self, character: &CharacterState, name: String) -> Option<Duelist> {
        Some(self.encounter.as_ref()?.duelist(character.guid, name, character.position))
    }

    pub fn duel_foe(&self) -> Option<u64> {
        self.encounter.as_ref()?.duel_foe()
    }

    pub fn duel_foe_health(&self) -> Option<u32> {
        self.encounter.as_ref()?.duel_foe_health()
    }

    pub fn update_duel_foe(&mut self, foe: Duelist) {
        if let Some(engine) = &mut self.encounter {
            engine.update_duel_foe(foe);
        }
    }

    pub fn take_sent_to_duel_foe(&mut self) -> Vec<(String, u32)> {
        self.encounter.as_mut().map(EncounterEngine::take_sent_to_duel_foe).unwrap_or_default()
    }

    pub fn begin_duel(&mut self, arena: &DuelArena, spot: usize, foe: Duelist, character: &CharacterState) -> io::Result<Outcome> {
        let mut out = Outcome::default();
        let profile = self.profiles()?.active();
        let result = self.encounter_mut()?.begin_duel(arena, spot, foe, character.clone(), profile)?;
        self.apply_encounter(result, &mut out)?;
        self.event_watch.duel_side = self.hero_side();
        Ok(out)
    }

    /// A step of the duel that the server takes for this player.
    pub fn duel_step(&mut self, step: impl FnOnce(&mut EncounterEngine) -> EncounterOutcome) -> io::Result<Outcome> {
        let mut out = Outcome::default();
        let result = step(self.encounter_mut()?);
        self.apply_encounter(result, &mut out)?;
        Ok(out)
    }

    /// The achievement every counted win gives.
    pub fn count_duel_win(&mut self) -> io::Result<Outcome> {
        let mut out = Outcome::default();
        self.achievement_event("pvp_duel_won", 1, &mut out);
        Ok(out)
    }

    /// The local day a win now counts for in HeroRealms Month: only with the chest item the duel
    /// began with.
    pub fn hero_day(&self) -> Option<i64> {
        self.hero_side().filter(|side| self.event_watch.duel_side == Some(*side))?;
        self.event_day()
    }

    /// What a win on a `hero_day` gives besides: the daily quest and its side's achievement, and
    /// Epic Dueler. `first_today`: the winner's first such win of the day over this opponent.
    pub fn count_hero_win(&mut self, first_today: bool) -> io::Result<Outcome> {
        let mut out = Outcome::default();
        let (Some(side), Some(day)) = (self.hero_side(), self.event_day()) else {
            return Ok(out);
        };
        let day = u32::try_from(day).unwrap_or(0);
        // (R) Two friends who trade wins get one each a day.
        if first_today {
            self.achievement_event("pvp_duel_won_with_buff", 1, &mut out);
        }
        if let Some(fight_id) = self.encounter.as_ref().and_then(|e| Some(e.state().active.as_ref()?.encounter_id)) {
            self.count_side_win(side, fight_id, day, &mut out)?;
        }
        Ok(out)
    }

    /// One win a day for a side, kept in the save as the note `hero_day`: a quest given up and
    /// taken again gets no second one. Not `npc_quest_event`: a duel is a rehearsal, which counts
    /// for no quest, and a group would share the win.
    pub(super) fn count_side_win(&mut self, side: &str, fight_id: u32, day: u32, out: &mut Outcome) -> io::Result<()> {
        let goal = format!("region-{}", self.achievement_session.region);
        let Some(mut quests) = self.npc_quests.clone() else { return Ok(()) };
        let result = quests.on_event(crate::quest_engine::QuestEvent::FightGoal { fight_id, goal, done: 1, of: 1 })?;
        if !result.changed {
            return Ok(());
        }
        let mut notes = self.progression_extras.achievement_state();
        if notes.counters.insert(HERO_DAY.to_owned(), day) == Some(day) {
            out.replies.push(chat::system("You already won a duel for your side today."));
            return Ok(());
        }
        self.progression_extras.set_achievement_state(notes);
        self.npc_quests = Some(quests);
        self.append_npc_quest_outcome_synced(result, out)?;
        self.sync_client_objectives(out);
        self.achievement_event(side, 1, out);
        Ok(())
    }

    /// The counter of the side this player fights for, by the chest item they wear, in
    /// HeroRealms Month.
    fn hero_side(&self) -> Option<&'static str> {
        if !self.event_running(HERO_MONTH) {
            return None;
        }
        let profile = self.profiles.as_ref()?.active();
        self.inventory.equipped_passives(profile, self.job_level(profile)).find_map(|worn| match worn {
            (3, GLEAM_STRENGTH) => Some("pvp_duel_won_with_gleam"),
            (3, GLOAM_POWER) => Some("pvp_duel_won_with_gloam"),
            _ => None,
        })
    }

    /// (R) The original kept consumables out of a duel in the arena (locale 440029).
    pub(super) fn refuse_items_in_duel(&self) -> Option<Outcome> {
        self.duel_foe()?;
        Some(Outcome {
            replies: vec![crate::abilities::unsupported_cast_failure(), chat::system("You can't use items in a duel.")],
            ..Outcome::default()
        })
    }
}
