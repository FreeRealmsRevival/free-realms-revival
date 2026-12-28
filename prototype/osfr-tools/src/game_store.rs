//! Version-seven character, gameplay, housing, pet and recipe snapshots, committed together.
//! Older envelopes migrate without changing character, gameplay or instance-counter state.
//! The pet roster rides in `Snapshot` (S17), so one `replace_bytes` carries it with the rest.
use crate::character_store::{CharacterState, link_over, replace_bytes};
use crate::gameplay::GameplayState;
use crate::housing_service::stored;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::{
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
    time::SystemTime,
};

#[path = "position_saves.rs"]
pub mod position_saves;

pub const MAX_SNAPSHOT_BYTES: usize = 1024 * 1024;
/// (R) What a save keeps free: pieces are written out only up to here, so that an older release, which
/// writes them all indented, still has room for what the player does there.
pub const SAVE_RESERVE: usize = 100 * 1024;
// (R) Local JSON format version; no original client save schema was recovered.
pub const BASE_SCHEMA_VERSION: u32 = 5;
pub const PET_SCHEMA_VERSION: u32 = 6;
pub const SCHEMA_VERSION: u32 = 7;
pub const GAMEPLAY_SCHEMA_VERSION: u32 = SCHEMA_VERSION;

/// The written form of the gameplay state, in saves and in the trade journal alike: what a release
/// up to 0.7.4 doesn't know travels as notes that it passes through.
mod noted {
    use super::GameplayState;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(game: &Option<GameplayState>, to: S) -> Result<S::Ok, S::Error> {
        let mut game = game.clone();
        game.iter_mut().for_each(crate::farm::stow);
        game.iter_mut().for_each(crate::encounter::director::team::stow);
        game.serialize(to)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Option<GameplayState>, D::Error> {
        let mut game = Option::<GameplayState>::deserialize(from)?;
        game.iter_mut().for_each(crate::housing_service::stored::unpack);
        game.iter_mut().for_each(crate::farm::unstow);
        game.iter_mut().for_each(crate::encounter::director::team::unstow);
        Ok(game)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    pub character: CharacterState,
    #[serde(default, with = "noted")]
    pub gameplay: Option<GameplayState>,
    /// The saved pet roster (`pets::PetRoster`), written in the same atomic replace as the
    /// character and gameplay, so an adoption's spent item and its new pet land together or not
    /// at all. `None` keeps the roster already on disk (an empty live roster sends `None`); a
    /// future feature that can shrink a roster (release, trade away) must send `Some`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pets: Option<Value>,
}

impl Snapshot {
    /// The same as a save holds it, with the pieces that don't fit as notes. For the trade journal, so
    /// that whoever finishes the trade can write it.
    pub fn fitted(self) -> Self {
        let mut document = Document::from(self);
        document.fit();
        Self { character: document.character, gameplay: document.gameplay, pets: document.pets }
    }

    /// Whether the two differ in how hurt somebody is, and beside that at most in where they stand. Such a change may be
    /// written some seconds later; a death, like everything won, spent or learned, may not, nor may a journey.
    pub fn only_wounds_since(mut self, mut other: Self) -> bool {
        if self.gameplay == other.gameplay {
            return false;
        }
        self.forget_pose_and_wounds();
        other.forget_pose_and_wounds();
        self == other
    }

    /// Whether the two differ at most in where the player stands, how hurt somebody is, and the enemies of the
    /// battle that runs. For a member of a shared battle, whose save only holds a copy of them.
    pub fn only_battle_enemies_since(mut self, mut other: Self) -> bool {
        for snapshot in [&mut self, &mut other] {
            snapshot.forget_pose_and_wounds();
            let encounter = snapshot.gameplay.as_mut().and_then(|game| game.encounter.as_mut());
            if let Some(active) = encounter.and_then(|encounter| encounter.active.as_mut()) {
                active.enemies.clear();
            }
        }
        self == other
    }

    fn forget_pose_and_wounds(&mut self) {
        (self.character.position, self.character.rotation) = ([0.0; 3], [0.0; 3]);
        let Some(gameplay) = &mut self.gameplay else { return };
        gameplay.combat.enemy_health = gameplay.combat.enemy_health.min(1);
        let Some(encounter) = &mut gameplay.encounter else { return };
        encounter.player_health = encounter.player_health.min(1);
        let mut enemies: Vec<_> = encounter.world_enemies.iter_mut().collect();
        if let Some(active) = &mut encounter.active {
            enemies.extend(&mut active.enemies);
            if let Some(run) = &mut active.run_save {
                run.forget_clock();
            }
        }
        for enemy in enemies {
            (enemy.health, enemy.position) = (enemy.health.min(1), [0.0; 3]);
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    schema_version: Option<u32>,
    #[serde(default, skip_serializing)]
    version: Option<u32>,
    character: CharacterState,
    #[serde(default, with = "noted")]
    gameplay: Option<GameplayState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    housing: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pets: Option<Value>,
}

impl From<Snapshot> for Document {
    fn from(snapshot: Snapshot) -> Self {
        Self {
            // Keep legacy/housing-only saves on schema 5. Pet state requires schema 6.
            schema_version: Some(if snapshot.gameplay.is_some() {
                GAMEPLAY_SCHEMA_VERSION
            } else if snapshot.pets.is_some() {
                PET_SCHEMA_VERSION
            } else {
                BASE_SCHEMA_VERSION
            }),
            version: None,
            character: snapshot.character,
            gameplay: snapshot.gameplay,
            housing: None,
            pets: snapshot.pets,
        }
    }
}

impl Document {
    /// Turn pieces into notes until the indented save keeps `SAVE_RESERVE` free. A save that does
    /// already stays as it is.
    fn fit(&mut self) {
        const ROOM: usize = MAX_SNAPSHOT_BYTES - SAVE_RESERVE;
        let pieces = self.gameplay.as_ref().map_or(0, stored::count);
        if pieces == 0 || (pieces * stored::LEAST_WRITTEN <= ROOM && self.size() <= ROOM) {
            return;
        }
        let whole = self.gameplay.clone();
        self.pack(0);
        let room = ROOM.saturating_sub(self.size());
        self.gameplay = whole;
        self.pack(room);
    }

    fn pack(&mut self, room: usize) {
        self.gameplay.iter_mut().for_each(|game| stored::pack(game, room));
    }

    /// The bytes of the indented save.
    fn size(&self) -> usize {
        struct Count(usize);
        impl io::Write for Count {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                self.0 += bytes.len();
                Ok(bytes.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let mut count = Count(0);
        serde_json::to_writer_pretty(&mut count, self).map_or(usize::MAX, |()| count.0)
    }
}

/// The bytes of this save with every piece packed; no later one with the same content is smaller.
pub fn least_size(snapshot: Snapshot) -> usize {
    let mut document = Document::from(snapshot);
    document.pack(0);
    document.size()
}

fn invalid(message: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

/// Read only the current character save. Visiting another player's property must never
/// create, repair, or restore their file (a backup may also contain obsolete permissions).
pub fn read_snapshot(path: &Path) -> io::Result<Snapshot> {
    position_saves::write_waiting(path)?;
    let (document, _) = read_document(path)?;
    Ok(Snapshot {
        character: document.character,
        gameplay: document.gameplay,
        pets: document.pets,
    })
}

/// Seed a first login from the matching legacy save, never over a character's
/// own recovery copy. Keep the source intact and commit its exact validated bytes.
pub fn adopt_legacy(
    legacy: &Path,
    path: &Path,
    guid: u64,
) -> io::Result<Option<CharacterState>> {
    if path.try_exists()? || sibling(path, ".last-good").try_exists()? {
        return Ok(None);
    }
    let (document, bytes) = match load_with_backup(legacy) {
        Ok(saved) => saved,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    if document.character.guid != guid {
        return Ok(None);
    }
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    replace_bytes(path, &bytes)?;
    Ok(Some(document.character))
}

pub fn load_or_create(path: &Path, initial: CharacterState) -> io::Result<Snapshot> {
    let document = match load_document(path) {
        Ok(document) => document,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let initial = Snapshot {
                character: initial,
                gameplay: None,
                pets: None,
            };
            save(path, &initial)?;
            return Ok(initial);
        }
        Err(error) => return Err(error),
    };
    Ok(Snapshot {
        character: document.character,
        gameplay: document.gameplay,
        pets: document.pets,
    })
}

/// Write the whole character document in one atomic replace. Housing is read back from disk
/// (it still saves read-modify-write), and so is the roster when `snapshot.pets` is `None`.
pub fn save(path: &Path, snapshot: &Snapshot) -> io::Result<()> {
    // This one is newer than any position that still waits.
    position_saves::drop_waiting(path);
    save_now(path, snapshot)
}

fn save_now(path: &Path, snapshot: &Snapshot) -> io::Result<()> {
    snapshot.character.validate()?;
    let (housing, pets, previous_wallet, previous) = match load_with_backup(path) {
        Ok((document, bytes)) => (
            document.housing,
            snapshot.pets.clone().or(document.pets),
            document.gameplay.and_then(|game| game.sc_wallet),
            Some(bytes),
        ),
        Err(error) if error.kind() == io::ErrorKind::NotFound => (None, snapshot.pets.clone(), None, None),
        Err(error) => return Err(error),
    };
    let mut document = Document::from(Snapshot { pets, ..snapshot.clone() });
    document.housing = housing;
    write_document(path, &mut document, previous.as_deref())?;
    // The sale is already committed. A failed merchandising update must never retry the grant.
    if let Some(wallet) = document.gameplay.as_ref().and_then(|game| game.sc_wallet.as_ref())
        && let Err(error) = crate::shop_stock::publish_sales(previous_wallet.as_ref(), wallet)
    {
        eprintln!("Marketplace sale not reflected in Top Sellers: {error}");
    }
    Ok(())
}

/// L043: rewrite only the saved character's position and rotation (`rotation` `None` keeps it),
/// for an admin moving a character no session owns. The save must exist and be in `zone_id`;
/// nothing is created. Gameplay and the pet roster are carried through unchanged into the
/// one atomic `save`. Returns the character before and after; a refusal or failure leaves the
/// file untouched.
pub fn replace_pose(
    path: &Path,
    zone_id: u32,
    position: [f32; 3],
    rotation: Option<[f32; 3]>,
) -> io::Result<(CharacterState, CharacterState)> {
    let document = load_document(path)?;
    if document.character.zone_id != zone_id {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the saved character is in another zone",
        ));
    }
    let before = document.character;
    let after = CharacterState {
        position,
        rotation: rotation.unwrap_or(before.rotation),
        ..before.clone()
    };
    let snapshot = Snapshot {
        character: after.clone(),
        gameplay: document.gameplay,
        pets: document.pets,
    };
    save(path, &snapshot)?;
    Ok((before, after))
}

/// Load housing state from the same canonical save envelope. The caller supplies its own state
/// type so this module stays independent of the not-yet-routed housing service.
pub fn load_housing_state<T: DeserializeOwned>(path: &Path) -> io::Result<Option<T>> {
    load_document(path)?
        .housing
        .map(serde_json::from_value)
        .transpose()
        .map_err(invalid)
}

/// Atomically replace only the housing payload while preserving character, gameplay and counters.
pub fn save_housing_state<T: Serialize>(path: &Path, housing: &T) -> io::Result<()> {
    position_saves::write_waiting(path)?;
    let (mut document, previous) = load_with_backup(path)?;
    document.housing = Some(serde_json::to_value(housing).map_err(invalid)?);
    document.schema_version = Some(if document.gameplay.is_some() {
        GAMEPLAY_SCHEMA_VERSION
    } else if document.pets.is_some() {
        PET_SCHEMA_VERSION
    } else {
        BASE_SCHEMA_VERSION
    });
    document.version = None;
    write_document(path, &mut document, Some(&previous))
}

fn read_document(path: &Path) -> io::Result<(Document, Vec<u8>)> {
    let file = File::open(path)?;
    let mut bytes = Vec::new();
    file.take((MAX_SNAPSHOT_BYTES + 1) as u64)
        .read_to_end(&mut bytes)?;
    Ok((document_from_bytes(&bytes)?, bytes))
}

/// The checks `read_document` applies to a save's bytes: the size cap, the JSON envelope, a
/// supported version and a valid character. The backup paths reuse it, so a `.last-good`
/// copy is only ever kept or restored for bytes that load cleanly.
fn document_from_bytes(bytes: &[u8]) -> io::Result<Document> {
    if bytes.len() > MAX_SNAPSHOT_BYTES {
        return Err(invalid("gameplay snapshot exceeds 1 MiB"));
    }
    let document: Document = serde_json::from_slice(bytes).map_err(invalid)?;
    // Version 4 adds InventoryItem.stored_count, 5 housing, 6 pets, and 7
    // persisted NPC quest/learned-recipe state. Serde defaults migrate older
    // gameplay snapshots with empty new state (R); legacy counters stay intact.
    let supported = match (document.schema_version, document.version) {
        (Some(7 | 6 | 5 | 4 | 3), None) => true,
        (None, Some(2)) => true,
        (None, Some(1)) => document.gameplay.is_none(),
        _ => false,
    };
    if !supported {
        return Err(invalid("unsupported gameplay snapshot version"));
    }
    document.character.validate()?;
    Ok(document)
}

/// `previous`: the bytes now in the file, as they were just read and checked.
fn write_document(path: &Path, document: &mut Document, previous: Option<&[u8]>) -> io::Result<()> {
    document.fit();
    let mut bytes = serde_json::to_vec_pretty(document).map_err(invalid)?;
    if bytes.len() > MAX_SNAPSHOT_BYTES {
        // Without its indentation, which every release can read.
        bytes = serde_json::to_vec(document).map_err(invalid)?;
    }
    if bytes.len() > MAX_SNAPSHOT_BYTES {
        return Err(invalid("gameplay snapshot exceeds 1 MiB"));
    }
    // A refused snapshot must not rotate away the previous rollback point.
    if let Some(previous) = previous {
        let backup = sibling(path, ".last-good");
        // The file is on the disk already, so a second name for it is enough, and half the waiting.
        if link_over(path, &backup).is_err() {
            replace_bytes(&backup, previous)?;
        }
    }
    replace_bytes(path, &bytes)
}

fn load_document(path: &Path) -> io::Result<Document> {
    position_saves::write_waiting(path)?;
    load_with_backup(path).map(|(document, _)| document)
}

/// Older recovery moved the damaged file away before replacing it. A crash in
/// that gap leaves only `.last-good`; only two missing files mean a new save.
fn load_with_backup(path: &Path) -> io::Result<(Document, Vec<u8>)> {
    use io::ErrorKind::{InvalidData, NotFound};

    let error = match read_document(path) {
        Ok(saved) => return Ok(saved),
        Err(error) if matches!(error.kind(), InvalidData | NotFound) => error,
        Err(error) => return Err(error),
    };
    let backup = match read_document(&sibling(path, ".last-good")) {
        Ok(saved) => saved,
        Err(_) if error.kind() == InvalidData => return Err(error),
        Err(backup_error) => return Err(backup_error),
    };
    let damaged = if error.kind() == InvalidData {
        Some(preserve_damaged(path)?)
    } else {
        None
    };
    if let Err(restore) = replace_bytes(path, &backup.1) {
        if let Some(copy) = damaged {
            fs::remove_file(copy)?;
        }
        return Err(restore);
    }
    eprintln!(
        "game store: {} failed to load ({error}); restored the last good save",
        path.display()
    );
    Ok(backup)
}

/// `path` with `suffix` appended to its file name, in the same directory.
fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

/// Keep the original in place until atomic replacement. Stream even oversized
/// files, and never overwrite an earlier damaged copy from the same second.
fn preserve_damaged(path: &Path) -> io::Result<PathBuf> {
    let seconds = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let mut original = File::open(path)?;
    let mut candidate = sibling(path, &format!(".corrupt-{seconds}"));
    let mut index = 1;
    let mut copy = loop {
        match File::create_new(&candidate) {
            Ok(file) => break file,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                candidate = sibling(path, &format!(".corrupt-{seconds}-{index}"));
                index += 1;
            }
            Err(error) => return Err(error),
        }
    };
    if let Err(error) = io::copy(&mut original, &mut copy).and_then(|_| copy.sync_all()) {
        drop(copy);
        fs::remove_file(candidate)?;
        return Err(error);
    }
    Ok(candidate)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wound_may_wait_for_its_save_but_a_death_or_a_coin_may_not() {
        let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/content");
        let mut state = crate::gameplay::Gameplay::load(&content, None).unwrap().state();
        state.encounter = serde_json::from_value(serde_json::json!({
            "version": 1, "content_sha256": "", "active": null, "world_stage": 0, "player_health": 90,
            "world_enemies": [{"guid": 5, "health": 80, "position": [1.0, 2.0, 3.0]}], "rewarded": [], "next_instance_id": 1,
        })).unwrap();
        state.npc_quests = serde_json::from_value(serde_json::json!({
            "version": 1, "character_id": 1, "quests": {}, "pending_offer": null, "pending_turnin": null,
            "selected_quest_id": null, "auto_switch_selected": true,
        })).unwrap();
        state.profiles = Some(crate::profiles::ProfileState {
            version: 1, active: 1, unlocked: [1].into(), experience: Default::default(),
        });
        let character = CharacterState { guid: 1, zone_id: 0, position: [1.0; 3], rotation: [0.0, 0.0, 1.0] };
        let before = Snapshot { character, gameplay: Some(state), pets: None };
        let after = |change: fn(&mut Snapshot, &mut GameplayState)| {
            let mut after = before.clone();
            let mut state = after.gameplay.take().unwrap();
            change(&mut after, &mut state);
            after.gameplay = Some(state);
            after.only_wounds_since(before.clone())
        };
        assert!(after(|all, state| {
            all.character.position = [5.0; 3];
            let encounter = state.encounter.as_mut().unwrap();
            encounter.player_health -= 1;
            encounter.world_enemies[0].health -= 1;
            encounter.world_enemies[0].position = [2.0; 3];
        }));
        let copy_only = |before: &Snapshot, change: fn(&mut GameplayState)| {
            let mut after = before.clone();
            change(after.gameplay.as_mut().unwrap());
            after.only_battle_enemies_since(before.clone())
        };
        let mut fighting = before.clone();
        fighting.gameplay.as_mut().unwrap().encounter.as_mut().unwrap().active = serde_json::from_value(serde_json::json!({
            "encounter_id": 7, "instance_id": 1, "phase": "fighting", "enemies": [{"guid": 6, "health": 80, "position": [1.0, 2.0, 3.0]}],
            "return_location": {"guid": 1, "zone_id": 0, "position": [1.0, 1.0, 1.0], "rotation": [0.0, 0.0, 1.0]},
        })).unwrap();
        fn active(state: &mut GameplayState) -> &mut crate::encounter::ActiveEncounter {
            state.encounter.as_mut().unwrap().active.as_mut().unwrap()
        }
        assert!(copy_only(&fighting, |state| active(state).enemies[0].health = 0));
        assert!(!copy_only(&fighting, |state| {
            active(state).enemies[0].health = 0;
            state.inventory.coins += 1;
        }));
        assert!(!copy_only(&fighting, |state| active(state).phase = crate::encounter::EncounterPhase::Won));
        assert!(!copy_only(&fighting, |state| state.encounter.as_mut().unwrap().player_health = 0));
        assert!(!copy_only(&fighting, |state| state.encounter.as_mut().unwrap().active = None));
        assert!(!after(|_, state| state.encounter.as_mut().unwrap().world_enemies[0].health = 0));
        assert!(!after(|_, state| state.encounter.as_mut().unwrap().player_health = 0));
        assert!(!after(|_, state| state.inventory.coins += 1));
        assert!(!after(|_, state| state.inventory.items.push(serde_json::from_value(serde_json::json!({
            "definition_id": 1, "tint": 0, "id": 99, "count": 1, "consumed_count": 0, "last_cast_time": 0, "rental": null,
            "ability_count": 0, "activate_enabled": false,
        })).unwrap())));
        assert!(!after(|_, state| state.quests.trial_completions += 1));
        assert!(!after(|_, state| state.npc_quests.as_mut().unwrap().pending_offer = Some(1)));
        assert!(!after(|_, state| *state.profiles.as_mut().unwrap().experience.entry(2).or_default() += 1));
        assert!(!after(|_, state| assert!(state.encounter.as_mut().unwrap().rewarded.insert(1))));
        assert!(!after(|all, _| all.character.position = [5.0; 3]), "sent elsewhere by a journey or the host");
    }

    #[test]
    fn sibling_appends_the_suffix_to_the_whole_path() {
        assert_eq!(
            sibling(Path::new("dir/state.json"), ".last-good"),
            PathBuf::from("dir/state.json.last-good")
        );
        assert_eq!(
            sibling(Path::new("state.json"), ".last-good"),
            PathBuf::from("state.json.last-good")
        );
    }
}
