//! L930: kart row selection at entry (the derby's `derby_rows.rs`, for the kart race).
//!
//! The row a race runs as is the first open `finish_minigame` objective that names a row the
//! race can run, else the Games window row played, else the gates' default row. The choice reads
//! the saved quest state and the server's row table only, never a client field.
use super::*;

impl Gameplay {
    /// Switches to Kart Driver and enters the track, as the row the player's open objective or
    /// the row `entered` names: the Games window row played, or the speedway of the gate person
    /// `gate`, whose own quests may name a row on another track.
    pub(super) fn begin_kart_row(
        &mut self,
        character: &CharacterState,
        entered: Option<u32>,
        gate: Option<u64>,
    ) -> io::Result<Outcome> {
        let wanted = (self.npc_quests.as_ref())
            .map(crate::quest_engine::QuestEngine::open_finish_minigame_ids)
            .unwrap_or_default();
        let own = (self.npc_quests.as_ref().zip(gate))
            .map(|(quests, npc_id)| quests.open_minigame_ids_given_by(npc_id))
            .unwrap_or_default();
        if let Some(kart) = self.kart_entry.as_mut() {
            kart.choose_gate_row(&wanted, &own, entered);
        }
        self.begin_kart_race(character)
    }
}
