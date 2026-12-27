//! A team dungeon over real sockets: a full one says so and opens no second run, a member who
//! lost the connection is asked back in, a team that lost it all together finds its dungeon
//! waiting, and who left on purpose comes back by pressing Go.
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
use group_battle_rig::{A, B, BATTLE, C, D, PLAYERS, Rig};
use osfr_tools::encounter_invite::{self as invite, LATE_MS, Reply, TTL_MS};
use serde_json::{Value, json};
use std::{collections::BTreeSet, time::Duration};

/// Battle 96's marker, with our own team dungeon behind it: one enemy that nobody fights here.
fn dungeon(most: u32, keep_s: u32) -> Value {
    json!({
        "schema_version": 1, "id": BATTLE, "kind": "battle",
        "entry": {"battle_row": true},
        "place": {"zone": 9600, "arena": "sg_random_encounter_clearing", "sky": "sky_wilds24.xml",
                  "geometry_id": 214, "arrive": [134, 0.6, 134], "exit_door": [145, -0.08, 175]},
        "rules": {"group_max": most, "team": {"keep_s": keep_s}},
        "kinds": {"wheel": {"definition_id": 7001, "name": "Wheel", "name_id": 1, "model_id": 3,
                            "max_health": 5000, "damage": 1,
                            "behaviour": {"mode": "stationary", "stance": {"move": "hold", "attack": null}}}},
        "actors": {"wheel": {"definition": "wheel", "at": [137, 0.15, 160]}},
        "objectives": [{"id": "main", "kind": "defeat", "target": {"actor": "wheel"}, "primary": true}],
        "source": [{"kind": "reconstructed", "evidence": "(R) test fight"}]
    })
}

fn yes(who: u64) -> Reply {
    Reply { encounter: 0, run: 0, character: who, accept: true }
}

/// A question that was asked only now, not the one before it.
fn new_question(rig: &Rig, who: u64) -> bool {
    rig.host(move |s| s.test_invite_left(who)).is_some_and(|left| left > TTL_MS / 2)
}

fn members(rig: &Rig, run: i32) -> Option<BTreeSet<u64>> {
    rig.host(move |s| s.test_arena_members(run))
}

fn joins(rig: &mut Rig, who: u64, run: i32) {
    rig.answers(who, yes(who));
    rig.until("the member in the dungeon", |rig| {
        rig.host(move |s| s.test_arena(who).is_some_and(|(at, _)| at == run))
    });
    rig.ready(who);
}

/// The dungeon says who may come in, whoever started it.
#[test]
fn a_full_team_dungeon_refuses_in_words_and_opens_no_second_run() {
    let mut rig = Rig::party_with_fight(3, &dungeon(2, 180));
    let run = rig.starts_battle(A);
    joins(&mut rig, B, run);
    assert!(rig.has_invite(C), "C was asked, too");
    rig.take(2);
    rig.answers(C, yes(C));
    let words = b"This battle is full: 2 of 2 players.";
    rig.until("the refusal", |rig| {
        rig.inbox[2].iter().any(|m| m.windows(words.len()).any(|part| part == words))
    });
    rig.settle();
    assert_eq!(rig.host(|s| s.test_location(C)).unwrap().0.zone_id, 0, "C stays in the world");
    assert!(!rig.has_invite(C), "the invitation is used up");
    assert_eq!(members(&rig, run), Some(BTreeSet::from([A, B])));
}

/// The leader presses Go and stays on the loading screen until `Rig::ready`; the others are asked.
fn leader_on_the_way(rig: &mut Rig) -> i32 {
    let others = PLAYERS[1..rig.bots.len()].to_vec();
    leader_on_the_way_past(rig, &others)
}

fn leader_on_the_way_past(rig: &mut Rig, asked: &[u64]) -> i32 {
    rig.presses_go(A);
    rig.until("the invitations", |rig| asked.iter().all(|who| rig.has_invite(*who)));
    let (place, run, ..) = rig.host(|s| s.test_location(A)).unwrap();
    assert_eq!(place.zone_id, 9600);
    assert!(!loaded(rig, A), "the leader still loads");
    run
}

fn loaded(rig: &Rig, who: u64) -> bool {
    rig.host(move |s| s.test_gateway(who).unwrap().is_world_loaded())
}

fn zone(rig: &Rig, who: u64) -> u32 {
    rig.host(move |s| s.test_location(who)).unwrap().0.zone_id
}

