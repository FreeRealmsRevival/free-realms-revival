//! How many pieces a character may place, and that a save holds them all.
#[path = "common/content_copy.rs"]
mod content_copy;
#[path = "support/housing_move.rs"]
mod housing_move;

use osfr_tools::{
    character_store::CharacterState,
    farm::{Bed, Farm},
    game_store::{self, MAX_SNAPSHOT_BYTES, SAVE_RESERVE, Snapshot},
    gameplay::{Gameplay, GameplayState},
    housing::{FixtureTransform, Housing, PropertyDefinition, PropertyGrant, SavedFixture},
    housing_native::InstanceData,
    housing_service::{
        HousingContent, HousingServiceState, SERVICE_SCHEMA_VERSION, creative::selector,
    },
};
use std::{
    fs,
    path::{Path, PathBuf},
};

const OWNER: u64 = 7;
/// Fun Block, and the first number of the creative catalog that a placed piece gets.
const BLOCK: i32 = 218;
const PLACED: u32 = (1 << 30) + (1 << 20);
const LIMIT: &str = "You've reached the limit for items in your houses.";
const FULL: &str = "Your houses can't hold any more items. Pick something up first.";

fn shipped() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("data/content")
}

/// The shipped content with the creative catalog on, and these settings beside.
fn content(name: &str, settings: &str) -> PathBuf {
    let to = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("house-limit-{name}"));
    let _ = fs::remove_dir_all(&to);
    content_copy::copy_tree(&shipped(), &to);
    let settings = format!(r#"{{"schema_version":1,"creative_catalog":true{settings}}}"#);
    fs::write(to.join("housing_settings.json"), settings).unwrap();
    to
}

fn character() -> CharacterState {
    CharacterState { guid: OWNER, zone_id: 0, position: [1.0; 3], rotation: [0.0, 0.0, 1.0] }
}

/// A character with one house for each number, and so many pieces in it, each turned and dyed.
fn with_pieces(content: &Path, houses: &[usize]) -> GameplayState {
    let mut housing = Housing::new();
    let lots = HousingContent::load(&content.join("houses.json")).unwrap().lots;
    let mut id = PLACED;
    let mut state = HousingServiceState { schema_version: SERVICE_SCHEMA_VERSION, lots: Vec::new() };
    for (row, &pieces) in lots.iter().filter(|row| row.enabled).zip(houses) {
        let property = PropertyDefinition {
            property_id: row.property_id,
            zone_id: row.zone_id,
            name_id: row.name_id,
            max_fixtures: row.max_fixtures,
            max_landmarks: row.max_landmarks,
            build_areas: row.build_areas.clone(),
        };
        let lot_guid = housing.lot_guid(OWNER, row.property_id).unwrap();
        housing.grant_property(PropertyGrant { owner_guid: OWNER, property, lot_guid }).unwrap();
        let mut lot = housing.saved_fixtures(lot_guid).unwrap();
        let [x, y, z, ..] = lot.build_areas[0];
        lot.fixtures = (0..pieces)
            .map(|n| {
                id += 1;
                let turn = n as f32 * 0.37 % 3.0;
                SavedFixture {
                    fixture_guid: u64::from(id) << 8,
                    house_guid: lot_guid,
                    item_instance_id: id,
                    fixture_definition_id: BLOCK,
                    transform: FixtureTransform {
                        position: [x + 1.0 + n as f32 * 0.013, y + 101.0, z + 1.0 + n as f32 % 9.0 * 1.1],
                        rotation: [turn, 0.0, 0.0, 0.0],
                        tilt: FixtureTransform::facing([turn, 0.0, 0.0, 0.0]),
                        scale: if n % 3 == 0 { 1.5 } else { 1.0 },
                        tint_id: (n % 40) as i32,
                    },
                    placed_by: OWNER,
                }
            })
            .collect();
        lot.count = pieces as u32;
        state.lots.push(lot);
    }
    let mut game = Gameplay::load(content, None).unwrap().state();
    game.housing = Some(state);
    // As the game holds it: in the order of the lots' guids.
    Gameplay::load(content, Some(game)).unwrap().state()
}

