//! The Gloam invasion of Shrouded Glade, both sides and the last battle, then the Skullz line
//! of Sunstone Valley from Dorn's first request to the rescue, then the Seaside line from the
//! Captain's first errand to the report on the Kraken, and the Wugachug line. Each is played in order.
use super::*;
use battles::world_hunts;
use npc_quest_chain::{counts, send};
use osfr_tools::encounter::{EncounterPhase, director::{self, entrances::Table, fight::{Fight, GoalKind, Side}}};
use std::sync::LazyLock;

static DOORS: LazyLock<Table> = LazyLock::new(|| Table::load(&content_dir()).unwrap().unwrap());
static FIGHTS: LazyLock<Vec<Fight>> = LazyLock::new(|| director::load_dir(&content_dir()).unwrap());

const GLADE: std::ops::RangeInclusive<u32> = 3_958_685..=3_958_709;
const FIRST: u32 = 3_958_670;
const LAST: u32 = 3_958_684;
pub(super) const LINE: std::ops::RangeInclusive<u32> = FIRST..=LAST;
/// High Class Vitamins: five of the palace's creatures get one each.
pub(super) const VITAMINS: u32 = 3_958_831;
const DORN: u64 = 9_500_000_668;
const GOLMIE: u64 = 9_500_000_821;

/// Fight ids per battle step; a field enemy's definition for a hunt outside.
pub(super) const ROUTES: &[(u32, &[u32])] = &[
    (3_958_672, &[14123]),
    (3_958_673, &[14124]),
    (3_958_674, &[14125]),
    (3_958_675, &[13078, 13078, 13078]),
    (3_958_676, &[13077]),
    (3_958_677, &[HUNTER]),
    (3_958_678, &[14126]),
    (3_958_679, &[14127]),
    (3_958_681, &[THUG]),
    (LAST, &[14128]),
    (3_958_690, &[14129]),
    (3_958_691, &[1_414_001]),
    (3_958_692, &[1_414_002]),
    (3_958_694, &[1_414_003, 1_414_003, 1_414_003]),
    (3_958_695, &[14130]),
    (3_958_700, &[1_414_008]),
    (3_958_702, &[14131]),
    (3_958_703, &[1_414_007]),
    (3_958_704, &[1_414_007]),
    (3_958_705, &[1_414_004]),
    (3_958_706, &[1_414_004, 1_414_005, 1_414_006]),
    (3_958_707, &[14132]),
    (3_958_709, &[14133]),
    (3_958_728, &[CRAY]),
    (3_958_731, &[14137]),
    (3_958_732, &[14138]),
    (3_958_733, &[1_414_011]),
    (3_958_734, &[1_414_010]),
    (3_958_735, &[14139]),
    (3_958_736, &[14140]),
    (3_958_740, &[14141]),
    (3_958_741, &[FLOREN]),
    (3_958_746, &[1_414_201, 1_414_202, 1_414_203]),
    (3_958_747, &[14142]),
    (3_958_748, &[14143]),
    (3_958_750, &[14144, 14144, 14144, 14144, 14144]),
    (3_958_754, &[14094]),
    (3_958_755, &[14041]),
    (3_958_756, &[14076]),
    (3_958_757, &[13002]),
    (3_958_758, &[14001, 14145]),
    (3_958_759, &[14080]),
    (3_958_760, &[13019]),
    (3_958_761, &[14079, 14079]),
    (3_958_762, &[14049]),
    (3_958_763, &[14089]),
    (3_958_764, &[14086]),
    (3_958_765, &[14064, 14064]),
    (3_958_766, &[14095]),
    (3_958_767, &[13003]),
    (3_958_768, &[13041]),
    (3_958_769, &[14021]),
    (3_958_770, &[13075, 13075]),
    (3_958_771, &[14043]),
    (3_958_772, &[14029]),
    (3_958_773, &[14082]),
    (3_958_774, &[14037]),
    (3_958_775, &[14147]),
    (3_958_776, &[14103]),
    (3_958_777, &[13035]),
    (3_958_778, &[14148]),
    (3_958_779, &[14033]),
    (3_958_780, &[14045]),
    (3_958_781, &[14044]),
    (3_958_782, &[14034]),
    (3_958_783, &[14027]),
    (3_958_784, &[14016]),
    (3_958_785, &[14146, 14146]),
    (3_958_786, &[14047]),
    (3_958_787, &[14074]),
    (3_958_788, &[14073]),
    (3_958_789, &[14026]),
    (3_958_790, &[13072]),
    (3_958_574, &[14023]),
    (3_958_791, &[SOUTH_SOLDIER]),
    (3_958_794, &[1_415_902, 1_415_903]),
    (3_958_795, &[13003, 13003]),
    (3_958_797, &[PATROLMAN]),
    (3_958_799, &[13002]),
    (3_958_800, &[14149]),
    (3_958_802, &[APPRENTICE]),
    (3_958_804, &[14001]),
    (3_958_805, &[DECEIVER, 14150]),
    // The cultists at the caves open the battle that was theirs before, 12311.
    (3_958_807, &[12311]),
    (3_958_808, &[14151, 14151, 14151]),
    (3_958_810, &[14152]),
    (3_958_833, &[14012, 14012]),
    (world_hunts::HAMMERING, &[14154]),
    (3_958_860, &[13019]),
    (3_958_864, &[13078]),
    (3_958_870, &[13078]),
];
/// Enemies that open a fight of their own where they stand: the quest-gated ones of the invaded
/// Glade, the unmasked one of Seaside, the ninjawugs, and the camps two lines hunt.
pub(super) const PACKS: &[u32] = &[1_414_001, 1_414_002, 1_414_003, 1_414_004, 1_414_005, 1_414_006,
    1_414_007, 1_414_008, 1_414_009, 1_414_010, 1_414_011, 1_414_201, 1_414_202, 1_414_203,
    CRAY, FLOREN, VINEWOLF, SOUTH_SOLDIER, 1_415_902, 1_415_903, PATROLMAN,
    APPRENTICE, DECEIVER];
const SEASIDE: std::ops::RangeInclusive<u32> = 3_958_727..=3_958_737;
const SOUTH: std::ops::RangeInclusive<u32> = 3_958_791..=3_958_814;
const WUGACHUG: std::ops::RangeInclusive<u32> = 3_958_738..=3_958_749;
const CRAY: u32 = 930_008;
const FLOREN: u32 = 930_058;
/// The bixies Sergeant Larkspur's first task is about.
const SOUTH_SOLDIER: u32 = 1_415_901;
const PATROLMAN: u32 = 3460;
const APPRENTICE: u32 = 3499;
const DECEIVER: u32 = 4118;
/// Eddie's wolves of Thistlerow.
pub(super) const VINEWOLF: u32 = 2872;
pub(super) const HUNTER: u32 = 930_017;
pub(super) const THUG: u32 = 1_307_660;

