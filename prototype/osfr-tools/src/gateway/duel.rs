//! One duelist's side of a duel: the server stages these on a clone of the player's gateway.
use super::{Gateway, GatewayOutcome, invalid, wrapped};
use crate::encounter::{DuelArena, Duelist, EncounterEngine, EncounterOutcome};
use crate::gameplay::{NoDuel, Outcome};
use crate::players::ZoneInstance;
use std::io;

impl Gateway {
    /// Whether this loaded session is free to be in a duel.
    pub fn can_duel(&self) -> Result<(), NoDuel> {
        let game = self.gameplay.as_deref().filter(|_| self.loaded);
        game.ok_or(NoDuel::Busy)?.can_duel(&self.state)
    }

    pub fn duelist(&self, name: String) -> Option<Duelist> {
        self.gameplay.as_deref()?.duelist(&self.state, name)
    }

    pub fn duel_foe(&self) -> Option<u64> {
        self.gameplay.as_deref()?.duel_foe()
    }

    pub fn duel_foe_health(&self) -> Option<u32> {
        self.gameplay.as_deref()?.duel_foe_health()
    }

    pub fn update_duel_foe(&mut self, foe: Duelist) {
        if let Some(game) = self.gameplay.as_deref_mut() {
            game.update_duel_foe(foe);
        }
    }

    pub fn take_sent_to_duel_foe(&mut self) -> Vec<(String, u32)> {
        self.gameplay.as_deref_mut().map(|game| game.take_sent_to_duel_foe()).unwrap_or_default()
    }

    pub fn duel_step(&mut self, step: impl FnOnce(&mut EncounterEngine) -> EncounterOutcome) -> io::Result<Outcome> {
        self.gameplay.as_deref_mut().ok_or_else(|| invalid("no gameplay session"))?.duel_step(step)
    }

    pub fn count_duel_win(&mut self) -> io::Result<Outcome> {
        self.gameplay.as_deref_mut().ok_or_else(|| invalid("no gameplay session"))?.count_duel_win()
    }

    pub fn hero_day(&self) -> Option<i64> {
        self.gameplay.as_deref()?.hero_day()
    }

    pub fn count_hero_win(&mut self, first_today: bool) -> io::Result<Outcome> {
        self.gameplay.as_deref_mut().ok_or_else(|| invalid("no gameplay session"))?.count_hero_win(first_today)
    }

    /// Begin the duel against `foe` in the World instance `run`. An error stages nothing.
    pub fn stage_duel(&mut self, arena: &DuelArena, spot: usize, foe: Duelist, run: i32, now_ms: u64) -> io::Result<GatewayOutcome> {
        let mut game = self.gameplay.clone().ok_or_else(|| invalid("no gameplay session"))?;
        let mut result = game.begin_duel(arena, spot, foe, &self.state)?;
        let scene = result.zoning.take().ok_or_else(|| invalid("the duel did not start a scene"))?;
        let target = ZoneInstance::from_world(scene.zone_id, run).map_err(io::Error::other)?;
        let mut outcome = self.stage_instance_transfer(target, scene, now_ms)?;
        self.gameplay = Some(game);
        outcome.replies.splice(0..0, result.replies.iter().map(|reply| wrapped(reply)));
        outcome.gameplay_changed = true;
        Ok(outcome)
    }
}
