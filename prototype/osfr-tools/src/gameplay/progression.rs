//! Progress-driven achievements over authoritative gameplay state.
//!
//! Job rank and completed-quest counters are read from the same saved state the
//! rest of gameplay mutates. Only a counter that actually moved is observed, so
//! an ordinary request or tick emits no progress packet and clones no reward
//! state when nothing was earned. Every transaction that can move a counter
//! settles its achievements here: job XP (`apply_encounter`, mining/harvesting
//! and the derby), quest completion, and the minigame payouts applied by
//! `tick`. The request-only hook left tick and shared-field rewards unnoticed
//! until the next reconnect. Completion is the durable entitlement; claim
//! capacity can delay delivery but cannot erase a one-shot event or fail a
//! shared-field tick.
//!
//! Three kinds of counter feed the rules in `achievements.json` (the key vocabulary is in its
//! `counter_binding_report`):
//! * observed: a value read from saved state (job rank, quests, pets, mounts, recipes, other
//!   achievements), settled by `settle_achievement_counters` around every request and tick;
//! * events: `npc_quest_event` is the one funnel every kill, dungeon win, minigame result, pet
//!   trick and item use already passes through, so `achievement_events_for` turns the same
//!   event into counter increments there;
//!   A card match between two players counts the best of its games (`card_match_over`).
//!   Coins, the store screen, cows and rockets have their own hooks (`achievement_events`);
//! * `waiting:<event>`: raised by a game or hook that does not exist yet; nothing fires them.
use super::*;

/// Session-only achievement state, boxed in `Gameplay` (it is cloned at every staging site).
#[derive(Clone, Debug, Default)]
pub(super) struct AchievementSession {
    /// Actor receiving in-world celebrations; absent during login catch-up.
    pub(super) player: Option<u64>,
    /// The last overworld region the player stood in; 0 before the first classification.
    pub(super) region: u32,
    /// Read owned lots once on entry, then use the committed edit's snapshot.
    house_items_max: u32,
    house_customized: bool,
    /// Dress Up! was visited in this session.
    pub(super) dressed_up: bool,
    /// When this player can tip the next cow or launch the next rocket.
    pub(super) one_shot_after: u64,
    /// Where `region` was classified, so a player standing still costs one comparison.
    at: Option<[f32; 2]>,
}

impl AchievementSession {
    fn observe_lot(&mut self, lot: &crate::housing::LotSnapshot) {
        self.house_items_max = self.house_items_max.max(lot.count);
        self.house_customized |= !lot.surfaces.is_empty();
    }
}

/// AchievementTrophies.txt GAIN_COMPOSITE_ID, keyed by trophy row, not point value.
/// The 40-point row uses the platinum effect too.
fn trophy_effect(trophy: u32) -> Option<i32> {
    match trophy {
        1 | 5 => Some(15895),
        2 | 6 => Some(15896),
        3 | 7 | 10 => Some(15897),
        4 | 8 | 9 => Some(15898),
        _ => None,
    }
}

/// Whether a counter asks for so much in a single card game, not in all of them together.
fn in_one_game(key: &str) -> bool {
    ["tcg_cards_", "tcg_battle_margin", "tcg_game_turns", "tcg_point_margin"].iter().any(|part| key.starts_with(part))
}

/// The achievement number inside a key (`wiki:achievement:097:music-student` -> 97).
fn key_number(key: &str) -> Option<u32> {
    key.split(':').nth(2)?.parse().ok()
}

impl Gameplay {
    pub(crate) fn public_title(&self) -> [u32; 4] {
        self.progression_extras.titles().active_row()
    }

    /// The worn title over the player's own head, to send once the client has finished loading:
    /// it drops 35/40 for an actor it does not hold (`00930ea7`), and reports the load only when
    /// its own actor stands (`00936d00`). `None` without a worn title.
    pub(crate) fn own_title(&self, guid: u64) -> Option<Vec<u8>> {
        let titles = self.progression_extras.titles();
        titles.active().map(|_| titles.actor_update(guid))
    }

    /// `realm titles` and `realm title <name|none>`: the title picker of the client's own window
    /// exists only in its China version, so chat is the way to wear an earned title. `Ok` is the
    /// title id to select (0 takes the title off), `Err` a line for the player.
    pub(super) fn title_command(
        &self,
        inner: &[u8],
        guid: u64,
    ) -> io::Result<Option<Result<u32, String>>> {
        // A chat packet that does not parse is refused by the chat handler, not here.
        let Ok(Some(text)) = crate::chat::request(inner, guid) else {
            return Ok(None);
        };
        let text = text.trim().to_lowercase();
        let wanted = match text.strip_prefix("realm title") {
            Some("" | "s") => "",
            Some(rest) if rest.starts_with(' ') => rest.trim(),
            _ => return Ok(None),
        };
        if wanted == "none" {
            return Ok(Some(Ok(0)));
        }
        let owned: Vec<(u32, &str)> = (self.progression_extras.titles().owned_ids())
            .filter_map(|id| Some((id, self.achievement_bindings.title_name(id)?)))
            .collect();
        if let Some(&(id, _)) = owned.iter().find(|(_, name)| name.to_lowercase() == wanted) {
            return Ok(Some(Ok(id)));
        }
        let names: Vec<&str> = owned.iter().map(|(_, name)| *name).collect();
        Ok(Some(Err(if names.is_empty() {
            "You don't have any titles yet. You can earn them from some achievements, like reaching level 20 in a job.".into()
        } else {
            format!(
                "Your titles: {}. Type realm title and a name to wear one, or realm title none to take it off.",
                names.join(", ")
            )
        })))
    }

