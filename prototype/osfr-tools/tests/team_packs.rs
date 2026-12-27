//! The team dungeons of our optional packs, played by simulated groups (`sim_team.rs`): one,
//! three, five and ten players with mixed jobs and levels. Every group has to win, in a time that
//! fits an evening, and nobody may be able to do it without care for the tasks. The table prints
//! with `--nocapture`.
use osfr_tools::{
    character_store::CharacterState,
    encounter::{
        EncounterEngine,
        director::{Life, fight::{GoalKind, GoalState, Side}},
        sim_team::{Skill, TeamClear, TeamRig},
        wire,
    },
    opening_abilities::{JobAbility, OpeningAbilities},
};
use std::{
    collections::BTreeSet,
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
    let mut told = Vec::new();
    for _ in 0..2_400 {
        rig.step(100).unwrap();
        told.extend(rig.seats[0].replies.iter().filter_map(|p| osfr_tools::chat::broadcast_text(p)));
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
    assert!(told.iter().any(|line| line.starts_with("This room is lost.")), "{told:?}");
    assert!(!told.iter().any(|line| line.contains("knocked out")), "nobody lay on the ground: {told:?}");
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

/// Where the last movement packet among `replies` puts `guid`.
fn moved(replies: &[Vec<u8>], guid: u64) -> Option<[f32; 3]> {
    let packet = replies.iter().rfind(|p| p.len() >= 22 && p.starts_with(&[125, 0]) && p[2..10] == guid.to_le_bytes())?;
    Some(std::array::from_fn(|i| f32::from_le_bytes(packet[10 + 4 * i..14 + 4 * i].try_into().unwrap())))
}

/// Guard Reli walks her own way down. She stands until somebody asks her, however many ask she sets off
/// once, she waits when everybody is far away, and nobody who left, came late or fell holds her up.
#[test]
fn guard_reli_walks_her_way_when_she_is_asked() {
    let world = world("plus-dungeon-remembers");
    let jobs = jobs(&world, 10, 18);
    let bars: Vec<_> = jobs.iter().map(|job| bar(&world.abilities, *job)).collect();
    let mut rig = TeamRig::enter(&world.engine, 3_540_001, &home(), &jobs).unwrap();
    // Long steps up to the Seal Stones: every `play` waits two seconds anew before anybody goes to them.
    for (goal, step) in [("posts", 5_000), ("clerk", 100)] {
        while rig.run().unwrap().goal(goal).unwrap().0 != GoalState::Done {
            assert!(!rig.play(&bars, &Skill::GOOD, step).unwrap().won && rig.now < 3_600_000, "{goal} is never done");
        }
    }
    let def = rig.run().unwrap().definition().clone();
    let slot = def.roster.iter().position(|slot| slot.key == "pim").unwrap();
    let (guid, start) = (def.guid(Some(slot)), def.roster[slot].spot);
    let way = &def.points["way_down"];
    let far = [start[0] - 200.0, start[1], start[2]];
    let stand = |rig: &mut TeamRig, at: [f32; 3]| rig.seats.iter_mut().for_each(|seat| seat.at = at);
    // Steps of a tenth of a second; the last place she was sent to, and how often she says that she comes.
    let walk = |rig: &mut TeamRig, ms: u64| {
        let (mut at, mut said) = (None, 0);
        for _ in 0..ms / 100 {
            rig.step(100).unwrap();
            at = moved(&rig.seats[9].replies, guid).or(at);
            said += rig.seats[9].replies.iter().filter(|p| p.windows(4).any(|w| w == 7_500_031_u32.to_le_bytes())).count();
        }
        (at, said)
    };

    // Nobody has asked: she stands, also with everybody beside her.
    stand(&mut rig, start);
    assert_eq!(walk(&mut rig, 10_000), (None, 0), "she went before anybody asked");

    // All ten ask. She says so once and goes once.
    (0..10).for_each(|i| rig.click(i, guid, start).unwrap());
    let (at, said) = walk(&mut rig, 3_000);
    let first = at.expect("she never set off");
    assert_eq!(said, 1);
    (0..10).for_each(|i| rig.click(i, guid, first).unwrap());

    // Whoever comes late sees her where she is now.
    let scene = redrawn(&rig, 4);
    let drawn = scene.iter().find(|p| p.starts_with(&[35, 0, 2, 0]) && p[4..12] == guid.to_le_bytes()).unwrap();
    let place: Vec<u8> = first.iter().flat_map(|v| v.to_le_bytes()).collect();
    assert!(drawn.windows(12).any(|w| w == place), "a late player sees her somewhere else than {first:?}");

    // Everyone falls until the room starts over: she stands at its beginning and can be asked again.
    let mut again = rig.clone();
    for _ in 0..600 {
        if again.run().unwrap().team_restarts() > rig.run().unwrap().team_restarts() {
            break;
        }
        (0..10).for_each(|i| again.act(i, |engine, now| Ok(engine.receive_arena_damage(u32::MAX, now))).unwrap());
        again.step(100).unwrap();
    }
    assert!(again.run().unwrap().team_restarts() > rig.run().unwrap().team_restarts(), "the room never started over");
    walk(&mut again, 15_000);
    stand(&mut again, start);
    assert_eq!(walk(&mut again, 5_000), (None, 0), "after a new start she went before anybody asked");
    again.click(3, guid, start).unwrap();
    let (at, said) = walk(&mut again, 3_000);
    assert!(at.is_some() && said == 1, "after a new start nobody could ask her: {at:?}, said {said}");

    // Everybody far away: she waits where she is. One of them comes back: she goes on.
    stand(&mut rig, far);
    let (stopped, said) = walk(&mut rig, 5_000);
    assert_eq!((stopped, said), (None, 0), "she went on alone");
    assert_eq!(rig.run().unwrap().goal("pim").unwrap().0, GoalState::Active);
    // The one who comes back is not the one who drives the run, who has gone.
    rig.drop_member(0);
    let mut here = first;
    let mut last = 0;
    for _ in 0..600 {
        if rig.run().unwrap().goal("pim").unwrap().0 == GoalState::Done {
            break;
        }
        rig.seats[9].at = here;
        if let (Some(at), _) = walk(&mut rig, 100) {
            here = at;
            // Never back, and always on her way.
            let near = |i: usize| (0..3).map(|a| (way[i][a] - here[a]).powi(2)).sum::<f32>();
            let leg = (0..way.len()).min_by(|a, b| near(*a).total_cmp(&near(*b))).unwrap();
            assert!(leg >= last, "she turned round at {here:?}");
            last = leg;
        }
    }
    assert_eq!(rig.run().unwrap().goal("pim").unwrap().0, GoalState::Done, "she stopped at {here:?}");
    assert_eq!(last, way.len() - 1);

    // The group ran past the fights: with her arrival the last of them leave, and no later ones come.
    let walkers = |rig: &TeamRig| {
        let run = rig.run().unwrap();
        def.roster.iter().enumerate()
            .filter(|(i, slot)| slot.tags.iter().any(|tag| tag.starts_with("wave:walk_")) && run.life(def.guid(Some(*i))) == Some(Life::Alive))
            .count()
    };
    walk(&mut rig, 15_000);
    assert_eq!(walkers(&rig), 0, "enemies of the way down after she has arrived");
}

/// What member `who` is sent when their client asks for the whole scene again.
fn redrawn(rig: &TeamRig, who: usize) -> Vec<Vec<u8>> {
    let mut rig = rig.clone();
    rig.seats[who].replies.clear();
    let profile = rig.seats[who].profile;
    rig.act(who, |engine, now| engine.on_zone_ready(profile, now)).unwrap();
    std::mem::take(&mut rig.seats[who].replies)
}

/// What a player is sent who comes into the running battle.
fn joined(rig: &TeamRig, world: &World, id: u32) -> Vec<Vec<u8>> {
    let mut rig = rig.clone();
    let mut seat = rig.seats[0].clone();
    seat.guid = 99;
    seat.engine = world.engine.clone();
    seat.engine.set_player_guid(seat.guid);
    seat.engine.set_player_job(seat.profile, 20);
    seat.engine.begin(id, CharacterState { guid: seat.guid, ..home() }, seat.profile).unwrap();
    seat.replies.clear();
    rig.arena.members.insert(seat.guid);
    rig.seats.push(seat);
    let (who, profile) = (rig.seats.len() - 1, rig.seats[0].profile);
    rig.act(who, |engine, now| engine.on_zone_ready(profile, now)).unwrap();
    std::mem::take(&mut rig.seats[who].replies)
}

/// A mark is a plain stone or lamp of the client's. The light over it is what tells players that there is
/// something to do, so everybody gets it with the mark. A mark that is used up goes, and its light with it.
#[test]
fn every_mark_of_the_team_dungeons_has_its_light() {
    for (pack, id, lowest) in [("plus-dungeon-remembers", 3_540_001, 18), ("plus-dungeon-tears", 3_540_021, 13), ("plus-dungeon-soup", 3_540_011, 4)] {
        let world = world(pack);
        let jobs = jobs(&world, 5, lowest);
        let bars: Vec<_> = jobs.iter().map(|job| bar(&world.abilities, *job)).collect();
        let mut rig = TeamRig::enter(&world.engine, id, &home(), &jobs).unwrap();
        let def = rig.run().unwrap().definition().clone();
        let marks: Vec<_> = def.roster.iter().enumerate()
            .filter(|(_, slot)| slot.side != Side::Enemy)
            .filter_map(|(i, slot)| {
                let guid = def.guid(Some(i));
                Some((i, slot, guid, wire::attach(guid, wire::OVERHEAD_TAG, def.resolved[&slot.kind].overhead_effect_id?, 0)))
            })
            .collect();
        assert!(!marks.is_empty(), "{pack} has no lit marks");
        let drawn = |replies: &[Vec<u8>], guid: u64| replies.iter().position(|p| p.starts_with(&[35, 0, 2, 0]) && p[4..12] == guid.to_le_bytes());
        // Whether the goal at this place is done.
        let done = |rig: &TeamRig, spot: [f32; 3]| def.objectives.iter().any(|goal| {
            goal.kind == GoalKind::Hold && def.points[&def.holds[goal.target.point.as_ref().unwrap()].points].contains(&spot)
                && rig.run().is_some_and(|run| run.goal(&goal.id).unwrap().0 == GoalState::Done)
        });
        let (mut seen, mut used, mut held) = (BTreeSet::new(), BTreeSet::new(), false);
        loop {
            // Together at the places of a goal: when it is done, its lights go out for everybody.
            let goal = def.objectives.iter().find(|goal| goal.kind == GoalKind::Hold);
            if let Some(goal) = goal.filter(|goal| !held && rig.run().is_some_and(|run| run.goal(&goal.id).unwrap().0 == GoalState::Active)) {
                let mut team = rig.clone();
                let places = &def.points[&def.holds[goal.target.point.as_ref().unwrap()].points];
                team.seats.iter_mut().enumerate().for_each(|(i, seat)| seat.at = places[i % places.len()]);
                let mut sent = vec![Vec::new(); 5];
                for _ in 0..100 {
                    team.step(100).unwrap();
                    team.seats.iter().zip(&mut sent).for_each(|(seat, sent)| sent.extend(seat.replies.iter().cloned()));
                }
                assert_eq!(team.run().unwrap().goal(&goal.id).unwrap().0, GoalState::Done, "{pack}: {}", goal.id);
                for (_, slot, guid, _) in marks.iter().filter(|mark| places.contains(&mark.1.spot)) {
                    let out = wire::detach(*guid, wire::OVERHEAD_TAG);
                    assert!(sent.iter().all(|sent| sent.iter().filter(|p| **p == out).count() == 1), "{pack}: the light of {}", slot.key);
                }
                held = true;
            }
            // As the marks appear in the running game.
            for (who, seat) in rig.seats.iter().enumerate() {
                for (_, slot, guid, light) in &marks {
                    if let Some(at) = drawn(&seat.replies, *guid) {
                        assert!(seat.replies[at..].contains(light) || done(&rig, slot.spot), "{pack}: player {who} sees {} without its light", slot.key);
                    }
                }
            }
            let Some(run) = rig.run() else { break };
            let lives = serde_json::to_value(run.save()).unwrap()["lives"].clone();
            let now: BTreeSet<usize> = marks.iter().map(|mark| mark.0).filter(|&i| lives[i] == 1).collect();
            // For whoever comes back to the scene.
            let scene = redrawn(&rig, 4);
            for (i, slot, guid, light) in &marks {
                if now.contains(i) && let Some(at) = drawn(&scene, *guid) {
                    assert_eq!(scene[at..].contains(light), !done(&rig, slot.spot), "{pack}: the light of {} for who comes back", slot.key);
                    seen.insert(*i);
                }
            }
            // Whoever joins gets each of them once.
            let scene = joined(&rig, &world, id);
            for (i, slot, guid, light) in marks.iter().filter(|mark| now.contains(&mark.0) && !done(&rig, mark.1.spot)) {
                let spawns = scene.iter().filter(|p| p.starts_with(&[35, 0, 2, 0]) && p[4..12] == guid.to_le_bytes()).count();
                let lights = scene.iter().filter(|p| *p == light).count();
                assert_eq!((spawns, lights), (1, 1), "{pack}: {} (mark {i}) for who joins", slot.key);
            }
            // The first of each kind that is clicked goes and stays away.
            for (i, slot, guid, light) in &marks {
                if used.contains(&slot.kind) || def.interact(*i).is_none() || !seen.contains(i) || !now.contains(i) {
                    continue;
                }
                let mut clicked = rig.clone();
                clicked.seats[0].replies.clear();
                clicked.click(0, *guid, slot.spot).unwrap();
                let mut sent = clicked.seats[0].replies.clone();
                for _ in 0..50 {
                    clicked.step(100).unwrap();
                    sent.extend(clicked.seats[0].replies.iter().cloned());
                }
                let gone = sent.iter().position(|p| p.starts_with(&[35, 0, 3, 0]) && p[6..14] == guid.to_le_bytes());
                let gone = gone.unwrap_or_else(|| panic!("{pack}: {} is used up and still stands there", slot.key));
                assert!(!sent[gone..].contains(light), "{pack}: the light of {} comes back", slot.key);
                assert!(!redrawn(&clicked, 4).contains(light), "{pack}: {} is used up and lit for who comes back", slot.key);
                used.insert(slot.kind.clone());
            }
            // Longer than the time a player needs for a task, which begins anew with each call.
            if rig.play(&bars, &Skill::GOOD, 3_000).unwrap().won || rig.now > 3_600_000 {
                break;
            }
        }
        // By kind: a quick group picks up a single splinter between two looks.
        let kinds: BTreeSet<_> = marks.iter().map(|(_, slot, ..)| &slot.kind).collect();
        let stood: BTreeSet<_> = marks.iter().filter(|(i, ..)| seen.contains(i)).map(|(_, slot, ..)| &slot.kind).collect();
        assert_eq!(stood, kinds, "{pack}: the kinds that stood there in {} s", rig.now / 1_000);
        let clicks: BTreeSet<_> = marks.iter().filter(|(i, ..)| def.interact(*i).is_some()).map(|(_, slot, ..)| slot.kind.clone()).collect();
        assert_eq!(clicks, used, "{pack}: the kinds that were clicked");
        assert!(held, "{pack}: nobody held its places");
        println!("{pack}: {} marks with a light, used up: {used:?}", marks.len());
    }
}
