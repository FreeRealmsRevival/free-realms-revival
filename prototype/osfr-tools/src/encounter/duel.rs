//! A duel, as one duelist's engine sees it. Each of the two has a private run, set up like the
//! studio's rehearsal: nothing is saved, nothing is paid, and health, energy, cooldowns and the
//! held power-up come back at its end. The run's one enemy stands in for the other player: it
//! carries that player's guid, is never spawned and never acts, and its health and place are
//! copied from them before every step. So weapons, abilities and critical hits work as in any
//! battle, and the server takes what was hit from the other player (`bin/osfr_gateway/duels.rs`).
use super::director::Rehearsal;
use super::*;

/// The place and the card of a duel (`duels.json`).
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DuelArena {
    /// (R) The run's number on the client; no fight file has it.
    pub encounter_id: u32,
    pub title_id: i32,
    pub description_id: i32,
    pub goal_id: i32,
    pub zone: ZoneTransition,
    /// Where the challenger and the challenged player start; they face each other.
    pub spots: [[f32; 3]; 2],
    /// (R) Share of a hit that counts.
    pub damage_percent: u32,
    /// (R) Share of the healing between fights (`regenerate_health`) that works in a duel.
    #[serde(default)]
    pub rest_percent: u32,
    /// The host's rule, not the file's: see `duel_damage`.
    #[serde(skip)]
    pub even_health: bool,
    /// (R) A stun, a root or a silence lasts this long at most, and after one the player can't
    /// be held again for the pause: nobody is held until they are down.
    pub hold_ms: u32,
    pub hold_pause_ms: u64,
}

impl DuelArena {
    pub(crate) fn validate(&self) -> io::Result<()> {
        validate_zone(&self.zone)?;
        if self.encounter_id == 0 || !self.spots.iter().all(|spot| valid_position(*spot))
            || !(1..=1000).contains(&self.damage_percent)
            || self.rest_percent > 100
            || !(100..=30_000).contains(&self.hold_ms) || self.hold_pause_ms > 60_000
        {
            return Err(invalid("invalid duel arena"));
        }
        Ok(())
    }
}

/// What a duelist's run needs of the other one, fresh before every step.
#[derive(Clone, Debug, PartialEq)]
pub struct Duelist {
    pub guid: u64,
    pub name: String,
    pub level: u32,
    pub position: [f32; 3],
    pub health: u32,
    pub max_health: u32,
    /// The most health by job and level alone.
    pub base_health: u32,
    /// The share of a hit that gets through this player's guards and gear.
    pub mitigation: f32,
}

#[derive(Clone, Debug)]
pub(super) struct Duel {
    foe: Duelist,
    damage_percent: u32,
    rest_percent: u32,
    even_health: bool,
    hold_ms: u32,
    hold_pause_ms: u64,
    /// This player can't be held again before then.
    held_until: u64,
    /// What this player's step put on the other one, for the server to pass on.
    sent: Vec<(String, u32)>,
    /// There is no duel after all: go home on the next step, without results.
    off: bool,
}

impl EncounterEngine {
    fn duel(&self) -> Option<&Duel> {
        self.fight_state.rehearsal.as_ref()?.duel.as_ref()
    }

    /// The other player's guid while this one is in a duel, its results included.
    pub fn duel_foe(&self) -> Option<u64> {
        self.duel().map(|duel| duel.foe.guid)
    }

    pub(super) fn is_duel_foe(&self, guid: u64) -> bool {
        self.duel_foe() == Some(guid)
    }

    /// This player as the other one's opponent.
    pub fn duelist(&self, guid: u64, name: String, position: [f32; 3]) -> Duelist {
        Duelist {
            guid,
            name,
            level: self.job_level.clamp(1, 20),
            position,
            health: self.state.player_health,
            max_health: self.max_health.max(1),
            base_health: self.base_health.max(1),
            mitigation: self.skills.mitigation(),
        }
    }