    /// The line after a title change.
    pub(super) fn worn_title_line(&self) -> String {
        let worn = self.progression_extras.titles().active();
        match worn.and_then(|id| self.achievement_bindings.title_name(id)) {
            Some(name) => format!("You're now wearing the title {name}."),
            None => "You're not wearing a title anymore.".into(),
        }
    }

    /// Data-bound counter values: one rank counter per unlocked job, the completed regional
    /// story quest total, and every state-derived counter of a rule that is still open.
    pub(super) fn achievement_counters(&self) -> BTreeMap<String, u32> {
        let mut counters = BTreeMap::<String, u32>::new();
        if let Some(profiles) = &self.profiles {
            for &profile in &profiles.state().unlocked {
                if let Some(slug) = self.achievement_bindings.job_slug(profile) {
                    counters.insert(
                        format!("job_rank:{slug}"),
                        profiles.rank(profile).saturating_sub(1),
                    );
                }
            }
        }
        if let Some(quests) = &self.npc_quests {
            // A repeatable quest taken again keeps counting (`QuestState::completed_count`).
            counters.insert(
                "quest_completed_count".into(),
                u32::try_from(quests.state().completed_count()).unwrap_or(1_000_000),
            );
        }
        self.observe_derived_counters(&mut counters);
        counters
    }

    /// Counters computed from saved state for every rule that has not completed yet.
    fn observe_derived_counters(&self, counters: &mut BTreeMap<String, u32>) {
        let state = self.progression_extras.achievement_state_ref();
        let done_numbers: BTreeSet<u32> = state
            .completed
            .iter()
            .filter_map(|key| key_number(key))
            .collect();
        for rule in self.achievement_bindings.rules() {
            if state.completed.contains(&rule.key) || counters.contains_key(&rule.counter_key) {
                continue;
            }
            if let Some(value) = self.derived_counter(&rule.counter_key, &done_numbers) {
                counters.insert(rule.counter_key.clone(), value);
            }
        }
    }

    fn derived_counter(&self, key: &str, done_numbers: &BTreeSet<u32>) -> Option<u32> {
        let (kind, arg) = key.split_once(':').unwrap_or((key, ""));
        match kind {
            "quest_done" => Some(u32::from(
                self.npc_quests.as_ref()?.state().is_done(arg.parse().ok()?),
            )),
            // How many of these quests are done.
            "quests_done_of" => {
                let state = self.npc_quests.as_ref()?.state();
                Some(arg.split('|').filter(|id| id.parse().is_ok_and(|id| state.is_done(id))).count() as u32)
            }
            "quest_repeat_completions" => {
                // One quest, or several counted together (`<id>|<id>`).
                let quests = self.npc_quests.as_ref()?;
                arg.split('|').try_fold(0u32, |sum, id| {
                    let id = id.parse().ok()?;
                    quests.repeat_hours(id)?;
                    Some(sum.saturating_add(quests.state().completions(id)))
                })
            }
            "event_repeat_completions" => {
                let quests = self.npc_quests.as_ref()?;
                Some(
                    quests.event_quests()
                        .filter(|&(id, event)| event == arg && quests.repeat_hours(id).is_some())
                        .map(|(id, _)| quests.state().completions(id))
                        .fold(0u32, u32::saturating_add),
                )
            }
            "event_repeats_each" => {
                // Every daily of the event, each finished at least once.
                let quests = self.npc_quests.as_ref()?;
                let mut dailies = quests
                    .event_quests()
                    .filter(|&(id, event)| event == arg && quests.repeat_hours(id).is_some())
                    .map(|(id, _)| quests.state().completions(id) > 0)
                    .peekable();
                Some(u32::from(dailies.peek().is_some() && dailies.all(|done| done)))
            }
            "style_card_equipped" => Some(u32::from(self.style_cards.has_saved_look())),
            "item_equipped" => {
                let definition: i32 = arg.parse().ok()?;
                let bag = self.inventory.state();
                Some(u32::from(bag.items.iter().any(|item| {
                    item.definition_id == definition && item.spendable() > 0
                        && bag.equipment.iter().any(|worn| worn.item_id == item.id)
                })))
            }
            "house_visited" => Some(u32::from(self.housing.as_ref()?.visiting_foreign_lot())),
            "house_customized" => Some(u32::from(self.achievement_session.house_customized)),
            "house_items_max" => Some(self.achievement_session.house_items_max),
            "completed_of" => Some(
                arg.split('|')
                    .filter_map(|n| n.parse::<u32>().ok())
                    .filter(|n| done_numbers.contains(n))
                    .count() as u32,
            ),
            "job_rank_max" => {
                let profiles = self.profiles.as_ref()?;
                profiles.state().unlocked.iter().map(|&id| profiles.rank(id)).max()
            }
            "opening_complete" => Some(u32::from(self.opening.as_ref()?.complete())),
            // The pet that is out now came from this item.
            "pet_out" => {
                let item: i32 = arg.parse().ok()?;
                let out = self.pets.active_pet_id().and_then(|id| self.pets.pet(id));
                Some(u32::from(out.is_some_and(|pet| pet.adoption_item_definition_id == Some(item))))
            }
            "pets_owned" => Some(u32::try_from(self.pets.pet_count()).unwrap_or(u32::MAX)),
            "mounts_owned" => {
                let mounts = self.mounts.as_ref()?.catalog();
                Some(mounts.owned_mounts(self.inventory.state()).len() as u32)
            }
            "mounts_owned_of" => {
                // The named rides by mount definition id (United We Stand's five combiner rides).
                let wanted: BTreeSet<i32> = arg.split('|').filter_map(|n| n.parse().ok()).collect();
                let mounts = self.mounts.as_ref()?.catalog();
                let owned = mounts
                    .owned_mounts(self.inventory.state())
                    .into_iter()
                    .filter(|m| wanted.contains(&m.id))
                    .count();
                Some(owned as u32)
            }
            "recipes_all" => {
                // (R) Sacred Grove blacksmithing = the original recipe ids below 100; Sunstone
                // Valley = the expansion ids from 169.
                let (job, group) = arg.split_once(':')?;
                let prefix = format!("{job}.");
                let ids: Vec<u32> = self
                    .recipe_catalog
                    .records
                    .iter()
                    .filter(|r| r.key.starts_with(&prefix))
                    .filter_map(|r| r.recipe_id)
                    .filter(|id| match group {
                        "lt100" => *id < 100,
                        "ge100" => *id >= 100,
                        _ => false,
                    })
                    .collect();
                Some(u32::from(
                    !ids.is_empty() && ids.iter().all(|id| self.learned_recipes.contains(id)),
                ))
            }
            _ => None,
        }
    }

