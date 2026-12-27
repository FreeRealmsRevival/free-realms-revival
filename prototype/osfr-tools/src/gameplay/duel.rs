//! A duel, seen by one player's gameplay session.
use super::*;
use crate::encounter::kits::{GLEAM_STRENGTH, GLOAM_POWER};
use crate::encounter::{DuelArena, Duelist};

/// The calendar event in which Gleam Strength and Gloam Power work.
pub(super) const HERO_MONTH: &str = "herorealms";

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
        Ok(out)
    }

    /// A step of the duel that the server takes for this player.
    pub fn duel_step(&mut self, step: impl FnOnce(&mut EncounterEngine) -> EncounterOutcome) -> io::Result<Outcome> {
        let mut out = Outcome::default();
        let result = step(self.encounter_mut()?);
        self.apply_encounter(result, &mut out)?;
        Ok(out)
    }

    /// All that a duel leaves behind: the winner's achievements and, in HeroRealms Month, the
    /// daily quest. `first_today`: the winner's first counted win of the day over this opponent.
    pub fn count_duel_win(&mut self, first_today: bool) -> io::Result<Outcome> {
        let mut out = Outcome::default();
        self.achievement_event("pvp_duel_won", 1, &mut out);
        let Some(side) = self.hero_side() else {
            return Ok(out);
        };
        // (R) Two friends who trade wins get one each a day.
        if first_today {
            self.achievement_event("pvp_duel_won_with_buff", 1, &mut out);
        }
        let Some(fight_id) = self.encounter.as_ref().and_then(|e| Some(e.state().active.as_ref()?.encounter_id)) else {
            return Ok(out);
        };
        // Not `npc_quest_event`: a duel is a rehearsal, which counts for no quest, and a group
        // would share the win.
        if let Some(quests) = self.npc_quests.as_mut() {
            let goal = format!("region-{}", self.achievement_session.region);
            let result = quests.on_event(crate::quest_engine::QuestEvent::FightGoal { fight_id, goal, done: 1, of: 1 })?;
            if result.changed {
                self.append_npc_quest_outcome_synced(result, &mut out)?;
                self.sync_client_objectives(&mut out);
                self.achievement_event(side, 1, &mut out);
            }
        }
        Ok(out)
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
