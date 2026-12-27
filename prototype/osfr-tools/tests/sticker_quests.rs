//! The four sticker quests of Cobblestone Village and Seaside, played from the offer to the pay.

#[path = "support/npc_quest_chain.rs"]
mod npc_quest_chain;

use npc_quest_chain::{
    CHARACTER, Fixture, ZoneQuest, ZoneQuests, assert_no_offer, coins, content_dir, counts,
    has_family, pick, pickups, quest_end_reply, quest_status, release_end_screen, seed_quest, send,
    talk_step, zone_player_with_quests,
};
use osfr_tools::quest_engine::QuestStatus;

const ADVENTURER: i32 = 1;
const POSTMAN: i32 = 4;
const MINER: i32 = 14;
const BLACKSMITH: i32 = 16;
const CHEF: i32 = 45;
const JONELLE: u64 = 9_000_000_120;
const DUANE: u64 = 9_500_000_576;
const DIGGY: u64 = 9_000_000_070;
const DIANA: u64 = 9_500_000_573;
const FAREWELL_FEAST: u32 = 3_951_668;
const IN_MEMORIAM: u32 = 2_568;
const MAP: ZoneQuests = ZoneQuests {
    default_file: "seaside.json",
    files: &[
        (JONELLE, "cobblestone_village.json"),
        (9_000_000_189, "cobblestone_village.json"),
        (9_500_000_255, "cobblestone_village.json"),
        (9_000_000_021, "cobblestone_village.json"),
        (9_500_000_254, "cobblestone_village.json"),
        (9_000_000_121, "cobblestone_village.json"),
    ],
    runtime: &[],
};

fn quest(id: u32, giver: u64, card: [u32; 3], end_text: u32) -> ZoneQuest {
    ZoneQuest { id, giver, card, steps: &[], turnin: giver, end_text, coins: 25, xp: 100, profile_xp: 100 }
}

fn fixture() -> Fixture {
    let fixture = Fixture::new();
    fixture.overlay_content(&content_dir());
    // The opening fixture's bag has no harvesting reward rows; no board is played here.
    std::fs::remove_file(fixture.path().join("harvesting.json")).unwrap();
    fixture.with_bulk_quests()
}

#[test]
fn a_postman_hands_out_the_care_packages() {
    let fixture = fixture();
    let cheer = quest(2587, JONELLE, [5_101_187, 5_101_186, 5_101_188], 5_101_189);
    let mut now = 1_000;
    let mut other = zone_player_with_quests(&fixture, CHARACTER, ADVENTURER, &[ADVENTURER], &[]);
    assert_no_offer(&mut other, &MAP.at(CHARACTER, JONELLE), JONELLE, &mut now, "no Postman");

    let mut game = zone_player_with_quests(&fixture, CHARACTER, POSTMAN, &[ADVENTURER, POSTMAN], &[]);
    MAP.accept(&mut game, CHARACTER, &cheer, &mut now);
    for npc in [9_000_000_189, 9_500_000_255, 9_000_000_021, 9_500_000_254, 9_000_000_121] {
        now += 10;
        talk_step(&mut game, &MAP.at(CHARACTER, npc), npc, now, &npc.to_string());
    }
    assert_eq!(counts(&game, 2587), [1, 1, 1, 1, 1, 0]);
    now += 10;
    MAP.turn_in(&mut game, CHARACTER, &cheer, POSTMAN, &mut now);
}

#[test]
fn the_vein_and_the_coin_are_found_and_brought_back() {
    let fixture = fixture();
    let mut now = 1_000;
    let mut new = zone_player_with_quests(&fixture, CHARACTER, ADVENTURER, &[ADVENTURER], &[]);
    assert_no_offer(&mut new, &MAP.at(CHARACTER, DIANA), DIANA, &mut now, "before In Memoriam");

    let done: &[(u32, &[u32])] = &[(IN_MEMORIAM, &[1, 1])];
    let mut game = zone_player_with_quests(&fixture, CHARACTER, ADVENTURER, &[ADVENTURER], done);
    for (row, node) in [
        (quest(2602, DUANE, [442_851, 442_863, 442_857], 442_869), "quest-rare-metal-vein"),
        (quest(2606, DIANA, [442_855, 442_867, 442_861], 442_873), "quest-legendary-seaside-coin"),
    ] {
        MAP.accept(&mut game, CHARACTER, &row, &mut now);
        pick(&mut game, CHARACTER, &pickups(node)[0], &mut now);
        assert_eq!(counts(&game, row.id), [1, 0], "{node}");
        now += 10;
        MAP.turn_in(&mut game, CHARACTER, &row, ADVENTURER, &mut now);
    }
}