    /// Remember the last overworld region the player stood in: a kill inside a battle
    /// instance counts for the region the fight was started from.
    pub(super) fn note_achievement_region(&mut self, character: &CharacterState) {
        self.achievement_session.player = Some(character.guid);
        let at = [character.position[0], character.position[2]];
        if self.achievement_bindings.rules().is_empty() || self.achievement_session.at == Some(at) {
            return;
        }
        let region = self
            .region_table()
            .and_then(|table| table.region_at(character.zone_id, at[0], at[1]));
        if let Some(region) = region {
            self.achievement_session.region = region;
            self.achievement_session.at = Some(at);
        }
    }

    /// 150/4: every live row, before any 150/7 or 150/3 can mean anything to the client.
    pub(super) fn append_achievement_definitions(&mut self, out: &mut Outcome) {
        if self.achievement_bindings.client_rows().is_empty() {
            return;
        }
        let state = self.progression_extras.achievement_state_ref();
        out.replies.push(self.achievement_bindings.initialize_packet(state));
    }

    /// Counter keys of the form `<prefix>:<id>|<id>...` that name this id.
    fn list_keys_for(&self, prefix: &str, id: u32) -> Vec<String> {
        let mut keys: BTreeSet<&str> = BTreeSet::new();
        for rule in self.achievement_bindings.rules() {
            if let Some(list) = rule.counter_key.strip_prefix(prefix) {
                if list.split('|').any(|n| n.parse::<u32>().ok() == Some(id)) {
                    keys.insert(rule.counter_key.as_str());
                }
            }
        }
        keys.into_iter().map(str::to_owned).collect()
    }

    /// A winning minigame settle that carries no result facts (`npc_movie_win`: the
    /// song runs of the Music Stand, cooking, smelting). The result-event path counts the same
    /// win through `MinigameResult`; a settle takes exactly one of the two.
    pub(super) fn achievement_minigame_win(&mut self, minigame_id: u32, out: &mut Outcome) {
        let events = self
            .list_keys_for("minigame_win:", minigame_id)
            .into_iter()
            .map(|key| (key, 1))
            .collect();
        self.apply_achievement_events(events, out);
    }

    /// The counter increments one quest event is worth, read before the quest engine takes it.
    pub(super) fn achievement_events_for(
        &self,
        event: &crate::quest_engine::QuestEvent,
    ) -> Vec<(String, u32)> {
        use crate::quest_engine::{DanceTeam, QuestEvent};
        let rules = self.achievement_bindings.rules();
        let mut out: Vec<(String, u32)> = Vec::new();
        if rules.is_empty() {
            return out;
        }
        let keys_with = |prefix: &str| -> BTreeSet<String> {
            rules
                .iter()
                .filter(|r| r.counter_key.starts_with(prefix))
                .map(|r| r.counter_key.clone())
                .collect()
        };
        match event {
            QuestEvent::CompleteDungeon { encounter_id } => {
                if let Some(dungeon) = self.achievement_bindings.dungeon_for_fight(*encounter_id) {
                    out.push((format!("dungeon_clear:{dungeon}"), 1));
                }
            }
            QuestEvent::Kill { fact } => {
                let Some(name) = self.achievement_bindings.kind_name(fact.kind) else {
                    return out;
                };
                for key in keys_with("kill:") {
                    let mut parts = key.splitn(3, ':').skip(1);
                    let region: u32 = parts
                        .next()
                        .and_then(|r| r.parse().ok())
                        .unwrap_or(u32::MAX);
                    let pattern = parts.next().unwrap_or("");
                    if (region == 0 || region == self.achievement_session.region) && name.contains(pattern)
                    {
                        out.push((key, 1));
                    }
                }
            }
            QuestEvent::MinigameResult {
                minigame_id,
                result,
            } if result.won => {
                out.extend(self.list_keys_for("minigame_win:", *minigame_id).into_iter().map(|k| (k, 1)));
                if self
                    .activities
                    .cards()
                    .is_some_and(|cards| cards.is_duel_row(*minigame_id))
                {
                    out.push(("tcg_win".into(), 1));
                    for key in keys_with("tcg_win_under:") {
                        let limit: Option<u32> = key["tcg_win_under:".len()..].parse().ok();
                        if let (Some(limit), Some(elapsed)) = (limit, result.elapsed_seconds) {
                            if elapsed < limit {
                                out.push((key, 1));
                            }
                        }
                    }
                }
            }
            QuestEvent::PetTrick { .. } => out.push(("pet_trick".into(), 1)),
            QuestEvent::UseItem { quantity, .. } if *quantity > 0 => {
                out.push(("consumable_use".into(), *quantity));
            }
            QuestEvent::JoinDanceOff { team } => out.push((
                match team {
                    DanceTeam::Vampire => "join_dance_team:vampire",
                    DanceTeam::Werewolf => "join_dance_team:werewolf",
                }
                .into(),
                1,
            )),
            _ => {}
        }
        out.retain(|(key, _)| rules.iter().any(|r| &r.counter_key == key));
        out
    }

