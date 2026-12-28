//! Duels between two players over two real sockets: the question and its answers, the fight in
//! one shared arena, and every way out of it. Nobody may lose or earn anything.
#[path = "../src/bin/osfr-bot.rs"]
#[allow(dead_code)]
mod bot;
#[path = "common/field_battle_fixture.rs"]
mod field_battle_fixture;
#[path = "../src/bin/osfr-gateway.rs"]
#[allow(dead_code)]
mod gateway_runner;
#[path = "common/group_battle_rig.rs"]
mod group_battle_rig;
#[path = "common/group_invite_wire.rs"]
mod group_invite_wire;
use field_battle_fixture::{Fixture, content_dir, read_json, send};
use group_battle_rig::{A, B, BRAWLER, Rig, is_sub};
use osfr_tools::{
    client_areas::ClientAreas,
    duel,
    encounter::EncounterPhase,
    game_store::Snapshot,
    gateway::Gateway,
    player_radial::DUEL_ENTRY_ID,
    quest_engine::{QuestProgress, QuestStatus},
};
use std::time::{Duration, SystemTime};

const ARENA: u32 = 256_670;

/// A clicks B's Duel entry.
fn challenge(rig: &mut Rig) {
    rig.take(0);
    rig.take(1);
    let select = [&[26, 0, 19, 0][..], &A.to_le_bytes(), &B.to_le_bytes()].concat();
    let choose = [&[26, 0, 10, 0][..], &B.to_le_bytes(), &DUEL_ENTRY_ID.to_le_bytes()].concat();
    for inner in [select, choose] {
        rig.bot(A).send_message(&bot::wrap(&inner), "wheel").unwrap();
    }
    rig.pump(Duration::from_millis(500));
}

fn asked(rig: &mut Rig) -> bool {
    rig.take(1).contains(&duel::encode_question(A, B))
}

fn answers(rig: &mut Rig, yes: bool) {
    rig.bot(B).send_message(&bot::wrap(&duel::encode_answer(A, yes)), "41/105").unwrap();
    rig.pump(Duration::from_millis(500));
}

fn phase(rig: &Rig, guid: u64) -> Option<EncounterPhase> {
    rig.host(move |s| s.test_gateway(guid).and_then(|gateway| gateway.run_phase()))
}

fn health(rig: &Rig, guid: u64) -> u32 {
    rig.host(move |s| s.test_gateway(guid).unwrap().duelist(String::new()).unwrap().health)
}

/// Whether a click by `guid` on `other` opens the player wheel.
fn wheel_opens(rig: &mut Rig, seat: usize, guid: u64, other: u64) -> bool {
    rig.take(seat);
    let select = [&[26, 0, 19, 0][..], &guid.to_le_bytes(), &other.to_le_bytes()].concat();
    rig.bot(guid).send_message(&bot::wrap(&select), "select").unwrap();
    rig.pump(Duration::from_millis(500));
    rig.take(seat).iter().any(|m| m.starts_with(&[26, 0, 9, 0]))
}

/// `guid` logs out and comes back with one point of health.
fn comes_back_hurt(rig: &mut Rig, guid: u64) {
    let path = rig.host(move |s| s.test_state_path(guid).clone());
    rig.disconnect(guid);
    let mut saved: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    *saved.pointer_mut("/gameplay/encounter/player_health").unwrap() = 1.into();
    std::fs::write(&path, saved.to_string()).unwrap();
    rig.reconnect(guid);
}

/// Everything a player owns, without the run counter.
fn owns(rig: &Rig, guid: u64) -> serde_json::Value {
    let mut saved = serde_json::to_value(rig.host(move |s| s.test_gateway(guid).unwrap().snapshot())).unwrap();
    if let Some(run) = saved.pointer_mut("/gameplay/encounter/next_instance_id") {
        *run = 0.into();
    }
    saved
}

/// Challenge, yes, both loaded, countdown over.
fn begin(rig: &mut Rig) {
    challenge(rig);
    assert!(asked(rig), "B gets the question");
    answers(rig, true);
    for guid in [A, B] {
        assert_eq!(rig.host(move |s| s.test_location(guid).unwrap().0.zone_id), ARENA);
        rig.ready(guid);
    }
    let run = |rig: &Rig, guid: u64| rig.host(move |s| s.test_location(guid).unwrap().1);
    assert_eq!(run(rig, A), run(rig, B), "one arena for both");
    rig.host(|s| s.test_advance_clock(100));
    rig.pump(Duration::from_millis(300));
    rig.host(|s| s.test_advance_clock(3_000));
    rig.pump(Duration::from_millis(300));
}