fn pieces(game: &GameplayState) -> Vec<SavedFixture> {
    game.housing.iter().flat_map(|housing| &housing.lots).flat_map(|lot| lot.fixtures.clone()).collect()
}

/// Decorating the first or the second of the houses of `with_pieces`.
struct Visit {
    game: Gameplay,
    /// Free ground on this lot.
    at: [f32; 4],
    house: u64,
    /// The limit in the house's record (127/28), which the decorating tray shows.
    told: u32,
}

impl Visit {
    fn new(content: &Path, state: GameplayState, house: usize) -> Self {
        let mut game = Gameplay::load(content, Some(state)).unwrap();
        let lots = HousingContent::load(&content.join("houses.json")).unwrap().lots;
        let row = lots.iter().filter(|row| row.enabled).nth(house).unwrap();
        let [x, y, z, ..] = row.build_areas[0];
        let house = Housing::new().lot_guid(OWNER, row.property_id).unwrap();
        let enter = [&[127, 0, 19, 0][..], &house.to_le_bytes(), &[0; 5]].concat();
        assert!(game.handle_in_world(&enter, &character(), 1_000).unwrap().scene_zoning.is_some());
        let loaded = game.initialize_world(&character(), 2_000).unwrap();
        let record = loaded.replies.iter().find(|reply| reply.starts_with(&[127, 0, 28, 0])).unwrap();
        let told = InstanceData::decode(&record[2..]).unwrap().max_fixtures;
        game.handle_in_world(&[127, 0, 6, 0, 1], &character(), 3_000).unwrap();
        Self { game, at: [x + 2.0, y + 101.0, z + 2.0, 1.0], house, told }
    }

    /// Place one block of the catalog; what the player reads when it is refused.
    fn place(&mut self) -> Result<(), String> {
        let item = selector(BLOCK).unwrap().to_le_bytes();
        let ask = [&[127, 0, 1, 0][..], &item, &[255; 8], &[0]].concat();
        self.game.handle_in_world(&ask, &character(), 4_000).unwrap();
        let floats = self.at.into_iter().chain([0.0; 4]).chain([1.0]).flat_map(f32::to_le_bytes);
        let place = [&[127, 0, 2, 0][..], &item].concat().into_iter().chain(floats).collect::<Vec<u8>>();
        let done = self.game.handle_in_world(&place, &character(), 5_000).unwrap();
        if done.changed {
            return Ok(());
        }
        Err(done.replies.iter().find_map(|reply| osfr_tools::chat::broadcast_text(reply)).unwrap())
    }

    fn first(&self) -> u64 {
        let here = |piece: &&SavedFixture| piece.house_guid == self.house;
        pieces(&self.game.state()).iter().find(here).unwrap().fixture_guid
    }

    fn move_one(&mut self) -> bool {
        let frame = housing_move::move_frame(self.first(), self.at, [1.0, 0.0, 0.0, 0.0]);
        self.game.handle_in_world(&frame, &character(), 6_000).unwrap().changed
    }

    fn pick_up(&mut self) -> bool {
        let frame = [&[127, 0, 3, 0][..], &self.first().to_le_bytes()].concat();
        self.game.handle_in_world(&frame, &character(), 7_000).unwrap().changed
    }
}