#[test]
fn diggy_gets_fifteen_bundles() {
    let fixture = fixture();
    let food = quest(2605, DIGGY, [442_854, 442_866, 442_860], 442_872);
    let done: &[(u32, &[u32])] = &[(FAREWELL_FEAST, &[1, 1, 1])];
    let mut game = zone_player_with_quests(&fixture, CHARACTER, CHEF, &[ADVENTURER, CHEF], done);
    let mut now = 1_000;
    MAP.accept(&mut game, CHARACTER, &food, &mut now);
    let mut state = game.state();
    seed_quest(&mut state, 2605, QuestStatus::Active, &[5, 5, 5, 0]);
    let mut game = fixture.game_as(CHARACTER, Some(state));
    MAP.turn_in(&mut game, CHARACTER, &food, CHEF, &mut now);
}

/// The quests whose goal and pay both belong to a crafting job, and the goals' full counts.
const CRAFTERS: [(u32, u64, i32, &[u32]); 4] = [
    (2_569, 9_500_000_306, MINER, &[10, 0]),
    (2_570, 9_000_000_405, BLACKSMITH, &[1, 0]),
    (2_571, 9_500_000_497, CHEF, &[1, 0]),
    (2_605, DIGGY, CHEF, &[5, 5, 5, 0]),
];

#[test]
fn a_crafting_sticker_quest_is_offered_only_to_its_job() {
    let fixture = fixture();
    for (id, giver, job, _) in CRAFTERS {
        for (jobs, reason) in [(&[ADVENTURER][..], "job"), (&[ADVENTURER, job][..], "offerable")] {
            let game = zone_player_with_quests(&fixture, CHARACTER, ADVENTURER, jobs, &[]);
            let rows = game.npc_offer_blocks(giver);
            let row = rows.as_array().unwrap().iter().find(|row| row["quest_id"] == id).unwrap();
            assert_eq!(row["reason"], reason, "quest {id} with the jobs {jobs:?}");
        }
    }
}

/// 0.7.4 offered three of them to everybody: such a quest stays in the journal, waits for the job
/// and is paid once the player has learned it. A finished one stays finished.
#[test]
fn a_quest_taken_before_its_job_was_asked_for_can_be_finished() {
    let fixture = fixture();
    let food = quest(2605, DIGGY, [442_854, 442_866, 442_860], 442_872);
    let done: &[(u32, &[u32])] = &[(FAREWELL_FEAST, &[1, 1, 1]), (2_569, &[10, 1])];
    let mut state =
        zone_player_with_quests(&fixture, CHARACTER, ADVENTURER, &[ADVENTURER], done).state();
    for (id, _, _, goals) in &CRAFTERS[1..] {
        seed_quest(&mut state, *id, QuestStatus::Active, goals);
    }
    let mut game = fixture.game_as(CHARACTER, Some(state));
    assert_eq!(quest_status(&game, 2_569), QuestStatus::Completed);
    for (id, _, _, goals) in &CRAFTERS[1..] {
        assert_eq!(quest_status(&game, *id), QuestStatus::Active, "quest {id}");
        assert_eq!(counts(&game, *id), *goals, "quest {id}");
    }

    // Without the job the hand-in pays nothing and loses nothing.
    let mut now = 1_000;
    let diggy = MAP.at(CHARACTER, DIGGY);
    let before = coins(&game);
    talk_step(&mut game, &diggy, DIGGY, now, "without the job");
    release_end_screen(&mut game, &diggy, 2605, DIGGY, food.end_text, now + 2);
    let refused = send(&mut game, &diggy, &quest_end_reply(2605), now + 4);
    assert!(!refused.replies.iter().any(|packet| has_family(packet, 49, 4, Some(2605))));
    assert_eq!(quest_status(&game, 2605), QuestStatus::Active);
    assert_eq!(coins(&game), before);

    let mut state = game.state();
    state.profiles.as_mut().unwrap().unlocked.insert(CHEF);
    let mut game = fixture.game_as(CHARACTER, Some(state));
    now += 10;
    MAP.turn_in(&mut game, CHARACTER, &food, CHEF, &mut now);
}
