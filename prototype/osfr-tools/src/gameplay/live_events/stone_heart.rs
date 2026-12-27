//! Stone Heart's rampage in the Festival of Hearts: he paces Merry Vale's main path, a love potion
//! gives love arrows for a while, and each arrow that hits him counts for Bowheart.
//!
//! He is the Stone Heart who stands in the town for the whole festival, not a second one and not an
//! enemy, so no click on him opens a fight. Where he is follows from the clock alone: every player
//! sees him at the same place, and nothing is shared or saved but the hits.
use super::*;
use crate::abilities::effect_packets::{encode_add_composite_effect, encode_remove_composite_effect};
use crate::harvest_nodes::Denied;
use crate::world_events::piece_052 as patrol;

const STONE_HEART: u64 = 9_500_000_426;
/// Global.Text 427137 "Love Potion".
const LOVE_POTION: i32 = 427_137;
/// His visits in `event_calendar.json`.
const RAMPAGE: &str = "rampage";
/// Where he stands (`npcs/merry_vale.json`), and which way he looks there.
const HOME: [f32; 3] = [-1122.69, -39.936, -406.863];
const HOME_FACING: [f32; 3] = [0.419, 0.0, -0.908];
/// One round on the main path: nodes 864, 863, 864 and 865 of `road_graph.json`, and home again.
const ROUND: [[f32; 3]; 7] = [
    HOME,
    [-1119.883, -39.94, -410.608],
    [-1110.821, -39.94, -437.804],
    [-1119.883, -39.94, -410.608],
    [-1116.838, -39.842, -392.25],
    [-1119.883, -39.94, -410.608],
    HOME,
];
/// (R) Whole rounds in one visit, so that he is home when it ends: 2 m/s in 5 minutes.
const ROUNDS: f32 = 6.0;
/// (R) Players this near to his place are sent his steps.
const SEEN_M: f32 = 70.0;
const STEP_MS: u64 = 200;
/// (R) The length of the arrows, the pause between two of them, and the two reaches.
const ARROWS_MS: u64 = 30_000;
const SHOT_MS: u64 = 1_000;
const SHOT_M: f32 = 25.0;
const POTION_M: f32 = 12.0;
/// `com_range_attack_02`, the bow's shot in AnimationGroups.xml.
const SHOOT: i32 = 1102;
/// `PFX_hearts_red_p2p`: hearts that fly from its source to the actor it is on. (R) Their time.
const HEARTS: i32 = 5475;
const HEARTS_MS: u64 = 800;

/// What this session knows of the rampage. Never saved.
#[derive(Clone, Default)]
pub(super) struct Rampage {
    walking: bool,
    step_due: u64,
    arrows_until: u64,
    shot_due: u64,
    /// The hearts still in the air: their tag, and when they end.
    hearts: Option<(i32, u64)>,
}

fn near(a: [f32; 3], b: [f32; 3], reach: f32) -> bool {
    a.iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum::<f32>() <= reach * reach
}

/// Where he is and which way he goes at `progress` (0 to 1) of a visit.
fn on_the_path(progress: f32) -> ([f32; 3], [f32; 3]) {
    let length = |way: &[[f32; 3]]| (way[1][0] - way[0][0]).hypot(way[1][2] - way[0][2]);
    let round: f32 = ROUND.windows(2).map(length).sum();
    let mut left = (progress * ROUNDS).fract() * round;
    for way in ROUND.windows(2) {
        let long = length(way);
        if left <= long {
            let at = std::array::from_fn(|i| way[0][i] + (way[1][i] - way[0][i]) * left / long);
            return (at, [(way[1][0] - way[0][0]) / long, 0.0, (way[1][2] - way[0][2]) / long]);
        }
        left -= long;
    }
    (HOME, HOME_FACING)
}

fn to_all(out: &mut Outcome, packet: Vec<u8>) {
    out.nearby.push(packet.clone());
    out.replies.push(packet);
}

impl Gameplay {
    /// Where Stone Heart walks now. `None` while he stands at home: between his visits, and for a
    /// player whose quest wants to talk to him.
    fn stone_heart(&self) -> Option<([f32; 3], [f32; 3])> {
        let unix_ms = self.event_watch.clock.unwrap_or_else(unix_now_ms);
        let areas = self.event_watch.seasons.as_ref()?;
        let progress = areas.calendar().visit_progress(RAMPAGE, areas, unix_ms)?;
        (!self.stone_heart_is_wanted()).then(|| on_the_path(progress))
    }

    fn stone_heart_is_wanted(&self) -> bool {
        let quests = self.npc_quests.as_ref();
        quests.is_some_and(|quests| crate::quest_markers::marker_for(quests, STONE_HEART).is_some())
    }

    /// A new scene has him at home again.
    pub(in crate::gameplay) fn forget_rampage_steps(&mut self) {
        self.event_watch.rampage.walking = false;
        self.event_watch.rampage.hearts = None;
    }