#[test]
fn a_house_holds_2000_pieces_and_all_houses_9999() {
    let content = content("counts", "");
    let mut visit = Visit::new(&content, with_pieces(&content, &[1_999, 5]), 0);
    assert_eq!(visit.place(), Ok(()));
    assert_eq!(visit.place(), Err(LIMIT.into()));
    assert!(visit.move_one() && visit.pick_up());
    assert_eq!(visit.place(), Ok(()), "room again");
    let mut other = Visit::new(&content, visit.game.state(), 1);
    assert_eq!(other.place(), Ok(()), "the other house has room");

    let mut visit = Visit::new(&content, with_pieces(&content, &[1_000, 1_998, 2_000, 2_000, 2_000, 1_000]), 0);
    assert_eq!(visit.place(), Ok(()), "number 9,999");
    assert_eq!(visit.place(), Err(LIMIT.into()));
    assert!(visit.move_one() && visit.pick_up());
}

/// It was 9,999 in every house.
#[test]
fn the_tray_shows_the_limit_that_counts_in_this_house() {
    let content = content("told", "");
    let told = |houses: &[usize]| Visit::new(&content, with_pieces(&content, houses), 0).told;
    assert_eq!(told(&[1_500, 5]), 2_000);
    assert_eq!(told(&[2_500]), 2_000, "an older house keeps its pieces, not its limit");

    let mut visit = Visit::new(&content, with_pieces(&content, &[1_000, 1_998, 2_000, 2_000, 2_000, 1_000]), 0);
    assert_eq!(visit.told, 1_001, "the other houses leave no more");
    assert_eq!(visit.place(), Ok(()));
    assert_eq!(visit.place(), Err(LIMIT.into()), "at the number that was told");
}

#[test]
fn a_house_above_the_limit_keeps_every_piece() {
    let content = content("above", "");
    let before = with_pieces(&content, &[2_500]);
    let mut visit = Visit::new(&content, before.clone(), 0);
    assert_eq!(pieces(&visit.game.state()), pieces(&before));
    assert_eq!(visit.place(), Err(LIMIT.into()));
    assert!(visit.move_one() && visit.pick_up());
    assert_eq!(pieces(&visit.game.state()).len(), 2_499);
    assert_eq!(visit.place(), Err(LIMIT.into()));
}