/// `one` walks up to `other` and hits until that one is down or `most` hits have landed.
fn beats(rig: &mut Rig, one: u64, other: u64, most: usize) {
    let at = rig.host(move |s| s.test_gateway(other).unwrap().state().position);
    rig.walk(one, [at[0] - 1.5, at[1], at[2]]);
    let mut landed = 0;
    for _ in 0..600 {
        let before = health(rig, other);
        rig.hit(one, other);
        rig.host(|s| s.test_advance_clock(1_500));
        rig.pump(Duration::from_millis(120));
        landed += usize::from(health(rig, other) < before);
        if landed >= most || phase(rig, other) != Some(EncounterPhase::Fighting) {
            return;
        }
    }
    panic!("{landed} hits landed");
}

fn at_home(rig: &mut Rig, guid: u64) {
    rig.until("the player back in the world", |rig| {
        rig.host(move |s| s.test_location(guid).is_some_and(|row| row.0.zone_id == 0))
    });
    rig.ready(guid);
}

#[test]
fn a_question_is_answered_once_and_a_no_pauses_the_next() {
    let mut rig = Rig::new(false);
    challenge(&mut rig);
    assert!(asked(&mut rig));
    answers(&mut rig, false);
    assert!(rig.take(0).contains(&duel::encode_answer(A, false)), "A reads that B declined");
    answers(&mut rig, true);
    assert_eq!(phase(&rig, A), None, "a second answer does nothing");
    challenge(&mut rig);
    assert!(!asked(&mut rig));
    assert!(rig.take(0).contains(&duel::text::line(duel::text::ASKED_TOO_SOON)));
    rig.host(|s| s.test_advance_clock(60_000));
    challenge(&mut rig);
    assert!(asked(&mut rig));
    rig.host(|s| s.test_advance_clock(45_000));
    rig.pump(Duration::from_millis(500));
    assert!(rig.take(0).contains(&duel::text::line(duel::text::NO_ANSWER)));
    answers(&mut rig, true);
    assert_eq!(phase(&rig, A), None, "too late");
}

#[test]
fn a_duel_is_fought_to_its_end_and_costs_and_pays_nothing() {
    let mut rig = Rig::new(false);
    let before = [owns(&rig, A), owns(&rig, B)];
    begin(&mut rig);
    beats(&mut rig, A, B, usize::MAX);
    rig.pump(Duration::from_millis(300));
    assert_eq!((phase(&rig, A), phase(&rig, B)), (Some(EncounterPhase::Won), Some(EncounterPhase::Lost)));
    for (seat, guid) in [(0, A), (1, B)] {
        assert!(rig.take(seat).iter().any(|m| is_sub(m, 39, 47) || m.starts_with(&[39, 0, 47])), "{guid} has results");
        rig.bot(guid).send_message(&bot::wrap(&[26, 0, 42, 0]), "close").unwrap();
    }
    for guid in [A, B] {
        at_home(&mut rig, guid);
    }
    assert_eq!([owns(&rig, A), owns(&rig, B)], before);
}

#[test]
fn a_win_in_a_fight_counts_for_the_winner_only() {
    let mut rig = Rig::new(false);
    let before = [owns(&rig, A), owns(&rig, B)];
    begin(&mut rig);
    beats(&mut rig, B, A, 1);
    beats(&mut rig, A, B, usize::MAX);
    rig.pump(Duration::from_millis(300));
    assert_eq!(phase(&rig, A), Some(EncounterPhase::Won));
    let after = owns(&rig, A);
    assert_ne!(after, before[0]);
    assert!(after.to_string().contains("wiki:achievement:178:duelist"), "A is a Duelist now");
    assert!(!owns(&rig, B).to_string().contains("wiki:achievement:178:duelist"));
}