/// Friends press Accept while the leader still looks at the loading screen. Ten bots who did were split:
/// four in one dungeon and six each alone, because the run was not there yet to ask for its rules.
#[test]
fn five_come_in_before_the_leader_has_loaded_and_the_sixth_is_told_it_is_full() {
    let mut rig = Rig::party_with_fight(6, &dungeon(5, 180));
    let run = leader_on_the_way(&mut rig);
    for who in &PLAYERS[1..5] {
        joins(&mut rig, *who, run);
    }
    let last = PLAYERS[5];
    rig.take(5);
    rig.answers(last, yes(last));
    rig.reads(last, "This battle is full: 5 of 5 players.");
    assert!(!loaded(&rig, A), "the leader is the last to load");
    rig.ready(A);
    rig.pump(Duration::from_millis(400));
    assert_eq!(members(&rig, run), Some(PLAYERS[..5].iter().copied().collect()));
    assert_eq!(zone(&rig, last), 0, "the sixth stays in the world");
    assert_eq!(rig.host(|s| s.test_arena_count()), 1);
}

#[test]
fn answers_before_while_and_after_the_leader_loads_lead_into_one_dungeon() {
    let mut rig = Rig::party_with_fight(4, &dungeon(10, 180));
    let run = leader_on_the_way(&mut rig);
    joins(&mut rig, B, run);
    // C answers before the leader has loaded and is still loading afterwards.
    rig.answers(C, yes(C));
    rig.until("C on the way", |rig| zone(rig, C) == 9600);
    rig.ready(A);
    assert!(!loaded(&rig, C));
    rig.ready(C);
    joins(&mut rig, D, run);
    rig.pump(Duration::from_millis(400));
    // B loaded first, and what B hits is the enemy the leader sees.
    let wheel = rig.host(|s| s.test_arena(A)).unwrap().1.enemies()[0].guid;
    rig.take(0);
    rig.land(B, wheel);
    let seen = |m: &Vec<u8>| group_battle_rig::is_sub(m, 35, 5) && m.windows(8).any(|w| w == wheel.to_le_bytes());
    rig.until("the enemy's health at the leader's", |rig| rig.inbox[0].iter().any(seen));
    assert_eq!(members(&rig, run), Some(BTreeSet::from([A, B, C, D])));
    assert_eq!(rig.host(|s| s.test_arena_count()), 1);
}

#[test]
fn two_who_press_go_in_the_same_moment_open_one_dungeon() {
    let mut rig = Rig::party_with_fight(2, &dungeon(10, 180));
    rig.press_go_together(&[A, B]);
    let away = |rig: &Rig| [A, B].map(|who| zone(rig, who) == 9600);
    rig.until("the first one on the way", |rig| away(rig).contains(&true));
    rig.pump(Duration::from_millis(600));
    let (first, second) = match away(&rig) {
        [true, false] => (A, B),
        [false, true] => (B, A),
        _ => panic!("both opened a dungeon"),
    };
    assert!(rig.has_invite(second));
    let run = rig.host(move |s| s.test_location(first)).unwrap().1;
    joins(&mut rig, second, run);
    rig.ready(first);
    assert_eq!(members(&rig, run), Some(BTreeSet::from([A, B])));
    assert_eq!(rig.host(|s| s.test_arena_count()), 1);
}

/// "The group is inside" must never outlive the run it speaks of, or the group is locked out.
#[test]
fn a_go_that_fails_or_a_player_lost_while_loading_locks_nobody_out() {
    let mut rig = Rig::party_with_fight(3, &dungeon(10, 180));
    // C is too far away when the Go arrives: it is refused, and nobody is inside.
    let go = rig.opens_card(C);
    let from = rig.host(|s| s.test_location(C)).unwrap().0.position;
    rig.walk(C, [from[0] + 40.0, from[1], from[2]]);
    rig.bot(C).send_message(&go, "41/108").unwrap();
    rig.pump(Duration::from_millis(600));
    assert_eq!(zone(&rig, C), 0);
    // A gets in and is lost on the loading screen, before anybody has loaded.
    let run = leader_on_the_way_past(&mut rig, &[B]);
    rig.disconnect(A);
    rig.until("no run left", |rig| members(rig, run).is_none());
    // B's own Go opens the dungeon now.
    let next = rig.starts_battle(B);
    rig.until("B in the dungeon", |rig| members(rig, next) == Some(BTreeSet::from([B])));
    assert_eq!(rig.host(|s| s.test_arena_count()), 1);
}

