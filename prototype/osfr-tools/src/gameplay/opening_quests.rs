//! Opening quest commands and payout into inventory and the NPC journal.

use super::npc::{DISMISS_QUEST_26_29, patch_npc_actor};
use super::*;
use crate::opening::{OpeningJournalEntry, OpeningWindow};
use crate::quest_engine::{encode_quest_reward_bundle, end_screen_packet};
use crate::rewards::{ItemGrant, RewardDisplay, RewardGrant};

/// The job stars each opening quest pays (R).
pub(super) const STARS: u32 = 25;

impl Gameplay {
    pub(super) fn quest_command(&mut self, command: &str, now_ms: u64, out: &mut Outcome) -> io::Result<()> {
        let mut staged = self.quests.clone();
        match staged.handle_command(command, now_ms) {
            Ok(quest) => {
                self.quests = staged;
                self.apply_quest(quest, out)?;
            }
            Err(error) => out
                .replies
                .push(chat::system(&format!("Can't do that yet: {error}"))),
        }
        Ok(())
    }

    pub(super) fn apply_quest(&mut self, quest: QuestOutcome, out: &mut Outcome) -> io::Result<()> {
        out.changed |= quest.changed;
        out.replies.extend(quest.replies);
        out.replies
            .extend(quest.messages.iter().map(|message| chat::system(message)));
        for reward in quest.rewards {
            let mut inventory = self.inventory.clone();
            let mut quests = self.quests.clone();
            let coins = self.payout_boost().coins(reward.coins);
            // A boys' or girls' reward piece goes only to that wearer.
            let mut items = reward.items.clone();
            items.retain(|&(id, _)| inventory.reward_fits_gender(id, self.gender));
            match inventory.grant_bundle(coins, &items) {
                Ok(result) => {
                    if reward.quest_id != 0 {
                        quests.acknowledge_reward(reward.quest_id)?;
                    }
                    self.inventory = inventory;
                    self.inventory.note_earned_coins(coins);
                    self.quests = quests;
                    out.changed |= result.changed;
                    out.replies.extend(result.replies);
                    for (item_id, quantity) in items.iter().copied().filter(|(_, n)| *n > 0) {
                        self.npc_quest_event(
                            crate::quest_engine::QuestEvent::CollectItem {
                                item_id,
                                quantity: quantity.min(1_000_000),
                            },
                            out,
                        )?;
                    }
                }
                Err(error) => out.replies.push(chat::system(&format!(
                    "Can't collect this reward yet: {error}. It's still waiting for you."
                ))),
            }
        }
        Ok(())
    }

    /// The offer or end screen of an opening quest, as the regional quests send theirs.
    pub(super) fn opening_window_packet(&self, window: &OpeningWindow, player_guid: u64) -> io::Result<Vec<u8>> {
        let name_id = window.title_id;
        let items: Vec<_> = (window.reward.items.iter())
            .map(|&(definition_id, count)| ItemGrant { definition_id, count })
            .collect();
        let rows = self.item_rows(&items);
        let reward = RewardGrant {
            coins: window.reward.coins,
            items,
            job_xp: BTreeMap::from([(self.profiles()?.active(), STARS)]),
            sc: 0,
            display: RewardDisplay {
                source_guid: window.actor,
                player_guid,
                reward_kind: 0,
                icon_id: 0,
                name_id: i32::try_from(name_id).unwrap_or(0),
                rows,
            },
        };
        if window.ends {
            return end_screen_packet(window.quest_id, window.actor, window.text_id, &reward);
        }
        let mut offer = npc_interaction::encode_quest_offer_49_1(&npc_interaction::QuestOfferPacket49_1 {
            quest_id: window.quest_id,
            intro_text_string_id: window.text_id,
            field_2: name_id,
            name_string_id: name_id,
            description_string_id: window.description_id,
            field_5: name_id,
            members_only: false,
            reward_bundle_body: encode_quest_reward_bundle(&reward)?,
            trailing_dwords: [0; 2],
            trailing_float_bits: 0,
            trailing_flags: [false; 2],
        })
        .map_err(|_| invalid("an opening quest's offer could not be encoded"))?;
        patch_npc_actor(&mut offer, window.actor);
        Ok(offer)
    }

    /// The dungeon this giver's quest leads into now.
    pub(super) fn pending_opening_cave(&self, giver: u64) -> Option<u32> {
        let opening = self.opening.as_ref()?;
        let stage = opening.active_stage().filter(|stage| stage.giver_guid == giver)?;
        let progress = opening.state().stages.get(&stage.id).filter(|p| p.accepted)?;
        let goals = stage.objectives.iter().zip(&progress.counts);
        goals.filter(|(goal, count)| **count < goal.required).find_map(|(goal, _)| match goal.trigger {
            OpeningTrigger::DungeonCompleted { encounter_id } => Some(encounter_id),
            _ => None,
        })
    }