    /// `kinds_beaten:<name>|<name>`: one step for each of these enemies at its first defeat, which
    /// stays in the save as the note `beaten:<name>`.
    pub(super) fn first_defeats(&mut self, event: &crate::quest_engine::QuestEvent) -> Vec<(String, u32)> {
        let crate::quest_engine::QuestEvent::Kill { fact } = event else { return Vec::new() };
        let Some(name) = self.achievement_bindings.kind_name(fact.kind) else { return Vec::new() };
        let state = self.progression_extras.achievement_state_ref();
        let note = format!("beaten:{name}");
        if state.counters.contains_key(&note) {
            return Vec::new();
        }
        let steps: Vec<_> = (self.achievement_bindings.rules().iter())
            .filter(|rule| !state.completed.contains(&rule.key))
            .filter(|rule| {
                let kinds = rule.counter_key.strip_prefix("kinds_beaten:");
                kinds.is_some_and(|kinds| kinds.split('|').any(|kind| kind == name))
            })
            .map(|rule| (rule.counter_key.clone(), 1))
            .collect();
        if !steps.is_empty() {
            let mut state = state.clone();
            state.counters.insert(note, 1);
            self.progression_extras.set_achievement_state(state);
        }
        steps
    }

    /// Add event increments to every bound rule. Bad amounts are logged and
    /// never fail the transaction that raised the event.
    pub(super) fn apply_achievement_events(
        &mut self,
        events: Vec<(String, u32)>,
        out: &mut Outcome,
    ) {
        if events.is_empty() {
            return;
        }
        if let Err(error) = self.try_apply_achievement_events(events, out) {
            eprintln!("achievement: event deferred: {error}");
        }
    }

    fn try_apply_achievement_events(
        &mut self,
        events: Vec<(String, u32)>,
        out: &mut Outcome,
    ) -> io::Result<()> {
        let rewards = self.reward_snapshot();
        let mut achievements = crate::progression_extras::AchievementProgression::new(
            self.achievement_bindings.rules().to_vec(),
            self.progression_extras.achievement_state(),
        )?;
        let mut packets = Vec::new();
        let mut completed = Vec::new();
        for (key, amount) in events {
            let transition = if in_one_game(&key) {
                achievements.best(&key, amount, &rewards)?
            } else {
                achievements.on_event(&key, amount, &rewards)?
            };
            packets.extend(transition.packets);
            if !transition.newly_completed.is_empty() {
                packets.extend(transition.reward_packets);
                completed.extend(transition.newly_completed);
            }
        }
        if completed.is_empty() {
            // Progress only: keep the counters and tell the client; nothing is awarded.
            if achievements.state() != self.progression_extras.achievement_state_ref() {
                self.progression_extras.set_achievement_state(achievements.into_state());
                out.replies.extend(packets);
                out.changed = true;
            }
            return Ok(());
        }
        self.commit_achievements(achievements, packets, &completed, out);
        // Another achievement may be the sum of the ones just completed.
        self.sync_achievement_progress(out, None)
    }

    /// A67: the finish time belongs to the completion, not to a later claim.
    fn commit_achievements(
        &mut self,
        achievements: crate::progression_extras::AchievementProgression,
        packets: Vec<Vec<u8>>,
        completed: &[String],
        out: &mut Outcome,
    ) {
        let mut state = achievements.into_state();
        let now = current_unix_seconds();
        for key in completed {
            state.finished.entry(key.clone()).or_insert(now);
        }
        self.progression_extras.set_achievement_state(state);
        out.replies.extend(packets);
        let had: BTreeSet<u32> = self.progression_extras.titles().owned_ids().collect();
        self.progression_extras
            .settle_achievement_rewards(&self.achievement_bindings, &mut out.replies);
        for id in self.progression_extras.titles().owned_ids().filter(|id| !had.contains(id)) {
            if let Some(name) = self.achievement_bindings.title_name(id) {
                out.replies.push(crate::chat::system(&format!(
                    "You earned the title {name}. Type realm title {name} to wear it."
                )));
            }
        }
        // 150/3 plays the emote, not the trophy. Sanctuary AchievementManager.Record
        // sends 35/16 to the earner and observers a second later (-zp-94_-ImE 1333s).
        if let Some(guid) = self.achievement_session.player {
            for row in self.achievement_bindings.client_rows() {
                if completed.contains(&row.key)
                    && let Some(id) = trophy_effect(row.trophy_id)
                {
                    // 00931d02: zero XYZ binds to the actor. A world point bypasses
                    // the trophy emitter's HEAD_FX attachment (21300–21303).
                    let burst = crate::abilities::effect_packets::encode_delayed_composite_effect(
                        guid, id, [0.; 3], 1000,
                    );
                    out.nearby.push(burst.clone());
                    out.replies.push(burst);
                }
            }
        }
        out.changed = true;
    }

    /// Observe authoritative persisted progress. A partial observation alone
    /// does not force a save or emit packets, including during a shared tick.
    pub(super) fn sync_achievement_progress(
        &mut self,
        out: &mut Outcome,
        only: Option<&BTreeSet<String>>,
    ) -> io::Result<()> {
        if self.achievement_bindings.rules().is_empty() {
            return Ok(());
        }
        // A completion can finish a sum of achievements (`completed_of`): look again, with every
        // counter, until a pass completes nothing.
        let mut only = only;
        for _ in 0..4 {
            match self.try_sync_achievement_progress(out, only) {
                Ok(true) => only = None,
                Ok(false) => break,
                Err(error) => {
                    eprintln!("achievement: settlement deferred: {error}");
                    break;
                }
            }
        }
        Ok(())
    }