/// The first body of a camp.
pub(super) fn camp_member(kind: u32) -> u64 {
    let name = match kind {
        CRAY => "w58_cray_snapper_l5_enemy",
        PATROLMAN => "bandit_patrolman",
        APPRENTICE => "ninja_apprentice",
        DECEIVER => "ninja_deceiver",
        _ => "floren",
    };
    let camps = read_json(&content_dir().join("field_camps.json"));
    let camp = camps["camps"].as_array().unwrap().iter().find(|c| c["definition"] == name).unwrap();
    camp["members"][0].as_u64().unwrap()
}

/// A Brawler of `level` who has done everything before `first`.
fn hero(fixture: &Fixture, first: u32, level: u32) -> Client {
    hero_as(fixture, 43, first, level)
}

/// The weapon the job's shop sells for that level. A hit counts the weapon's Power, so the training
/// weapon does a ninth of what a level 20 hits for.
fn shop_weapon(job: i32, level: u32) -> i32 {
    let step = [5, 8, 12, 16].iter().filter(|&&from| from <= level).count();
    match job {
        2 => [75091, 75093, 75097, 75103, 75111][step],
        43 => [75030, 75032, 75036, 75042, 75050][step],
        _ => panic!("no shop weapons listed for job {job}"),
    }
}

fn hero_as(fixture: &Fixture, job: i32, first: u32, level: u32) -> Client {
    let book = shipped();
    let (mut state, _) = book.eligible(&fixture.game(None).state(), &[first]);
    seed_active_profile(&mut state, job, &[]);
    quest_loadout::equip_weapon_id(&mut state, job, shop_weapon(job, level));
    let curves = osfr_tools::profiles::load_curves(fixture.path()).unwrap();
    state.profiles.as_mut().unwrap().experience.insert(job, curves[&job].xp_for(level));
    let (at, _) = book.giver(CHARACTER, book.records[&first].giver_npc_id).unwrap();
    Client::new(fixture.game(Some(state)), at)
}

pub(super) fn world(base: Fixture) -> Fixture {
    let fixture = base.with_bulk_quests();
    quest_battle::add_battles(&fixture);
    battles::add_combat_kits(&fixture);
    for name in ["quest_nodes.json", "field_kill_rewards.json"] {
        fixture.copy_content(name);
    }
    fixture
}

/// Play one quest from its giver, log in again, and report who of `cast` still stands.
fn play(fixture: &Fixture, client: &mut Client, id: u32, cast: &[u64]) -> Vec<bool> {
    let book = shipped();
    assert!(book.engine.is_enabled(id), "missing {id}");
    let quest = &book.records[&id];
    let (at, giver) = book.giver(CHARACTER, quest.giver_npc_id).unwrap();
    client.at = at;
    play_route(client, quest, giver, &std::cell::OnceCell::new(), 1);
    client.game = fixture.reload_serialized(&client.game);
    assert_eq!(quest_status(&client.game, id), QuestStatus::Completed);
    cast.iter().map(|&npc| {
        let (at, actor) = book.giver(CHARACTER, npc).unwrap();
        client.game.update_npc_visibility(&at).unwrap();
        client.game.npc_model(actor).is_some()
    }).collect()
}

/// Play a Ninja's tasks in order. One that fails is named at the end and the next starts from a new
/// save, so one run names them all.
fn play_line(fixture: &Fixture, line: impl IntoIterator<Item = u32>, cast: &[u64], stands: impl Fn(u32) -> Vec<bool>) {
    let mut client = None;
    let mut broken = vec![];
    for id in line {
        let mut hero = client.take().unwrap_or_else(|| hero_as(fixture, 2, id, 20));
        let run = std::panic::AssertUnwindSafe(|| {
            assert_eq!(play(fixture, &mut hero, id, cast), stands(id), "after {id}");
        });
        match std::panic::catch_unwind(run) {
            Ok(()) => client = Some(hero),
            Err(_) => broken.push(id),
        }
    }
    assert!(broken.is_empty(), "these tasks cannot be played, each reason stands above: {broken:?}");
}

#[test]
fn the_glade_invasion_runs_through_both_sides_to_the_last_battle() {
    const MERK: u64 = 9_500_006_008;
    const GUS: u64 = 9_500_000_687;
    let fixture = world(battles::battle_fixture());
    let mut client = hero(&fixture, *GLADE.start(), 20);
    for id in GLADE {
        let last = id == *GLADE.end();
        // Both camps are there for the invasion only.
        assert_eq!(play(&fixture, &mut client, id, &[MERK, GUS]), [!last, !last], "after {id}");
    }
}

#[test]
fn the_skullz_line_runs_from_dorn_to_the_rescue() {
    let fixture = world(battles::battle_fixture());
    let mut client = hero(&fixture, FIRST, 20);
    for id in FIRST..=LAST {
        // Golmie is a captive from the duel to the rescue; Dorn does not stand up again.
        assert_eq!(play(&fixture, &mut client, id, &[GOLMIE, DORN]),
            [!(3_958_679..LAST).contains(&id), id != LAST], "after {id}");
    }
}

#[test]
fn the_seaside_line_runs_from_the_first_errand_to_the_report() {
    let fixture = world(gathering::fixture());
    // Level 3 opens the first battle; what the line itself pays must open the later ones.
    let mut client = hero(&fixture, *SEASIDE.start(), 3);
    // Diggy's leaves grow on a Chef's farm.
    let mut state = client.game.state();
    gathering::train(&mut state, SEASIDE.map(|id| &shipped().records[&id]), &fixture);
    client.game = fixture.game(Some(state));
    // The line pays whatever job is played, so what it paid the Brawler opens the gates for all.
    let curves = osfr_tools::profiles::load_curves(fixture.path()).unwrap();
    let xp = |client: &Client| client.game.state().profiles.unwrap().experience[&43];
    let start = xp(&client);
    for id in SEASIDE {
        let paid = xp(&client) - start;
        let fights = ROUTES.iter().filter(|r| r.0 == id).flat_map(|r| r.1);
        for fight in fights.filter_map(|id| FIGHTS.iter().find(|f| f.id == *id)) {
            for job in [2, 11, 12, 32, 35, 43] {
                let curve = &curves[&job];
                let gate = fight.entry.min_combat_level;
                assert!(curve.xp_for(3) + paid >= curve.xp_for(gate), "job {job} before {}", fight.id);
            }
        }
        play(&fixture, &mut client, id, &[]);
    }
}

