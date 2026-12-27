//! The team dungeons of our optional packs, played by simulated groups (`sim_team.rs`): one,
//! three, five and ten players with mixed jobs and levels. Every group has to win, in a time that
//! fits an evening, and nobody may be able to do it without care for the tasks. The table prints
//! with `--nocapture`.
use osfr_tools::{
    character_store::CharacterState,
    encounter::{
        EncounterEngine,
        sim_team::{TeamClear, TeamRig},
    },
    opening_abilities::{JobAbility, OpeningAbilities},
    quest_engine::{CharacterEligibility, QuestEngine, QuestEvent},
};
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

const BRAWLER: i32 = 43;

struct World {
    dir: PathBuf,
    engine: EncounterEngine,
    abilities: OpeningAbilities,
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The shipped world with one pack laid over it, loaded as `Gameplay::load` does.
fn world(pack: &str) -> World {
    static SERIAL: AtomicU64 = AtomicU64::new(0);
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = std::env::temp_dir().join(format!("osfr-team-pack-{pack}-{}-{}", std::process::id(), SERIAL.fetch_add(1, Ordering::Relaxed)));
    osfr_tools::mods::build(&root.join("data/content"), &[root.join("../../packs").join(pack)], &dir)
        .unwrap_or_else(|e| panic!("{e}"));
    let mut engine = EncounterEngine::load(&dir, None).unwrap_or_else(|e| panic!("{e}"));
    engine.load_behaviours(&dir.join("behaviours.json")).unwrap();
    engine.load_field_enemies(&dir.join("field_enemies.json")).unwrap();
    engine.load_field_camps(&dir).unwrap();
    engine.load_field_battles(&dir.join("field_battles.json")).unwrap();
    engine.load_power_ups(&dir.join("power_ups.json")).unwrap();
    engine.prepare_fights().unwrap();
    let mut abilities = OpeningAbilities::load(&dir).unwrap();
    abilities.load_job_abilities(&dir.join("job_abilities.json")).unwrap();
    World { dir, engine, abilities }
}

fn home() -> CharacterState {
    CharacterState { guid: 1, zone_id: 0, position: [0.0; 3], rotation: [0.0, 0.0, 1.0] }
}

/// Jobs and levels a group mixes: strong ones and beginners at the lowest level allowed.
fn jobs(world: &World, players: usize, lowest: u32) -> Vec<(i32, u32)> {
    let known: Vec<i32> = [BRAWLER, 0, 2, 11, 12, 32, 35].into_iter()
        .filter(|job| world.abilities.job_slot(*job, 1, 20).is_some())
        .collect();
    let levels = [lowest + 4, lowest, lowest + 2, 20, lowest + 1];
    (0..players).map(|i| (known[i % known.len()], levels[i % levels.len()].clamp(lowest, 20))).collect()
}

fn bar(abilities: &OpeningAbilities, (job, level): (i32, u32)) -> Vec<JobAbility> {
    (1..=7).filter_map(|slot| abilities.job_slot(job, slot, level).cloned()).collect()
}

fn play(world: &World, id: u32, players: usize, lowest: u32, care: f32, slow_ms: u64) -> TeamClear {
    let jobs = jobs(world, players, lowest);
    let bars: Vec<_> = jobs.iter().map(|job| bar(&world.abilities, *job)).collect();
    let mut rig = TeamRig::enter(&world.engine, id, &home(), &jobs).unwrap();
    let clear = rig.play(&bars, care, slow_ms, 45 * 60_000).unwrap();
    println!(
        "{id} players {players:>2} care {care} late {slow_ms}: {} in {:.0} s, falls {:?}, room restarts {}, rooms {:?}, at most {} enemies and {} packets a step",
        if clear.won { "won" } else { "LOST" }, clear.seconds, clear.falls, clear.restarts, clear.rooms, clear.most_enemies, clear.busiest
    );
    if !clear.won {
        let run = rig.run().unwrap();
        for goal in &run.definition().objectives {
            println!("  {} {:?}", goal.id, run.goal(&goal.id));
        }
        for enemy in rig.arena.enemies().iter().filter(|e| e.health > 0) {
            println!("  {} at {:?} health {} dormant {}", enemy.guid & 0xff, enemy.position, enemy.health, enemy.dormant);
        }
        println!("  players at {:?}", rig.seats.iter().map(|s| (s.at, s.engine.player_health().0)).collect::<Vec<_>>());
    }
    clear
}

#[test]
fn the_room_that_remembers_is_won_by_every_size_of_group() {
    let world = world("plus-dungeon-remembers");
    for players in [1, 3, 5, 10] {
        for (care, slow) in [(0.8, 2_000), (0.3, 6_000)] {
            let clear = play(&world, 3_540_001, players, 8, care, slow);
            assert!(clear.won, "{players} players");
        }
    }
}

#[test]
fn soup_for_everyone_is_won_by_every_size_of_group() {
    let world = world("plus-dungeon-soup");
    for players in [1, 3, 5] {
        for (care, slow) in [(0.8, 2_000), (0.3, 6_000)] {
            let clear = play(&world, 3_540_011, players, 4, care, slow);
            assert!(clear.won, "{players} players");
        }
    }
}

/// Posy Almost's quest: only a win in the room itself counts, not the number of its door.
#[test]
fn a_win_counts_for_the_quest_about_the_room() {
    let world = world("plus-dungeon-remembers");
    let strong = CharacterEligibility {
        player_level: 20,
        job_levels: [("brawler".into(), 20)].into(),
        member: true,
        nonmember_quest_limit: 30,
        member_quest_limit: 30,
    };
    let mut quests = QuestEngine::from_split_content(&world.dir, 1, strong, None).unwrap();
    assert!(quests.offer(4_130_001, 9_790_300_001).changed);
    assert!(quests.accept(4_130_001).changed);
    for (fight, counted) in [(3_540_002, 0), (3_540_001, 1)] {
        quests.on_event(QuestEvent::CompleteDungeon { encounter_id: fight }).unwrap();
        assert_eq!(quests.progress(4_130_001).unwrap().counts, [counted, 0], "fight {fight}");
    }
}