    /// One observation pass; `true` when it completed an achievement.
    fn try_sync_achievement_progress(
        &mut self,
        out: &mut Outcome,
        only: Option<&BTreeSet<String>>,
    ) -> io::Result<bool> {
        let counters = self.achievement_counters();
        let rewards = self.reward_snapshot();
        let before = self.progression_extras.achievement_state();
        let mut achievements = crate::progression_extras::AchievementProgression::new(
            self.achievement_bindings.rules().to_vec(),
            before,
        )?;
        let mut packets = Vec::new();
        let mut completed = Vec::new();
        for (counter, value) in counters {
            if only.is_some_and(|keys| !keys.contains(&counter)) {
                continue;
            }
            let transition = achievements.observe(&counter, value, &rewards)?;
            if !transition.newly_completed.is_empty() {
                packets.extend(transition.packets);
                packets.extend(transition.reward_packets);
                completed.extend(transition.newly_completed);
            }
        }
        if completed.is_empty() {
            self.progression_extras.set_achievement_state(achievements.into_state());
            return Ok(false);
        }
        self.commit_achievements(achievements, packets, &completed, out);
        Ok(true)
    }

    /// World entry: catch up on anything earned while no transaction watched (a pet or ride
    /// granted by a path that does not settle). The packets go out now and the state saves with
    /// the next change or the logout save; a login alone never forces a save, so a replayed or
    /// refused request after reconnecting still changes nothing persisted.
    pub(super) fn sync_achievement_at_login(&mut self, out: &mut Outcome) -> io::Result<()> {
        let changed = out.changed;
        for lot in self.own_house_lots() {
            self.achievement_session.observe_lot(&lot);
        }
        self.progression_extras
            .settle_achievement_rewards(&self.achievement_bindings, &mut out.replies);
        self.sync_achievement_progress(out, None)?;
        let titles = self.progression_extras.titles();
        if !titles.is_empty() {
            out.replies.push(titles.update_all_packet()?);
        }
        out.changed = changed;
        Ok(())
    }

    /// Compare the counters with a snapshot taken before one authoritative
    /// transaction and observe only the ones that moved. A transaction that
    /// changed nothing relevant does no achievement work.
    pub(super) fn settle_achievement_counters(
        &mut self,
        before: &BTreeMap<String, u32>,
        out: &mut Outcome,
    ) -> io::Result<()> {
        if let Some(edit) = &out.house_broadcast
            && self.achievement_session.player == Some(edit.lot.owner_guid)
        {
            self.achievement_session.observe_lot(&edit.lot);
        }
        let moved: BTreeSet<String> = self
            .achievement_counters()
            .into_iter()
            .filter(|(key, value)| before.get(key) != Some(value))
            .map(|(key, _)| key)
            .collect();
        if !moved.is_empty() {
            self.sync_achievement_progress(out, Some(&moved))?;
        }
        Ok(())
    }
}

/// The funnel and the derived counters, walked on a real `Gameplay` with the shipped
/// `achievements.json` (the bundled content set is the fallback of `AchievementBindings::load`).
#[cfg(test)]
mod tests {
    use super::super::t013_objective_events::game;
    use super::*;
    use crate::encounter::{KillFact, Rank};
    use crate::quest_engine::{MinigameResult, QuestEvent};

    fn done(game: &Gameplay, number: u32) -> bool {
        game.progression_extras
            .achievement_state_ref()
            .completed
            .iter()
            .any(|key| key_number(key) == Some(number))
    }

    fn kill(kind: u32) -> QuestEvent {
        QuestEvent::Kill {
            fact: KillFact {
                kind,
                guid: 1,
                rank: Rank::Normal,
                tags: Vec::new(),
                zone: 0,
                area: None,
                fight: None,
                solo: true,
                job: 43,
                ability: None,
                item: None,
            },
        }
    }

    fn win(id: u32) -> QuestEvent {
        QuestEvent::MinigameResult {
            minigame_id: id,
            result: MinigameResult {
                won: true,
                elapsed_seconds: Some(100),
                score: None,
                placement: None,
                knocked_out: false,
            },
        }
    }

    #[test]
    fn kills_count_in_the_region_the_player_stood_in() {
        let mut game = game();
        let mut out = Outcome::default();
        const THUGAWUG: u32 = 4115;
        game.achievement_session.region = 8; // Snowhill: not Arrested Development's Southern Wilds
        for _ in 0..5 {
            game.npc_quest_event(kill(THUGAWUG), &mut out).unwrap();
        }
        assert!(!done(&game, 179));
        game.achievement_session.region = 1;
        for _ in 0..5 {
            game.npc_quest_event(kill(THUGAWUG), &mut out).unwrap();
        }
        assert!(done(&game, 179), "Arrested Development I after 5 kills");
        assert!(!done(&game, 180), "II needs 50");
    }

    #[test]
    fn an_enemy_that_exists_only_in_a_fight_file_counts_for_its_region() {
        // Sweetwater Climb (fight 14029) is the only Wugachug bixie fight.
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("data/content/fights/14029.json");
        let fight: serde_json::Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        let kind = fight["kinds"]
            .as_object()
            .unwrap()
            .values()
            .find(|k| k["name"].as_str().is_some_and(|n| n.to_lowercase().contains("bixie")))
            .and_then(|k| k["definition_id"].as_u64())
            .expect("a bixie kind in the fight") as u32;
        let mut game = game();
        let mut out = Outcome::default();
        game.achievement_session.region = 9; // Wugachug
        for _ in 0..5 {
            game.npc_quest_event(kill(kind), &mut out).unwrap();
        }
        assert!(done(&game, 191), "Bugging Out I");
    }