/// Three foes of these lines stand in the world for everybody; only their battles wait for a quest.
#[test]
fn foes_who_open_a_battle_stand_there_without_the_quest() {
    let fixture = world(battles::battle_fixture());
    let mut client = hero(&fixture, *SEASIDE.start(), 1);
    for id in ["seaside_king", "seaside_kraken", "wugachug_raven"] {
        let door = DOORS.entrances.iter().find(|row| row.id == id).unwrap();
        client.at = character_at_for(CHARACTER, 0, door.at);
        client.game.update_npc_visibility(&client.at).unwrap();
        assert_eq!(client.game.npc_model(door.guid), Some(door.model_id as u32), "{id}");
        client.now += 100;
        let out = client.game.handle_in_world(&npc_interact(door.guid), &client.at, client.now).unwrap();
        assert!(!out.changed, "{id} answered without its quest");
    }
}

/// Stompenmugg and Jintaka open their battles with the bodies everybody sees. Without the quest
/// they stand there all the same, and touching them shows no battle.
#[test]
fn the_southern_leaders_stand_there_without_the_quest() {
    let fixture = world(battles::battle_fixture());
    let mut client = hero(&fixture, *SOUTH.start(), 1);
    for id in ["wilds_stompenmugg", "wilds_jintaka"] {
        let door = DOORS.entrances.iter().find(|row| row.id == id).unwrap();
        client.at = character_at_for(CHARACTER, 0, door.at);
        client.game.update_npc_visibility(&client.at).unwrap();
        assert_eq!(client.game.npc_model(door.guid), Some(door.model_id as u32), "{id}");
        client.now += 100;
        let out = client.game.handle_in_world(&npc_interact(door.guid), &client.at, client.now).unwrap();
        assert!(!out.replies.iter().any(|p| p.starts_with(&[41, 0, 114, 0])), "{id} opened its battle");
    }
}

/// Floren Forest goes easier on a player alone only while the Wugachug line sends them there.
#[test]
fn floren_forest_is_easier_for_its_story_quest_only() {
    const FOREST: u32 = 3_958_744;
    let fixture = world(battles::battle_fixture());
    let door = DOORS.entrances.iter().find(|row| row.fight == Some(14037)).unwrap();
    let at = character_at_for(CHARACTER, 0, door.at);
    let before = hero(&fixture, FOREST, 10).game.state();
    let health = |game: &Gameplay| game.state().encounter.unwrap().player_health;
    for (counts, lands) in [(None, 100), (Some([0, 0]), 45), (Some([1, 0]), 100)] {
        let mut state = before.clone();
        if let Some(counts) = counts {
            let progress = QuestProgress { status: QuestStatus::Active, counts: counts.to_vec() };
            state.npc_quests.as_mut().unwrap().quests.insert(FOREST, progress);
        }
        let (mut game, mut now) = (fixture.game(Some(state)), 1_000);
        game.initialize_world(&at, now).unwrap();
        quest_battle::enter(&mut game, &at, door.guid, FOREST - 1, &mut now);
        let full = health(&game);
        game.receive_arena_damage(100, now + 100).unwrap();
        assert_eq!(full - health(&game), lands, "goals met: {counts:?}");
    }
}

/// Give the Brawler `xp`; what it held before.
fn set_xp(fixture: &Fixture, client: &mut Client, xp: u32) -> u32 {
    let mut state = client.game.state();
    let before = state.profiles.as_mut().unwrap().experience.insert(43, xp).unwrap();
    client.game = fixture.game(Some(state));
    before
}

#[test]
fn the_wugachug_line_runs_from_the_gate_to_the_captain() {
    const GUARD: u64 = 9_500_006_022;
    const QUEEN: u64 = 9_500_006_023;
    let fixture = world(battles::battle_fixture());
    let mut client = hero(&fixture, *WUGACHUG.start(), 10);
    let strong = osfr_tools::profiles::load_curves(fixture.path()).unwrap()[&43].xp_for(19);
    for id in WUGACHUG {
        // The scripted player cannot dodge through the two long dungeons at level 10: it goes in
        // strong and keeps only what the dungeon paid.
        let own = matches!(id, 3_958_739 | 3_958_744).then(|| set_xp(&fixture, &mut client, strong));
        // The queen and her guard are in town from the contest to Raven's defeat.
        let there = (3_958_740..3_958_748).contains(&id);
        assert_eq!(play(&fixture, &mut client, id, &[GUARD, QUEEN]), [there; 2], "after {id}");
        if let Some(own) = own {
            let paid = client.game.state().profiles.unwrap().experience[&43] - strong;
            assert!(paid > 0, "quest {id} paid no experience");
            set_xp(&fixture, &mut client, own + paid);
        }
    }
}

/// The goals inside the Den go to one battle that Yuriah opens; a new player can win it.
#[test]
fn the_rainbow_ends_in_the_den_of_secrets() {
    let fixture = world(battles::battle_fixture());
    let mut client = hero(&fixture, 3_958_750, 1);
    play(&fixture, &mut client, 3_958_750, &[]);
}

#[test]
fn the_potion_for_the_arch_druid_costs_a_trip_up_misty_mountain() {
    let fixture = world(battles::battle_fixture());
    let mut client = hero(&fixture, 3_958_751, 20);
    for id in 3_958_751..=3_958_753 {
        play(&fixture, &mut client, id, &[]);
    }
}

const KAZUO: u64 = 9_000_000_129;
const ROKURO: u64 = 9_500_000_619;
const CAPTURE: std::ops::RangeInclusive<u32> = 3_958_754..=3_958_761;

#[test]
fn kazuo_is_taken_at_danger_peaks_and_freed_from_darvon() {
    let fixture = world(battles::battle_fixture());
    let mut client = hero_as(&fixture, 2, *CAPTURE.start(), 20);
    for id in CAPTURE {
        let gone = (3_958_758..3_958_761).contains(&id);
        assert_eq!(play(&fixture, &mut client, id, &[KAZUO]), [!gone], "after {id}");
    }
}