    pub(in crate::gameplay) fn tick_rampage(&mut self, character: &CharacterState, now: u64, out: &mut Outcome) {
        if self.event_watch.rampage.hearts.is_some_and(|(_, end)| now >= end) {
            self.end_hearts(out);
        }
        if now < self.event_watch.rampage.step_due {
            return;
        }
        self.event_watch.rampage.step_due = now.saturating_add(STEP_MS);
        let here = character.zone_id == crate::world::OPEN_WORLD_ZONE && near(HOME, character.position, SEEN_M);
        let step = if here { self.stone_heart() } else { None };
        let walked = std::mem::replace(&mut self.event_watch.rampage.walking, step.is_some());
        if let Some((at, facing)) = step {
            if !walked {
                out.replies.push(patrol::animation_packet(STONE_HEART, patrol::ANIM_ID_WALK, true));
                out.replies.push(chat::system(
                    "Stone Heart is on a rampage! Pick up a love potion beside the path and shoot love arrows at him.",
                ));
            }
            out.replies.push(patrol::movement_packet(STONE_HEART, at, facing));
        } else if walked && character.zone_id == crate::world::OPEN_WORLD_ZONE {
            out.replies.push(patrol::movement_packet(STONE_HEART, HOME, HOME_FACING));
            out.replies.push(patrol::animation_packet(STONE_HEART, patrol::ANIM_ID_STAND, true));
        }
    }

    fn end_hearts(&mut self, out: &mut Outcome) {
        if let Some((tag, _)) = self.event_watch.rampage.hearts.take() {
            to_all(out, encode_remove_composite_effect(STONE_HEART, tag));
        }
    }

