//! Team dungeons (`encounter/director/team.rs`): strength by the number of players, places held
//! together, a wipe that starts the room again and not the dungeon, and what each player who
//! took part is paid. The group runs without a server on `sim_team::TeamRig`, which does what
//! the gateway's arena driver does.
use osfr_tools::encounter::{
    EncounterEngine, EncounterPhase, FightFact, director::fight::GoalState, sim_team::TeamRig,
};
use serde_json::{Value, json};

#[path = "support/fight_kit.rs"]
mod fight_kit;
use fight_kit::*;

const ID: u32 = 3_549_000;

/// Two rooms: two grunts, then two levers held together, then a chief.
fn dungeon(team: Value) -> Value {
    json!({
        "schema_version": 1, "id": ID, "kind": "battle", "place": arena(), "source": source(),
        "rules": {"team": team, "group_max": 10},
        "kinds": {
            "grunt": {"definition_id": 7001, "name": "Grunt", "name_id": 1, "model_id": 3, "max_health": 100, "damage": 1},
            "chief": {"definition_id": 7003, "name": "Chief", "name_id": 1, "model_id": 3, "rank": "boss",
                      "boss": true, "max_health": 1000, "damage": 1}
        },
        "actors": {
            "g1": {"definition": "grunt", "at": [10, 0, 0], "tags": ["guards"]},
            "g2": {"definition": "grunt", "at": [12, 0, 0], "tags": ["guards"]},
            "chief": {"definition": "chief", "at": [60, 0, 0], "boss": true, "dormant": true, "tags": ["chief"]}
        },
        "points": {"levers": [[40, 0, -6], [40, 0, 6]]},
        "holds": {"levers": {"points": "levers", "radius": 3, "needs": [1, 2], "ms": 2000}},
        "objectives": [
            {"id": "guards", "kind": "defeat", "target": {"tag": "guards"}, "primary": true,
             "checkpoint": {"at": [30, 0, 0]}},
            {"id": "levers", "kind": "hold", "target": {"point": "levers"}, "primary": true},
            {"id": "chief", "kind": "defeat", "target": {"actor": "chief"}, "primary": true}
        ],
        "script": [{"id": "in", "when": {"objective_done": {"id": "levers"}}, "do": [{"wake": {"tag": "actor:chief"}}]}],
        "rewards": {"coins": 100}
    })
}

fn group(team: Value, players: usize) -> (std::path::PathBuf, EncounterEngine, TeamRig) {
    let (dir, engine) = engine_with(&[dungeon(team)]);
    let mut rig = TeamRig::enter(&engine, ID, &home(), &vec![(BRAWLER, 10); players]).unwrap();
    rig.wait(300).unwrap();
    (dir, engine, rig)
}

fn guid(rig: &TeamRig, actor: &str) -> u64 {
    let fight = rig.run().unwrap().definition();
    let i = fight.roster.iter().position(|slot| slot.key == actor).unwrap();
    fight.guid(Some(i))
}

fn health(rig: &TeamRig, actor: &str) -> u32 {
    let guid = guid(rig, actor);
    rig.arena.enemies().iter().find(|e| e.guid == guid).unwrap().health
}

/// `who` hit the actor until it falls, walking along with it.
fn defeat(rig: &mut TeamRig, who: &[usize], actor: &str) {
    let guid = guid(rig, actor);
    for _ in 0..600 {
        let at = rig.arena.enemies().iter().find(|e| e.guid == guid).unwrap();
        if at.health == 0 {
            return;
        }
        let at = at.position;
        for &i in who {
            rig.seats[i].at = [at[0] + 1.0, at[1], at[2]];
            let (from, profile) = (rig.seats[i].at, rig.seats[i].profile);
            rig.act(i, |engine, now| engine.attack(guid, from, profile, 0, now)).unwrap();
        }
        rig.step(100).unwrap();
    }
    panic!("{actor} still stands");
}

fn knock_out(rig: &mut TeamRig, i: usize) {
    rig.act(i, |engine, now| Ok(engine.receive_arena_damage(u32::MAX, now))).unwrap();
}

fn state(rig: &TeamRig, goal: &str) -> GoalState {
    rig.run().unwrap().goal(goal).unwrap().0
}

fn first_room(rig: &mut TeamRig) {
    defeat(rig, &[0], "g1");
    defeat(rig, &[0], "g2");
    rig.wait(300).unwrap();
    assert_eq!(state(rig, "guards"), GoalState::Done);
}

fn hold_levers(rig: &mut TeamRig) {
    let last = rig.seats.len() - 1;
    rig.seats[0].at = [40., 0., -6.];
    rig.seats[last].at = if last == 0 { [40., 0., -6.] } else { [40., 0., 6.] };
    rig.wait(2_500).unwrap();
    assert_eq!(state(rig, "levers"), GoalState::Done);
}