/// The save is measured with every piece packed, over all houses: here it has room for one more.
#[test]
fn a_piece_is_refused_when_the_packed_save_would_not_keep_its_reserve() {
    let roomy = content("reserve-0", "");
    let state = with_pieces(&roomy, &[300, 300]);
    let size = |game: &Gameplay| {
        game_store::least_size(Snapshot {
            character: character(),
            gameplay: Some(game.state()),
            pets: game.pets_document(),
        })
    };
    let mut visit = Visit::new(&roomy, state.clone(), 0);
    let mut placed = || {
        visit.place().unwrap();
        size(&visit.game)
    };
    let (one, two) = (placed(), placed());
    assert!((24..=60).contains(&(two - one)), "{} bytes a piece", two - one);

    let tight = content("reserve-1", &format!(r#","save_reserve":{}"#, MAX_SNAPSHOT_BYTES - one));
    let mut visit = Visit::new(&tight, state, 0);
    assert_eq!(visit.place(), Ok(()));
    assert_eq!(visit.place(), Err(FULL.into()));
    assert_eq!(pieces(&visit.game.state()).len(), 601, "nothing half placed");
    assert!(visit.move_one() && visit.pick_up());
    assert_eq!(visit.place(), Ok(()));
}

fn file(name: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("house-limit-{name}.json"));
    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(path.with_extension("json.last-good"));
    path
}

fn save_and_read(path: &Path, game: &GameplayState) -> (serde_json::Value, GameplayState) {
    let snapshot = Snapshot { character: character(), gameplay: Some(game.clone()), pets: None };
    game_store::save(path, &snapshot).unwrap();
    let read = game_store::read_snapshot(path).unwrap();
    (serde_json::from_slice(&fs::read(path).unwrap()).unwrap(), read.gameplay.unwrap())
}

fn written(file: &serde_json::Value) -> Vec<u64> {
    let lots = file["gameplay"]["housing"]["lots"].as_array().unwrap().iter();
    lots.flat_map(|lot| lot["fixtures"].as_array().unwrap()).map(|f| f["fixture_guid"].as_u64().unwrap()).collect()
}

#[test]
fn a_full_save_reads_back_as_it_was_and_an_ordinary_one_is_written_as_before() {
    let content = content("save", "");
    let (file, read) = save_and_read(&file("ordinary"), &with_pieces(&content, &[600]));
    assert_eq!((written(&file).len(), file.to_string().contains("pieces:")), (600, false));
    assert_eq!(pieces(&read).len(), 600);

    let mut game = with_pieces(&content, &[2_000, 2_000, 2_000, 2_000, 1_999]);
    let lot = game.housing.as_mut().unwrap().lots.last_mut().unwrap();
    let crop = lot.fixtures.last().unwrap().fixture_guid;
    lot.farm = Some(Farm { beds: [(crop, Bed { crop: 1, ..Bed::default() })].into(), ..Farm::default() });
    let path = self::file("full");
    let (file, read) = save_and_read(&path, &game);
    assert_eq!((&read.housing, &read.inventory), (&game.housing, &game.inventory));
    let size = fs::read(&path).unwrap().len();
    assert!(size <= MAX_SNAPSHOT_BYTES - SAVE_RESERVE, "{size}");
    let shown = written(&file);
    assert!(shown.contains(&crop) && shown.len() > 100, "{} for an older release", shown.len());
    Gameplay::load(&content, Some(read)).unwrap();

    // One damaged note hides its own pieces only, and is still there after the next save.
    let note = notes(&file).remove(0);
    let text = fs::read_to_string(&path).unwrap().replacen(&note, &note[..note.len() - 1], 1);
    fs::write(&path, text).unwrap();
    let read = game_store::read_snapshot(&path).unwrap().gameplay.unwrap();
    let hidden = 9_999 - pieces(&read).len();
    assert!((1..=2_000).contains(&hidden), "{hidden} hidden");
    let read = Gameplay::load(&content, Some(read)).unwrap().state();
    let (file, again) = save_and_read(&path, &read);
    assert!(notes(&file).iter().any(|kept| *kept == note[..note.len() - 1]));
    assert_eq!(pieces(&again), pieces(&read));
}

/// The packed pieces, a note for each lot.
fn notes(file: &serde_json::Value) -> Vec<String> {
    let counters = file["gameplay"]["progression_extras"]["achievements"]["counters"].as_object().unwrap();
    counters.keys().filter(|key| key.starts_with("pieces:")).cloned().collect()
}

/// An older release passes the note through and gives numbers away that packed pieces have.
#[test]
fn packed_pieces_join_those_an_older_release_placed_meanwhile() {
    let content = content("older", "");
    let game = with_pieces(&content, &[2_000]);
    let path = file("older");
    let (mut file, _) = save_and_read(&path, &game);
    let shown = written(&file);
    let packed = pieces(&game).into_iter().find(|piece| !shown.contains(&piece.fixture_guid)).unwrap();
    let lot = &mut file["gameplay"]["housing"]["lots"][0];
    let mut newer = packed.clone();
    newer.transform.position[1] += 3.0;
    lot["fixtures"].as_array_mut().unwrap().push(serde_json::to_value(&newer).unwrap());
    lot["count"] = (shown.len() + 1).into();
    fs::write(&path, serde_json::to_vec_pretty(&file).unwrap()).unwrap();

    let read = game_store::read_snapshot(&path).unwrap().gameplay.unwrap();
    let all = pieces(&read);
    assert_eq!(all.len(), 2_001);
    assert!(all.contains(&newer));
    let moved = all.iter().find(|piece| piece.transform == packed.transform).unwrap();
    assert!(moved.item_instance_id != packed.item_instance_id && moved.fixture_guid != packed.fixture_guid);
    // The load refuses two pieces with one number.
    assert_eq!(pieces(&Gameplay::load(&content, Some(read)).unwrap().state()).len(), 2_001);
}