/// Kazuo is away only during his capture. Giving the quest up brings him back, Rokuro is always
/// there with the next task, and whoever has an open quest with Kazuo keeps him.
#[test]
fn nobody_is_stuck_without_kazuo() {
    const ROKURO: u64 = 9_500_000_619;
    const LAST: u32 = *CAPTURE.end();
    let (fixture, book) = (world(battles::battle_fixture()), shipped());
    let before = hero_as(&fixture, 2, *CAPTURE.start(), 20).game.state();
    let there = |game: &mut Gameplay, npc: u64| {
        let (at, actor) = book.giver(CHARACTER, npc).unwrap();
        game.update_npc_visibility(&at).unwrap();
        game.npc_model(actor).is_some()
    };
    // Every quest of the line up to `open` is done, and `open` has met `met` goals.
    let captured = |open: u32, met: usize, extra: Option<u32>| {
        let mut state = before.clone();
        let quests = &mut state.npc_quests.as_mut().unwrap().quests;
        for id in (*CAPTURE.start()..=open).chain(extra) {
            let goals = &book.records[&id].objectives;
            // The older quest is open, though its number is lower.
            let past = id < open && Some(id) != extra;
            let done = if past { goals.len() } else if id == open { met } else { 0 };
            let counts = goals.iter().enumerate()
                .map(|(i, goal)| if i < done { goal["count"].as_u64().unwrap_or(1) as u32 } else { 0 }).collect();
            let status = if past { QuestStatus::Completed } else { QuestStatus::Active };
            quests.insert(id, QuestProgress { status, counts });
        }
        fixture.game(Some(state))
    };
    for (open, met, stands) in [(3_958_758, 1, true), (3_958_758, 2, false), (3_958_759, 0, false),
        (3_958_760, 1, false), (LAST, 2, false), (LAST, 3, true)] {
        let mut game = captured(open, met, None);
        assert_eq!((there(&mut game, KAZUO), there(&mut game, ROKURO)), (stands, true), "{open} after {met} goals");
        // Whoever gives it up can ask the same person again.
        let giver = book.records[&open].giver_npc_id;
        let (at, _) = book.giver(CHARACTER, giver).unwrap();
        send(&mut game, &at, &npc_quest_chain::quest_abandon(open), 1_000);
        assert!(there(&mut game, giver), "{open} given up after {met} goals");
        assert_eq!(there(&mut game, KAZUO), open == 3_958_758, "{open} given up after {met} goals");
    }
    // Every quest of today's game that starts or ends with Kazuo.
    let mut kept = 0;
    for (&id, quest) in book.records.iter().filter(|(id, _)| *id < CAPTURE.start() && book.engine.is_enabled(**id)) {
        if quest.giver_npc_id == KAZUO || quest.objectives.iter().any(|goal| goal["npc_id"] == KAZUO) {
            assert!(there(&mut captured(3_958_759, 0, Some(id)), KAZUO), "open quest {id}");
            kept += 1;
        }
    }
    assert!(kept >= 11, "{kept}");
}

/// Rokuro's tasks from the ghosts of the dojo to the cure that fails, then Akari's first.
#[test]
fn the_search_for_a_cure_goes_from_the_dojo_to_the_tavern_cellar() {
    let fixture = world(battles::battle_fixture());
    play_line(&fixture, 3_958_762..=3_958_771, &[], |_| vec![]);
}

/// Akari's tasks, the two scrolls that heal Kazuo, and Chloe's troubles in Blackspore.
#[test]
fn the_ninja_finds_rokuro_and_the_scroll_that_heals_kazuo() {
    let fixture = world(battles::battle_fixture());
    // Rokuro looks for a cure while Akari gives the tasks; she sends the player after him.
    let line = (3_958_772..=3_958_785).chain([3_958_574]).chain(3_958_786..=3_958_790);
    play_line(&fixture, line, &[ROKURO, KAZUO], |id| vec![id >= 3_958_785 || id == 3_958_574, true]);
}

/// Rokuro is away from his farewell to his rescue only, and giving either quest up undoes it.
#[test]
fn rokuro_is_away_between_his_farewell_and_his_rescue() {
    const FAREWELL: u32 = 3_958_771;
    const RESCUE: u32 = 3_958_785;
    let (fixture, book) = (world(battles::battle_fixture()), shipped());
    let before = hero_as(&fixture, 2, FAREWELL, 20).game.state();
    let (at, rokuro) = book.giver(CHARACTER, ROKURO).unwrap();
    for (done, open, counts, here) in [
        (None, None, vec![], true),
        (None, Some(FAREWELL), vec![0, 0, 0, 0], true),
        (None, Some(FAREWELL), vec![1, 0, 0, 0], false),
        (Some(FAREWELL), None, vec![], false),
        (Some(FAREWELL), Some(RESCUE), vec![1, 1, 0, 0], false),
        (Some(FAREWELL), Some(RESCUE), vec![1, 1, 1, 0], true),
        (Some(RESCUE), None, vec![], true),
    ] {
        let mut state = before.clone();
        let quests = &mut state.npc_quests.as_mut().unwrap().quests;
        for id in FAREWELL..=done.unwrap_or(0) {
            let counts = book.records[&id].objectives.iter().map(|g| g["count"].as_u64().unwrap_or(1) as u32).collect();
            quests.insert(id, QuestProgress { status: QuestStatus::Completed, counts });
        }
        if let Some(id) = open {
            quests.insert(id, QuestProgress { status: QuestStatus::Active, counts: counts.clone() });
        }
        let mut game = fixture.game(Some(state));
        game.update_npc_visibility(&at).unwrap();
        assert_eq!(game.npc_model(rokuro).is_some(), here, "done {done:?}, open {open:?} {counts:?}");
        if let Some(id) = open {
            // The next step always has someone to give it.
            send(&mut game, &at, &npc_quest_chain::quest_abandon(id), 1_000);
            let (at, giver) = book.giver(CHARACTER, book.records[&id].giver_npc_id).unwrap();
            game.update_npc_visibility(&at).unwrap();
            assert!(game.npc_model(giver).is_some(), "{id} given up at {counts:?}");
        }
    }
}

