//! L1208: an opening stage and a regional quest record can be the same client quest (one
//! title id: Fighting off the Pack 910007 = Fighting the Pack 3000009). Finishing the stage
//! settles the record so Cleetus and Pappy Farnum never offer it again; a save that finished
//! stages before this settles them at login. Built on the shipped content: `data/content`
//! (quest records) and `data/release/opening.json` (the stages the release ships).
use super::*;
use crate::opening::OpeningStage;
use crate::quest_engine::{QuestProgress, QuestState, QuestStatus};

fn shipped() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data/content")
}

fn release() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data/release")
}

/// The shipped opening with every stage before `stage_id` finished.
fn opening_through(stage_id: u32) -> OpeningEngine {
    let fresh = OpeningEngine::load(&release(), None).unwrap();
    let mut state = fresh.state().clone();
    for stage in fresh.stages().iter().filter(|s| s.id < stage_id) {
        let progress = state.stages.get_mut(&stage.id).unwrap();
        progress.accepted = true;
        progress.completed = true;
        progress.rewarded = true;
        progress.counts = stage.objectives.iter().map(|g| g.required).collect();
    }
    OpeningEngine::load(&release(), Some(state)).unwrap()
}

/// Every shipped quest record id whose client title is `title_id` (read from the data).
fn records_titled(title_id: u32) -> Vec<u32> {
    let mut ids = Vec::new();
    for entry in std::fs::read_dir(shipped().join("quests")).unwrap() {
        let text = std::fs::read_to_string(entry.unwrap().path()).unwrap();
        let file: serde_json::Value = serde_json::from_str(&text).unwrap();
        let records = file["records"].as_array().into_iter().flatten();
        ids.extend(
            records
                .filter(|r| r["title_string_id"].as_u64() == Some(u64::from(title_id)))
                .filter_map(|r| r["id"].as_u64().and_then(|id| u32::try_from(id).ok())),
        );
    }
    ids
}

fn game_with(opening: OpeningEngine, saved: Option<QuestState>) -> Gameplay {
    let mut game = Gameplay::load(&shipped(), None).unwrap();
    game.opening = Some(opening);
    game.saved_npc_quests = saved;
    game.bind_npc_quest_catalogue(&shipped(), 1).unwrap();
    game
}

fn status(game: &Gameplay, quest_id: u32) -> Option<QuestStatus> {
    let engine = game.npc_quests.as_ref().unwrap();
    engine.progress(quest_id).map(|p| p.status.clone())
}

/// A save that holds `quest_id` with nothing done yet.
fn taken(quest_id: u32, goals: usize, selected_quest_id: Option<u32>) -> QuestState {
    let active = QuestProgress { status: QuestStatus::Active, counts: vec![0; goals] };
    let quests = BTreeMap::from([(quest_id, active)]);
    QuestState {
        version: 1,
        character_id: 1,
        quests,
        pending_offer: None,
        pending_turnin: None,
        pending_turnin_actor: None,
        selected_quest_id,
        auto_switch_selected: false,
        repeats: Default::default(),
        rescues: Vec::new(),
        provisioned: Default::default(),
        treats: None,
        aside: Default::default(),
        aside_selected: None,
    }
}

/// The first shipped stage that has an enabled regional twin, and that twin.
fn first_twinned_stage(game: &Gameplay) -> (OpeningStage, u32) {
    let engine = game.npc_quests.as_ref().unwrap();
    let opening = OpeningEngine::load(&release(), None).unwrap();
    (opening.stages().iter())
        .find_map(|stage| {
            let mut twins = records_titled(stage.title_id).into_iter();
            let twin = twins.find(|id| engine.is_enabled(*id))?;
            Some((stage.clone(), twin))
        })
        .expect("the shipped opening has a stage with an enabled regional twin")
}

