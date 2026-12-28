//! The battle count: which open battles and dungeons a lone player wins at the level they ask for.
//! A measurement, not a rule, so it is ignored and nothing in it can lose:
//!     cargo test --release --test battle_count -- --ignored --nocapture
//! `COUNT_ONLY=14003,14008` looks at those only. First the plain player of `simulate_clear`, a
//! Brawler but for two job battles; where that one does not win, the careful player of
//! `sim/person.rs`, four tries without and four with five potions. A battle that only the
//! plain player loses needs no change, and one meant for a group may be lost alone.
//!
//! `alone_damage_sweep` in the same way tries milder values of `alone_damage_percent` for the
//! battles of `COUNT_ONLY`: `COUNT_ALONE=100,75,60` and `COUNT_LEVEL=1,3` say which and at what level.
//! `COUNT_RANKED=health`, `damage` or `both` plays them with the numbers of the enemies' ranks in place
//! of the stated ones. In both tests `COUNT_TRIES=20` plays more tries than four, and `COUNT_FOES_FIRST=1`
//! has the careful player leave things that do nothing alone while something near them fights.
use osfr_tools::{
    character_store::CharacterState,
    encounter::{EncounterEngine, kits::WeaponFacts, sim::{SimEnd, person::Person}},
    opening_abilities::OpeningAbilities,
};
use serde_json::Value;
use std::{collections::BTreeMap, fs, path::{Path, PathBuf}};

const LIMIT_MS: u64 = 1_200_000;

fn data(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("data").join(rel)
}

fn json(rel: &str) -> Value {
    serde_json::from_slice(&fs::read(data(rel)).unwrap()).unwrap()
}

/// The job's own weapon and stones by the level its quests give them, from the balance runs of
/// 24 December 2026: weapons of Power 1 to 4 from levels 1, 4, 8 and 12.
fn person(items: &Value, job: i32, level: u32) -> Person {
    let (weapons, reach) = match job {
        12 => ([75151, 75152, 75156, 75162], 10.0),
        35 => ([75000, 75002, 75006, 75012], 15.0),
        _ => ([75030, 75032, 75036, 75042], 5.0),
    };
    let stones = match (job, level) {
        (_, ..5) => vec![],
        (12, 8..) => vec![(8, 4610), (12, 4514)],
        (12, _) => vec![(8, 4610), (12, 4518)],
        (35, _) => vec![(8, 4610), (12, 4530)],
        (_, 8..) => vec![(8, 4613), (12, 4529)],
        _ => vec![(8, 4610), (12, 4529)],
    };
    let id = weapons[[4, 8, 12].iter().filter(|&&from| from <= level).count()];
    let columns = items["columns"].as_array().unwrap();
    let row = items["rows"].as_array().unwrap().iter().find(|row| row[0] == id).unwrap();
    let field = |name: &str| row[1][columns.iter().position(|c| c == name).unwrap()].as_i64().unwrap() as i32;
    let weapon = WeaponFacts {
        item_id: id,
        item_text: [field("NameId"), field("DescriptionId")],
        power: field("PowerRating") as u32,
        ..Default::default()
    };
    Person { job, level, weapon, worn: stones, potions: 0, reach, foes_first: std::env::var_os("COUNT_FOES_FIRST").is_some(), seed: 0 }
}

fn engine() -> EncounterEngine {
    let content = data("content");
    let mut engine = EncounterEngine::load(&content, None).unwrap_or_else(|e| panic!("{e}"));
    engine.load_behaviours(&content.join("behaviours.json")).unwrap();
    engine.load_field_enemies(&content.join("field_enemies.json")).unwrap();
    engine.load_field_camps(&content).unwrap();
    engine.load_field_battles(&content.join("field_battles.json")).unwrap();
    engine.load_power_ups(&content.join("power_ups.json")).unwrap();
    engine
}

fn home() -> CharacterState {
    CharacterState { guid: 1, zone_id: 0, position: [0.0; 3], rotation: [0.0, 0.0, 1.0] }
}

/// The numbers of a list in the environment.
fn listed(name: &str) -> Option<Vec<u32>> {
    let list = std::env::var(name).ok()?;
    Some(list.split(',').map(|n| n.trim().parse().unwrap()).collect())
}

/// Health and damage of each kind as the careful player really meets it.
fn met(engine: &EncounterEngine, id: u32, person: &Person) -> BTreeMap<String, (u32, u32)> {
    engine.simulate_person(id, person, home(), 0).unwrap().foes
}

fn tries_each() -> u64 {
    listed("COUNT_TRIES").map_or(4, |n| u64::from(n[0].max(1)))
}

fn asked_level(fight: &Value) -> u32 {
    fight["entry"]["min_combat_level"].as_u64().unwrap_or(1).max(1) as u32
}

/// The careful player's tries: how many it wins, and all of them in words.
fn tries(engine: &EncounterEngine, id: u32, person: &Person) -> (u64, String) {
    let all = tries_each();
    let (mut won, mut seconds, mut knockouts, mut left) = (0, 0.0, 0, Vec::new());
    for seed in 0..all {
        match engine.simulate_person(id, &Person { seed, ..person.clone() }, home(), LIMIT_MS) {
            Ok(played) => {
                won += u64::from(played.end == SimEnd::Won);
                seconds += played.seconds / all as f32;
                knockouts += played.knockouts;
                if played.end != SimEnd::Won {
                    left = vec![format!("{:?}", played.end), played.left.join(",")];
                }
            }
            Err(why) => left = vec![why.to_string()],
        }
    }
    let potions = person.potions;
    (won, format!("[{potions} potions: {won}/{all}, {seconds:.0} s, {knockouts} knockouts {}] ", left.join(" ")))
}

