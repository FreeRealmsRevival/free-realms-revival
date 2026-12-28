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

/// Two places need two players. When one of them has no life left, the other must still find a way on.
#[test]
fn nobody_waits_at_the_places_for_who_lies_there_for_good() {
    let (dir, _, mut rig) = group(json!({"lives_per_player": 0}), 2);
    first_room(&mut rig);
    rig.seats[0].at = [40., 0., -6.];
    rig.seats[1].at = [40., 0., 20.];
    rig.wait(2_500).unwrap();
    assert_eq!(state(&rig, "levers"), GoalState::Active, "both can still take a place");
    knock_out(&mut rig, 1);
    rig.wait(2_500).unwrap();
    assert_eq!(rig.seats[1].engine.player_health().0, 0, "the other still lies there");
    assert_eq!(rig.run().unwrap().team_restarts(), 0);
    assert_eq!(state(&rig, "levers"), GoalState::Done);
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
    rig.wait(8_500).unwrap();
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
    rig.wait(8_500).unwrap();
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
        // Who just stood up cannot be hurt until 2 seconds after the enemies are back.
        rig.wait(10_500).unwrap();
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

#[test]
fn a_player_who_left_the_keyboard_does_not_keep_the_others_on_the_ground() {
    let (dir, _, mut rig) = group(json!({"lives_per_player": 0}), 3);
    for i in [0, 1] {
        knock_out(&mut rig, i);
    }
    rig.wait(25_000).unwrap();
    assert_eq!(rig.run().unwrap().team_restarts(), 0, "the third may still do something");
    rig.wait(12_000).unwrap();
    assert_eq!(rig.run().unwrap().team_restarts(), 1, "the room starts again");
    assert!(rig.seats.iter().all(|seat| seat.engine.player_health().0 > 0));
    let _ = std::fs::remove_dir_all(dir);
}

/// Standing where the team needs somebody is no sign of life; a turn is one.
#[test]
fn a_player_away_from_the_keyboard_on_a_wanted_place_does_not_keep_the_others_down() {
    let (dir, _, mut rig) = group(json!({"lives_per_player": 0}), 4);
    first_room(&mut rig);
    knock_out(&mut rig, 1);
    knock_out(&mut rig, 2);
    rig.seats[0].at = [40., 0., -6.];
    // The fourth could take the other place, but only stands there.
    rig.seats[3].at = [40., 0., 20.];
    for turn in 0..45_u8 {
        rig.act(0, |engine, now| {
            engine.stands([40., 0., -6.], [f32::from(turn), 0., 1.], now);
            Ok(Default::default())
        }).unwrap();
        rig.wait(1_000).unwrap();
    }
    assert_eq!(state(&rig, "levers"), GoalState::Active, "one is not enough");
    assert_eq!(rig.run().unwrap().team_restarts(), 0, "somebody is there");
    rig.wait(25_000).unwrap();
    assert_eq!(rig.run().unwrap().team_restarts(), 0);
    rig.wait(20_000).unwrap();
    assert_eq!(rig.run().unwrap().team_restarts(), 1, "nobody is there");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_last_life_stays_with_who_took_it() {
    let (dir, _, mut rig) = group(json!({"lives_per_player": 1}), 3);
    for _ in 0..2 {
        knock_out(&mut rig, 0);
        rig.wait(20_000).unwrap();
        assert!(rig.seats[0].engine.player_health().0 > 0);
    }
    knock_out(&mut rig, 0);
    knock_out(&mut rig, 1);
    rig.wait(20_000).unwrap();
    assert!(rig.seats[0].engine.player_health().0 > 0, "the third life was theirs");
    assert_eq!(rig.seats[1].engine.player_health().0, 0);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn leaving_and_coming_back_is_no_way_to_stand_up() {
    let (dir, engine, mut rig) = group(json!({"lives_per_player": 0}), 2);
    knock_out(&mut rig, 1);
    rig.wait(500).unwrap();
    rig.drop_member(1);
    rig.wait(500).unwrap();
    let mut again = TeamRig::enter(&engine, ID, &home(), &[(BRAWLER, 10)]).unwrap().seats.remove(0);
    again.engine.set_player_guid(2);
    again.guid = 2;
    rig.seats[1] = again;
    rig.arena.members.insert(2);
    rig.wait(20_000).unwrap();
    assert_eq!(rig.seats[1].engine.player_health().0, 0, "they lie where they left off");
    first_room(&mut rig);
    rig.wait(3_000).unwrap();
    assert!(rig.seats[1].engine.player_health().0 > 0, "until the room is done");
    let _ = std::fs::remove_dir_all(dir);
}

/// The first room with a chest, a bonus goal and a pile of coins from the script.
fn rich() -> Value {
    let mut fight = dungeon(json!({"full_rewards_per_day": 1, "repeat_percent": 25}));
    fight["kinds"]["chest"] = json!({
        "definition_id": 7010, "name": "Chest", "name_id": 1, "model_id": 151, "rank": "object", "side": "ally",
        "interact": {"cursor": 17, "single_use": true, "chest": {
            "blocked_text_id": 1, "open_animation": 1111, "opened_pose": 1301, "effect": 5596, "coins": 500}}});
    fight["kinds"]["crate"] = json!({
        "definition_id": 7011, "name": "Crate", "name_id": 1, "model_id": 3, "rank": "object", "side": "ally",
        "interact": {"cursor": 17, "single_use": true, "goal": "crate"}});
    fight["actors"]["chest"] = json!({"definition": "chest", "at": [5, 0, 0]});
    fight["actors"]["crate"] = json!({"definition": "crate", "at": [5, 0, 3]});
    fight["points"]["pile"] = json!([[5, 0, 40]]);
    fight["objectives"].as_array_mut().unwrap().push(
        json!({"id": "crate", "kind": "destroy", "target": {"actor": "crate"}, "bonus": true}));
    fight["script"].as_array_mut().unwrap().push(json!({
        "id": "pile", "when": {"talked": {"tag": "actor:crate"}},
        "do": [{"drop_power_ups": {"table": "dome_bronze", "at": "pile"}}]}));
    fight["rewards"] = json!({"coins": 100, "bonus_item_on_completion": true, "bonus_by_job": {"43": [75871]}});
    fight
}

#[test]
fn chests_bonus_items_and_scripted_coins_pay_once_however_often_the_room_starts() {
    let (dir, mut engine) = engine_with(&[rich()]);
    engine.load_power_ups(&content().join("power_ups.json")).unwrap();
    let mut rig = TeamRig::enter(&engine, ID, &home(), &[(BRAWLER, 10), (BRAWLER, 10)]).unwrap();
    rig.wait(300).unwrap();
    let mut piles = Vec::new();
    for _ in 0..3 {
        for actor in ["chest", "crate"] {
            let at = [5., 0., if actor == "crate" { 3. } else { 0. }];
            let guid = guid(&rig, actor);
            rig.click(0, guid, at).unwrap();
        }
        // Both walk over the pile.
        for seat in &mut rig.seats {
            seat.at = [5., 0., 40.];
        }
        rig.wait(1_500).unwrap();
        piles.push(rig.seats.iter().map(|seat| seat.engine.pile_coins()).sum::<u32>());
        rig.wait(4_000).unwrap();
        knock_out(&mut rig, 0);
        knock_out(&mut rig, 1);
        rig.wait(8_500).unwrap();
    }
    assert_eq!(rig.run().unwrap().team_restarts(), 3);
    let chests: u32 = rig.seats.iter().flat_map(|seat| &seat.rewards).map(|reward| reward.coins).sum();
    assert_eq!(chests, 500 + piles[2], "one chest, once, beside the coins from the ground");
    for seat in &rig.seats {
        let items: usize = seat.rewards.iter().map(|reward| reward.items.len()).sum();
        assert_eq!(items, 1, "each player has the one item");
    }
    assert!(piles[0] > 0, "{piles:?}");
    assert_eq!(piles[1..], [piles[0]; 2], "no new pile beside the first: {piles:?}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn leaving_and_entering_again_does_not_fill_a_chest_or_the_scripts_pile() {
    let (dir, mut engine) = engine_with(&[rich()]);
    engine.load_power_ups(&content().join("power_ups.json")).unwrap();
    let mut got = Vec::new();
    for _ in 0..2 {
        let before = engine.pile_coins(); // the engine counts them for the whole session
        let mut rig = TeamRig::enter(&engine, ID, &home(), &[(BRAWLER, 10)]).unwrap();
        rig.wait(300).unwrap();
        for (actor, at) in [("chest", [5., 0., 0.]), ("crate", [5., 0., 3.])] {
            let guid = guid(&rig, actor);
            rig.click(0, guid, at).unwrap();
        }
        let chest = rig.seats[0].rewards.iter().map(|reward| reward.coins).sum::<u32>();
        rig.seats[0].at = [5., 0., 40.];
        rig.wait(1_500).unwrap();
        got.push((chest, rig.seats[0].engine.pile_coins() > before));
        engine = rig.seats.remove(0).engine;
        engine.exit().unwrap();
    }
    assert_eq!(got, [(500, true), (125, false)]);
    let _ = std::fs::remove_dir_all(dir);
}

/// The day would pay a second pile here, but this is the same one in the same run.
#[test]
fn coming_back_into_the_same_run_brings_no_second_pile() {
    let mut fight = rich();
    fight["rules"]["team"]["full_rewards_per_day"] = json!(5);
    let (dir, mut engine) = engine_with(&[fight]);
    engine.load_power_ups(&content().join("power_ups.json")).unwrap();
    let mut rig = TeamRig::enter(&engine, ID, &home(), &[(BRAWLER, 10), (BRAWLER, 10)]).unwrap();
    rig.wait(300).unwrap();
    let crate_ = guid(&rig, "crate");
    rig.click(0, crate_, [5., 0., 3.]).unwrap();
    rig.seats[1].at = [5., 0., 40.];
    rig.wait(1_500).unwrap();
    let had = rig.seats[1].engine.pile_coins();
    assert!(had > 0, "each has their own pile");

    rig.drop_member(1);
    rig.wait(300).unwrap();
    let mut engine = rig.seats[1].engine.clone();
    engine.exit().unwrap();
    let mut again = TeamRig::enter(&engine, ID, &home(), &[(BRAWLER, 10)]).unwrap().seats.remove(0);
    again.engine.set_player_guid(2);
    (again.guid, again.at) = (2, [5., 0., 40.]);
    rig.seats[1] = again;
    rig.arena.members.insert(2);
    rig.wait(3_000).unwrap();
    assert_eq!(rig.seats[1].engine.pile_coins(), had);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_chest_stays_shut_for_who_did_too_little() {
    let mut fight = rich();
    fight["rules"]["team"]["least_share"] = json!(25);
    let (dir, engine) = engine_with(&[fight]);
    let mut rig = TeamRig::enter(&engine, ID, &home(), &[(BRAWLER, 10), (BRAWLER, 10)]).unwrap();
    rig.wait(300).unwrap();
    first_room(&mut rig);
    let chest = guid(&rig, "chest");
    for (seat, coins) in [(1, 0), (0, 500)] {
        rig.click(seat, chest, [5., 0., 0.]).unwrap();
        assert_eq!(rig.seats[seat].rewards.iter().map(|reward| reward.coins).sum::<u32>(), coins);
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// The same table in a later room is another drop, also when that room comes in a later try.
#[test]
fn a_drop_in_a_later_room_is_not_taken_for_the_first_one() {
    let mut fight = rich();
    fight["script"].as_array_mut().unwrap().push(json!({
        "id": "second_pile", "when": {"objective_done": {"id": "levers"}},
        "do": [{"drop_power_ups": {"table": "dome_bronze", "at": "pile"}}]}));
    let (dir, mut engine) = engine_with(&[fight]);
    engine.load_power_ups(&content().join("power_ups.json")).unwrap();
    let mut rig = TeamRig::enter(&engine, ID, &home(), &[(BRAWLER, 10)]).unwrap();
    rig.wait(300).unwrap();
    let guid = guid(&rig, "crate");
    rig.click(0, guid, [5., 0., 3.]).unwrap();
    let mut coins = Vec::new();
    let mut collect = |rig: &mut TeamRig| {
        rig.seats[0].at = [5., 0., 40.];
        rig.wait(1_500).unwrap();
        coins.push(rig.seats[0].engine.pile_coins());
    };
    collect(&mut rig);
    first_room(&mut rig);
    rig.wait(4_000).unwrap();
    knock_out(&mut rig, 0);
    rig.wait(8_500).unwrap();
    assert_eq!(rig.run().unwrap().team_restarts(), 1);
    hold_levers(&mut rig);
    collect(&mut rig);
    assert!(coins[0] > 0 && coins[1] > coins[0], "{coins:?}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_chest_pays_the_smaller_part_after_the_days_full_clear() {
    let (dir, engine) = engine_with(&[rich()]);
    let mut rig = TeamRig::enter(&engine, ID, &home(), &[(BRAWLER, 10)]).unwrap();
    rig.wait(300).unwrap();
    first_room(&mut rig);
    hold_levers(&mut rig);
    defeat(&mut rig, &[0], "chief");
    walk_out(&mut rig);
    let mut again = rig.seats.remove(0).engine;
    again.exit().unwrap();
    let mut rig = TeamRig::enter(&again, ID, &home(), &[(BRAWLER, 10)]).unwrap();
    rig.wait(300).unwrap();
    let chest = guid(&rig, "chest");
    rig.click(0, chest, [5., 0., 0.]).unwrap();
    assert_eq!(rig.seats[0].rewards.iter().map(|reward| reward.coins).sum::<u32>(), 125);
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
    rig.wait(6_000).unwrap();
    assert_eq!(state(&rig, "guards"), GoalState::Done, "what the team had done stays done");
    assert_eq!(rig.seats[1].at, [30., 0., 0.], "they stand where the room begins");
    // It cost no try: the team may still fall once.
    knock_out(&mut rig, 1);
    rig.wait(8_500).unwrap();
    assert_eq!(rig.seats[1].engine.run_phase(), Some(EncounterPhase::Fighting));
    hold_levers_alone(&mut rig, 1);
    let _ = std::fs::remove_dir_all(dir);
}

/// A line that breaks again on the loading screen costs no try either, and the wait does not begin anew.
#[test]
fn a_connection_lost_twice_before_the_room_starts_costs_no_try() {
    let (dir, _, mut rig) = group(json!({"restarts": 1, "keep_s": 180}), 2);
    first_room(&mut rig);
    rig.drop_member(1);
    let lose_the_line = |rig: &mut TeamRig| {
        rig.arena.members.clear();
        rig.arena.away.insert(1);
    };
    lose_the_line(&mut rig);
    assert!(rig.arena.keep(rig.now, 0));
    for _ in 0..3 {
        rig.now += 50_000;
        rig.arena.wake(rig.now);
        rig.arena.members.insert(1);
        lose_the_line(&mut rig);
        assert!(rig.arena.keep(rig.now, 0), "still within the first 180 seconds");
    }
    assert!(!rig.arena.clone().keep(rig.now + 31_000, 0), "180 seconds in all");
    rig.arena.wake(rig.now);
    rig.arena.members.insert(1);
    rig.arena.away.clear();
    rig.wait(8_000).unwrap();
    assert_eq!(rig.run().unwrap().team_restarts(), 1);
    knock_out(&mut rig, 0);
    rig.wait(8_500).unwrap();
    assert_eq!(rig.seats[0].engine.run_phase(), Some(EncounterPhase::Fighting), "one more try was left");
    // Who just stood up cannot be hurt until 2 seconds after the enemies are back.
    rig.wait(2_000).unwrap();
    knock_out(&mut rig, 0);
    rig.wait(8_500).unwrap();
    assert_eq!(rig.seats[0].engine.run_phase(), Some(EncounterPhase::Lost), "and that was the last");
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

fn job_xp(rig: &TeamRig, i: usize) -> u32 {
    rig.seats[i].rewards.iter().filter(|r| r.victory_wheel_coins.is_some()).map(|r| r.job_xp).sum()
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

/// A place that must be held is work only while somebody waits for it.
#[test]
fn standing_on_a_place_that_is_done_with_is_no_part_in_the_fighting() {
    let mut fight = dungeon(json!({"least_share": 40, "health_per_player": 0}));
    fight["kinds"]["chief"]["max_health"] = json!(120_000);
    let (dir, engine) = engine_with(&[fight]);
    let mut rig = TeamRig::enter(&engine, ID, &home(), &[(BRAWLER, 10); 3]).unwrap();
    rig.wait(300).unwrap();
    rig.seats[2].at = [40., 0., 6.];
    defeat(&mut rig, &[0, 1], "g1");
    defeat(&mut rig, &[0, 1], "g2");
    rig.seats[0].at = [40., 0., -6.];
    rig.wait(2_600).unwrap();
    assert_eq!(state(&rig, "levers"), GoalState::Done);
    let chief = guid(&rig, "chief");
    // A long fight, in which the third only stands there.
    for _ in 0..400 {
        for i in [0, 1] {
            let from = [58., 0., 0.];
            rig.seats[i].at = from;
            rig.act(i, |engine, now| engine.attack(chief, from, BRAWLER, 0, now)).unwrap();
        }
        rig.wait(500).unwrap();
        if health(&rig, "chief") == 0 {
            break;
        }
    }
    walk_out(&mut rig);
    assert_eq!((coins(&rig, 0), coins(&rig, 1), coins(&rig, 2)), (100, 100, 0));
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
    let full = job_xp(&rig, 0);
    assert!(full >= 4, "{full}");
    // The same character, home again and back in: their own engine carries the count.
    let mut again = rig.seats.remove(0).engine;
    again.exit().unwrap();
    let mut rig = TeamRig::enter(&again, ID, &home(), &[(BRAWLER, 10)]).unwrap();
    rig.wait(300).unwrap();
    clear(&mut rig);
    assert_eq!(coins(&rig, 0), 25);
    assert_eq!(job_xp(&rig, 0), full * 25 / 100);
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
    broken(|f| {
        let hold = f["holds"]["levers"].clone();
        f["holds"] = (0..17).map(|i| (format!("levers{i}"), hold.clone())).collect::<serde_json::Map<_, _>>().into();
    }, "/holds: at most 16");
    broken(|f| {
        f["rules"].as_object_mut().unwrap().remove("team");
        f["objectives"][0].as_object_mut().unwrap().remove("checkpoint");
    }, "need a team dungeon");
    broken(|f| {
        let f = f.as_object_mut().unwrap();
        f["rules"].as_object_mut().unwrap().remove("team");
        f.remove("holds");
        f["objectives"] = json!([{"id": "guards", "kind": "defeat", "target": {"tag": "guards"}, "primary": true}]);
        f["script"] = json!([{"id": "in", "when": {"objective_done": {"id": "guards"}}, "if": [{"players": {"min": 2}}],
                              "do": [{"wake": {"tag": "actor:chief"}}]}]);
    }, "need a team dungeon");
}

/// The first room's battle without a team, growing with the level.
fn growing() -> Value {
    let mut fight = dungeon(json!({}));
    let rules = fight["rules"].as_object_mut().unwrap();
    rules.remove("team");
    rules.insert("grow_with_level".into(), json!(true));
    // Places held together and rooms are for team dungeons only.
    fight.as_object_mut().unwrap().remove("holds");
    let goals = fight["objectives"].as_array_mut().unwrap();
    goals.retain(|goal| goal["id"] != "levers");
    for goal in goals {
        goal.as_object_mut().unwrap().remove("checkpoint");
    }
    fight["script"][0]["when"] = json!({"objective_done": {"id": "guards"}});
    fight
}

#[test]
fn a_battle_grows_with_the_highest_level_and_hits_each_player_by_their_own() {
    let (dir, engine) = engine_with(&[growing()]);
    let enter = |levels: &[u32]| {
        let jobs: Vec<_> = levels.iter().map(|level| (BRAWLER, *level)).collect();
        let mut rig = TeamRig::enter(&engine, ID, &home(), &jobs).unwrap();
        rig.wait(300).unwrap();
        rig
    };
    let own = health(&enter(&[1]), "g1");
    let strong = health(&enter(&[20]), "g1");
    assert_eq!(own, 100, "at its own level the battle is what its file says");
    assert!(strong > 3 * own, "{strong}");
    let mut last = 0;
    for level in [1, 4, 8, 12, 16] {
        let now = health(&enter(&[level]), "g1");
        assert!(now > last, "level {level}");
        last = now;
    }

    let mut mixed = enter(&[1, 20]);
    assert_eq!(health(&mixed, "g1"), strong);
    let lost = [0, 1].map(|i| {
        let before = mixed.seats[i].engine.player_health().0;
        mixed.act(i, |engine, now| Ok(engine.receive_arena_damage(20, now))).unwrap();
        before - mixed.seats[i].engine.player_health().0
    });
    assert_eq!(lost[0], 20, "a beginner is hit as in a group of beginners");
    assert!(lost[1] > 3 * lost[0], "{lost:?}");
    mixed.drop_member(1);
    mixed.wait(300).unwrap();
    assert_eq!(health(&mixed, "g1"), own, "and the battle fits who stays");
    let _ = std::fs::remove_dir_all(dir);
}

/// No battle of its own file outlasts a login, so its grown enemies never have to fit a save.
#[test]
fn a_login_leaves_a_grown_battle_and_goes_back_to_its_beginning() {
    let (dir, mut engine) = engine_with(&[growing()]);
    engine.set_player_job(BRAWLER, 20);
    engine.begin(ID, home(), BRAWLER).unwrap();
    engine.on_zone_ready(BRAWLER, 1_000).unwrap();
    engine.tick([9., 0., 0.], BRAWLER, 1_100).unwrap();
    let saved = serde_json::to_value(engine.state()).unwrap();
    let mut back = EncounterEngine::load(&dir, Some(serde_json::from_value(saved).unwrap())).unwrap();
    assert!(back.state().active.is_none());
    assert_eq!(back.take_dropped_return().unwrap().position, home().position);
    let _ = std::fs::remove_dir_all(dir);
}

/// A signal is raised once. An enemy that is stunned at that moment still answers it, once.
#[test]
fn a_stunned_enemy_hears_a_signal_when_it_can_act_again() {
    let mut fight = dungeon(json!({}));
    fight["actors"]["g1"]["behaviour"] = json!({"rules": [
        {"id": "answer", "when": {"signal": {"name": "go"}}, "do": [{"signal": {"name": "answer"}}]}
    ]});
    fight["script"] = json!([
        {"id": "ask", "when": {"fight_started": {"after_ms": 3000}}, "once": true,
         "do": [{"signal": {"name": "go"}, "on": "actor:g1"}]},
        {"id": "in", "when": {"signal": {"name": "answer"}}, "do": [{"wake": {"tag": "actor:chief"}}]}
    ]);
    let (dir, _) = engine_with(&[fight]);
    std::fs::copy(content().join("status_effects.json"), dir.join("status_effects.json")).unwrap();
    let engine = EncounterEngine::load(&dir, None).unwrap();
    let mut rig = TeamRig::enter(&engine, ID, &home(), &[(BRAWLER, 10); 2]).unwrap();
    rig.wait(1_500).unwrap();
    let g1 = guid(&rig, "g1");
    rig.act(0, |engine, now| {
        let mut out = Default::default();
        assert!(engine.apply_status(g1, "stun", 6_000, now, &mut out));
        Ok(out)
    }).unwrap();
    let asleep = |rig: &TeamRig| {
        let chief = guid(rig, "chief");
        rig.arena.enemies().iter().find(|e| e.guid == chief).unwrap().dormant
    };
    rig.wait(4_000).unwrap();
    assert!(asleep(&rig), "asked, but stunned");
    rig.wait(4_000).unwrap();
    assert!(!asleep(&rig), "answered after the stun");
    let _ = std::fs::remove_dir_all(dir);
}

/// Lukov is freed, not killed: his farewell comes after the goal, when the run calls him beaten.
/// An enemy that does not give up is gone and says nothing more. Last words before the `yield` of
/// the same rule, by number or as text, still reach the actor that stays: he is drawn anew first.
#[test]
fn who_gave_up_still_speaks_to_the_whole_group() {
    const LAST: i32 = 7_549_002;
    const FAREWELL: i32 = 7_549_001;
    for gives_up in [true, false] {
        let mut fight = dungeon(json!({}));
        if gives_up {
            fight["kinds"]["chief"]["behaviour"] = json!({"rules": [
                {"id": "freed", "when": {"died": {}}, "once": true, "do": [
                    {"say": {"text_id": LAST, "how": "bubble"}}, {"say": {"text": "Enough.", "how": "speak"}}, {"yield": {}}]}]});
        }
        fight["script"].as_array_mut().unwrap().push(json!({
            "id": "farewell", "when": {"objective_done": {"id": "chief"}}, "once": true,
            "do": [{"say": {"text_id": FAREWELL, "how": "green"}, "on": "actor:chief", "wait_ms": 500}]}));
        let (dir, engine) = engine_with(&[fight]);
        let mut rig = TeamRig::enter(&engine, ID, &home(), &[(BRAWLER, 10), (BRAWLER, 10)]).unwrap();
        rig.wait(300).unwrap();
        first_room(&mut rig);
        hold_levers(&mut rig);
        rig.wait(300).unwrap();
        let chief = guid(&rig, "chief");
        let mut seen = [Vec::new(), Vec::new()];
        let mut keep = |rig: &mut TeamRig| rig.seats.iter_mut().zip(&mut seen).for_each(|(seat, seen)| seen.append(&mut seat.replies));
        for _ in 0..600 {
            if health(&rig, "chief") == 0 {
                break;
            }
            let at = rig.arena.enemies().iter().find(|e| e.guid == chief).unwrap().position;
            rig.seats[0].at = [at[0] + 1., at[1], at[2]];
            let from = rig.seats[0].at;
            rig.act(0, |engine, now| engine.attack(chief, from, BRAWLER, 0, now)).unwrap();
            keep(&mut rig);
            rig.step(100).unwrap();
            keep(&mut rig);
        }
        for _ in 0..20 {
            rig.step(100).unwrap();
            keep(&mut rig);
        }
        for (i, seen) in seen.iter().enumerate() {
            let places = |test: &dyn Fn(&[u8]) -> bool| -> Vec<usize> {
                seen.iter().enumerate().filter(|(_, p)| test(p)).map(|(i, _)| i).collect()
            };
            let line = |id: i32| places(&|p| p.starts_with(&[15, 0, 4, 0])
                && p[4..12] == chief.to_le_bytes() && p[12..16] == id.to_le_bytes());
            let spoken = places(&|p| p.starts_with(&[15, 0, 1, 0])
                && p[6..14] == chief.to_le_bytes() && p.windows(7).any(|w| w == b"Enough."));
            // The strike's own packets reach the striker here; the gateway passes them on to the others.
            let (heard, last) = (usize::from(gives_up), usize::from(gives_up && i == 0));
            assert_eq!([line(LAST).len(), spoken.len(), line(FAREWELL).len()], [last, last, heard], "gives up: {gives_up}");
            if last == 1 {
                let drawn = *places(&|p| p.starts_with(&[35, 0, 2, 0]) && p[4..12] == chief.to_le_bytes())
                    .last().expect("drawn anew");
                assert!(drawn < line(LAST)[0], "the line by number comes after the redraw");
                assert!(line(LAST)[0] < spoken[0], "and the lines keep their order");
            }
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// Lukov kept his red name, an empty bar and an X prompt after he was freed: the client holds on to them
/// through a change of disposition. Who gives up is drawn anew, and nothing after that brings the bar back.
#[test]
fn who_gave_up_is_no_enemy_any_more() {
    let mut fight = dungeon(json!({}));
    fight["kinds"]["chief"]["behaviour"] = json!({"rules": [
        {"id": "freed", "when": {"died": {}}, "once": true, "do": [{"yield": {}}]}]});
    fight["actors"]["chief"]["heading"] = json!(std::f32::consts::PI);
    let (dir, engine) = engine_with(&[fight]);
    let mut rig = TeamRig::enter(&engine, ID, &home(), &[(BRAWLER, 10); 2]).unwrap();
    rig.wait(300).unwrap();
    first_room(&mut rig);
    hold_levers(&mut rig);
    rig.wait(300).unwrap();
    let chief = guid(&rig, "chief");
    let from = [59., 0., 0.];
    rig.seats[0].at = from;
    let mut seen = Vec::new();
    for _ in 0..600 {
        rig.act(0, |engine, now| engine.attack(chief, from, BRAWLER, 0, now)).unwrap();
        seen.append(&mut rig.seats[0].replies);
        rig.step(100).unwrap();
        seen.append(&mut rig.seats[0].replies);
    }
    assert_eq!(health(&rig, "chief"), 0);
    let about = |p: &Vec<u8>, head: [u8; 4], at: usize| p.starts_with(&head) && p.get(at..at + 8) == Some(&chief.to_le_bytes()[..]);
    let gone = seen.iter().position(|p| about(p, [35, 0, 3, 0], 6)).expect("the enemy is taken away");
    assert_eq!((seen[gone].len(), &seen[gone][4..6]), (14, &[0, 0][..]), "at once: a graceful remove would swallow the friend");
    let again: Vec<_> = seen.iter().enumerate().filter(|(_, p)| about(p, [35, 0, 2, 0], 4)).collect();
    let (at, friend) = *again.last().unwrap();
    assert!(at > gone, "and drawn again after that");
    assert_eq!(friend[77..81], 1_i32.to_le_bytes(), "as a friend");
    let float = |p: &[u8], i: usize| f32::from_le_bytes(p[i..i + 4].try_into().unwrap());
    let turned = seen[..at].iter().rfind(|p| p.starts_with(&[125, 0]) && p[2..10] == chief.to_le_bytes())
        .expect("it turned to its attacker");
    let way = [float(turned, 22), float(turned, 30)];
    assert!((way[0].hypot(way[1]) - 1.).abs() < 0.01 && way[1] > -0.9, "not the way of the fight file: {way:?}");
    for (drawn, sent) in [(53, 22), (61, 30)] {
        assert!((float(friend, drawn) - float(turned, sent)).abs() < 0.01, "and stands as it stood: {way:?}");
    }
    assert!(!seen[at..].iter().any(|p| about(p, [35, 0, 3, 0], 6)), "who stays");
    let bar = |p: &Vec<u8>| about(p, [35, 0, 35, 0], 12);
    assert!(!seen[at..].iter().any(bar), "without a bar");
    let _ = std::fs::remove_dir_all(dir);
}