    /// (R) What the open goal of this giver's quest needs and the player no longer has: what the
    /// recipe uses, or the piece to wear. Nothing once the giver has replaced it since the login.
    pub(super) fn opening_missing(&self, giver: u64) -> Option<(u32, Vec<(i32, u32)>)> {
        let opening = self.opening.as_ref()?;
        let stage = opening.active_stage().filter(|stage| stage.giver_guid == giver)?;
        let progress = opening.state().stages.get(&stage.id).filter(|p| p.accepted)?;
        let mut goals = stage.objectives.iter().zip(&progress.counts);
        let (goal, _) = goals.find(|(goal, count)| **count < goal.required)?;
        let needs = match goal.trigger {
            OpeningTrigger::Craft { recipe_id: 2001 } => self.cooking.as_ref().map(|c| c.opening_requirements().to_vec()),
            OpeningTrigger::Craft { recipe_id: 2002 } => self.smelting.as_ref().map(|s| s.opening_requirements().to_vec()),
            OpeningTrigger::Craft { recipe_id: 2003 } => self.forging.as_ref().map(|f| f.opening_requirements().to_vec()),
            OpeningTrigger::CosmeticEquipped { definition_id } => Some(vec![(definition_id, 1)]),
            _ => None,
        };
        let missing: Vec<_> = (needs?.into_iter())
            .map(|(id, need)| (id, u64::from(need).saturating_sub(self.material_count(id)) as u32))
            .filter(|(_, count)| *count > 0)
            .collect();
        (stage.id != self.resupplied_quest && !missing.is_empty()).then_some((stage.id, missing))
    }

    /// The giver hands it over, once per quest and login, so that nobody can live off selling it.
    pub(super) fn opening_resupply(&mut self, giver: u64, out: &mut Outcome) -> io::Result<()> {
        let Some((quest, missing)) = self.opening_missing(giver) else {
            return Ok(());
        };
        let name = self.opening()?.actors().iter().find(|actor| actor.guid == giver).map(|actor| actor.name.clone());
        self.resupplied_quest = quest;
        self.grant_reward(0, &missing, out)?;
        let name = name.unwrap_or_default();
        out.replies.push(chat::system(&format!("{name} gives you what you're missing.")));
        Ok(())
    }

    /// The answer to an opening quest's window: accept or decline (49/2), or the end screen's
    /// close (49/14), which pays. An answer to no open window changes nothing.
    pub(super) fn answer_opening_window(
        &mut self,
        inner: &[u8],
        character: &CharacterState,
        out: &mut Outcome,
    ) -> io::Result<bool> {
        let Some((quest_id, yes, ends)) = window_answer(inner)? else {
            return Ok(false);
        };
        let window = self.opening()?.window_of(quest_id).filter(|window| window.ends == ends);
        let Some(window) = window.filter(|_| yes && !self.busy_outside_housing()) else {
            return Ok(true);
        };
        // The cave refuses a player who is down; the quest must not be taken without it.
        if !ends && self.encounter()?.player_health().0 == 0 {
            out.replies.push(chat::system("You're knocked out. Get back up first."));
            return Ok(true);
        }
        let result = self.opening_mut()?.on_interaction(window.actor)?;
        self.apply_opening(result, out)?;
        self.opening_equipment_events(out)?;
        self.sync_world_stage(out)?;
        if let Some(id) = self.pending_opening_cave(window.actor) {
            self.enter_opening_cave(id, character, out)?;
        }
        Ok(true)
    }

    /// What follows the journal's own packets: an answered window gives the camera back, and
    /// whoever took a quest back goes straight on with the next, as the regional givers do
    /// (`npc_quest_end_49_14`). The client keeps its bars down after a yes or a closed end screen
    /// until 26/29, so a refused one sends it too.
    pub(super) fn follow_opening_answer(
        &self,
        inner: &[u8],
        before: &[OpeningJournalEntry],
        player_guid: u64,
        out: &mut Outcome,
    ) -> io::Result<()> {
        if !self.direct_quests {
            return Ok(());
        }
        let opening = self.opening()?;
        let answer = window_answer(inner)?;
        if answer.is_some() {
            out.replies.push(END_DIALOG_26_4.to_vec());
        }
        let after = opening.journal_entries();
        let handed_in = after.iter().zip(before).find(|(now, then)| now.rewarded && !then.rewarded);
        let next = handed_in
            .and_then(|(now, _)| opening.stages().iter().find(|stage| stage.id == now.quest_id))
            .and_then(|stage| opening.window(stage.turnin_guid));
        if let Some(offer) = next {
            out.replies.push(self.opening_window_packet(&offer, player_guid)?);
        } else if answer.is_some_and(|(_, yes, _)| yes) {
            out.replies.push(DISMISS_QUEST_26_29.to_vec());
        }
        Ok(())
    }
}

/// `(quest, yes, whether it closes an end screen)`.
fn window_answer(inner: &[u8]) -> io::Result<Option<(u32, bool, bool)>> {
    let malformed = |_| invalid("invalid opening quest reply");
    if inner.starts_with(&[49, 0, 2, 0]) {
        let (id, yes) = npc_interaction::decode_quest_reply_49_2(inner).map_err(malformed)?;
        Ok(Some((id, yes, false)))
    } else if inner.starts_with(&[49, 0, 14, 0]) {
        let id = npc_interaction::decode_quest_end_reply_49_14(inner).map_err(malformed)?;
        Ok(Some((id, true, true)))
    } else {
        Ok(None)
    }
}
