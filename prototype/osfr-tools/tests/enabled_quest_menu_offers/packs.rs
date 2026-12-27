//! A story pack from the first offer to the last payment, laid over the world as a server does it.
//! The content folder is fixed for a whole test program, so this one starts itself again on the
//! modded world. The positions are supplied at each target; this does not certify pathfinding.
use super::*;
use std::{path::{Path, PathBuf}, process::Command};

/// The packs whose every goal has a driver here, and the level each of the three players has.
const PACKS: &[(&str, [&str; 3])] = &[(TALES, ["13", "16", "20"])];
const PLAY: &str = "packs::play_the_pack_of_this_world";
const PACK: &str = "OSFR_TEST_PACK";
/// Quests of mods (docs/Modding.md, Numbers).
pub(super) const OURS: std::ops::RangeInclusive<u32> = 4_100_000..=4_199_999;

/// Battles of our packs (packs/README.md, Numbers).
pub(super) fn battles(fight: u32) -> bool {
    (3_530_000..3_550_000).contains(&fight)
}

/// A pack's own battle for this step.
pub(super) fn battle(quest: &RawQuest, goal: &serde_json::Value) -> Option<u32> {
    (OURS.contains(&quest.id) && goal["kind"] == "complete_dungeon")
        .then(|| goal["encounter_id"].as_u64().unwrap() as u32)
}

fn folder(pack: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs").join(pack)
}