#[test]
fn a_finished_stage_settles_its_regional_twin_once_without_paying() {
    let mut game = game_with(OpeningEngine::load(&release(), None).unwrap(), None);
    let (stage, twin) = first_twinned_stage(&game);
    assert_eq!(status(&game, twin), None, "a fresh character has not met the twin");
    // The stage's goals are met; the Talk to its turn-in guide completes it.
    let mut opening = opening_through(stage.id);
    let mut state = opening.state().clone();
    let progress = state.stages.get_mut(&stage.id).unwrap();
    progress.accepted = true;
    progress.counts = stage.objectives.iter().map(|g| g.required).collect();
    opening = OpeningEngine::load(&release(), Some(state)).unwrap();
    let guide = (opening.actors().iter()).find(|a| a.guid == stage.turnin_guid).unwrap();
    opening.set_location_without_events(guide.zone_id, guide.position).unwrap();
    let result = opening.on_event(OpeningEvent::Talk { actor_id: stage.turnin_guid }).unwrap();
    assert_eq!(result.completed_title_ids, [stage.title_id], "{:?}", result.messages);
    // Only the settle part of the outcome: the stage's own reward is not under test here.
    let completed_title_ids = result.completed_title_ids;
    let settle = OpeningOutcome { completed_title_ids, ..Default::default() };
    let mut out = Outcome::default();
    game.apply_opening(settle.clone(), &mut out).unwrap();
    assert!(out.changed);
    assert_eq!(status(&game, twin), Some(QuestStatus::Completed));
    let page = game.finished_quests_packet().expect("a finished quest");
    assert_eq!(out.replies, [page], "only the sticker page; the twin pays nothing, the stage paid");
    // The settled record is a valid completion: a reload of the saved state accepts it.
    let fresh = OpeningEngine::load(&release(), None).unwrap();
    let reloaded = game_with(fresh, game.npc_quest_state());
    assert_eq!(status(&reloaded, twin), Some(QuestStatus::Completed));
    // A second report changes nothing.
    let mut again = Outcome::default();
    game.apply_opening(settle, &mut again).unwrap();
    assert!(!again.changed);
}

#[test]
fn a_save_that_finished_the_opening_settles_every_enabled_twin_at_login() {
    let game = game_with(opening_through(u32::MAX), None);
    let engine = game.npc_quests.as_ref().unwrap();
    let opening = OpeningEngine::load(&release(), None).unwrap();
    let mut settled = 0;
    for stage in opening.stages() {
        for id in records_titled(stage.title_id) {
            if engine.is_enabled(id) {
                let done = Some(QuestStatus::Completed);
                assert_eq!(status(&game, id), done, "{id} twins {}", stage.id);
                settled += 1;
            } else {
                assert_eq!(status(&game, id), None, "disabled twin {id} stays untouched");
            }
        }
    }
    assert!(settled > 0, "the shipped content has enabled twins");
    let completed = (engine.state().quests.values())
        .filter(|p| p.status == QuestStatus::Completed)
        .count();
    assert_eq!(completed, settled, "only twins were settled");
}

#[test]
fn a_twin_the_player_already_took_stays_in_the_journal() {
    let probe = game_with(OpeningEngine::load(&release(), None).unwrap(), None);
    let (stage, twin) = first_twinned_stage(&probe);
    // The record's goal count, from the copy a finished stage settles.
    let settled = game_with(opening_through(stage.id + 1), None);
    let goals = settled.npc_quests.as_ref().unwrap().progress(twin).unwrap().counts.len();
    let saved = taken(twin, goals, None);
    let active = saved.quests[&twin].clone();
    let game = game_with(opening_through(stage.id + 1), Some(saved));
    assert_eq!(game.npc_quests.as_ref().unwrap().progress(twin), Some(&active));
}