    /// Start this player's run against `foe` from `spot`. The caller stages it on a copy.
    pub fn begin_duel(
        &mut self,
        arena: &DuelArena,
        spot: usize,
        foe: Duelist,
        home: CharacterState,
        profile: i32,
    ) -> io::Result<EncounterOutcome> {
        self.can_begin(&home)?;
        if self.arena.acting.is_some() || self.shared_sender.is_some() || self.fight_state.rehearsal.is_some()
            || self.fight_state.fights.contains_key(&arena.encounter_id)
        {
            return Err(invalid("a duel can't start here"));
        }
        let (at, towards) = (arena.spots[spot.min(1)], arena.spots[1 - spot.min(1)]);
        let length = distance(at, towards).max(0.01);
        let mut zone = self.fight_state.doors.complete(arena.zone.clone());
        zone.position = at;
        zone.rotation = std::array::from_fn(|i| (towards[i] - at[i]) / length);
        zone.rotation[1] = 0.0;
        validate_zone(&zone)?;
        let stand_in: Actor = serde_json::from_value(serde_json::json!({
            "guid": foe.guid, "definition_id": 0, "model_id": 1, "name_id": 0, "name": foe.name,
            "texture_alias": "", "position": towards, "max_health": foe.max_health, "damage": 0,
            "boss": false, "dormant": true, "level": foe.level,
        }))
        .map_err(|_| invalid("invalid duelist"))?;
        let dungeon = Dungeon {
            id: arena.encounter_id,
            title_id: arena.title_id,
            description_id: arena.description_id,
            objective_id: arena.goal_id,
            completion_only: false,
            icon_id: -1,
            zone,
            guide: None,
            enemies: vec![stand_in],
            reward_coins: 0,
            reward_items: Vec::new(),
            prizes: Vec::new(),
            wheel_coins: 0,
        };
        self.fight_state.rehearsal = Some(Rehearsal {
            dungeon: Arc::new(dungeon),
            fights: self.fight_state.fights.clone(),
            behaviours: self.behaviour_of.clone(),
            brain: self.brain_state.data.clone(),
            held: self.held_power_up.take(),
            checkpoint_boss: None,
            health: self.state.player_health,
            energy: self.energy,
            cooldowns: std::mem::take(&mut self.ability_ready),
            duel: Some(Duel {
                foe,
                damage_percent: arena.damage_percent,
                rest_percent: arena.rest_percent,
                even_health: arena.even_health,
                hold_ms: arena.hold_ms,
                hold_pause_ms: arena.hold_pause_ms,
                held_until: 0,
                sent: Vec::new(),
                off: false,
            }),
        });
        let mut out = self.begin(arena.encounter_id, home, profile)?;
        self.fight_state.guarded_until = 0;
        out.replies.extend(self.heal_full());
        out.feedback = None;
        Ok(out)
    }

    /// Both are there and ready: from now on they can hit each other.
    pub fn duel_go(&mut self, now_ms: u64) -> EncounterOutcome {
        let Some(foe) = self.duel_foe() else { return EncounterOutcome::default() };
        let Some(stand_in) = self.state.active.as_mut().and_then(|a| a.enemies.first_mut()) else {
            return EncounterOutcome::default();
        };
        stand_in.dormant = false;
        self.armed = true;
        self.last_tick = Some(now_ms);
        self.skills.kit.focus = Some(foe);
        EncounterOutcome { replies: instance_relevance(&[foe], false).collect(), ..Default::default() }
    }

    /// The other player as they are now.
    pub fn update_duel_foe(&mut self, foe: Duelist) {
        let Some(duel) = self.fight_state.rehearsal.as_mut().and_then(|r| r.duel.as_mut()) else { return };
        if duel.foe.guid != foe.guid {
            return;
        }
        if let Some(stand_in) = self.state.active.as_mut().and_then(|a| a.enemies.first_mut()) {
            stand_in.position = foe.position;
            stand_in.health = foe.health.min(foe.max_health);
        }
        duel.foe = foe;
    }

