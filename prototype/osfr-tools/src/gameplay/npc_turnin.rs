//! Saved turn-in replay: a pending 49/13 end screen is re-sent only in a batch that also
//! carries its opener's 35/2 AddNpc, on both the per-session and shared-field view paths.
use super::*;
use crate::rewards::{ItemGrant, RewardBundleRow};

impl Gameplay {
    /// Reopen a saved pending turn-in only in a batch that also sends its speaker's 35/2
    /// AddNpc. `ShowQuestEndScreen` (0x00A95420) resolves the packet's actor through the
    /// client actor table first and does not retry when it is absent; sending the 49/13
    /// from login synchronization put it before every visibility spawn.
    pub(super) fn append_pending_turnin_screen(
        &self,
        packets: &mut Vec<Vec<u8>>,
    ) -> io::Result<()> {
        let Some(engine) = self.npc_quests.as_ref() else {
            return Ok(());
        };
        let Some(actor_id) = engine.pending_turnin_actor() else {
            return Ok(());
        };
        let Some(quest_id) = engine.state().pending_turnin else {
            return Ok(());
        };
        let Some(runtime_actor) = packets.iter().find_map(|packet| {
            let npc = crate::startup_world::parse_add_npc(packet).ok()?;
            let same_npc = npc.actor_id == actor_id
                || self.content_key_for_turnin(npc.actor_id) == Some(actor_id);
            same_npc.then_some(npc.actor_id)
        }) else {
            return Ok(());
        };
        packets.push(engine.quest_end_packet_with(quest_id, runtime_actor, self.quest_item_rows(quest_id))?);
        Ok(())
    }

    /// The item entries of a quest's offer card and end screen for this wearer.
    pub(super) fn quest_item_rows(&self, quest_id: u32) -> Vec<RewardBundleRow> {
        self.npc_quests.as_ref().map_or_else(Vec::new, |engine| self.item_rows(engine.announced_items(quest_id)))
    }

    /// One entry for each item this player will get: the other gender's piece is not paid, so it is
    /// not shown, and an item the catalogue does not have can't be drawn. A promised item has no
    /// instance yet, so its trailing word is 0 (R).
    pub(super) fn item_rows(&self, items: &[ItemGrant]) -> Vec<RewardBundleRow> {
        (items.iter())
            .filter(|item| self.inventory.reward_fits_gender(item.definition_id, self.gender))
            .filter_map(|item| {
                let look = self.inventory.presentation(item.definition_id).ok()?;
                let count = i32::try_from(item.count).ok().filter(|count| *count > 0)?;
                let look = [0, look.icon_tint, look.icon_id, look.name_id];
                Some(RewardBundleRow::item(item.definition_id, count, look, Some(0)))
            })
            .collect()
    }

    /// Shared-field path: the same saved end screen, but a packet failure is logged for this
    /// viewer instead of faulting the shared tick.
    pub(super) fn append_shared_pending_end_screen(&self, packets: &mut Vec<Vec<u8>>) {
        if let Err(error) = self.append_pending_turnin_screen(packets) {
            npc_event(serde_json::json!({
                "event": "pending_end_screen_refused",
                "reason": error.to_string()
            }));
        }
    }

    /// Runtime-GUID -> content-key map for a saved turn-in opener. The interaction router's
    /// opening-scene exclusion ([`Self::content_npc_key`]) must not apply here:
    /// `pending_turnin_actor` is saved server state naming the NPC the quest engine saw talked
    /// to, which can be a named Talk-objective target or an opening trigger actor (opening
    /// Talk triggers store their scene actor GUID; see `From<OpeningTrigger> for QuestEvent`).
    /// Excluding opening actors here would lose the spawn match for such a saved opener.
    pub(super) fn content_key_for_turnin(&self, runtime_guid: u64) -> Option<u64> {
        self.npc_visibility
            .as_ref()
            .and_then(|visibility| visibility.content_key(runtime_guid))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quest_engine::{QuestProgress, QuestState, QuestStatus};
    use crate::quest_markers::{QuestMarker, marker_for};

    /// The shipped quests, with `quest` done and its end screen open at `speaker`.
    fn at_the_end_screen(quest: u32, speaker: u64) -> Gameplay {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let (content, release) = (root.join("data/content"), root.join("data/release"));
        let mut game = Gameplay::load(&content, None).unwrap();
        game.profiles = Some(Profiles::load(&release, None).unwrap());
        game.profile_content_directory = Some(release);
        let done = QuestProgress { status: QuestStatus::Active, counts: vec![1] };
        game.saved_npc_quests = Some(QuestState {
            version: 1,
            character_id: 1,
            quests: BTreeMap::from([(quest, done)]),
            pending_offer: None,
            pending_turnin: Some(quest),
            pending_turnin_actor: Some(speaker),
            selected_quest_id: None,
            auto_switch_selected: false,
            repeats: Default::default(),
            rescues: Vec::new(),
            provisioned: Default::default(),
            treats: None,
            aside: Default::default(),
            aside_selected: None,
        });
        game.bind_npc_quest_catalogue(&content, 1).unwrap();
        game.open_quests_directly();
        game
    }

    /// Samantha's "Introduce Yourself" ends at Ricky Danger, down the road from her: his own
    /// quest comes next, not one of hers. Both keep their '!', also when his offer is closed.
    #[test]
    fn the_next_offer_comes_from_the_one_who_showed_the_end_screen() {
        const INTRODUCE: u32 = 3_000_021;
        const SAMANTHA: u64 = 9_000_000_189;
        const RICKY: u64 = 9_500_000_254;
        const HIS_NEXT: u32 = 3_000_059;
        let mut game = at_the_end_screen(INTRODUCE, RICKY);
        let character = CharacterState { guid: 1, zone_id: 0, position: [0.0; 3], rotation: [1.0, 0.0, 0.0] };
        let end = [&[49, 0, 14, 0, 0, 0][..], &INTRODUCE.to_le_bytes()].concat();
        let out = game.handle_in_world(&end, &character, 1_000).unwrap();
        let offer = out.replies.iter().find(|p| p.starts_with(&[49, 0, 1, 0])).expect("an offer");
        assert_eq!(offer[6..10], HIS_NEXT.to_le_bytes());
        assert_eq!(offer[offer.len() - 14..offer.len() - 6], RICKY.to_le_bytes());
        let close = [&[49, 0, 2, 0, 0, 0][..], &HIS_NEXT.to_le_bytes(), &[0]].concat();
        game.handle_in_world(&close, &character, 2_000).unwrap();
        let engine = game.npc_quests.as_ref().unwrap();
        for npc in [RICKY, SAMANTHA] {
            assert_eq!(marker_for(engine, npc), Some(QuestMarker::Available), "{npc}");
        }
    }
}