    #[test]
    fn a_dungeon_win_clears_the_dungeon_its_fight_belongs_to() {
        let mut game = game();
        let mut out = Outcome::default();
        // 13003 is the Bixie Hive goal fight in dungeons/bixie_hive.json.
        game.npc_quest_event(QuestEvent::CompleteDungeon { encounter_id: 13003 }, &mut out)
            .unwrap();
        assert!(done(&game, 106));
        assert!(!done(&game, 107));
        assert!(!done(&game, 126));
        game.npc_quest_event(QuestEvent::CompleteDungeon { encounter_id: 14042 }, &mut out)
            .unwrap();
        assert!(done(&game, 126), "The Snarling Hedges");
    }

    #[test]
    fn sheep_watch_trophy_precedes_the_legacy_battle_payout_and_never_repeats() {
        use crate::encounter::FightFact;

        let mut game = game();
        let player = CharacterState {
            guid: 77,
            zone_id: 1238,
            position: [384., -57., 546.],
            rotation: [0., 0., 1.],
        };
        game.note_achievement_region(&player);
        let mut deliver = |fact| {
            let mut out = Outcome::default();
            game.credit_combat(vec![], vec![], None, vec![], vec![fact], &mut out).unwrap();
            out.replies.retain(|p| p.starts_with(&[150, 0, 3, 0, 0, 0]) || p.starts_with(&[35, 0, 16, 0]));
            (out.replies, out.nearby)
        };
        let clear = FightFact::Cleared { fight: 13041 };
        let (packets, nearby) = deliver(clear.clone());
        assert_eq!(packets.len(), 2);
        assert_eq!(&packets[0][6..10], &1090519149_u32.to_le_bytes());
        let burst = &packets[1];
        assert_eq!(&burst[4..12], &player.guid.to_le_bytes());
        assert_eq!(&burst[20..24], &15895_i32.to_le_bytes());
        assert_eq!(&burst[24..32], &1000_u64.to_le_bytes(), "a second later, for its own time");
        assert_eq!(&burst[32..44], &[0; 12], "bind the trophy to the player's head, not the floor");
        assert_eq!(nearby, packets[1..]);
        for fact in [FightFact::Won { fight: 12350 }, clear] {
            let (packets, nearby) = deliver(fact);
            assert!(packets.is_empty() && nearby.is_empty());
        }
        assert!(done(&game, 109));
        assert!(!done(&game, 145), "no full-group trophy for a solo clear");
    }

    #[test]
    fn minigame_wins_complete_their_rows_and_the_sum_row_follows() {
        let mut game = game();
        let mut out = Outcome::default();
        // A loss counts nothing.
        let loss = QuestEvent::MinigameResult {
            minigame_id: 201,
            result: MinigameResult {
                won: false,
                elapsed_seconds: None,
                score: None,
                placement: None,
                knocked_out: false,
            },
        };
        game.npc_quest_event(loss, &mut out).unwrap();
        assert!(!done(&game, 97));
        for id in 201..=205 {
            game.npc_quest_event(win(id), &mut out).unwrap();
        }
        // Checkers (game 21) and a chess row (20) raise the result event.
        game.npc_quest_event(win(21), &mut out).unwrap();
        game.npc_quest_event(win(20), &mut out).unwrap();
        assert!(done(&game, 104), "Checkers Boss");
        assert!(done(&game, 105), "Chess Master");
        for number in 97..=101 {
            assert!(done(&game, number), "Feeling the Beat row {number}");
        }
        assert!(done(&game, 102), "Maestro: all five songs");
    }

    #[test]
    fn pet_tricks_advance_only_their_own_thresholds() {
        let mut game = game();
        let mut out = Outcome::default();
        game.npc_quest_event(QuestEvent::PetTrick { trick_id: 1 }, &mut out)
            .unwrap();
        assert!(done(&game, 254) && !done(&game, 255));
        for _ in 1..15 {
            game.npc_quest_event(QuestEvent::PetTrick { trick_id: 1 }, &mut out)
                .unwrap();
        }
        assert!(done(&game, 255) && !done(&game, 256));
        assert_eq!(game.progression_extras.pending_count(), 0);
    }

    #[test]
    fn repeat_turnins_count_across_reconnect_without_reissuing_claims() {
        use crate::quest_engine::{CharacterEligibility, QuestEngine, QuestRepeat};

        let mut game = game();
        let content = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/content");
        let load = |saved| {
            QuestEngine::from_split_content(&content, 1, CharacterEligibility::default(), saved)
                .unwrap()
        };
        let mut saved = load(None).state().clone();
        saved.repeats.insert(3954720, QuestRepeat { last: 1, times: 19 });
        saved.repeats.insert(3955888, QuestRepeat { last: 1, times: 29 });
        saved.repeats.insert(3957176, QuestRepeat { last: 1, times: 70 });
        game.npc_quests = Some(load(Some(saved.clone())));
        game.sync_achievement_at_login(&mut Outcome::default()).unwrap();
        assert!(done(&game, 312) && done(&game, 1074));
        assert!(!done(&game, 313) && !done(&game, 1075) && !done(&game, 1077));
        let before = game.achievement_counters();
        saved.repeats.insert(3954720, QuestRepeat { last: 2, times: 20 });
        saved.repeats.insert(3955888, QuestRepeat { last: 2, times: 30 });
        game.npc_quests = Some(load(Some(saved)));
        let mut out = Outcome::default();
        game.settle_achievement_counters(&before, &mut out).unwrap();
        assert!(out.changed && done(&game, 313) && done(&game, 1075) && done(&game, 1077));
        assert_eq!(game.progression_extras.pending_count(), 2);
        let saved = game.progression_extras.state();
        game.progression_extras =
            crate::progression_extras::ProgressionExtras::load(Some(saved.clone())).unwrap();
        let mut login = Outcome::default();
        game.sync_achievement_at_login(&mut login).unwrap();
        assert_eq!(game.progression_extras.state(), saved);
        assert!(!login.replies.iter().any(|p| p.starts_with(&[150, 0, 3, 0])));
    }