#[test]
fn a_leader_lost_on_the_loading_screen_leaves_the_dungeon_to_the_others_and_is_asked_back() {
    let mut rig = Rig::party_with_fight(2, &dungeon(10, 180));
    let run = leader_on_the_way(&mut rig);
    joins(&mut rig, B, run);
    rig.disconnect(A);
    rig.until("B alone", |rig| members(rig, run) == Some(BTreeSet::from([B])));
    rig.reconnect(A);
    rig.until("the invitation back", |rig| rig.has_invite(A));
    joins(&mut rig, A, run);
    assert_eq!(members(&rig, run), Some(BTreeSet::from([A, B])));
}

#[test]
fn a_leader_lost_before_anybody_answered_takes_nobody_into_a_dungeon_alone() {
    let mut rig = Rig::party_with_fight(2, &dungeon(10, 180));
    leader_on_the_way(&mut rig);
    rig.disconnect(A);
    rig.take(1);
    rig.answers(B, yes(B));
    rig.reads(B, "The player who invited you has left the battle");
    rig.pump(Duration::from_millis(600));
    assert_eq!(zone(&rig, B), 0);
    assert_eq!(rig.host(|s| s.test_arena_count()), 0);
}

#[test]
fn who_accepts_after_the_leader_was_lost_is_asked_again_by_the_group_inside() {
    let mut rig = Rig::party_with_fight(3, &dungeon(10, 180));
    let run = leader_on_the_way(&mut rig);
    joins(&mut rig, B, run);
    rig.disconnect(A);
    rig.until("the old question gone", |rig| !rig.has_invite(C));
    rig.answers(C, yes(C));
    rig.until("a new one", |rig| rig.has_invite(C));
    joins(&mut rig, C, run);
    assert_eq!(members(&rig, run), Some(BTreeSet::from([B, C])));
}

/// The question can stand on a loading screen for longer than the server waits.
#[test]
fn who_accepts_when_the_time_is_up_is_asked_again_by_the_group_inside() {
    let mut rig = Rig::party_with_fight(2, &dungeon(10, 180));
    let run = leader_on_the_way(&mut rig);
    rig.ready(A);
    rig.host(|s| s.test_advance_clock(TTL_MS + 1_000));
    rig.until("the old question gone", |rig| !rig.has_invite(B));
    rig.answers(B, yes(B));
    rig.until("a new one", |rig| rig.has_invite(B));
    joins(&mut rig, B, run);
    assert_eq!(members(&rig, run), Some(BTreeSet::from([A, B])));
}

#[test]
fn who_can_not_come_yet_changes_the_job_and_is_asked_anew_by_their_go() {
    let mut fight = dungeon(10, 180);
    fight["id"] = json!(group_battle_rig::FLOOR_BATTLE);
    let mut rig = Rig::party_with_fight(2, &fight);
    let run = rig.starts_battle(A);
    rig.b_switches_to(group_battle_rig::ARCHER);
    rig.answers(B, yes(B));
    rig.reads(B, "You can't join this battle right now");
    assert!(!rig.has_invite(B), "the old question is out of the way");
    rig.b_switches_to(group_battle_rig::BRAWLER);
    rig.presses_go(B);
    rig.until("a new question", |rig| rig.has_invite(B));
    joins(&mut rig, B, run);
    assert_eq!(members(&rig, run), Some(BTreeSet::from([A, B])));
}

/// Ordinary battles: the file's own number of places, or four. Whoever finds none plays a run of their own.
#[test]
fn an_ordinary_battle_keeps_its_own_number_of_places_while_the_leader_loads() {
    for (rules, places) in [(json!({"group_max": 2}), 2), (json!({}), 4)] {
        let mut fight = dungeon(10, 180);
        fight["rules"] = rules;
        let mut rig = Rig::party_with_fight(5, &fight);
        let run = leader_on_the_way(&mut rig);
        for who in &PLAYERS[1..places] {
            joins(&mut rig, *who, run);
        }
        let next = PLAYERS[places];
        rig.answers(next, yes(next));
        rig.until("a run of their own", |rig| zone(rig, next) == 9600);
        rig.ready(next);
        rig.ready(A);
        rig.pump(Duration::from_millis(400));
        assert_eq!(members(&rig, run), Some(PLAYERS[..places].iter().copied().collect()), "{places} places");
    }
}