#[test]
fn the_journal_gives_a_chosen_opening_quest_back() {
    let probe = game_with(OpeningEngine::load(&release(), None).unwrap(), None);
    let (stage, twin) = first_twinned_stage(&probe);
    let settled = game_with(opening_through(stage.id + 1), None);
    let goals = settled.npc_quests.as_ref().unwrap().progress(twin).unwrap().counts.len();
    // The next stage is open beside a tracked regional quest.
    let opening = opening_through(stage.id + 1);
    let next = opening.stages().iter().map(|s| s.id).filter(|id| *id > stage.id).min().unwrap();
    let mut state = opening.state().clone();
    state.stages.get_mut(&next).unwrap().accepted = true;
    let opening = OpeningEngine::load(&release(), Some(state)).unwrap();
    let mut game = game_with(opening, Some(taken(twin, goals, Some(twin))));

    let character = CharacterState { guid: 1, zone_id: 0, position: [0.0; 3], rotation: [1.0, 0.0, 0.0] };
    let closed = [&[194, 0, 4, 9, 0, 0, 0][..], b"StoryBook", &[4, 0, 0, 0], b"Hide", &[0; 4]].concat();
    let fill = |id: u32| crate::base_ui::execute_script("QuestHelper.PopulateHelper", &[id as i32]).unwrap();
    let button = crate::base_ui::execute_script("MiniMap.SetObjectiveTarget", &[]).unwrap();
    // The player chooses `id`, then a page of the journal selects a quest not held. The panel's
    // Take Me There button comes back only for a quest with a pin.
    let mut read_after = |id: u32| -> Vec<Vec<u8>> {
        for quest in [id, 2513] {
            let select = [&[47, 0, 12][..], &quest.to_le_bytes()].concat();
            game.handle_in_world(&select, &character, 1_000).unwrap();
        }
        let out = game.handle_in_world(&closed, &character, 1_000).unwrap();
        out.replies.into_iter().filter(|p| p.starts_with(&[47, 0, 7])).collect()
    };
    assert_eq!(read_after(next), [fill(next), button.clone()]);
    assert_eq!(read_after(twin), [fill(twin), button]);
}

/// The first stage taken, its job goal done: the book is next. `held` is a regional quest.
fn reading_the_book(held: Option<u32>) -> Gameplay {
    let mut state = OpeningEngine::load(&release(), None).unwrap().state().clone();
    let first = state.stages.get_mut(&910001).unwrap();
    first.accepted = true;
    first.counts[0] = 1;
    let opening = OpeningEngine::load(&release(), Some(state)).unwrap();
    game_with(opening, held.map(|id| taken(id, 1, Some(id))))
}

#[test]
fn take_me_there_follows_the_quest_the_panel_shows() {
    // 3000011: talk to someone who has a place in the world.
    const HELD: u32 = 3000011;
    let mut game = reading_the_book(Some(HELD));
    let character = CharacterState { guid: 1, zone_id: 0, position: [0.0; 3], rotation: [1.0, 0.0, 0.0] };
    let closed = [&[194, 0, 4, 9, 0, 0, 0][..], b"StoryBook", &[4, 0, 0, 0], b"Hide", &[0; 4]].concat();
    let button = crate::base_ui::execute_script("MiniMap.SetObjectiveTarget", &[]).unwrap();
    // The quest and guid of the pin the client has after choosing `id`, and whether closing the
    // book over a page of a quest not held gives the button back.
    let choose = |game: &mut Gameplay, id: u32| {
        let mut pin = None;
        for quest in [id, 2513] {
            let select = [&[47, 0, 12][..], &quest.to_le_bytes()].concat();
            let out = game.handle_in_world(&select, &character, 1_000).unwrap();
            pin = out.replies.into_iter().rfind(|p| p.starts_with(&[47, 0, 14])).or(pin);
        }
        let pin = pin.expect("another quest moves the pin");
        let pin = (pin[3] == 1).then(|| {
            let quest = u32::from_le_bytes(pin[4..8].try_into().unwrap());
            (quest, u64::from_le_bytes(pin[16..24].try_into().unwrap()))
        });
        let out = game.handle_in_world(&closed, &character, 1_000).unwrap();
        (pin, out.replies.contains(&button))
    };
    let book = 5715144128442925058;
    assert_eq!(choose(&mut game, 910001), (Some((910001, book)), true));
    let (pin, shown) = choose(&mut game, HELD);
    assert_eq!((pin.map(|(quest, _)| quest), shown), (Some(HELD), true));
    // A job goal has no place: the pin goes, and the button stays away.
    let mut state = game.opening.as_ref().unwrap().state().clone();
    state.stages.get_mut(&910001).unwrap().counts[0] = 0;
    game.opening = Some(OpeningEngine::load(&release(), Some(state)).unwrap());
    assert_eq!(choose(&mut game, 910001), (None, false));
}