    /// The Southern Wilds and Seaside rows opened after the quests: who finished them before gets
    /// the rows at the next login, once.
    #[test]
    fn quests_finished_before_their_achievement_opened_count_at_login() {
        use crate::quest_engine::{CharacterEligibility, QuestEngine, QuestProgress, QuestStatus};

        let mut game = game();
        let content = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/content");
        let load = |saved| {
            QuestEngine::from_split_content(&content, 1, CharacterEligibility::default(), saved).unwrap()
        };
        let mut saved = load(None).state().clone();
        let books = [(1005, 3_958_791..=3_958_814), (1042, 3_958_727..=3_958_737)];
        for id in books.iter().flat_map(|(_, quests)| quests.clone().skip(1)) {
            saved.quests.insert(id, QuestProgress { status: QuestStatus::Completed, counts: Vec::new() });
        }
        game.npc_quests = Some(load(Some(saved.clone())));
        game.sync_achievement_at_login(&mut Outcome::default()).unwrap();
        for number in [244, 245, 246, 247, 1004, 1041] {
            assert!(done(&game, number), "row {number}");
        }
        for (book, quests) in books {
            assert!(!done(&game, book), "book {book} misses one quest");
            saved.quests.insert(*quests.start(), QuestProgress { status: QuestStatus::Completed, counts: Vec::new() });
            game.npc_quests = Some(load(Some(saved.clone())));
            game.sync_achievement_at_login(&mut Outcome::default()).unwrap();
            assert!(done(&game, book), "book {book}");
        }
        let mut again = Outcome::default();
        game.sync_achievement_at_login(&mut again).unwrap();
        assert!(!again.replies.iter().any(|p| p.starts_with(&[150, 0, 3, 0])));
    }

    /// One Down needs any of the Three, Three Less all of them: the same one twice is one step, and
    /// a reload forgets none.
    #[test]
    fn the_three_count_once_each() {
        const THREE: [u32; 3] = [930_041, 930_042, 930_085];
        let mut game = game();
        let beat = |game: &mut Gameplay, kind| {
            game.npc_quest_event(kill(kind), &mut Outcome::default()).unwrap();
        };
        assert!(!done(&game, 300));
        beat(&mut game, THREE[0]);
        assert!(done(&game, 300), "One Down");
        beat(&mut game, THREE[0]);
        beat(&mut game, THREE[1]);
        beat(&mut game, THREE[1]);
        assert!(!done(&game, 301), "two of the three");
        let saved = game.progression_extras.state();
        game.progression_extras =
            crate::progression_extras::ProgressionExtras::load(Some(saved)).unwrap();
        beat(&mut game, THREE[0]);
        assert!(!done(&game, 301), "still two of the three after a reload");
        beat(&mut game, THREE[2]);
        assert!(done(&game, 301), "Three Less");
    }

    /// Sticker Fever I and A True Hero opened after their quests: nine stickers or three books are
    /// not enough, the next one is, and who has them already gets the row at login, once.
    #[test]
    fn ten_sticker_quests_and_four_story_books_count_at_login() {
        use crate::quest_engine::{CharacterEligibility, QuestEngine, QuestProgress, QuestStatus};

        let mut game = game();
        let content = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/content");
        let load = |saved| {
            QuestEngine::from_split_content(&content, 1, CharacterEligibility::default(), saved).unwrap()
        };
        let mut saved = load(None).state().clone();
        let mut finish = |game: &mut Gameplay, quests: &[u32]| {
            for id in quests {
                saved.quests.insert(*id, QuestProgress { status: QuestStatus::Completed, counts: Vec::new() });
            }
            game.npc_quests = Some(load(Some(saved.clone())));
            game.sync_achievement_at_login(&mut Outcome::default()).unwrap();
        };
        finish(&mut game, &[2568, 2569, 2570, 2571, 2572, 2573, 2574, 2575, 2587]);
        assert!(!done(&game, 1018), "nine stickers");
        finish(&mut game, &[3_000_016]);
        assert!(done(&game, 1018), "ten stickers");

        let books: Vec<u32> = (3_958_791..=3_958_814).chain(3_958_727..=3_958_737).collect();
        finish(&mut game, &books);
        finish(&mut game, &[3_958_749]);
        assert!(done(&game, 1005) && done(&game, 1042) && done(&game, 1021));
        assert!(!done(&game, 234), "the tutorial is missing");
        let mut state = game.progression_extras.achievement_state();
        let tutorial = (game.achievement_bindings.rules().iter())
            .find(|rule| key_number(&rule.key) == Some(243))
            .unwrap();
        state.completed.insert(tutorial.key.clone());
        game.progression_extras.set_achievement_state(state);
        finish(&mut game, &[]);
        assert!(done(&game, 234), "all four books");

        let mut again = Outcome::default();
        game.sync_achievement_at_login(&mut again).unwrap();
        assert!(!again.replies.iter().any(|p| p.starts_with(&[150, 0, 3, 0])));
    }