#[test]
fn nobody_heals_by_waiting_and_the_wheel_stays_closed_in_a_duel() {
    let mut rig = Rig::new(false);
    let full = health(&rig, B);
    comes_back_hurt(&mut rig, B);
    assert!(wheel_opens(&mut rig, 0, A, B));
    begin(&mut rig);
    beats(&mut rig, A, B, 1);
    let hurt = health(&rig, B);
    for _ in 0..20 {
        rig.host(|s| s.test_advance_clock(1_000));
        rig.pump(Duration::from_millis(60));
    }
    assert_eq!(health(&rig, B), hurt);
    assert_eq!(phase(&rig, B), Some(EncounterPhase::Fighting));
    assert!(!wheel_opens(&mut rig, 0, A, B) && !wheel_opens(&mut rig, 1, B, A));

    // Afterwards B is as hurt as before the duel, and waiting heals again.
    beats(&mut rig, A, B, usize::MAX);
    rig.pump(Duration::from_millis(300));
    for guid in [A, B] {
        rig.bot(guid).send_message(&bot::wrap(&[26, 0, 42, 0]), "close").unwrap();
    }
    for guid in [A, B] {
        at_home(&mut rig, guid);
    }
    let hurt = health(&rig, B);
    assert!(hurt < full, "{hurt} of {full}");
    for _ in 0..10 {
        rig.host(|s| s.test_advance_clock(1_000));
        rig.pump(Duration::from_millis(60));
    }
    assert!(health(&rig, B) > hurt);
}

#[test]
fn leaving_counts_as_a_defeat_only_after_the_first_hit() {
    let mut rig = Rig::new(false);
    let before = [owns(&rig, A), owns(&rig, B)];
    begin(&mut rig);
    rig.disconnect(B);
    at_home(&mut rig, A);
    assert_eq!(owns(&rig, A), before[0]);
    rig.reconnect(B);
    assert_eq!(owns(&rig, B), before[1], "a lost connection costs nothing");

    begin(&mut rig);
    beats(&mut rig, A, B, 1);
    rig.disconnect(B);
    rig.pump(Duration::from_millis(300));
    assert_eq!(phase(&rig, A), Some(EncounterPhase::Won));
    rig.reconnect(B);
    assert_eq!(owns(&rig, B), before[1]);
}

/// Choosing Sides: the calendar key, the quest, and a warpstone in its region.
const SIDES: [(&str, u32, [f32; 3]); 6] = [
    ("sides_wilds", 3_959_925, [-1904.46, -39.79, 413.316]),
    ("sides_sunstone", 3_959_926, [902.052, 3.663, 2235.318]),
    ("sides_seaside", 3_959_927, [-636.96, 9.31, -1041.615]),
    ("sides_blackspore", 3_959_928, [-2140.764, -32.948, 1041.53]),
    ("sides_briarwood", 3_959_929, [-808.386, -21.029, 1631.789]),
    ("sides_snowhill", 3_959_930, [51.391, 30.987, 363.156]),
];
/// A chest with Gleam Strength, and the slot it is worn in.
const GLEAM_CHEST: i32 = 78_626;
const CHEST: i32 = 3;

/// The place in `SIDES` of the region that is open today.
fn side_today() -> usize {
    let areas = ClientAreas::load(&content_dir()).unwrap();
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_millis() as u64;
    let open = areas.calendar().open_visits(areas.local_minute(now));
    let visits = read_json(&content_dir().join("event_calendar.json"))["visits"].as_array().unwrap().clone();
    let is_open = |key: &str| visits.iter().position(|visit| visit["key"] == key).is_some_and(|at| open >> at & 1 == 1);
    SIDES.iter().position(|(key, ..)| is_open(key)).expect("a region for every day")
}

/// HeroRealms Month, switched on by hand.
const HERO_MONTH: &str = r#"{"schema_version":1,"modes":{"herorealms":"on"}}"#;

fn has_quest(saved: &mut Snapshot, quest: u32, duels: u32) {
    let quests = saved.gameplay.as_mut().unwrap().npc_quests.as_mut().unwrap();
    quests.quests.insert(quest, QuestProgress { status: QuestStatus::Active, counts: vec![duels, 0] });
}

/// What A's save says: wins as Duelist, Gleam Hero and Epic Dueler, the duel of the quest, and
/// whether there is a note of the day. Duelist needs one win and stops there.
fn credit(rig: &Rig, quest: u32) -> ([u32; 3], u32, bool) {
    let game = rig.host(|s| s.test_gateway(A).unwrap().snapshot()).gameplay.unwrap();
    let extras = serde_json::to_value(game.progression_extras.unwrap()).unwrap();
    let counters: std::collections::BTreeMap<String, u32> =
        serde_json::from_value(extras["achievements"]["counters"].clone()).unwrap();
    let wins = ["178:duelist", "315:gleam-hero", "317:epic-dueler"]
        .map(|key| counters.get(&format!("wiki:achievement:{key}")).copied().unwrap_or(0));
    (wins, game.npc_quests.unwrap().quests[&quest].counts[0], counters.contains_key("hero_day"))
}