#[test]
fn the_openings_guide_carries_the_mark_of_its_stage() {
    let darkthorne = 5715144128442925057;
    let rows = |game: &Gameplay| {
        let fresh = BTreeSet::from([darkthorne]);
        let packets = game.marker_packets(&fresh, &BTreeSet::new());
        packets.iter().map(|p| i32::from_le_bytes(p[25..29].try_into().unwrap())).collect::<Vec<_>>()
    };
    let new = game_with(OpeningEngine::load(&release(), None).unwrap(), None);
    let images = new.quest_markers.content.clone().unwrap();
    assert_eq!(rows(&new), [images.available_image_id]);
    let mut reading = reading_the_book(None);
    assert!(rows(&reading).is_empty(), "nothing to say to the guide now");
    let before = reading.quest_marker_revision();
    let mut state = reading.opening.as_ref().unwrap().state().clone();
    state.stages.get_mut(&910001).unwrap().counts[1] = 1;
    reading.opening = Some(OpeningEngine::load(&release(), Some(state)).unwrap());
    assert_ne!(reading.quest_marker_revision(), before);
    let none = reading.quest_marker_packets(&BTreeSet::new());
    assert!(none.is_empty(), "the client does not have the guide");
    reading.quest_markers.spawned.insert(darkthorne);
    let packets = reading.quest_marker_packets(&BTreeSet::new());
    assert_eq!(packets.len(), 1);
    assert_eq!(packets[0][25..29], images.turnin_image_id.to_le_bytes());
}

/// The client opens a journal page when a quest of its current chapter is in the finished list
/// (`00a44100`): the lowest chapter with a quest that is not in it (`00a43f97`).
#[test]
fn a_new_player_can_turn_to_three_journal_pages() {
    let game = game_with(OpeningEngine::load(&release(), None).unwrap(), None);
    let packet = game.finished_quests_packet().unwrap();
    let finished: Vec<_> =
        packet[10..].chunks(8).map(|row| u32::from_le_bytes(row[..4].try_into().unwrap())).collect();
    let text = std::fs::read_to_string(shipped().join("startup/snapshot.json")).unwrap();
    let file: serde_json::Value = serde_json::from_str(&text).unwrap();
    let journal = &file["world"]["journal_definitions"];
    let rows = |table: &str| -> Vec<Vec<u32>> {
        let rows = journal[table].as_array().unwrap().iter();
        rows.map(|row| serde_json::from_value(row["fields"].clone()).unwrap()).collect()
    };
    let (pages, chapters, quests) = (rows("regions"), rows("hubs"), rows("hub_quests"));
    let of = |chapter: u32| quests.iter().filter(move |row| row[0] == chapter).map(|row| row[1]);
    let is_finished = |id: u32| finished.contains(&id);
    let open = pages.iter().map(|row| row[0]).filter(|page| {
        let current = (chapters.iter())
            .filter(|row| row[1] == *page && !of(row[0]).all(is_finished))
            .min_by_key(|row| row[2])
            .unwrap();
        of(current[0]).any(is_finished)
    });
    assert_eq!(open.collect::<Vec<_>>(), [1, 2, 3]);
    let engine = game.npc_quests.as_ref().unwrap();
    assert!(finished.iter().all(|id| !engine.is_enabled(*id)), "not a quest of ours");
}
