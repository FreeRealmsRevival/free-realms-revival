//! The four sticker quests of Cobblestone Village and Seaside, played from the offer to the pay.

#[path = "support/npc_quest_chain.rs"]
mod npc_quest_chain;

use npc_quest_chain::{
    CHARACTER, Fixture, ZoneQuest, ZoneQuests, assert_no_offer, content_dir, counts, pick, pickups,
    seed_quest, talk_step, zone_player_with_quests,
};
use osfr_tools::quest_engine::QuestStatus;

const ADVENTURER: i32 = 1;
const POSTMAN: i32 = 4;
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
