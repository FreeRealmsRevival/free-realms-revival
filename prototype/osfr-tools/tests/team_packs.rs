//! The team dungeons of our optional packs, played by simulated groups (`sim_team.rs`): one,
//! three, five and ten players with mixed jobs and levels. Every group has to win, in a time that
//! fits an evening, and nobody may be able to do it without care for the tasks. The table prints
//! with `--nocapture`.
use osfr_tools::{
    character_store::CharacterState,
    encounter::{
        EncounterEngine,
        sim_team::{Skill, TeamClear, TeamRig},
    },
    opening_abilities::{JobAbility, OpeningAbilities},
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

fn play(world: &World, id: u32, players: usize, lowest: u32, skill: &Skill) -> TeamClear {
    let jobs = jobs(world, players, lowest);
    let bars: Vec<_> = jobs.iter().map(|job| bar(&world.abilities, *job)).collect();
    let mut rig = TeamRig::enter(&world.engine, id, &home(), &jobs).unwrap();
    let clear = rig.play(&bars, skill, 60 * 60_000).unwrap();
    println!(
        "{id} players {players:>2} {skill:?}: {} in {:.0} s, falls {:?}, room restarts {}, rooms {:?}, at most {} enemies and {} packets a step",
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

/// Plays every row side by side, prints them all, and only then complains.
fn play_all(pack: &str, id: u32, lowest: u32, rows: &[(usize, Skill)]) -> Vec<TeamClear> {
    let world = world(pack);
    let clears: Vec<_> = rows.iter().map(|(players, skill)| play(&world, id, *players, lowest, skill)).collect();
    let lost: Vec<_> = rows.iter().zip(&clears).filter(|(_, clear)| !clear.won).map(|(row, _)| row).collect();
    assert!(lost.is_empty(), "lost: {lost:?}");
    clears
}

#[test]
fn the_seal_under_briarheart_is_won_by_every_size_of_group() {
    let rows = [1, 3, 5, 10].map(|players| (players, Skill::GOOD));
    play_all("plus-dungeon-remembers", 3_540_001, 18, &rows);
}

/// Late, a third of the warnings missed, one player who only stands about: three and five such
/// players still win, and no more than twice does a room start again.
#[test]
fn clumsy_groups_win_the_seal_by_the_third_try() {
    let rows: Vec<_> = [3, 5].into_iter()
        .flat_map(|players| (1..=4).map(move |seed| (players, Skill { seed, ..Skill::CLUMSY })))
        .collect();
    let clears = play_all("plus-dungeon-remembers", 3_540_001, 18, &rows);
    let restarts: Vec<_> = clears.iter().map(|clear| clear.restarts).collect();
    assert!(restarts.iter().all(|n| *n <= 2), "room restarts {restarts:?}");
}

#[test]
fn under_the_isle_of_tears_is_won_by_every_size_of_group() {
    let rows = [1, 3, 5, 10].map(|players| (players, Skill::GOOD));
    play_all("plus-dungeon-tears", 3_540_021, 13, &rows);
}

#[test]
fn clumsy_groups_free_lukov_by_the_third_try() {
    let rows: Vec<_> = [3, 5].into_iter()
        .flat_map(|players| (1..=4).map(move |seed| (players, Skill { seed, ..Skill::CLUMSY })))
        .collect();
    let clears = play_all("plus-dungeon-tears", 3_540_021, 13, &rows);
    let restarts: Vec<_> = clears.iter().map(|clear| clear.restarts).collect();
    assert!(restarts.iter().all(|n| *n <= 2), "room restarts {restarts:?}");
}

#[test]
fn soup_for_everyone_is_won_by_every_size_of_group() {
    let rows: Vec<_> = [1, 3, 5].into_iter()
        .flat_map(|players| [(players, Skill::GOOD), (players, Skill::CLUMSY)])
        .collect();
    play_all("plus-dungeon-soup", 3_540_011, 4, &rows);
}
