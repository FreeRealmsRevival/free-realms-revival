//! The opening cave as its video shows it (3caQP-As968, 366 to 376 s): the Gloam Overlord's two
//! red lines as the cave opens, Darkthorne's yellow one about five seconds later, and a goal
//! that reads 0/3. Only an encounter with a guide has them; that is the opening cave alone.
use super::*;

/// The Overlord: "Ah, at last. I've found you." and "There is no escaping the Gloam!"
const FOUND_YOU: [i32; 2] = [4419671, 4419672];
/// Darkthorne: "[*target*]! Hold them off! I just need time!"
const HOLD_THEM_OFF: i32 = 4419674;
/// Colours of 15/4 (jump table `00b14f7c`): 1 is 0xFF0000, 2 is 0xFFFF00.
const RED: i32 = 1;
const YELLOW: i32 = 2;
/// (R) Read from video frames five seconds apart.
const CALL_AFTER_MS: u64 = 5_000;

/// The count the player sees: (R) in the cave the three Gloamlings, without the Overlord. The
/// win still needs everyone down (`goal_progress`).
pub(super) fn shown_progress(d: &Dungeon, active: &ActiveEncounter) -> (i32, i32) {
    if d.guide.is_none() || d.enemies.iter().all(|a| a.boss) {
        return goal_progress(d, active);
    }
    let counted = || d.enemies.iter().zip(&active.enemies).filter(|(a, _)| !a.boss);
    (counted().filter(|(_, s)| s.health == 0).count() as i32, counted().count() as i32)
}

impl EncounterEngine {
    /// The scene is up for a new run (a retry too, a reload not).
    pub(super) fn cave_opens(&mut self, now_ms: u64, out: &mut EncounterOutcome) {
        self.cave_call = None;
        let Some(d) = self.dungeon().filter(|d| d.guide.is_some()) else { return };
        let Some(boss) = d.enemies.iter().find(|a| a.boss) else { return };
        out.replies.extend(FOUND_YOU.map(|id| crate::chat::actor_say(boss.guid, id, Some(RED))));
        self.cave_call = Some(now_ms.saturating_add(CALL_AFTER_MS));
    }

    /// Darkthorne's call, once, and only while the fight goes on.
    pub(super) fn cave_calls(&mut self, now_ms: u64, out: &mut EncounterOutcome) {
        if self.cave_call.is_none_or(|at| now_ms < at) {
            return;
        }
        self.cave_call = None;
        let fighting = self.state.active.as_ref().is_some_and(|a| a.phase == EncounterPhase::Fighting);
        if let Some(guide) = self.dungeon().and_then(|d| d.guide.as_ref()).filter(|_| fighting) {
            out.replies.push(crate::chat::actor_say_to(guide.guid, self.solo_guid(), HOLD_THEM_OFF, Some(YELLOW)));
        }
    }
}