#[test]
#[ignore = "a measurement of several minutes: COUNT_ONLY=14043 cargo test --release --test battle_count alone_damage_sweep -- --ignored --nocapture"]
fn alone_damage_sweep() {
    let engine = engine();
    let items = json("release/item-table.json");
    let shares = listed("COUNT_ALONE").unwrap_or_else(|| vec![100, 85, 75, 60, 45, 35, 25]);
    let ranked = std::env::var("COUNT_RANKED").unwrap_or_default();
    let ranked = (matches!(&*ranked, "health" | "both"), matches!(&*ranked, "damage" | "both"));
    println!("rank's own health, damage: {ranked:?}\nid\tlevel\talone %\tcareful player");
    for id in listed("COUNT_ONLY").expect("COUNT_ONLY names the battles") {
        let file = json(&format!("content/fights/{id}.json"));
        let anyone = person(&items, 43, asked_level(&file));
        let (stated, played) = (met(&engine, id, &anyone), met(&engine.eased(id, 100, ranked), id, &anyone));
        println!("{id}: health and damage in the file {stated:?}\n{id}: as played {played:?}");
        for (kind, row) in file["kinds"].as_object().unwrap() {
            let (Some(old), Some(new)) = (stated.get(kind), played.get(kind)) else { continue };
            assert!(!ranked.0 || row["max_health"].is_null() || old.0 != new.0, "{id} {kind}: health unchanged");
            assert!(!ranked.1 || row["damage"].is_null() || old.1 != new.1, "{id} {kind}: damage unchanged");
        }
        for level in listed("COUNT_LEVEL").unwrap_or_else(|| vec![asked_level(&file)]) {
            for &alone in &shares {
                let eased = engine.eased(id, alone, ranked);
                let person = person(&items, 43, level);
                let (won, bare) = tries(&eased, id, &person);
                let (_, sips) = tries(&eased, id, &Person { potions: 5, ..person });
                println!("{id}\t{level}\t{alone}\t{bare}{sips}");
                // Milder still would only be won again.
                if won == tries_each() {
                    break;
                }
            }
        }
    }
}

#[test]
#[ignore = "a measurement of several minutes: cargo test --release --test battle_count every_entrance -- --ignored --nocapture"]
fn every_entrance_alone_at_the_level_it_asks_for() {
    let engine = engine();
    let content = data("content");
    let mut abilities = OpeningAbilities::load(&content).unwrap();
    abilities.load_job_abilities(&content.join("job_abilities.json")).unwrap();
    let items = json("release/item-table.json");
    let only = listed("COUNT_ONLY");

    // Several entrances can lead to one battle: it is played once and counted for each.
    let mut battles = BTreeMap::<u32, (String, u32)>::new();
    let entrances = json("content/entrances.json");
    for row in entrances["entrances"].as_array().unwrap() {
        let title = row["title"].as_str().unwrap();
        match engine.entrance(row["guid"].as_u64().unwrap()) {
            Some((id, true)) if only.as_ref().is_none_or(|only| only.contains(&id)) => {
                battles.entry(id).or_insert_with(|| (title.to_owned(), 0)).1 += 1;
            }
            Some((_, true)) => {}
            _ => println!("closed\t{title}"),
        }
    }
    assert!(!battles.is_empty(), "no open battle to count");
    println!("id\ttitle\tdoors\tlevel\tdifficulty\talone %\tjob\tend\tseconds\tknockouts\thealth\tcareful player");
    let (mut count, mut hard) = (BTreeMap::<String, u32>::new(), Vec::new());
    for (id, (title, doors)) in battles {
        let file = json(&format!("content/fights/{id}.json"));
        let level = asked_level(&file);
        let job = match id { 14118 => 12, 14119 => 35, _ => 43 };
        let bar: Vec<_> = (1..=7).filter_map(|slot| abilities.job_slot(job, slot, level).cloned()).collect();
        let (end, plain) = match engine.simulate_clear(id, level, job, &bar, home()) {
            Ok(sim) => (format!("{:?}", sim.end), format!("{:.0}\t{}\t{}/{}", sim.seconds, sim.knockouts, sim.health, sim.max_health)),
            Err(why) => ("Refused".to_owned(), format!("{why}\t\t")),
        };
        *count.entry(end.clone()).or_default() += doors;
        let mut careful = String::new();
        if end != "Won" {
            let mut won = 0;
            for potions in [0, 5] {
                let (wins, words) = tries(&engine, id, &Person { potions, ..person(&items, job, level) });
                won = wins;
                careful += &words;
            }
            if won + 1 < tries_each() {
                hard.push(format!("{id} {title} (level {level})"));
            }
        }
        let share = file["rules"]["alone_damage_percent"].as_u64().unwrap_or(100);
        println!("{id}\t{title}\t{doors}\t{level}\t{}\t{share}\t{job}\t{end}\t{plain}\t{careful}", file["difficulty"]);
    }
    println!("the plain player, by entrance: {count:?}");
    println!("lost by both ({}):\n{}", hard.len(), hard.join("\n"));
}