/// Who came to the clan's later tasks before the earlier ones were there keeps them, and Kazuo.
#[test]
fn a_ninja_past_foul_foes_can_still_take_the_earlier_tasks() {
    let fixture = world(battles::battle_fixture());
    let later = [(3_958_618, QuestStatus::Completed, vec![3, 1, 1]), (3_958_610, QuestStatus::Active, vec![0])];
    for taken in [&later[..], &[(3_958_618, QuestStatus::Active, vec![3, 1, 0])]] {
        // Foul Foes ends with a word to Kazuo. The first hand-in to him is that word.
        let kept_as = |id: u32, status: &QuestStatus, counts: &[u32]| match id {
            3_958_618 => (QuestStatus::Completed, vec![3, 1, 1]),
            _ => (status.clone(), counts.to_vec()),
        };
        let mut client = hero_as(&fixture, 2, *CAPTURE.start(), 20);
        let mut state = client.game.state();
        let quests = &mut state.npc_quests.as_mut().unwrap().quests;
        for (id, status, counts) in taken {
            quests.insert(*id, QuestProgress { status: status.clone(), counts: counts.clone() });
        }
        client.game = fixture.game(Some(state));
        for id in CAPTURE {
            assert_eq!(play(&fixture, &mut client, id, &[KAZUO]), [true], "after {id}");
            for (id, status, counts) in taken {
                let state = client.game.state();
                let kept = &state.npc_quests.as_ref().unwrap().quests[id];
                assert_eq!((kept.status.clone(), kept.counts.clone()), kept_as(*id, status, counts), "quest {id}");
            }
        }
    }
}

/// House Cleaning: until the gladiators are down, touching the traps does nothing.
#[test]
fn the_rumbledome_traps_open_after_the_gladiators() {
    const HOUSE_CLEANING: u32 = 3_958_678;
    let fixture = world(battles::battle_fixture());
    let mut client = hero(&fixture, HOUSE_CLEANING, 20);
    let mut state = client.game.state();
    state.npc_quests.as_mut().unwrap().quests.insert(HOUSE_CLEANING,
        QuestProgress { status: QuestStatus::Active, counts: vec![1, 0, 0, 0] });
    client.game = fixture.game(Some(state));
    let door = DOORS.entrances.iter().find(|d| d.fight == Some(14126)).unwrap();
    let fight = FIGHTS.iter().find(|f| f.id == 14126).unwrap();
    let traps: Vec<_> = fight.roster.iter().enumerate().filter(|(_, a)| a.interact.is_some()).collect();
    assert_eq!(traps.len(), 4);
    client.at = character_at_for(CHARACTER, 0, door.at);
    client.game.initialize_world(&client.at, client.now).unwrap();
    let mut arena = quest_battle::enter(&mut client.game, &client.at, door.guid, HOUSE_CLEANING, &mut client.now);
    let mut fought = false;
    // Half a minute: the opening, then with the first gladiator on the sand.
    for round in 0..60 {
        let (n, trap) = traps[round % traps.len()];
        arena.position = trap.spot;
        client.now += 500;
        let tick = client.game.tick(&arena, client.now).unwrap();
        let touch = send(&mut client.game, &arena, &npc_interact(fight.guid(Some(n))), client.now);
        assert!(![tick, touch].iter().flat_map(|out| &out.replies).any(|p| p.starts_with(&[35, 0, 2, 0])
            && p[4..12] == fight.guid(None).to_le_bytes()), "the way out opened in round {round}");
        let run = client.game.state().encounter.unwrap().active.unwrap();
        assert_eq!(run.phase, EncounterPhase::Fighting, "round {round}");
        fought |= run.enemies.iter().any(|e| e.health > 0 && !e.dormant
            && fight.roster.iter().enumerate().any(|(n, a)| a.side == Side::Enemy && fight.guid(Some(n)) == e.guid));
    }
    assert!(fought, "no gladiator came");
}

impl Client {
    pub(super) fn story_battle(&mut self, quest: &RawQuest, i: usize, battle: u32) {
        let id = quest.id;
        let goal = &quest.objectives[i];
        let clear = goal["kind"] == "complete_dungeon";
        let pick_up = goal["kind"] == "collect_node";
        let needed = if clear { 1 } else { goal[if pick_up { "quantity" } else { "count" }].as_u64().unwrap() as u32 };
        let door = DOORS.entrances.iter().find(|d| d.fight == Some(battle)).unwrap();
        let fight = FIGHTS.iter().find(|f| f.id == battle).unwrap();
        for _ in 0..12 {
            if counts(&self.game, id)[i] == needed {
                return;
            }
            self.at = character_at_for(CHARACTER, 0, door.at);
            let mut arena = self.enter_battle(quest, i, door.guid, battle).0;
            if pick_up {
                for thing in npc_quest_chain::pickups(goal["node_type"].as_str().unwrap()) {
                    arena.position = thing.position;
                    self.now += 100;
                    self.game.update_npc_visibility(&arena).unwrap();
                    send(&mut self.game, &arena, &npc_interact(thing.guid), self.now);
                }
                quest_battle::leave(&mut self.game, &arena, &mut self.now);
                continue;
            }
            let start = self.now;
            self.fight_to_the_door(&mut arena, fight);
            println!("quest {id}: {battle} took {} s", (self.now - start) / 1000);
            self.take_exit(&mut arena, fight);
            quest_battle::leave(&mut self.game, &arena, &mut self.now);
        }
        assert_eq!(counts(&self.game, id)[i], needed, "quest {id}: {battle}");
    }