thread_local! {
    /// The answer a story walk of this thread gives where there are several, counted from 0.
    pub(super) static ANSWER: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Which answer the player gives where there are several: the first, the second, or the last there is.
pub(super) fn answer(quest: u32, answers: usize) -> usize {
    let wish = std::env::var("OSFR_TEST_ANSWER").ok().filter(|_| OURS.contains(&quest));
    wish.map_or(ANSWER.get(), |wish| wish.parse().unwrap()).min(answers - 1)
}

/// How far the original's first chapter is when the pack's story is played.
const BEFORE: &str = "before";
const DURING: &str = "during";
const AFTER: &str = "after";
/// Quests of that chapter: its first, one in the middle, its last.
const CHAPTER_ONE: [u32; 3] = [3_000_029, 3_000_044, 3_000_050];

#[test]
fn story_packs_play_from_the_first_offer_to_the_last_payment() {
    for (pack, levels) in PACKS {
        let world = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("world-of-{pack}"));
        let (content, base) = (world.join("content"), world.join("base"));
        let release = content_dir().with_file_name("release");
        // A release has its item tables beside the content, and new items are added to them.
        let _ = std::fs::remove_dir_all(&base);
        npc_quest_chain::copy_tree(&content_dir(), &base);
        for table in ITEM_TABLES {
            std::fs::copy(release.join(table), base.join(table)).unwrap();
        }
        osfr_tools::mods::build(&base, &[folder(pack)], &content).unwrap();
        npc_quest_chain::copy_tree(&release, &world.join("release"));
        let start = |test: &str, modded: bool, more: &[(&str, &str)]| {
            let mut run = Command::new(std::env::current_exe().unwrap());
            run.args(["--exact", test, "--ignored", "--nocapture"]).env(PACK, pack).envs(more.iter().copied())
                .env("OSFR_TEST_SAVE", world.join("save.json"));
            if modded {
                run.env("OSFR_TEST_CONTENT", &content);
            }
            let run = run.output().unwrap();
            let said = format!("{}{}", String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
            println!("{said}");
            assert!(run.status.success() && said.contains("1 passed"), "{pack}: {test} {more:?}");
        };
        start(FIGHTS, true, &[]);
        start(HELPERS, true, &[]);
        start(LEVEL, true, &[]);
        start(SAVED, true, &[]);
        if *pack == TALES {
            start(HOLDS, true, &[]);
        }
        for (level, (chapter, answer)) in levels.iter().zip([(BEFORE, "0"), (DURING, "1"), (AFTER, "2")]) {
            start(PLAY, true, &[("OSFR_TEST_LEVEL", level), ("OSFR_TEST_CHAPTER", chapter), ("OSFR_TEST_ANSWER", answer)]);
        }
        // Half a quest is saved with the pack, opened and saved without it, and is there again with it.
        for (part, modded) in [("save", true), ("without", false), ("again", true)] {
            start(PART, modded, &[("OSFR_TEST_PART", part)]);
        }
    }
}

const ITEM_TABLES: [&str; 2] = ["item-table.json", "item-table-supplement.json"];
const FIGHTS: &str = "packs::one_player_wins_every_battle_of_this_world";
/// (R) A battle of a story at level 1: long enough to see the boss's trick, short enough to try again.
const SECONDS: std::ops::RangeInclusive<f32> = 25.0..=150.0;
/// (R) This player makes no mistake, so a child at level 1 needs some of its health left over.
const SPARE: u32 = 5;

fn battle_engine() -> osfr_tools::encounter::EncounterEngine {
    let dir = content_dir();
    let mut engine = osfr_tools::encounter::EncounterEngine::load(&dir, None).unwrap();
    engine.load_behaviours(&dir.join("behaviours.json")).unwrap();
    engine.load_power_ups(&dir.join("power_ups.json")).unwrap();
    engine
}

fn fights_of_the_pack() -> Vec<serde_json::Value> {
    let folder = folder(&std::env::var(PACK).unwrap()).join("server/fights");
    let mut files: Vec<_> = std::fs::read_dir(folder).unwrap().map(|file| file.unwrap().path()).collect();
    files.sort();
    files.iter().map(|file| read_json(file)).collect()
}

const HELPERS: &str = "packs::the_helpers_come_every_time_a_boss_calls";

/// A boss who calls at 66 % and again at 33 % gets the helpers of that wave both times.
#[test]
#[ignore = "started by the test above, on a world with a pack"]
fn the_helpers_come_every_time_a_boss_calls() {
    const PATIENCE: usize = 1_000;
    let mut missing = Vec::new();
    for fight in fights_of_the_pack() {
        let id = fight["id"].as_u64().unwrap() as u32;
        let kind = &fight["kinds"][fight["actors"]["boss"]["definition"].as_str().unwrap()];
        // How far down the boss calls, and how many come.
        let calls: Vec<(u64, u64)> = kind["behaviour"]["rules"].as_array().unwrap().iter().filter_map(|rule| {
            let below = rule["when"]["health_below"]["pct"].as_u64()?;
            let name = rule["do"].as_array().unwrap().iter().find_map(|step| step["signal"]["name"].as_str())?;
            let waves = fight["waves"].as_array().unwrap().iter().filter(|wave| wave["when"]["signal"]["name"] == name);
            Some((below, waves.flat_map(|wave| wave["spawn"].as_array().unwrap()).map(|s| s["count"].as_u64().unwrap()).sum()))
        }).collect();
        assert!(!calls.is_empty() && calls.iter().all(|call| call.1 > 0), "battle {id}: {calls:?}");
        let mut engine = battle_engine();
        engine.set_player_guid(CHARACTER);
        engine.set_player_job(43, (fight["entry"]["min_combat_level"].as_u64().unwrap() as u32).max(1));
        engine.toggle_god();
        engine.begin(id, character_at_for(CHARACTER, 0, [-1300.0, -14.9, 337.0]), 43).unwrap();
        engine.on_zone_ready(43, 1_000).unwrap();
        let run = engine.fight_run().unwrap().definition().clone();
        let boss = run.guid(Some(run.roster.iter().position(|slot| slot.key == "boss").unwrap()));
        let (mut now, mut at) = (1_000, run.place.arrive);
        let mut came = std::collections::BTreeSet::new();
        let mut step = |engine: &mut osfr_tools::encounter::EncounterEngine, strike: bool| {
            now += 700;
            engine.tick(at, 43, now).unwrap();
            // The helpers first: some bosses take no hit while one of them stands.
            let target = engine.standing_enemies().into_iter().filter(|foe| !foe.2).min_by_key(|foe| foe.0 == boss);
            if let Some((guid, place, _)) = target.filter(|_| strike) {
                at = place;
                engine.attack(guid, at, 43, 0, now).unwrap();
            }
            for foe in engine.standing_enemies() {
                came.insert(foe.0);
            }
            came.len()
        };
        let mut there = 0;
        for (below, promised) in calls {
            let health = |engine: &osfr_tools::encounter::EncounterEngine| {
                let foes = &engine.state().active.as_ref().unwrap().enemies;
                u64::from(foes.iter().find(|foe| foe.guid == boss).unwrap().health)
            };
            let line = kind["max_health"].as_u64().unwrap() * below / 100;
            let mut before = there;
            let mut patience = 0..PATIENCE;
            while health(&engine) > line && patience.next().is_some() {
                // They may stand there with the very blow that called them.
                before = there;
                there = step(&mut engine, true);
            }
            assert!(health(&engine) > 0 && health(&engine) <= line, "battle {id}: the boss never came to {below} %");
            for _ in 0..7 {
                there = step(&mut engine, false);
            }
            println!("battle {id}: {} of {promised} helpers at {below} %", there - before);
            if (there - before) as u64 != promised {
                missing.push((id, below));
            }
        }
    }
    assert!(missing.is_empty(), "called, but not there: {missing:?}");
}

const HOLDS: &str = "packs::the_second_hold_on_lukov_lasts_its_full_time";
const TALES: &str = "plus-expansion-unfinished-tales";

/// Bring Iliya: the relic holds Lukov at 66 % and at 33 %, and nothing hurts him until Iliya hums, asked or by
/// herself after a while. Players who ask at once and hit like a group begin the second hold while the wait of
/// the first is still running, and that old wait must not end it.
#[test]
#[ignore = "started by the test above, on a world with a pack"]
fn the_second_hold_on_lukov_lasts_its_full_time() {
    const FIGHT: u32 = 3_530_401;
    const STEP: u64 = 100;
    let fight = fights_of_the_pack().into_iter().find(|fight| fight["id"] == FIGHT).unwrap();
    let full = fight["kinds"]["lukov"]["max_health"].as_u64().unwrap();
    let hum = |name: &str| {
        let rule = fight["script"].as_array().unwrap().iter().find(|rule| rule["id"] == name).unwrap();
        rule["do"].as_array().unwrap().iter().find_map(|step| step["wait_ms"].as_u64()).unwrap()
    };
    let mut engine = battle_engine();
    engine.set_player_guid(CHARACTER);
    engine.set_player_job(43, 20);
    engine.toggle_god();
    engine.begin(FIGHT, character_at_for(CHARACTER, 0, [-1300.0, -14.9, 337.0]), 43).unwrap();
    engine.on_zone_ready(43, 1_000).unwrap();
    engine.set_consumable_buff(1_000, 0, u64::MAX);
    let run = engine.fight_run().unwrap().definition().clone();
    let actor = |key: &str| {
        let index = run.roster.iter().position(|slot| slot.key == key).unwrap();
        (run.guid(Some(index)), run.roster[index].spot)
    };
    let ((boss, _), (iliya, beside_her)) = (actor("boss"), actor("iliya"));
    let mut now = 1_000;
    // One step: the time and what is left of him after a strike at him.
    let mut strike = |engine: &mut osfr_tools::encounter::EncounterEngine, ask: bool| {
        now += STEP;
        let at = engine.standing_enemies().into_iter().find(|foe| foe.0 == boss).unwrap().1;
        engine.tick(at, 43, now).unwrap();
        if ask {
            engine.handle(&npc_interact(iliya), CHARACTER, beside_her, 43, now).unwrap();
        }
        engine.attack(boss, at, 43, 0, now).unwrap();
        let foes = &engine.state().active.as_ref().unwrap().enemies;
        (now, u64::from(foes.iter().find(|foe| foe.guid == boss).unwrap().health))
    };
    // Down to this share of his health: when the blow fell that brought him there, and what it left.
    let mut down_to = |engine: &mut osfr_tools::encounter::EncounterEngine, pct: u64, ask: bool| {
        (0..3_000).map(|_| strike(engine, ask)).find(|(_, left)| *left <= full * pct / 100).expect("he falls that far")
    };
    let (first, _) = down_to(&mut engine, 66, false);
    let (second, left) = down_to(&mut engine, 33, true);
    assert!(left > 0 && second < first + hum("held_grip"), "the first wait still runs: {first} to {second}");
    let (freed, _) = (0..3_000).map(|_| strike(&mut engine, false)).find(|now| now.1 < left).expect("she hums by herself");
    println!("battle {FIGHT}: held at {first} and {second}, hurt again at {freed}");
    let lasted = freed - second;
    assert!((hum("held_grip_again")..hum("held_grip_again") + 3_000).contains(&lasted), "the second hold lasted {lasted} ms");
}

const SAVED: &str = "packs::a_battle_left_in_a_save_begins_again_whole";

/// Who logs out in a battle and comes back after an update stands where it began, and enters it anew: nobody who
/// was beaten or hurt in the save is missing, dead or wounded in the new battle.
#[test]
#[ignore = "started by the test above, on a world with a pack"]
fn a_battle_left_in_a_save_begins_again_whole() {
    use osfr_tools::encounter::EncounterEngine;
    for fight in fights_of_the_pack() {
        let id = fight["id"].as_u64().unwrap() as u32;
        let home = character_at_for(CHARACTER, 0, [-1300.0, -14.9, 337.0]);
        let mut engine = battle_engine();
        engine.set_player_guid(CHARACTER);
        engine.set_player_job(43, 20);
        engine.toggle_god();
        engine.begin(id, home.clone(), 43).unwrap();
        engine.on_zone_ready(43, 1_000).unwrap();
        engine.set_consumable_buff(1_000, 0, u64::MAX);
        let whole = |engine: &EncounterEngine| engine.state().active.as_ref().unwrap().enemies.iter().map(|foe| foe.health).collect::<Vec<_>>();
        let at_first = whole(&engine);
        let boss = engine.fight_run().unwrap().definition().roster.iter().position(|slot| slot.key == "boss").unwrap();
        let boss = engine.fight_run().unwrap().definition().guid(Some(boss));
        let mut now = 1_000;
        // Until a helper has fallen or the boss is badly hurt.
        for _ in 0..600 {
            now += 250;
            let foe = engine.standing_enemies().into_iter().filter(|foe| !foe.2).min_by_key(|foe| foe.0 == boss);
            let at = foe.map_or(engine.fight_run().unwrap().definition().place.arrive, |foe| foe.1);
            engine.tick(at, 43, now).unwrap();
            if let Some((guid, at, _)) = foe {
                engine.attack(guid, at, 43, 0, now).unwrap();
            }
            if whole(&engine).iter().zip(&at_first).any(|(left, full)| *left < full / 2) {
                break;
            }
        }
        println!("battle {id}: saved with {:?} of {at_first:?}", whole(&engine));
        assert_ne!(whole(&engine), at_first, "battle {id}: nobody was hurt");
        let mut saved = serde_json::to_value(engine.state()).unwrap();
        // The battle of an older pack had a rule less.
        saved["active"]["run_save"]["rules"].as_array_mut().expect("the save knows the rules").pop();
        let mut engine = EncounterEngine::load(&content_dir(), Some(serde_json::from_value(saved).unwrap())).unwrap();
        assert!(engine.state().active.is_none(), "battle {id} is over");
        let back = engine.take_dropped_return().expect("back to where it began");
        assert_eq!(back.position, home.position);
        engine.begin(id, back, 43).unwrap();
        engine.on_zone_ready(43, 1_000).unwrap();
        assert_eq!(whole(&engine), at_first, "battle {id}: everybody is there and whole");
    }
}

/// One Brawler alone, with the real abilities of the level (`EncounterEngine::simulate_clear`).
#[test]
#[ignore = "started by the test above, on a world with a pack"]
fn one_player_wins_every_battle_of_this_world() {
    use osfr_tools::{encounter::sim::SimEnd, opening_abilities::OpeningAbilities};
    let (engine, dir) = (battle_engine(), content_dir());
    let mut abilities = OpeningAbilities::load(&dir).unwrap();
    abilities.load_job_abilities(&dir.join("job_abilities.json")).unwrap();
    let home = character_at_for(CHARACTER, 0, [-1300.0, -14.9, 337.0]);
    let mut bad = Vec::new();
    for fight in fights_of_the_pack() {
        let id = fight["id"].as_u64().unwrap() as u32;
        // From the level that may enter: a tale that follows a quest for level 13 begins there.
        let first = (fight["entry"]["min_combat_level"].as_u64().unwrap() as u32).max(1);
        for level in [first, 5, 10, 16, 20].into_iter().filter(|level| *level >= first) {
            let bar: Vec<_> = (1..=7).filter_map(|slot| abilities.job_slot(43, slot, level).cloned()).collect();
            let run = engine.simulate_clear(id, level, 43, &bar, home.clone()).unwrap();
            println!("battle {id} level {level}: {:?} in {:.0} s, lowest health {}/{}, {} hearts, {} knockouts",
                run.end, run.seconds, run.lowest, run.max_health, run.hearts, run.knockouts);
            let beginner = level > first || (run.lowest * SPARE >= run.max_health && SECONDS.contains(&run.seconds));
            if run.end != SimEnd::Won || run.seconds > *SECONDS.end() || run.knockouts > 0 || !beginner {
                bad.push((id, level));
            }
        }
    }
    assert!(bad.is_empty(), "too hard, too long or too short: {bad:?}");
}

const LEVEL: &str = "packs::a_tale_begins_at_the_level_of_its_battle";

/// Come Back Later has a battle for level 13. One level below, its giver names the level and offers nothing.
#[test]
#[ignore = "started by the test above, on a world with a pack"]
fn a_tale_begins_at_the_level_of_its_battle() {
    const TALE: u32 = 4_120_401;
    let (fixture, book) = (world(), shipped());
    let curves = osfr_tools::profiles::load_curves(fixture.path()).unwrap();
    let (at, giver) = book.giver(CHARACTER, book.records[&TALE].giver_npc_id).unwrap();
    for level in [12, 13] {
        let mut state = book.eligible(&fixture.game(None).state(), &[TALE]).0;
        seed_active_profile(&mut state, 43, &[]);
        state.profiles.as_mut().unwrap().experience.insert(43, curves[&43].xp_for(level));
        let mut client = Client::new(fixture.game(Some(state)), at.clone());
        let menu = client.send(npc_interact(giver)).unwrap();
        let heard = client.send(npc_select(giver, menu_option(&menu, TALK_LABEL))).unwrap();
        let said: Vec<_> = heard.replies.iter().filter_map(|packet| osfr_tools::chat::system_text(packet)).collect();
        let offered = client.walk(giver, Some(TALE));
        if level == 13 {
            assert_eq!(offered.err(), None);
            assert!(said.is_empty(), "{said:?}");
        } else {
            assert!(offered.is_err(), "offered at level {level}");
            assert_eq!(said, ["There's a quest for you here. Come back playing a job at level 13 or higher."]);
        }
    }
}

const PART: &str = "packs::a_half_done_quest_waits_while_its_pack_is_away";

/// Everything as a server has it. With only a part of it the loader takes the world without the pack.
fn world() -> Fixture {
    let fixture = story_lines::world(battles::battle_fixture());
    npc_quest_chain::copy_tree(&content_dir().with_file_name("release"), fixture.path());
    // With the pack, its own items stand in the table of its content.
    for table in ITEM_TABLES.iter().filter(|table| content_dir().join(table).is_file()) {
        std::fs::copy(content_dir().join(table), fixture.path().join(table)).unwrap();
    }
    fixture.overlay_content(&content_dir());
    fixture
}

fn quests_of(pack: &str) -> Vec<u32> {
    let file = read_json(&folder(pack).join(format!("server/quests/{pack}.json")));
    file["records"].as_array().unwrap().iter().map(|quest| quest["id"].as_u64().unwrap() as u32).collect()
}

/// The quests of a pack that a player of this level can finish: a tale (a hundred numbers) opens with its hardest battle.
fn quests_open_at(pack: &str, level: u32) -> Vec<u32> {
    let mut needed = std::collections::BTreeMap::<u32, u32>::new();
    for file in std::fs::read_dir(folder(pack).join("server/fights")).unwrap() {
        let entry = read_json(&file.unwrap().path())["entry"].clone();
        let least = entry["min_combat_level"].as_u64().unwrap() as u32;
        for quest in entry["quest_ids"].as_array().unwrap() {
            let tale = needed.entry(quest.as_u64().unwrap() as u32 / 100).or_default();
            *tale = least.max(*tale);
        }
    }
    let mut ids = quests_of(pack);
    ids.retain(|id| needed.get(&(id / 100)).is_none_or(|least| *least <= level));
    ids
}

#[test]
#[ignore = "started by the test above, with and without the pack"]
fn a_half_done_quest_waits_while_its_pack_is_away() {
    let ids = quests_of(&std::env::var(PACK).unwrap());
    let save = PathBuf::from(std::env::var("OSFR_TEST_SAVE").unwrap());
    let (fixture, part) = (world(), std::env::var("OSFR_TEST_PART").unwrap());
    let (done, half) = (ids[0], ids[1]);
    let mut game = if part == "save" {
        let mut state = fixture.game(None).state();
        let saved = state.npc_quests.as_mut().unwrap();
        let mut counts = vec![0; shipped().records[&half].objectives.len()];
        counts[0] = 1;
        saved.quests.insert(done, QuestProgress { status: QuestStatus::Completed, counts: Vec::new() });
        saved.quests.insert(half, QuestProgress { status: QuestStatus::Active, counts });
        saved.selected_quest_id = Some(half);
        fixture.game(Some(state))
    } else {
        fixture.game(Some(serde_json::from_slice(&std::fs::read(&save).unwrap()).unwrap()))
    };
    let at = character_at_for(CHARACTER, 0, [-1300.0, -14.9, 337.0]);
    game.initialize_world(&at, 1_000).unwrap();
    game.tick(&at, 2_000).unwrap();
    let quests = game.state().npc_quests.unwrap();
    if part == "without" {
        assert!(!shipped().records.contains_key(&half), "the pack is still there");
        assert!(!quests.quests.contains_key(&half));
        assert_eq!(quests.selected_quest_id, None);
    } else {
        assert_eq!(quests.quests[&half].status, QuestStatus::Active, "{part}");
        assert_eq!(quests.quests[&half].counts[0], 1, "{part}");
        assert_eq!(quests.selected_quest_id, Some(half), "{part}");
    }
    assert_eq!(quests.quests[&done].status, QuestStatus::Completed, "{part}");
    std::fs::write(&save, serde_json::to_vec(&game.state()).unwrap()).unwrap();
}

/// One Brawler plays every quest and logs in again after each: first the tales that stand beside
/// Chapter 1 while it is as far as asked, then the tales that follow its last quest.
#[test]
#[ignore = "started by the test above, on a world with a pack"]
fn play_the_pack_of_this_world() {
    let pack = std::env::var(PACK).expect("started by the test above");
    let level = std::env::var("OSFR_TEST_LEVEL").unwrap().parse().unwrap();
    let chapter = std::env::var("OSFR_TEST_CHAPTER").unwrap();
    let ids = quests_open_at(&pack, level);
    assert!(level < 20 || ids == quests_of(&pack), "the strongest player plays everything");
    let fixture = world();
    let book = shipped();
    let mut state = fixture.game(None).state();
    let [first, middle, last] = CHAPTER_ONE;
    if chapter != BEFORE {
        let (next, status) = if chapter == DURING { (middle, QuestStatus::Active) } else { (last, QuestStatus::Completed) };
        state = book.eligible(&state, &[next]).0;
        let counts = vec![u32::from(chapter == AFTER); book.records[&next].objectives.len()];
        state.npc_quests.as_mut().unwrap().quests.insert(next, QuestProgress { status, counts });
    }
    // What the original has to tell first: a tale begins where one of its quests ends.
    let opening = |id: &u32| book.records[id].prerequisite_quest_ids.iter().any(|before| !OURS.contains(before));
    // A tale that follows Chapter 1 waits for its last quest; the others are played beside it.
    let (later, beside): (Vec<u32>, Vec<u32>) = ids.iter().partition(|id| book.chain(**id).contains(&last));
    let curves = osfr_tools::profiles::load_curves(fixture.path()).unwrap();
    let told = |state: GameplayState, tales: &[u32]| {
        tales.iter().filter(|id| opening(id)).fold(state, |state, id| book.eligible(&state, &[*id]).0)
    };
    state = told(state, &beside);
    angling::train(&mut state, &fixture);
    seed_active_profile(&mut state, 43, &[]);
    quest_loadout::equip_weapon(&mut state, 43);
    let at_level = |state: &mut GameplayState| {
        state.profiles.as_mut().unwrap().experience.insert(43, curves[&43].xp_for(level));
    };
    at_level(&mut state);
    let (at, _) = book.giver(CHARACTER, book.records[&ids[0]].giver_npc_id).unwrap();
    let mut client = Client::new(fixture.game(Some(state)), at);
    let nodes = std::cell::OnceCell::new();
    let play = |client: &mut Client, id: u32| {
        let quest = &book.records[&id];
        assert!(book.engine.is_enabled(id), "missing {id}");
        let (at, giver) = book.giver(CHARACTER, quest.giver_npc_id).unwrap();
        client.at = at;
        client.game.update_npc_visibility(&client.at).unwrap();
        assert!(client.game.npc_model(giver).is_some(), "the giver of {id} is away");
        play_route(client, quest, giver, &nodes, 1);
        client.game = fixture.reload_serialized(&client.game);
        assert_eq!(quest_status(&client.game, id), QuestStatus::Completed);
    };
    for &id in &beside {
        play(&mut client, id);
    }
    match chapter.as_str() {
        BEFORE => {
            let quest = &book.records[&first];
            let (at, giver) = book.giver(CHARACTER, quest.giver_npc_id).unwrap();
            client.at = at;
            play_route(&mut client, quest, giver, &nodes, 1);
            assert_eq!(quest_status(&client.game, first), QuestStatus::Completed);
        }
        DURING => assert_eq!(quest_status(&client.game, middle), QuestStatus::Active),
        _ => assert_eq!(quest_status(&client.game, last), QuestStatus::Completed),
    }
    // `eligible` gives the player just the level a quest asks for.
    let mut state = told(client.game.state(), &later);
    at_level(&mut state);
    client.game = fixture.game(Some(state));
    for &id in &later {
        play(&mut client, id);
    }
    println!("{pack}: {} quests at level {level}, {chapter} Chapter 1", ids.len());
}