#[test]
fn strength_follows_the_players_from_one_to_ten() {
    let team = json!({"health_per_player": 50, "damage_per_player": 0});
    let mut last = 0;
    let alone = health(&group(team.clone(), 1).2, "g1");
    for players in 1..=10_usize {
        let (dir, _, rig) = group(team.clone(), players);
        let now = health(&rig, "g1");
        assert_eq!(now, alone * (100 + 50 * (players as u32 - 1)) / 100, "{players}");
        assert!(now > last);
        last = now;
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn an_enemy_keeps_its_wounds_in_proportion_when_somebody_leaves() {
    let (dir, _, mut rig) = group(json!({"health_per_player": 100}), 2);
    let (full, chief) = (health(&rig, "g1"), health(&rig, "chief"));
    rig.drop_member(1);
    rig.wait(300).unwrap();
    assert_eq!(health(&rig, "g1"), full / 2);
    assert_eq!(health(&rig, "chief"), chief / 2, "who waits is scaled as well");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn two_places_need_two_players_at_the_same_time() {
    let (dir, _, mut rig) = group(json!({}), 3);
    first_room(&mut rig);
    for seat in &mut rig.seats {
        seat.at = [40., 0., -6.];
    }
    rig.wait(5_000).unwrap();
    assert_eq!(state(&rig, "levers"), GoalState::Active, "three on one lever hold one lever");
    // Too short: the second lever is let go before its time.
    rig.seats[1].at = [40., 0., 6.];
    rig.wait(1_000).unwrap();
    rig.seats[1].at = [40., 0., 20.];
    rig.wait(1_500).unwrap();
    assert_eq!(state(&rig, "levers"), GoalState::Active);
    rig.seats[1].at = [40., 0., 6.];
    rig.wait(2_500).unwrap();
    assert_eq!(state(&rig, "levers"), GoalState::Done);
    assert!(rig.run().unwrap().life(guid(&rig, "chief")) == Some(osfr_tools::encounter::director::Life::Alive));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn one_player_alone_can_hold_what_a_group_must_share() {
    let (dir, _, mut rig) = group(json!({}), 1);
    first_room(&mut rig);
    hold_levers(&mut rig);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_fallen_team_starts_the_room_again_and_not_the_dungeon() {
    let (dir, _, mut rig) = group(json!({"restarts": 2}), 3);
    first_room(&mut rig);
    hold_levers(&mut rig);
    let chief = guid(&rig, "chief");
    let from = [59., 0., 0.];
    rig.seats[0].at = from;
    rig.act(0, |engine, now| engine.attack(chief, from, BRAWLER, 0, now)).unwrap();
    for i in 0..3 {
        knock_out(&mut rig, i);
    }
    rig.wait(6_500).unwrap();
    assert_eq!(state(&rig, "guards"), GoalState::Done, "the first room stays won");
    assert_eq!(health(&rig, "g1"), 0);
    assert_eq!(state(&rig, "levers"), GoalState::Active, "the second starts from its beginning");
    let row = rig.arena.enemies().iter().find(|e| e.guid == chief).unwrap();
    assert!(row.dormant && row.health > 0, "the chief waits for the levers again");
    for seat in &rig.seats {
        assert_eq!(seat.at, [30., 0., 0.], "everybody stands where the room begins");
        let (health, most) = seat.engine.player_health();
        assert_eq!(health, most);
        assert_eq!(seat.engine.run_phase(), Some(EncounterPhase::Fighting));
    }
    // And the room can be won now.
    hold_levers(&mut rig);
    defeat(&mut rig, &[0, 1, 2], "chief");
    walk_out(&mut rig);
    assert!(rig.seats.iter().all(|seat| seat.engine.run_phase() == Some(EncounterPhase::Won)));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_wipe_in_the_first_room_brings_its_enemies_back() {
    let (dir, _, mut rig) = group(json!({}), 2);
    defeat(&mut rig, &[0], "g1");
    let full = health(&rig, "g2");
    knock_out(&mut rig, 0);
    knock_out(&mut rig, 1);
    rig.wait(6_500).unwrap();
    assert_eq!((health(&rig, "g1"), health(&rig, "g2")), (full, full));
    first_room(&mut rig);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_dungeon_is_lost_after_the_last_try() {
    let (dir, _, mut rig) = group(json!({"restarts": 1}), 2);
    for tries in 0..2 {
        assert_eq!(rig.seats[0].engine.run_phase(), Some(EncounterPhase::Fighting), "{tries}");
        knock_out(&mut rig, 0);
        knock_out(&mut rig, 1);
        // Who just stood up cannot be hurt for 3.5 seconds.
        rig.wait(8_000).unwrap();
    }
    assert!(rig.seats.iter().all(|seat| seat.engine.run_phase() == Some(EncounterPhase::Lost)));
    assert!(rig.seats.iter().all(|seat| seat.rewards.is_empty()));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_team_without_lives_stays_down_until_the_room_is_done() {
    let (dir, _, mut rig) = group(json!({"lives_per_player": 0}), 2);
    knock_out(&mut rig, 1);
    rig.wait(30_000).unwrap();
    assert_eq!(rig.seats[1].engine.player_health().0, 0, "no life left to stand up with");
    first_room(&mut rig);
    rig.wait(3_000).unwrap();
    assert!(rig.seats[1].engine.player_health().0 > 0, "the room is done");
    let _ = std::fs::remove_dir_all(dir);
}

/// Out through the open door: the first to leave ends the run for everybody.
fn walk_out(rig: &mut TeamRig) {
    rig.wait(2_000).unwrap();
    rig.seats[0].at = [0., 0., 20.];
    rig.wait(1_000).unwrap();
}

#[test]
fn a_dungeon_waits_for_a_team_that_lost_its_connection() {
    let (dir, engine, mut rig) = group(json!({"restarts": 1, "keep_s": 180}), 2);
    first_room(&mut rig);
    let away = rig.seats[0].at;
    rig.drop_member(0);
    rig.drop_member(1);
    assert!(!rig.arena.clone().keep(rig.now, 0), "who left on purpose is not waited for");
    rig.arena.away.extend([1, 2]);
    assert!(!rig.arena.clone().keep(rig.now, 8), "a server keeps only so many");
    assert!(rig.arena.keep(rig.now, 0) && rig.arena.is_kept());
    assert!(!rig.arena.clone().keep(rig.now + 180_000, 0), "and not for ever");
    // Two minutes later the second player is back with a new session.
    rig.now += 120_000;
    let mut back = TeamRig::enter(&engine, ID, &home(), &[(BRAWLER, 10)]).unwrap().seats.remove(0);
    back.engine.set_player_guid(2);
    back.guid = 2;
    assert_ne!(back.at, away);
    rig.seats[1] = back;
    rig.arena.wake(rig.now);
    rig.arena.members.insert(2);
    rig.wait(2_500).unwrap();
    assert_eq!(state(&rig, "guards"), GoalState::Done, "what the team had done stays done");
    assert_eq!(rig.seats[1].at, [30., 0., 0.], "they stand where the room begins");
    // It cost no try: the team may still fall once.
    knock_out(&mut rig, 1);
    rig.wait(6_500).unwrap();
    assert_eq!(rig.seats[1].engine.run_phase(), Some(EncounterPhase::Fighting));
    hold_levers_alone(&mut rig, 1);
    let _ = std::fs::remove_dir_all(dir);
}

fn hold_levers_alone(rig: &mut TeamRig, i: usize) {
    rig.seats[i].at = [40., 0., -6.];
    rig.wait(2_500).unwrap();
    assert_eq!(state(rig, "levers"), GoalState::Done);
}

fn coins(rig: &TeamRig, i: usize) -> u32 {
    rig.seats[i].rewards.iter().filter(|r| r.victory_wheel_coins.is_some()).map(|r| r.coins).sum()
}

#[test]
fn who_stands_idle_is_paid_nothing_and_everybody_else_in_full() {
    let (dir, _, mut rig) = group(json!({"least_share": 25, "health_per_player": 0}), 3);
    defeat(&mut rig, &[0, 1], "g1");
    defeat(&mut rig, &[0, 1], "g2");
    rig.seats[0].at = [40., 0., -6.];
    rig.seats[1].at = [40., 0., 6.];
    rig.seats[2].at = [0., 0., 0.];
    rig.wait(2_600).unwrap();
    defeat(&mut rig, &[0, 1], "chief");
    walk_out(&mut rig);
    assert_eq!((coins(&rig, 0), coins(&rig, 1), coins(&rig, 2)), (100, 100, 0));
    let won = |i: usize| rig.seats[i].facts.contains(&FightFact::Won { fight: ID });
    assert!(won(0) && won(1) && !won(2));
    assert_eq!(rig.seats[2].engine.run_phase(), Some(EncounterPhase::Won), "but the idle one is out, too");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_second_clear_of_a_day_pays_the_smaller_part() {
    let (dir, _, mut rig) = group(json!({"full_rewards_per_day": 1, "repeat_percent": 25}), 1);
    let clear = |rig: &mut TeamRig| {
        first_room(rig);
        hold_levers(rig);
        defeat(rig, &[0], "chief");
        walk_out(rig);
    };
    clear(&mut rig);
    assert_eq!(coins(&rig, 0), 100);
    // The same character, home again and back in: their own engine carries the count.
    let mut again = rig.seats.remove(0).engine;
    again.exit().unwrap();
    let mut rig = TeamRig::enter(&again, ID, &home(), &[(BRAWLER, 10)]).unwrap();
    rig.wait(300).unwrap();
    clear(&mut rig);
    assert_eq!(coins(&rig, 0), 25);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_broken_team_file_is_refused_in_words() {
    let broken = |change: fn(&mut Value), words: &str| {
        let mut fight = dungeon(json!({}));
        change(&mut fight);
        let why = refusal(&fight);
        assert!(why.contains(words), "{why}");
    };
    broken(|f| f["rules"]["team"] = json!({"restarts": 0}), "/rules/team");
    broken(|f| f["holds"]["levers"]["needs"] = json!([3]), "/holds/levers");
    broken(|f| f["holds"]["levers"]["points"] = json!("nowhere"), "/holds/levers");
    broken(|f| f["objectives"][1]["target"] = json!({"point": "doors"}), "holds");
    broken(|f| { f["rules"].as_object_mut().unwrap().remove("team"); }, "checkpoint");
}