/// A duel in which both are hit and A wins, and both back in the world.
fn a_wins(rig: &mut Rig) {
    begin(rig);
    beats(rig, B, A, 1);
    beats(rig, A, B, usize::MAX);
    rig.pump(Duration::from_millis(300));
    assert_eq!(phase(rig, A), Some(EncounterPhase::Won));
    for guid in [A, B] {
        rig.bot(guid).send_message(&bot::wrap(&[26, 0, 42, 0]), "close").unwrap();
    }
    for guid in [A, B] {
        at_home(rig, guid);
    }
    rig.pump(Duration::from_millis(500));
}

#[test]
fn a_win_in_a_hero_chest_counts_for_the_side_once_a_day() {
    let (_, quest, at) = SIDES[side_today()];
    let mut rig = Rig::duelists(at, HERO_MONTH, &|guid, seat| {
        if guid == A {
            send(seat, &osfr_tools::chat::local_request(&format!("realm give {GLEAM_CHEST}")), 400);
        }
        let mut saved = seat.snapshot();
        has_quest(&mut saved, quest, 0);
        saved
    });
    a_wins(&mut rig);
    assert_eq!(credit(&rig, quest), ([1, 0, 0], 0, false), "without the chest");

    let bag = rig.host(|s| s.test_gateway(A).unwrap().snapshot()).gameplay.unwrap().inventory;
    let chest = bag.items.iter().find(|item| item.definition_id == GLEAM_CHEST).expect("the chest").id;
    let wear: Vec<u8> = [42_u16, 3].iter().flat_map(|n| n.to_le_bytes())
        .chain([chest, BRAWLER, CHEST].iter().flat_map(|n| n.to_le_bytes()))
        .collect();
    rig.bot(A).send_message(&bot::wrap(&wear), "42/3").unwrap();
    rig.until("the chest on A", |rig| {
        let worn = rig.host(|s| s.test_gateway(A).unwrap().snapshot()).gameplay.unwrap().inventory.equipment;
        worn.iter().any(|slot| (slot.profile_id, slot.slot, slot.item_id) == (BRAWLER, CHEST, chest))
    });
    a_wins(&mut rig);
    assert_eq!(credit(&rig, quest), ([1, 1, 1], 1, true), "with the chest");
    a_wins(&mut rig);
    assert_eq!(credit(&rig, quest), ([1, 1, 1], 1, true), "the same opponent on the same day");
    let loser = owns(&rig, B).to_string();
    assert!(!loser.contains("hero_day") && !loser.contains("315:gleam-hero"), "nothing for B");
}

#[test]
fn a_duel_won_yesterday_is_told_when_the_region_has_moved_on() {
    let fixture = Fixture::new();
    let world = field_battle_fixture::world_with_toggles(&fixture.root, HERO_MONTH);
    let (_, quest, at) = SIDES[(side_today() + 5) % 6];
    let line = "The duel you won still counts for your side.".as_bytes();
    for (duels, told) in [(1, true), (0, false)] {
        let seat = fixture.gateway(at, A);
        let mut saved = seat.snapshot();
        has_quest(&mut saved, quest, duels);
        let mut gateway =
            Gateway::load_gameplay(&fixture.reference, seat.state().clone(), &fixture.content, saved.gameplay).unwrap();
        gateway.set_world_dir(Some(world.clone())).unwrap();
        let mut replies = fixture.login(&mut gateway).replies;
        replies.extend(send(&mut gateway, &13_u16.to_le_bytes(), 400).replies);
        replies.extend(send(&mut gateway, &10_u16.to_le_bytes(), 500).replies);
        replies.extend(gateway.tick_at(5_000).unwrap().replies);
        assert_eq!(replies.iter().any(|m| m.windows(line.len()).any(|part| part == line)), told, "{duels} duels won");
        let quests = gateway.snapshot().gameplay.unwrap().npc_quests.unwrap().quests;
        assert!(quests.get(&quest).is_none_or(|left| left.status != QuestStatus::Active));
    }
}
