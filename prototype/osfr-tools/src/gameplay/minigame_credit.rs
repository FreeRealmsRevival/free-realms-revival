//! (R) T787: one settled server minigame reports its result facts to the quest engine.
//!
//! The id-only `FinishMinigame` event keeps crediting every goal authored without a
//! `require`, exactly as before. `MinigameResult` is the only event a `require` goal
//! matches, so a settle can never count one objective twice.
use super::*;

impl crate::quest_engine::MinigameResult {
    /// (R) T787: a race finished with the server-measured time. It has no score or knock-out
    /// fact; the kart race adds its place (C6, `KartRewardClaim::result`).
    pub(crate) fn finished_at(elapsed_seconds: Option<u32>) -> Self {
        Self {
            won: true,
            elapsed_seconds,
            score: None,
            placement: None,
            knocked_out: false,
        }
    }
}

impl Gameplay {
    /// Keep a won run, or a finished race whatever its place, for the leaderboards. A host without
    /// them never asks, so only a few are kept.
    pub(super) fn note_minigame_result(&mut self, minigame_id: u32, result: crate::quest_engine::MinigameResult) {
        if (result.won || result.placement.is_some()) && self.minigame_results.len() < 16 {
            self.minigame_results.push((minigame_id, result));
        }
    }

    pub fn take_minigame_results(&mut self) -> Vec<(u32, crate::quest_engine::MinigameResult)> {
        std::mem::take(&mut self.minigame_results)
    }

    /// Credit one settle at most once per objective. `result` carries only facts the
    /// server observed; a producer that has none sends the id-only event alone.
    pub(super) fn credit_minigame(
        &mut self,
        minigame_id: u32,
        result: crate::quest_engine::MinigameResult,
        out: &mut Outcome,
    ) -> io::Result<()> {
        self.pet_earn_minigame(minigame_id);
        self.note_minigame_result(minigame_id, result);
        self.npc_quest_event(
            crate::quest_engine::QuestEvent::FinishMinigame { minigame_id },
            out,
        )?;
        self.npc_quest_event(
            crate::quest_engine::QuestEvent::MinigameResult {
                minigame_id,
                result,
            },
            out,
        )
    }
}