    /// The health the stand-in has left after this player's step.
    pub fn duel_foe_health(&self) -> Option<u32> {
        self.duel()?;
        Some(self.state.active.as_ref()?.enemies.first()?.health)
    }

    /// What a hit on `guid` does once the other player's guards count. No sign of level matching
    /// was seen in the original; (R) on a host's `even` each player's strength is measured by
    /// the health of their job and level, so a level 5 and a level 20 meet as equals. What a
    /// player wears stays out of it, or a jewel for more health would weaken its wearer.
    pub(super) fn duel_damage(&self, guid: u64, damage: u32) -> u32 {
        let Some(duel) = self.duel().filter(|duel| duel.foe.guid == guid && damage > 0) else { return damage };
        let even = if duel.even_health { self.even_share(&duel.foe) } else { 1.0 };
        let share = f64::from(duel.damage_percent) / 100.0 * f64::from(duel.foe.mitigation.clamp(0.0, 4.0));
        (f64::from(damage) * even * share).round() as u32
    }

    pub(super) fn even_share(&self, foe: &Duelist) -> f64 {
        f64::from(foe.base_health) / f64::from(self.base_health.max(1))
    }

    /// The share of the healing between fights this player gets now.
    pub(super) fn rest_share(&self) -> f32 {
        self.duel().map_or(1.0, |duel| duel.rest_percent as f32 / 100.0)
    }

    fn duel_mut(&mut self) -> Option<&mut Duel> {
        self.fight_state.rehearsal.as_mut()?.duel.as_mut()
    }

    /// A stun, a poison or a curse on the other player belongs in their own engine.
    pub(super) fn send_to_duel_foe(&mut self, id: &str, ms: u32) -> bool {
        let up = self.enemy(self.duel_foe().unwrap_or(0)).is_some_and(|(_, s)| s.health > 0);
        let Some(duel) = self.duel_mut().filter(|duel| up && duel.sent.len() < 16) else { return false };
        duel.sent.push((id.to_owned(), ms));
        true
    }

    pub fn take_sent_to_duel_foe(&mut self) -> Vec<(String, u32)> {
        self.duel_mut().map(|duel| std::mem::take(&mut duel.sent)).unwrap_or_default()
    }

    /// The other player's stun, poison or curse arrives here.
    pub fn suffer_in_duel(&mut self, id: &str, ms: u32, now_ms: u64) -> EncounterOutcome {
        let mut out = EncounterOutcome::default();
        let me = self.me();
        let Some(row) = self.skills.kit.statuses.row(id).cloned() else { return out };
        let Some(duel) = self.duel_mut() else { return out };
        let mut ms = if ms == 0 { row.default_ms } else { ms };
        if !row.blocks.is_empty() {
            if now_ms < duel.held_until {
                return out;
            }
            ms = ms.min(duel.hold_ms);
            duel.held_until = now_ms.saturating_add(u64::from(ms)).saturating_add(duel.hold_pause_ms);
        }
        self.apply_status(me, id, ms, now_ms, &mut out);
        out
    }

    /// The other one left before anybody was hit: back to where this player was.
    pub fn call_off_duel(&mut self) {
        if let Some(duel) = self.fight_state.rehearsal.as_mut().and_then(|r| r.duel.as_mut()) {
            duel.off = true;
        }
    }

    pub(super) fn duel_is_off(&self) -> bool {
        self.duel().is_some_and(|duel| duel.off)
    }

    /// The duel is over for this player: their results follow.
    pub fn finish_duel(&mut self, won: bool, now_ms: u64) -> EncounterOutcome {
        let mut out = EncounterOutcome::default();
        if self.duel().is_none() {
            return out;
        }
        if won {
            // Counts as the one enemy of the results page.
            if let Some(stand_in) = self.state.active.as_mut().and_then(|a| a.enemies.first_mut()) {
                stand_in.health = 0;
            }
            out = self.finish_shared_win(now_ms);
        } else {
            self.lose_run(now_ms, &mut out);
            self.present_results(now_ms, &mut out);
        }
        out.feedback = None;
        out
    }
}