    /// A click on a love potion or on the walking Stone Heart. `None`: this is neither, and the
    /// click goes on as any other.
    pub(in crate::gameplay) fn rampage_click(&mut self, target: u64, character: &CharacterState, now: u64) -> Option<Outcome> {
        let potion = if target == STONE_HEART {
            None
        } else {
            let (name, at) = self.npc_table()?.actor_name_at(target)?;
            Some((name == LOVE_POTION).then_some(at)?)
        };
        if character.zone_id != crate::world::OPEN_WORLD_ZONE {
            return None;
        }
        let mut out = Outcome::default();
        if potion.is_some() && self.stone_heart_is_wanted() {
            out.replies.push(chat::system("Talk to Stone Heart first."));
            return Some(out);
        }
        let (at, _) = self.stone_heart()?;
        let (place, reach) = potion.map_or((at, SHOT_M), |place| (place, POTION_M));
        let refusal = if self.busy_outside_housing() {
            Some(Denied::Busy.message())
        } else if potion.is_none() && now >= self.event_watch.rampage.arrows_until {
            Some("You need love arrows. Pick up a love potion beside the path.".into())
        } else if !near(place, character.position, reach) {
            Some(Denied::TooFar.message())
        } else {
            None
        };
        if let Some(line) = refusal {
            out.replies.push(chat::system(&line));
        } else if potion.is_some() {
            self.event_watch.rampage.arrows_until = now.saturating_add(ARROWS_MS);
            out.replies.push(chat::system("Love arrows ready! Aim at Stone Heart."));
        } else if now >= self.event_watch.rampage.shot_due {
            self.event_watch.rampage.shot_due = now.saturating_add(SHOT_MS);
            self.end_hearts(&mut out);
            // One tag for each shooter: several can hit him at the same time.
            let tag = 0x5E00_0000 | (character.guid & 0xFF_FFFF) as i32;
            to_all(&mut out, crate::encounter::animation(character.guid, SHOOT, false));
            to_all(&mut out, encode_add_composite_effect(STONE_HEART, tag, HEARTS, character.guid));
            self.event_watch.rampage.hearts = Some((tag, now.saturating_add(HEARTS_MS)));
            self.achievement_event("love_arrows_hit_stone_heart", 1, &mut out);
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 14 February 2027, 12:05 UTC: his visit begins.
    const BEGINS: u64 = 1_802_606_700_000;
    const MINUTE: u64 = 60_000;
    const KEY: &str = "wiki:achievement:318:bowheart";

    fn game(at: u64) -> Gameplay {
        let release = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data/release");
        let mut game = Gameplay::load(&release, None).unwrap();
        game.set_event_clock(Some(at));
        game.bind_npc_quest_catalogue(&crate::content::bundled_content(), 1).unwrap();
        game
    }

    fn player(position: [f32; 3]) -> CharacterState {
        CharacterState { guid: 1, zone_id: 0, position, rotation: [0.0, 0.0, 1.0] }
    }

    fn potion(game: &Gameplay) -> (u64, [f32; 3]) {
        let content = crate::content::bundled_content().join("npc_spawns_extra.json");
        let rows: serde_json::Value = serde_json::from_slice(&fs::read(content).unwrap()).unwrap();
        let mine = |row: &&serde_json::Value| row["name_string_id"] == LOVE_POTION;
        let guid = rows["records"].as_array().unwrap().iter().find(mine).unwrap()["spawn_guid"].as_u64().unwrap();
        (guid, game.npc_table().unwrap().actor_name_at(guid).unwrap().1)
    }

    fn click(game: &mut Gameplay, target: u64, at: [f32; 3], now: u64) -> Outcome {
        let player = player(at);
        game.update_npc_visibility(&player).unwrap();
        let request = npc_interaction::NpcInteractRequest { target, trailing_flag: false }.encode();
        let out = game.handle_in_world(&request, &player, now).unwrap();
        assert!(!game.encounter.as_ref().is_some_and(|e| e.state().active.is_some()), "no fight");
        out
    }

    fn hits(game: &Gameplay) -> u32 {
        game.progression_extras.achievement_state_ref().counters.get(KEY).copied().unwrap_or(0)
    }

    #[test]
    fn he_paces_the_path_and_is_home_when_his_time_is_up() {
        let (start, _) = on_the_path(0.0);
        assert!(near(start, HOME, 0.01) && near(on_the_path(0.9999).0, HOME, 0.2));
        let mut last = start;
        for step in 1..1_500 {
            let (at, _) = on_the_path(step as f32 / 1_500.0);
            assert!(near(at, last, 0.7), "a jump at step {step}");
            assert!(near(at, HOME, SHOT_M + 10.0));
            last = at;
        }
        for (at, walks) in [(0, true), (4, true), (5, false), (14, false), (15, true)] {
            assert_eq!(game(BEGINS + at * MINUTE).stone_heart().is_some(), walks, "minute {at}");
        }
        assert!(game(BEGINS + 60 * 1_440 * MINUTE).stone_heart().is_none(), "after the festival");
    }

    #[test]
    fn only_love_arrows_in_reach_count_and_one_a_second() {
        let mut game = game(BEGINS + MINUTE);
        let (bottle, beside) = potion(&game);
        let (him, _) = game.stone_heart().unwrap();
        click(&mut game, STONE_HEART, him, 1_000);
        assert_eq!(hits(&game), 0, "without arrows");
        click(&mut game, bottle, [beside[0] + 40.0, beside[1], beside[2]], 2_000);
        click(&mut game, STONE_HEART, him, 3_000);
        assert_eq!(hits(&game), 0, "the potion was too far away");
        click(&mut game, bottle, beside, 4_000);
        click(&mut game, STONE_HEART, [him[0] + 40.0, him[1], him[2]], 5_000);
        assert_eq!(hits(&game), 0, "he is too far away");
        for now in [6_000, 6_500, 7_000] {
            click(&mut game, STONE_HEART, him, now);
        }
        assert_eq!(hits(&game), 2);
        click(&mut game, STONE_HEART, him, 4_000 + ARROWS_MS);
        assert_eq!(hits(&game), 2, "the arrows are used up");
        click(&mut game, bottle, beside, 40_000);
        game.set_event_clock(Some(BEGINS + 6 * MINUTE));
        click(&mut game, STONE_HEART, him, 41_000);
        assert_eq!(hits(&game), 2, "he has gone home");
    }

    #[test]
    fn a_player_whose_quest_wants_him_is_sent_to_talk_first() {
        use crate::quest_engine::{QuestProgress, QuestStatus};
        const SOFTENING: u32 = 3_958_721;
        let mut game = game(BEGINS + MINUTE);
        let (bottle, beside) = potion(&game);
        let mut state = game.npc_quests.as_ref().unwrap().state().clone();
        // His battle is won, and "Speak to Stone Heart" is open.
        state.quests.insert(SOFTENING, QuestProgress { status: QuestStatus::Active, counts: vec![1, 0, 0] });
        game.saved_npc_quests = Some(state);
        game.npc_quests = None; // The bound quests would win over the saved ones.
        game.bind_npc_quest_catalogue(&crate::content::bundled_content(), 1).unwrap();
        assert!(game.stone_heart().is_none(), "he waits at home");
        let out = click(&mut game, bottle, beside, 1_000);
        assert_eq!(out.replies, [chat::system("Talk to Stone Heart first.")]);
    }

    #[test]
    fn a_thousand_hits_give_bowheart_once() {
        let mut game = game(BEGINS + MINUTE);
        let (bottle, beside) = potion(&game);
        let (him, _) = game.stone_heart().unwrap();
        for shot in 0..1_005_u64 {
            let now = 1_000 + shot * SHOT_MS;
            if shot % 20 == 0 {
                game.rampage_click(bottle, &player(beside), now).unwrap();
            }
            game.rampage_click(STONE_HEART, &player(him), now).unwrap();
            assert_eq!(game.progression_extras.achievement_state_ref().completed.contains(KEY), shot >= 999, "hit {}", shot + 1);
        }
        assert_eq!(hits(&game), 1_000);
    }
}