    /// Fight whatever is near the charge, walk with it, touch what the goal asks for.
    fn fight_to_the_door(&mut self, arena: &mut CharacterState, fight: &Fight) {
        let far = |a: [f32; 3], b: [f32; 3]| (a[0] - b[0]).hypot(a[2] - b[2]);
        let slot = |guid: u64| fight.roster.iter().enumerate().find(|(n, _)| fight.guid(Some(*n)) == guid).unwrap().1;
        let mut charge = fight.roster.iter().enumerate().find(|(_, a)| matches!(a.key.as_str(), "dorn" | "kai"))
            .map(|(n, a)| (fight.guid(Some(n)), a.spot));
        let door = fight.guid(None);
        let things: Vec<_> = fight.roster.iter().enumerate()
            .filter(|(_, a)| a.interact.as_ref().is_some_and(|i| i.single_use)).collect();
        let places: Vec<_> = fight.objectives.iter().filter(|o| o.kind == GoalKind::Reach)
            .filter_map(|o| fight.points.get(o.target.point.as_ref()?)?.first().copied()).collect();
        // A friend who can be clicked again and again helps when asked.
        let friends: Vec<_> = fight.roster.iter().enumerate()
            .filter(|(_, a)| a.side == Side::Ally && packs::battles(fight.id) && a.interact.is_some()).collect();
        let mut target = None;
        for round in 0..1500 {
            let run = self.game.state().encounter.unwrap().active.unwrap();
            assert_eq!(run.phase, EncounterPhase::Fighting, "battle {} lost in round {round}", fight.id);
            let mut out = Vec::new();
            // Escorts move by at most 250 ms of a tick, as on the live server.
            for _ in 0..3 {
                self.now += 233;
                out.push(self.game.tick(arena, self.now).unwrap());
            }
            if round % 20 == 0 && let Some((n, friend)) = friends.first() {
                arena.position = friend.spot;
                out.push(send(&mut self.game, arena, &npc_interact(fight.guid(Some(*n))), self.now));
            }
            let from = charge.map_or(arena.position, |c| c.1);
            let near = if fight.id == 14128 { 26.0 } else { f32::MAX };
            let next = run.enemies.iter()
                .filter(|e| e.health > 0 && !e.dormant && slot(e.guid).side == Side::Enemy && far(e.position, from) < near)
                .min_by_key(|e| (slot(e.guid).boss, far(e.position, from) as u32));
            if let Some(e) = next {
                arena.position = e.position;
                if target != Some(e.guid) {
                    out.push(send(&mut self.game, arena, &npc_interact(e.guid), self.now));
                    target = Some(e.guid);
                }
                out.push(send(&mut self.game, arena, &npc_select(e.guid, 103), self.now));
            } else if !places.is_empty() {
                arena.position = places[round % places.len()];
            } else if !things.is_empty() {
                let (n, thing) = things[round % things.len()];
                arena.position = thing.spot;
                out.push(send(&mut self.game, arena, &npc_interact(fight.guid(Some(n))), self.now));
            } else if let Some((_, at)) = charge {
                arena.position = at;
            }
            for p in out.iter().flat_map(|o| &o.replies) {
                if let Some((guid, at)) = &mut charge
                    && p.starts_with(&[125, 0]) && p[2..10] == guid.to_le_bytes()
                {
                    *at = [10, 14, 18].map(|a| f32::from_le_bytes(p[a..a + 4].try_into().unwrap()));
                }
                if p.starts_with(&[35, 0, 2, 0]) && p[4..12] == door.to_le_bytes() {
                    return;
                }
            }
        }
        panic!("battle {} never opened its door", fight.id);
    }
}

/// Sergeant Larkspur's five tasks. The burning caravan and the stranger beside it are gone again
/// after the second.
#[test]
fn the_southern_wilds_begin_with_the_bixies_of_queensfields() {
    const STRANGER: u64 = 9_500_006_027;
    const WRECK: u64 = 9_500_006_028;
    let fixture = world(battles::battle_fixture());
    let mut client = hero(&fixture, 3_958_791, 20);
    for id in 3_958_791..=3_958_795 {
        assert_eq!(play(&fixture, &mut client, id, &[STRANGER, WRECK]), [false; 2], "after {id}");
    }
}

/// Larkspur sends the player to the Greenwood Archers; Glugmort's scouts are only there for the
/// first of his five tasks.
#[test]
fn the_greenwood_archers_ask_for_help_against_the_thugawugs() {
    const HERBERT: u64 = 9_500_006_029;
    const HILDA: u64 = 9_500_006_030;
    let fixture = world(battles::battle_fixture());
    let mut client = hero(&fixture, 3_958_811, 20);
    for id in [3_958_811].into_iter().chain(3_958_796..=3_958_800) {
        assert_eq!(play(&fixture, &mut client, id, &[HERBERT, HILDA]), [false; 2], "after {id}");
    }
}

/// Glugmort's package takes the player to Jojo, and Jojo's five wishes to a friend in Merry Vale.
#[test]
fn jojo_becomes_a_ninja_and_knows_a_detective() {
    let fixture = world(battles::battle_fixture());
    let mut client = hero(&fixture, 3_958_801, 20);
    for id in (3_958_801..=3_958_805).chain([3_958_812]) {
        play(&fixture, &mut client, id, &[]);
    }
}

/// Shaggy's case from the first clue to the villain, the Captain's thanks, and the errand that
/// sends a player to Larkspur, open from the start.
#[test]
fn merry_vale_is_rid_of_the_kidnappers() {
    let fixture = world(battles::battle_fixture());
    let mut client = hero(&fixture, 3_958_806, 20);
    for id in (3_958_806..=3_958_810).chain([3_958_813, 3_958_814]) {
        play(&fixture, &mut client, id, &[]);
    }
}

/// Red's search for her apprentice: ore and Sunstones of the valley's gold veins, badges of the
/// Skullz near them, then his battle.
#[test]
fn red_sends_her_apprentice_after_jarvus() {
    let fixture = world(gathering::fixture());
    fixture.copy_content("mining_nodes.json");
    // The Sunstones are ours, so the client's item table does not know them. The release carries both tables.
    std::fs::copy(
        content_dir().with_file_name("release").join("item-table-supplement.json"),
        fixture.path().join("item-table-supplement.json"),
    ).unwrap();
    let mut client = hero(&fixture, world_hunts::HAMMERING, 20);
    let mut state = client.game.state();
    gathering::train(&mut state, std::iter::once(&shipped().records[&world_hunts::HAMMERING]), &fixture);
    client.game = fixture.game(Some(state));
    play(&fixture, &mut client, world_hunts::HAMMERING, &[]);
}

/// The palace after Geoffrey: Ladyslipper's three tasks, then Captain Stalwart's four. The guards
/// who forgot their oath stand there until they are dismissed, and the recruits take their posts.
#[test]
fn the_palace_is_put_in_order_after_geoffrey() {
    const DISMISSED: u64 = 9_500_006_043;
    const ON_THE_ROAD: u64 = 9_500_006_046;
    const RECRUITED: u64 = 9_500_006_049;
    let fixture = world(gathering::fixture());
    fixture.copy_content(osfr_tools::sword_game::CONTENT_FILE);
    let mut client = hero(&fixture, 3_958_820, 5);
    for id in 3_958_820..=3_958_826 {
        assert_eq!(play(&fixture, &mut client, id, &[DISMISSED, ON_THE_ROAD, RECRUITED]),
            [id < 3_958_824, false, id >= 3_958_825], "after {id}");
    }
}

