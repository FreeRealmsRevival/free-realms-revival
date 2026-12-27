//! T788: the accepted pet trick feeds the quest engine.
//!
//! The client's `Pet.PerformTrick` (`00c06890`) reaches `DispatchPetActionRecord` (`00b5fb30`),
//! which finds the trick row on the summoned pet and passes its id to
//! `UnlockPetTricksAfterGesture` (`00cc7420`); that function sends 53/7
//! (`sub_B5FF50`) and 53/8 (`sub_B5FFE0`). The server accepts a 53/7 in
//! `pets::tricks::PetService::try_trick`, which sets `PetWire::accepted_trick`; every refusal leaves
//! it `None`. The grade is computed on the client and never sent, so the objective is "the server
//! accepted this trick", never "performed well".
use super::*;

const PET_TRAINER: i32 = 121;

impl Gameplay {
    /// Credit `QuestEvent::PetTrick` for one accepted 53/7, if any. `accepted_trick` is set by the
    /// pet service on acceptance only: an unknown trick, a pet the owner has not summoned, a blocked
    /// pet (a minigame) and a late 53/8 all leave it `None`, so they reach no engine.
    pub(super) fn pet_trick_quest_event(
        &mut self,
        accepted_trick: Option<u32>,
        now_ms: u64,
        out: &mut Outcome,
    ) -> io::Result<()> {
        if let Some(trick_id) = accepted_trick {
            self.npc_quest_event(crate::quest_engine::QuestEvent::PetTrick { trick_id }, out)?;
            let trainer = (self.profiles.as_ref()).is_some_and(|profiles| profiles.active() == PET_TRAINER);
            if trainer && self.pets.trick_earns(now_ms) {
                self.award_job_xp(self.activity_xp(PET_TRAINER, 0), out)?;
            }
        }
        self.pet_care_quest_events(out)
    }

    /// Credit the care the pet service noted since the last request or tick.
    pub(super) fn pet_care_quest_events(&mut self, out: &mut Outcome) -> io::Result<()> {
        for (work, mood) in self.pets.take_care() {
            self.npc_quest_event(crate::quest_engine::QuestEvent::PetCare { work, mood }, out)?;
        }
        Ok(())
    }
}