    /// Fortune and Glory: Kara Loft's fourteen riddles come in turn, one for each finished Scrap
    /// Collector, and every chest counts, a riddle's second one too.
    #[test]
    fn twenty_five_lost_treasure_chests_count_and_the_riddles_take_turns() {
        use crate::quest_engine::{CharacterEligibility, OfferBlock, QuestEngine, QuestRepeat};

        const JONES: u64 = 9_500_000_537;
        const SCRAPS: u32 = 3_959_910;
        const HUNTS: std::ops::RangeInclusive<u32> = 3_959_911..=3_959_924;
        let mut game = game();
        let content = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/content");
        let load = |saved| {
            QuestEngine::from_split_content(&content, 1, CharacterEligibility::default(), saved).unwrap()
        };
        let mut saved = load(None).state().clone();
        let turn = |saved: &crate::quest_engine::QuestState| {
            let engine = load(Some(saved.clone()));
            HUNTS.filter(|&id| engine.turn_block(id).is_none()).collect::<Vec<_>>()
        };
        assert!(turn(&saved).is_empty(), "no scraps, no riddle");
        // The first two chests, the end of the first round, the start of the second, the last one.
        for found in [0, 1, 13, 14, 24u32] {
            for (place, id) in (0u32..).zip(HUNTS) {
                let times = found / 14 + u32::from(place < found % 14);
                if times > 0 {
                    saved.repeats.insert(id, QuestRepeat { last: 1, times });
                }
            }
            saved.repeats.insert(SCRAPS, QuestRepeat { last: 1, times: found });
            assert!(turn(&saved).is_empty(), "one riddle for one map, {found} found");
            saved.repeats.insert(SCRAPS, QuestRepeat { last: 1, times: found + 1 });
            assert_eq!(turn(&saved), [HUNTS.start() + found % 14], "{found} found");
        }
        game.npc_quests = Some(load(Some(saved.clone())));
        game.sync_achievement_at_login(&mut Outcome::default()).unwrap();
        assert!(!done(&game, 1063), "twenty-four chests");
        saved.repeats.insert(HUNTS.start() + 10, QuestRepeat { last: 2, times: 2 });
        let engine = load(Some(saved.clone()));
        assert_eq!(engine.offer_block(SCRAPS, JONES), Some(OfferBlock::LiveEventOff), "outside the month");
        game.npc_quests = Some(engine);
        game.sync_achievement_at_login(&mut Outcome::default()).unwrap();
        assert!(done(&game, 1063), "twenty-five chests");

        // A release that does not know the quests keeps the trophy, and it is not paid again here.
        let kept = game.progression_extras.state();
        game.progression_extras =
            crate::progression_extras::ProgressionExtras::load(Some(kept)).unwrap();
        for quests in [None, Some(saved)] {
            game.npc_quests = Some(load(quests));
            let mut again = Outcome::default();
            game.sync_achievement_at_login(&mut again).unwrap();
            assert!(done(&game, 1063));
            assert!(!again.replies.iter().any(|p| p.starts_with(&[150, 0, 3, 0])));
        }
    }

    /// Scrap Collector counts any won fight, three of them.
    #[test]
    fn any_won_fight_gives_a_map_scrap() {
        use crate::quest_engine::{CharacterEligibility, QuestEngine, QuestProgress, QuestStatus};

        const SCRAPS: u32 = 3_959_910;
        let content = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/content");
        let load = |saved| {
            QuestEngine::from_split_content(&content, 1, CharacterEligibility::default(), saved).unwrap()
        };
        let mut saved = load(None).state().clone();
        saved.quests.insert(SCRAPS, QuestProgress { status: QuestStatus::Active, counts: vec![0, 0, 0] });
        let mut engine = load(Some(saved));
        for (won, fight) in [13_003, 930_041, 13_003].into_iter().enumerate() {
            assert_eq!(engine.state().quests[&SCRAPS].counts[0], won as u32);
            assert!(engine.on_event(QuestEvent::CompleteDungeon { encounter_id: fight }).unwrap().changed);
        }
        assert_eq!(engine.state().quests[&SCRAPS].counts[0], 3);
        assert!(!engine.on_event(QuestEvent::CompleteDungeon { encounter_id: 13_003 }).unwrap().changed);
    }

    /// Choosing Sides takes a duel from the day's region only, and one a day: giving the quest up
    /// and taking it again wins nothing more.
    #[test]
    fn a_duel_counts_for_the_region_it_began_in_and_once_a_day() {
        use crate::quest_engine::{CharacterEligibility, QuestEngine, QuestProgress, QuestStatus};

        const SNOWHILL: u32 = 3_959_930;
        const GLEAM: &str = "pvp_duel_won_with_gleam";
        let content = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/content");
        let load = |saved| {
            QuestEngine::from_split_content(&content, 1, CharacterEligibility::default(), saved).unwrap()
        };
        let mut saved = load(None).state().clone();
        saved.quests.insert(SNOWHILL, QuestProgress { status: QuestStatus::Active, counts: vec![0, 0] });
        let taken = load(Some(saved));
        let mut game = game();
        let duel = |game: &mut Gameplay, region: u32, day: u32| {
            game.achievement_session.region = region;
            game.count_side_win(GLEAM, 13_900, day, &mut Outcome::default()).unwrap();
            let goal = game.npc_quests.as_ref().unwrap().state().quests[&SNOWHILL].counts[0];
            let counters = &game.progression_extras.achievement_state_ref().counters;
            (goal, counters.iter().find(|(key, _)| key_number(key) == Some(315)).map_or(0, |(_, wins)| *wins))
        };
        game.npc_quests = Some(taken.clone());
        assert_eq!(duel(&mut game, 2, 20_000), (0, 0), "Blackspore");
        assert_eq!(duel(&mut game, 8, 20_000), (1, 1), "Snowhill");
        game.npc_quests.as_mut().unwrap().abandon(SNOWHILL);
        game.npc_quests = Some(taken);
        assert_eq!(duel(&mut game, 8, 20_000), (0, 1), "taken again on the same day");
        assert_eq!(duel(&mut game, 8, 20_001), (1, 2), "the next day");
    }
}