#[test]
fn a_member_who_lost_the_connection_is_asked_back_in() {
    let mut rig = Rig::party_with_fight(2, &dungeon(10, 180));
    let run = rig.starts_battle(A);
    joins(&mut rig, B, run);
    rig.pump(Duration::from_millis(400));
    rig.disconnect(B);
    rig.until("A alone", |rig| members(rig, run) == Some(BTreeSet::from([A])));
    rig.reconnect(B);
    rig.until("the invitation back", |rig| rig.has_invite(B));
    joins(&mut rig, B, run);
    assert_eq!(members(&rig, run), Some(BTreeSet::from([A, B])));
}

#[test]
fn a_dungeon_waits_for_a_team_that_lost_its_connection_together() {
    let mut rig = Rig::party_with_fight(2, &dungeon(10, 180));
    let run = rig.starts_battle(A);
    joins(&mut rig, B, run);
    rig.pump(Duration::from_millis(400));
    rig.disconnect(A);
    rig.disconnect(B);
    rig.pump(Duration::from_millis(300));
    assert_eq!(members(&rig, run), Some(BTreeSet::new()), "empty, but there");
    rig.reconnect(B);
    rig.until("the invitation back", |rig| rig.has_invite(B));
    joins(&mut rig, B, run);
    assert_eq!(members(&rig, run), Some(BTreeSet::from([B])));
    rig.reconnect(A);
    rig.until("the other invitation", |rig| rig.has_invite(A));
    joins(&mut rig, A, run);
    assert_eq!(members(&rig, run), Some(BTreeSet::from([A, B])));
}

#[test]
fn the_wait_has_an_end_and_leaving_on_purpose_is_no_reason_to_wait() {
    let mut rig = Rig::party_with_fight(2, &dungeon(10, 20));
    let run = rig.starts_battle(A);
    joins(&mut rig, B, run);
    rig.pump(Duration::from_millis(400));
    rig.leaves_battle(B, run);
    rig.pump(Duration::from_millis(400));
    assert!(!rig.has_invite(B), "who left is not asked again");
    rig.disconnect(A);
    rig.pump(Duration::from_millis(300));
    assert_eq!(members(&rig, run), Some(BTreeSet::new()));
    rig.host(|s| s.test_advance_clock(21_000));
    rig.until("the end of the wait", |rig| members(rig, run).is_none());
    // Everybody leaves on purpose: nothing waits.
    rig.reconnect(A);
    let run = rig.starts_battle(A);
    joins(&mut rig, B, run);
    rig.pump(Duration::from_millis(400));
    rig.leaves_battle(B, run);
    rig.leaves_battle(A, run);
    rig.until("the end of the run", |rig| members(rig, run).is_none());
}

#[test]
fn go_while_the_group_is_inside_asks_the_player_in() {
    let mut rig = Rig::party_with_fight(2, &dungeon(10, 180));
    let run = rig.starts_battle(A);
    joins(&mut rig, B, run);
    rig.pump(Duration::from_millis(400));
    rig.leaves_battle(B, run);
    rig.pump(Duration::from_millis(400));
    rig.presses_go(B);
    rig.until("the invitation", |rig| rig.has_invite(B));
    assert_eq!(rig.host(|s| s.test_location(B)).unwrap().0.zone_id, 0, "no run of their own");
    let words = b"Your group is already inside.";
    rig.until("the words", |rig| {
        rig.inbox[1].iter().any(|m| m.windows(words.len()).any(|part| part == words))
    });
    joins(&mut rig, B, run);
    assert_eq!(rig.host(|s| s.test_arena_count()), 1);
}

#[test]
fn a_dungeon_waits_for_a_player_who_was_alone_in_it() {
    let mut rig = Rig::party_with_fight(1, &dungeon(10, 180));
    let run = rig.starts_battle(A);
    rig.ready(A);
    rig.until("the run that can wait", |rig| members(rig, run) == Some(BTreeSet::from([A])));
    rig.pump(Duration::from_millis(400));
    rig.disconnect(A);
    rig.pump(Duration::from_millis(300));
    assert_eq!(members(&rig, run), Some(BTreeSet::new()));
    rig.reconnect(A);
    rig.until("the invitation back", |rig| rig.has_invite(A));
    joins(&mut rig, A, run);
    assert_eq!(members(&rig, run), Some(BTreeSet::from([A])));
    // Leaving on purpose still ends it.
    rig.pump(Duration::from_millis(400));
    rig.leaves_battle(A, run);
    rig.until("the end of the run", |rig| members(rig, run).is_none());
}