/// Briarheart Palace: Reli's hint, Sorrowspine's four tasks, the search for a food tester and his
/// first meal. The tester leaves Wugachug once he is hired and then stands in the palace.
#[test]
fn briarheart_palace_gets_its_vitamins_its_frogs_and_a_food_tester() {
    const IN_WUGACHUG: u64 = 9_500_000_992;
    const IN_THE_PALACE: u64 = 9_500_006_054;
    let fixture = world(gathering::fixture());
    let mut client = hero(&fixture, 3_958_830, 20);
    for id in 3_958_830..=3_958_834 {
        play(&fixture, &mut client, id, &[]);
    }
    let mut client = hero(&fixture, 3_958_835, 20);
    for id in [3_958_835, 3_958_836] {
        let hired = id == 3_958_836;
        assert_eq!(play(&fixture, &mut client, id, &[IN_WUGACHUG, IN_THE_PALACE]), [!hired, hired], "after {id}");
    }
}

/// Pony Vale: thirteen tasks from Peppermint's welcome to Xeydia's flowers. Sadie spies on the
/// druids while the player helps her, and Xeydia comes to Green Watch only for the end. Yarith and
/// Xeydia are asked twice in vain (answers 0 and 1) and once well (2); every walk reaches the end.
#[test]
fn pony_vale_cures_its_unicorns_and_xeydia_grows_flowers() {
    const SADIE: u64 = 9_500_000_849;
    const SADIE_SPIES: u64 = 9_500_006_060;
    const XEYDIA: u64 = 9_500_000_863;
    const RAZZLE: u64 = 9_500_000_845;
    let fixture = world(gathering::fixture());
    fixture.copy_content("vendors.json");
    for answer in 0..3 {
        packs::ANSWER.set(answer);
        let mut client = hero(&fixture, 3_958_840, 5);
        for id in 3_958_840..=3_958_852 {
            if id == 3_958_848 {
                for flavor in [2895, 2896] {
                    client.buy_supply(RAZZLE, flavor, 1, 12);
                }
            }
            let spying = (3_958_842..3_958_845).contains(&id);
            let gone = (3_958_842..3_958_850).contains(&id);
            assert_eq!(play(&fixture, &mut client, id, &[SADIE, SADIE_SPIES, XEYDIA]),
                [!spying, spying, !gone], "answer {answer}, after {id}");
        }
    }
}

/// Tugaboom after Sasparilla Thieves: four bixies to catch, choychoy for the recipe, a captive who
/// tastes it, and the stolen barrels. The captive and his guard go once he has tasted it.
#[test]
fn wugachug_keeps_its_sasparilla_from_the_bixies() {
    const CAPTIVE: u64 = 9_500_006_072;
    const GUARD: u64 = 9_500_006_073;
    let fixture = world(gathering::fixture());
    let mut client = hero(&fixture, 3_958_853, 10);
    // The scripted player takes the choychoy from the farm game, which is a Chef's. Without that
    // job it is picked from the plants in the village: see the next test.
    let mut state = client.game.state();
    gathering::train(&mut state, std::iter::once(&shipped().records[&3_958_854]), &fixture);
    client.game = fixture.game(Some(state));
    for id in 3_958_853..=3_958_856 {
        let caught = id == 3_958_854;
        assert_eq!(play(&fixture, &mut client, id, &[CAPTIVE, GUARD]), [caught; 2], "after {id}");
    }
}

const WUGACHUG_FARM: [f32; 2] = [64.0, -353.0];
/// The place the client's text 406919 names for Bran's gummyfruit.
const LAKESHORE_FIELDS: [f32; 2] = [-797.42, 938.269];
pub(super) const BRANS_FOOD: u32 = 3_958_873;

impl Client {
    /// Pick `count` plants of that name near `place`, each of them twice: it counts once.
    fn pick_plants(&mut self, name: &str, place: [f32; 2], count: usize, picked: impl Fn(&Client) -> u32) {
        let extras = read_json(&content_dir().join("npc_spawns_extra.json"));
        let plants: Vec<_> = extras["records"].as_array().unwrap().iter()
            .filter(|row| row["name"] == name)
            .map(|row| (serde_json::from_value::<[f32; 3]>(row["position"].clone()).unwrap(), row["spawn_guid"].as_u64().unwrap()))
            .filter(|(at, _)| (at[0] - place[0]).hypot(at[2] - place[1]) < 25.0)
            .take(count).collect();
        assert_eq!(plants.len(), count, "{name} near {place:?}");
        for (n, (position, plant)) in (1..).zip(plants) {
            self.at = character_at_for(CHARACTER, 0, position);
            self.game.update_npc_visibility(&self.at).unwrap();
            for _ in 0..2 {
                self.now += 10;
                self.send(npc_interact(plant)).unwrap();
                assert_eq!(picked(self), n, "{name} {plant}");
            }
        }
    }

    /// Bran's gummyfruit comes from the plants of Lakeshore Fields, so nobody has to become a Chef.
    pub(super) fn pick_gummyfruit(&mut self, quest: &RawQuest, i: usize) {
        assert!(!self.game.state().profiles.unwrap().unlocked.contains(&osfr_tools::harvesting::CHEF_PROFILE_ID));
        let needed = quest.objectives[i]["quantity"].as_u64().unwrap() as usize;
        self.pick_plants("Gummyfruit Plant", LAKESHORE_FIELDS, needed, |client| counts(&client.game, quest.id)[i]);
    }
}

/// The plants of Wugachug count for the goal, so nobody has to become a Chef for it. One plant
/// counts once until it has grown back.
#[test]
fn choychoy_picked_in_wugachug_counts_without_the_chef_job() {
    const QUEST: u32 = 3_958_854;
    let fixture = world(gathering::fixture());
    let mut client = hero(&fixture, QUEST, 10);
    assert!(!client.game.state().profiles.unwrap().unlocked.contains(&osfr_tools::harvesting::CHEF_PROFILE_ID));
    let book = shipped();
    let quest = &book.records[&QUEST];
    let (at, giver) = book.giver(CHARACTER, quest.giver_npc_id).unwrap();
    client.at = at;
    client.walk(giver, Some(QUEST)).unwrap();
    client.send(quest_reply(QUEST, true)).unwrap();
    let mut state = client.game.state();
    state.npc_quests.as_mut().unwrap().quests.get_mut(&QUEST).unwrap().counts[0] = 1;
    client.game = fixture.game(Some(state));
    let picked = |client: &Client| client.game.state().npc_quests.unwrap().quests[&QUEST].counts[1];
    client.pick_plants("Choychoy Plant", WUGACHUG_FARM, 4, picked);
}

