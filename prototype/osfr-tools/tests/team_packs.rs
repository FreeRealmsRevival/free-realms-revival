//! The team dungeons of our optional packs, played by simulated groups (`sim_team.rs`): one,
//! three, five and ten players with mixed jobs and levels. Every group has to win, in a time that
//! fits an evening, and nobody may be able to do it without care for the tasks. The table prints
//! with `--nocapture`.
use osfr_tools::{
    character_store::CharacterState,
    encounter::{
        EncounterEngine,
        director::fight::GoalState,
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
    report(&rig, &format!("{id} players {players:>2} {skill:?}"), &clear);
    clear
}

fn report(rig: &TeamRig, who: &str, clear: &TeamClear) {
    println!(
        "{who}: {} in {:.0} s, still for {:.0} s, falls {:?}, room restarts {}, rooms {:?}, at most {} enemies and {} packets a step",
        if clear.won { "won" } else { "LOST" }, clear.seconds, clear.still, clear.falls, clear.restarts, clear.rooms,
        clear.most_enemies, clear.busiest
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
}

/// (R) Longer than any fight for a goal takes a clumsy group. Whoever meets it has nothing left to do.
const STILL_S: f32 = 150.0;

/// Plays every row side by side, prints them all, and only then complains.
fn play_all(pack: &str, id: u32, lowest: u32, rows: &[(usize, Skill)]) -> Vec<TeamClear> {
    let world = world(pack);
    let clears: Vec<_> = rows.iter().map(|(players, skill)| play(&world, id, *players, lowest, skill)).collect();
    let lost: Vec<_> = rows.iter().zip(&clears).filter(|(_, clear)| !clear.won).map(|(row, _)| row).collect();
    assert!(lost.is_empty(), "lost: {lost:?}");
    let still: Vec<_> = clears.iter().map(|clear| clear.still).collect();
    assert!(still.iter().all(|s| *s < STILL_S), "nothing moved on for {still:?} s");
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

/// The ducks want soup, not players: with a team that only stands there they reach their kettles, and
/// the room starts again. (A real run with ten idle players had shown them round the players instead.)
#[test]
fn nobody_keeps_the_ducks_from_the_kettles_by_standing_there() {
    let world = world("plus-dungeon-soup");
    let jobs = jobs(&world, 3, 4);
    let mut rig = TeamRig::enter(&world.engine, 3_540_011, &home(), &jobs).unwrap();
    let run = rig.run().unwrap();
    let kettles: Vec<_> = run.definition().roster.iter().filter(|slot| slot.key.starts_with("kettle_")).map(|slot| slot.spot).collect();
    assert_eq!(kettles.len(), 3);
    let mut reached = [false; 3];
    for _ in 0..240 {
        rig.wait(1_000).unwrap();
        for (kettle, reached) in kettles.iter().zip(&mut reached) {
            *reached |= rig.arena.enemies().iter().any(|e| {
                e.health > 0 && !e.dormant && (e.position[0] - kettle[0]).hypot(e.position[2] - kettle[2]) < 4.0
            });
        }
        if rig.run().is_none_or(|run| run.team_restarts() > 0) {
            break;
        }
    }
    println!("kettles reached {reached:?} after {} ms", rig.now);
    assert_eq!(reached, [true; 3]);
    assert!(rig.run().is_none_or(|run| run.team_restarts() > 0), "a broken kettle starts the room again");
}

/// Which part of its script the run is in.
fn phase(rig: &TeamRig) -> u64 {
    rig.run().map_or(0, |run| serde_json::to_value(run.save()).unwrap()["phase"].as_u64().unwrap())
}

/// Whether the places called `marks` are drawn.
fn drawn(rig: &TeamRig, marks: &str) -> bool {
    let run = rig.run().unwrap();
    let saved = serde_json::to_value(run.save()).unwrap();
    let mut lives = run.definition().roster.iter().zip(saved["lives"].as_array().unwrap());
    lives.any(|(slot, life)| slot.key.starts_with(marks) && life == 1)
}

/// While the boss can't be hurt the way on is a task. A team that doesn't do it falls, and one player who is
/// left alone in that very moment can still do it. The marks to stand on are drawn only in the parts in which
/// they count, or they would call players away from what they have to do.
fn a_shielded_boss_waits_for_nobody(pack: &str, id: u32, lowest: u32, shielded: [(u64, bool); 2], marks: &str) {
    let world = world(pack);
    for players in [1, 3, 5, 10] {
        let jobs = jobs(&world, players, lowest);
        let bars: Vec<_> = jobs.iter().map(|job| bar(&world.abilities, *job)).collect();
        let mut rig = TeamRig::enter(&world.engine, id, &home(), &jobs).unwrap();
        for (part, count) in shielded {
            while phase(&rig) != part {
                let counts = shielded.contains(&(phase(&rig), true));
                assert!(counts || !drawn(&rig, marks), "{marks} are drawn before part {part}");
                rig.play(&bars, &Skill::GOOD, 3_000).unwrap();
                assert!(rig.now < 3_600_000 && rig.run().is_some(), "part {part} never begins");
            }
            assert_eq!(drawn(&rig, marks), count, "{marks} in part {part}");
            let (mut idle, before) = (rig.clone(), rig.run().unwrap().team_restarts());
            while idle.run().is_some_and(|run| run.team_restarts() == before) {
                idle.wait(1_000).unwrap();
                assert!(idle.now - rig.now < 300_000, "{players} idle players wait in part {part} for ever");
            }
            println!("{id} players {players} idle in part {part}: the room starts again after {} s", (idle.now - rig.now) / 1_000);
            let mut alone = rig.clone();
            (1..players).for_each(|i| alone.drop_member(i));
            let clear = alone.play(&bars, &Skill::GOOD, 40 * 60_000).unwrap();
            report(&alone, &format!("{id} alone of {players} from part {part}"), &clear);
            assert!(clear.won && clear.still < STILL_S, "nothing moves on after part {part}");
        }
    }
}

#[test]
fn latchwick_waits_for_nobody() {
    a_shielded_boss_waits_for_nobody("plus-dungeon-remembers", 3_540_001, 18, [(11, true), (12, true)], "clock_");
}

#[test]
fn lukov_waits_for_nobody() {
    a_shielded_boss_waits_for_nobody("plus-dungeon-tears", 3_540_021, 13, [(7, false), (11, true)], "ring_");
}

/// In every room four of five players leave for good. Whoever is left can still win, or falls and may try
/// again: no room waits for people who are gone.
fn one_of_five_stays(pack: &str, id: u32, lowest: u32) {
    let world = world(pack);
    let jobs = jobs(&world, 5, lowest);
    let bars: Vec<_> = jobs.iter().map(|job| bar(&world.abilities, *job)).collect();
    let mut rig = TeamRig::enter(&world.engine, id, &home(), &jobs).unwrap();
    let goals: Vec<String> = rig.run().unwrap().definition().objectives.iter().map(|goal| goal.id.clone()).collect();
    let mut stuck = Vec::new();
    'goals: for (i, goal) in goals.iter().enumerate() {
        // Ten seconds into the goal the others are gone.
        while rig.run().is_some_and(|run| run.goal(goal).unwrap().0 == GoalState::Waiting) {
            let clear = rig.play(&bars, &Skill::GOOD, 5_000).unwrap();
            // The treasure takes about four seconds, so it can begin and end within one step.
            if clear.won && i + 1 == goals.len() {
                println!("{id}: {goal} was over before anybody could leave");
                break 'goals;
            }
            assert!(rig.now < 3_600_000 && !clear.won, "{goal} never begins");
        }
        rig.play(&bars, &Skill::GOOD, 10_000).unwrap();
        // Nobody has to press an idle team in every room, so this is only told.
        let (mut idle, before) = (rig.clone(), rig.run().map(|run| run.team_restarts()));
        idle.wait(300_000).unwrap();
        let after = idle.run().map(|run| (run.team_restarts(), run.goal(goal).unwrap()));
        println!("{id} idle from {goal}: restarts {before:?}, after five minutes {after:?}");
        let mut alone = rig.clone();
        (1..5).for_each(|i| alone.drop_member(i));
        let clear = alone.play(&bars, &Skill::GOOD, 40 * 60_000).unwrap();
        report(&alone, &format!("{id} alone from {goal}"), &clear);
        if !clear.won || clear.still >= STILL_S {
            stuck.push(goal);
        }
    }
    assert!(stuck.is_empty(), "nothing moves on after {stuck:?}");
}

#[test]
fn who_is_left_alone_in_a_room_of_the_seal_can_go_on() {
    one_of_five_stays("plus-dungeon-remembers", 3_540_001, 18);
}

#[test]
fn who_is_left_alone_in_a_room_of_the_isle_can_go_on() {
    one_of_five_stays("plus-dungeon-tears", 3_540_021, 13);
}

#[test]
fn who_is_left_alone_in_the_soup_can_go_on() {
    one_of_five_stays("plus-dungeon-soup", 3_540_011, 4);
}