#[test]
fn who_missed_the_way_back_is_asked_again_and_who_said_no_is_not() {
    let mut rig = Rig::party_with_fight(2, &dungeon(10, 180));
    let run = rig.starts_battle(A);
    joins(&mut rig, B, run);
    rig.pump(Duration::from_millis(400));
    rig.disconnect(B);
    rig.until("A alone", |rig| members(rig, run) == Some(BTreeSet::from([A])));
    rig.reconnect(B);
    rig.until("the invitation back", |rig| rig.has_invite(B));
    rig.host(|s| s.test_advance_clock(TTL_MS + 1_000));
    rig.until("the old one gone and a new one there", |rig| new_question(rig, B));
    // A no that comes at once would be a late one to the old question.
    rig.host(|s| s.test_advance_clock(5_000));
    rig.answers(B, Reply { accept: false, ..yes(B) });
    rig.until("the answer", |rig| !rig.has_invite(B));
    rig.pump(Duration::from_millis(600));
    assert!(!rig.has_invite(B), "no is an answer");
}

/// The client may answer no by itself when its countdown ends. Three questions are enough.
#[test]
fn a_no_at_the_last_moment_is_no_answer_and_the_questions_have_an_end() {
    let mut rig = Rig::party_with_fight(2, &dungeon(10, 180));
    let run = rig.starts_battle(A);
    joins(&mut rig, B, run);
    rig.pump(Duration::from_millis(400));
    rig.disconnect(B);
    rig.until("A alone", |rig| members(rig, run) == Some(BTreeSet::from([A])));
    rig.reconnect(B);
    rig.until("the first question", |rig| rig.has_invite(B));
    // The client's countdown is just over, and its own no is late.
    rig.settle();
    rig.host(|s| {
        let left = s.test_invite_left(B).unwrap();
        s.test_advance_clock(left.saturating_sub(LATE_MS));
    });
    let no = invite::encode_reply(&Reply { accept: false, ..yes(B) });
    rig.bot(B).send_message(&bot::wrap(&no), "41/103").unwrap();
    rig.until("the second question", |rig| new_question(rig, B));
    rig.host(|s| s.test_advance_clock(TTL_MS + 1_000));
    rig.until("the third question", |rig| new_question(rig, B));
    rig.host(|s| s.test_advance_clock(TTL_MS + 1_000));
    rig.settle();
    assert!(!rig.has_invite(B), "no fourth one");
}

#[test]
fn nobody_is_asked_back_in_by_people_they_blocked() {
    let mut rig = Rig::party_with_fight(2, &dungeon(10, 180));
    let run = rig.starts_battle(A);
    joins(&mut rig, B, run);
    rig.pump(Duration::from_millis(400));
    let mut request = vec![26, 0, 30, 0];
    group_battle_rig::name_record(&mut request, A);
    request.push(1);
    rig.sends(B, &request);
    rig.pump(Duration::from_millis(400));
    rig.disconnect(B);
    rig.until("A alone", |rig| members(rig, run) == Some(BTreeSet::from([A])));
    rig.reconnect(B);
    rig.pump(Duration::from_millis(1_500));
    assert!(!rig.has_invite(B));
}

/// A crate whose click ends a goal: one enemy comes, another one goes.
fn dungeon_with_a_crate() -> Value {
    let mut fight = dungeon(10, 180);
    fight["kinds"]["crate"] = json!({
        "definition_id": 7011, "name": "Crate", "name_id": 1, "model_id": 3, "rank": "object", "side": "ally",
        "interact": {"cursor": 17, "single_use": true, "goal": "crate"}});
    let wheel = |at: Value, dormant: bool| json!({"definition": "wheel", "at": at, "dormant": dormant});
    fight["actors"] = json!({
        "a_comes": wheel(json!([139, 0.15, 160]), true),
        "b_goes": wheel(json!([141, 0.15, 160]), false),
        "crate": {"definition": "crate", "at": [134, 0.6, 136]},
        "wheel": wheel(json!([137, 0.15, 160]), false)
    });
    fight["objectives"] = json!([
        {"id": "crate", "kind": "destroy", "target": {"actor": "crate"}, "primary": true},
        {"id": "main", "kind": "defeat", "target": {"actor": "wheel"}, "primary": true}
    ]);
    fight["script"] = json!([{"id": "next", "when": {"objective_done": {"id": "crate"}}, "once": true, "do": [
        {"wake": {"tag": "actor:a_comes"}}, {"leave": {}, "on": "actor:b_goes"}]}]);
    fight
}