/// Three falls, a warning for Lakeshore and the bait of Little J, who stays where he is.
#[test]
fn embir_finds_what_stinks_in_the_water() {
    const LITTLE_J: u64 = 9_500_000_699;
    let fixture = world(gathering::fixture());
    let mut client = hero(&fixture, 3_958_857, 5);
    for id in 3_958_857..=3_958_859 {
        assert_eq!(play(&fixture, &mut client, id, &[LITTLE_J]), [true], "after {id}");
    }
}

/// Saedi's three pieces: one from each Berserker of the Forgotten Caves.
#[test]
fn saedi_gets_the_mural_of_her_sister_back() {
    const SAEDI: u64 = 9_500_000_528;
    let fixture = world(battles::battle_fixture());
    let mut client = hero(&fixture, 3_958_860, 20);
    assert_eq!(play(&fixture, &mut client, 3_958_860, &[SAEDI]), [true]);
}

/// The mesa above the Rumbledome: Wade's diner, Tommy's workshop, the road of Finnerty, the errands
/// of Will Bartley, Zippy's race and the dig of Hutch. Each of them goes on without the others.
#[test]
fn the_people_of_the_gateway_each_have_their_own_tasks() {
    let fixture = world(gathering::fixture());
    for line in [3_958_861..=3_958_864, 3_958_865..=3_958_867, 3_958_868..=3_958_870,
        3_958_871..=3_958_874, 3_958_875..=3_958_875, 3_958_876..=3_958_877] {
        let mut client = hero(&fixture, *line.start(), 10);
        for id in line {
            play(&fixture, &mut client, id, &[]);
        }
    }
}

/// Sirdo calls himself Squirrel Chaser until the player finds a better name for him. The King of
/// Squirrels stands there from then on. Every answer reaches the end.
#[test]
fn sirdo_becomes_the_king_of_squirrels() {
    const CHASER: u64 = 9_500_006_078;
    const KING: u64 = 9_500_000_064;
    let fixture = world(battles::battle_fixture());
    for answer in 0..3 {
        packs::ANSWER.set(answer);
        let mut client = hero(&fixture, 3_958_878, 5);
        for id in 3_958_878..=3_958_880 {
            let king = id == 3_958_880;
            assert_eq!(play(&fixture, &mut client, id, &[CHASER, KING]), [!king, king], "answer {answer}, after {id}");
        }
    }
}

/// People who share one line in the journal still say what is theirs, the last one too.
#[test]
fn everybody_on_a_shared_line_says_their_own_words() {
    let fixture = world(gathering::fixture());
    for id in [FIRST, 3_958_680] {
        let book = shipped();
        let quest = &book.records[&id];
        let mut client = hero(&fixture, id, 20);
        let (at, giver) = book.giver(CHARACTER, quest.giver_npc_id).unwrap();
        client.at = at;
        client.walk(giver, Some(id)).unwrap();
        client.send(quest_reply(id, true)).unwrap();
        let mut heard = 0;
        for goal in &quest.objectives {
            let Some(line) = goal["dialogue_string_id"].as_u64() else { continue };
            let (at, actor) = book.giver(CHARACTER, goal["npc_id"].as_u64().unwrap()).unwrap();
            client.at = at;
            client.now += 10;
            client.game.update_npc_visibility(&client.at).unwrap();
            let said = npc_quest_chain::talk(&mut client.game, &client.at, actor, client.now);
            assert_eq!(u64::from(npc_quest_chain::dialogue_body(&said)), line, "quest {id}: {actor}");
            heard += 1;
        }
        assert_eq!(heard, if id == FIRST { 5 } else { 2 });
    }
}

/// An errand to several people counts each of them once, in any order, and a save in the middle of
/// Show Promoter from the time of the single counter goes on where it was. The journal has one line
/// for all of them, and the client hears of no other.
#[test]
fn nobody_counts_twice_for_an_errand_to_several_people() {
    let fixture = world(gathering::fixture());
    for (id, first, people) in [(3_958_110, 1, 3), (3_958_849, 0, 5)] {
        let book = shipped();
        let quest = &book.records[&id];
        let who: Vec<u64> = quest.objectives[first..first + people].iter().map(|g| g["npc_id"].as_u64().unwrap()).collect();
        let mut client = hero(&fixture, id, 20);
        let (at, giver) = book.giver(CHARACTER, quest.giver_npc_id).unwrap();
        client.at = at;
        client.walk(giver, Some(id)).unwrap();
        client.send(quest_reply(id, true)).unwrap();
        let mut state = client.game.state();
        let saved = &mut state.npc_quests.as_mut().unwrap().quests.get_mut(&id).unwrap().counts;
        saved[..first].fill(1);
        client.game = fixture.game(Some(state));
        for (met, &npc) in who.iter().rev().enumerate() {
            let (line, met_now) = (first as u32 + 1, met as u32 + 1);
            let mut told = vec![];
            for _ in 0..people {
                let (at, actor) = book.giver(CHARACTER, npc).unwrap();
                client.at = at;
                client.now += 10;
                let said = npc_quest_chain::talk(&mut client.game, &client.at, actor, client.now);
                let read = |p: &Vec<u8>, at: usize| u32::from_le_bytes(p[at..at + 4].try_into().unwrap());
                told.extend(said.replies.iter()
                    .filter(|p| npc_quest_chain::has_family(p, 49, 9, Some(id)))
                    .map(|p| (read(p, 10), read(p, 14))));
                if met + 1 < people {
                    assert!(!npc_quest_chain::objective_complete(&said, id, line), "quest {id}: done after {met_now}");
                }
            }
            assert_eq!(told, [(line, met_now)], "quest {id}, {npc}: one step of the one line");
            let given: u32 = counts(&client.game, id)[first..first + people].iter().sum();
            assert_eq!(given, met as u32 + 1, "quest {id}, {npc} asked {people} times");
        }
    }
    for given in 0..=3 {
        let mut state = hero(&fixture, 3_958_110, 20).game.state();
        state.npc_quests.as_mut().unwrap().quests.insert(3_958_110, QuestProgress { status: QuestStatus::Active, counts: vec![1, given, 0] });
        let game = fixture.game(Some(state));
        let now = counts(&game, 3_958_110);
        assert_eq!((now.len(), now[0], now[1..4].iter().sum::<u32>(), now[4]), (5, 1, given, 0));
        assert_eq!(quest_status(&game, 3_958_110), QuestStatus::Active);
    }
}