/// Its roster is in the order of the names: who comes, who goes, the crate, the wheel.
fn slot(slot: u64) -> u64 {
    0x4647 << 48 | u64::from(BATTLE) << 8 | slot
}

fn opens_the_crate(rig: &mut Rig, who: u64) {
    rig.sends(who, &[&[26, 0, 8, 0][..], &slot(3).to_le_bytes(), &[0]].concat());
}

/// How often `who` was told that the actor appears (35/2) and that it is gone (35/3).
fn told(rig: &Rig, who: usize, actor: u64) -> [usize; 2] {
    [(2, 4), (3, 6)].map(|(sub, at)| {
        rig.inbox[who].iter()
            .filter(|m| m.starts_with(&[35, 0, sub, 0]) && m.get(at..at + 8) == Some(&actor.to_le_bytes()[..]))
            .count()
    })
}

/// The last crystal called the next wave and sent the warden to sleep: nine of ten test players
/// saw neither, because the answer to a click went only to who clicked.
#[test]
fn a_click_that_sends_a_wave_shows_it_to_the_whole_group() {
    let mut rig = Rig::party_with_fight(3, &dungeon_with_a_crate());
    let run = rig.starts_battle(A);
    joins(&mut rig, B, run);
    joins(&mut rig, C, run);
    // C lies on the ground and sees it all the same.
    rig.host(|s| s.test_knock_out(C, 5_000));
    rig.settle();
    opens_the_crate(&mut rig, A);
    rig.until("the wave on every screen", |rig| (0..3).all(|who| told(rig, who, slot(1))[0] > 0));
    rig.pump(Duration::from_millis(600));
    for who in 0..3 {
        assert_eq!(told(&rig, who, slot(1)), [1, 0], "player {who}: the wave comes once");
        assert_eq!(told(&rig, who, slot(2)), [0, 1], "player {who}: the other one goes once");
    }
}

/// Who still loads, or comes in later, gets the battle as it is: the wave, and nobody who left.
#[test]
fn who_loads_during_the_click_or_joins_after_it_meets_no_ghosts() {
    let mut rig = Rig::party_with_fight(3, &dungeon_with_a_crate());
    let run = rig.starts_battle(A);
    rig.answers(B, yes(B));
    rig.until("B on the way", |rig| rig.host(move |s| s.test_arena(B).is_some_and(|(at, _)| at == run)));
    assert!(!loaded(&rig, B), "B still loads");
    opens_the_crate(&mut rig, A);
    rig.until("the wave", |rig| told(rig, 0, slot(1))[0] > 0);
    rig.ready(B);
    // Joining empties every inbox: each looks around before the next one comes.
    let looks = |rig: &mut Rig, who: usize| {
        rig.pump(Duration::from_millis(600));
        assert_eq!(told(rig, who, slot(1)), [1, 0], "player {who}: the wave stands there once");
        assert_eq!(told(rig, who, slot(2))[0], 0, "player {who}: no ghost");
    };
    looks(&mut rig, 1);
    joins(&mut rig, C, run);
    looks(&mut rig, 2);
}

/// The last goal opens the way out: whoever clicked, everybody reads that the battle is won.
#[test]
fn a_click_that_opens_the_way_out_tells_the_whole_group_once() {
    let mut fight = dungeon_with_a_crate();
    fight["objectives"].as_array_mut().unwrap().truncate(1);
    let mut rig = Rig::party_with_fight(3, &fight);
    let run = rig.starts_battle(A);
    joins(&mut rig, B, run);
    joins(&mut rig, C, run);
    rig.settle();
    let lines = |rig: &Rig, who: usize| {
        rig.inbox[who].iter().filter_map(|m| osfr_tools::chat::broadcast_text(m)).collect::<Vec<_>>()
    };
    let before = [0, 1, 2].map(|who| lines(&rig, who).len());
    opens_the_crate(&mut rig, A);
    rig.until("the line on every screen", |rig| (0..3).all(|who| lines(rig, who).len() > before[who]));
    rig.pump(Duration::from_millis(600));
    let won = lines(&rig, 0)[before[0]..].to_vec();
    assert_eq!(won.len(), 1, "{won:?}");
    for who in 1..3 {
        assert_eq!(lines(&rig, who)[before[who]..], won, "player {who}");
    }
}
