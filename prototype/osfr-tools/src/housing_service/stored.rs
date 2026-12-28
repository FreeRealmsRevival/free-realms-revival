//! How a save holds more pieces than there is room for in their written form.
//!
//! A save has at most 1 MiB, and a piece in its written form takes up to 816 bytes of it. The pieces
//! that don't fit travel as a note (`ProgressionExtrasState::notes`), which every release since 0.7.0
//! passes through its own save: 24 to 36 bytes each, in base64. An older release shows only the pieces
//! in the written form; the others are back with this one.
use super::{MAX_STATE_FIXTURES, creative};
use crate::gameplay::GameplayState;
use crate::housing::{FixtureTransform, Housing, LotSnapshot, SavedFixture};
use std::{
    collections::BTreeSet,
    sync::{Mutex, PoisonError},
};

/// No piece in its written form takes less in an indented save.
pub(crate) const LEAST_WRITTEN: usize = 600;

/// What a record holds beside the definition, the instance, the tint and the position.
const GUID: u8 = 1;
const PLACER: u8 = 2;
const SCALE: u8 = 4;
/// The first of the four rotation lanes.
const LANE: u8 = 8;
const TILT: u8 = 128;

fn note(lot: u64) -> String {
    format!("pieces:{lot}:")
}

pub(crate) fn count(game: &GameplayState) -> usize {
    game.housing.iter().flat_map(|housing| &housing.lots).map(|lot| lot.fixtures.len()).sum()
}

/// Move the pieces to notes, except as many as fit into `room` bytes of an indented save. What has a
/// note of its own under its guid (a plant, a crop, a teleporter) stays before the others, because an
/// older release drops such a note when it misses the piece.
pub(crate) fn pack(game: &mut GameplayState, mut room: usize) {
    let Some(housing) = &mut game.housing else { return };
    let mut order: Vec<(u8, usize, usize)> = Vec::new();
    for (at, lot) in housing.lots.iter().enumerate() {
        // The brackets of a list that is no longer empty, and the digits of its count.
        room = room.saturating_sub(48);
        let farm = lot.farm.as_ref();
        let pads: BTreeSet<u64> = farm.iter().flat_map(|farm| &farm.pads).copied().collect();
        order.extend(lot.fixtures.iter().enumerate().map(|(index, piece)| {
            let guid = &piece.fixture_guid;
            let rank = match farm {
                Some(farm) if farm.plants.contains_key(guid) => 0,
                Some(farm) if farm.beds.contains_key(guid) => 1,
                Some(_) if pads.contains(guid) => 2,
                _ => 3,
            };
            (rank, at, index)
        }));
    }
    order.sort_unstable();
    let mut stay = BTreeSet::new();
    for (_, at, index) in order {
        let size = written(&housing.lots[at].fixtures[index]);
        if size > room {
            break;
        }
        room -= size;
        stay.insert((at, index));
    }
    let mut notes = Vec::new();
    for (at, lot) in housing.lots.iter_mut().enumerate() {
        let mut packed = Vec::new();
        let mut index = 0;
        let (owner, guid) = (lot.owner_guid, lot.lot_guid);
        lot.fixtures.retain(|piece| {
            let stays = stay.contains(&(at, index));
            index += 1;
            if !stays {
                write(&mut packed, piece, owner, guid);
            }
            stays
        });
        lot.count = lot.fixtures.len() as u32;
        if !packed.is_empty() {
            notes.push((note(guid) + &crate::account::base64(&packed), 1));
        }
    }
    if !notes.is_empty() {
        game.progression_extras.get_or_insert_default().notes().extend(notes);
    }
}

/// The bytes of a piece in an indented save, where each of its lines is 12 deeper.
fn written(piece: &SavedFixture) -> usize {
    serde_json::to_string_pretty(piece).map_or(usize::MAX, |text| text.len() + 12 * text.lines().count() + 2)
}

/// Tell the host that packed pieces stay out of sight, and that the save still has them. Once for each
/// lot and run: every save reads the one before it.
fn unread(lot: u64, reason: &str) {
    static TOLD: Mutex<BTreeSet<u64>> = Mutex::new(BTreeSet::new());
    if TOLD.lock().unwrap_or_else(PoisonError::into_inner).insert(lot) {
        println!("{}", serde_json::json!({
            "event": "house_pieces_unread", "lot": lot, "reason": reason, "kept": "in the save",
        }));
    }
}

/// After a load: the packed pieces stand in their lots again. A note that can't be read, or whose lot
/// is gone, stays where it is.
pub(crate) fn unpack(game: &mut GameplayState) {
    let (Some(housing), Some(extras)) = (&mut game.housing, &mut game.progression_extras) else {
        return;
    };
    let mut read = Vec::new();
    let mut pieces: Vec<(usize, SavedFixture)> = Vec::new();
    for (at, lot) in housing.lots.iter().enumerate() {
        let key = note(lot.lot_guid);
        for text in extras.notes().keys().filter(|text| text.starts_with(&key)) {
            let Some(found) = decode(&text[key.len()..]).and_then(|bytes| records(&bytes, lot)) else {
                unread(lot.lot_guid, "a record is damaged");
                continue;
            };
            pieces.extend(found.into_iter().map(|piece| (at, piece)));
            read.push(text.clone());
        }
    }
    let standing: usize = housing.lots.iter().map(|lot| lot.fixtures.len()).sum();
    if read.is_empty() {
        return;
    }
    if standing + pieces.len() > MAX_STATE_FIXTURES {
        return pieces.iter().for_each(|(_, piece)| unread(piece.house_guid, "too many pieces"));
    }

    // An older release may have given a number of theirs away meanwhile: that piece gets a new one.
    let bag = &mut game.inventory;
    let mut taken: BTreeSet<u32> = bag.items.iter().filter_map(|item| u32::try_from(item.id).ok()).collect();
    taken.extend(housing.lots.iter().flat_map(|lot| &lot.fixtures).map(|piece| piece.item_instance_id));
    let mut ids = Ids::above(&taken, &pieces, bag.next_instance_id);
    let first = ids.item;
    let mut guids: BTreeSet<u64> =
        housing.lots.iter().flat_map(|lot| &lot.fixtures).map(|piece| piece.fixture_guid).collect();
    for (_, piece) in &mut pieces {
        while piece.item_instance_id == 0
            || taken.contains(&piece.item_instance_id)
            || guids.contains(&piece.fixture_guid)
        {
            let Some(id) = ids.next(piece.item_instance_id) else {
                return unread(piece.house_guid, "no instance number is left");
            };
            piece.item_instance_id = id;
            piece.fixture_guid = Housing::mint_fixture_guid(piece.house_guid, piece.fixture_definition_id, id);
        }
        taken.insert(piece.item_instance_id);
        guids.insert(piece.fixture_guid);
    }
    if ids.item != first {
        bag.next_instance_id = Some(i64::from(ids.item));
    }
    for (at, piece) in pieces {
        housing.lots[at].fixtures.push(piece);
    }
    for lot in &mut housing.lots {
        lot.fixtures.sort_by_key(|piece| piece.fixture_guid);
        lot.count = lot.fixtures.len() as u32;
        lot.max_fixtures = lot.max_fixtures.max(lot.count);
    }
    extras.notes().retain(|text, _| !read.contains(text));
}

/// The next free instance numbers, of the bag and of the creative catalog.
struct Ids {
    item: u32,
    placed: u32,
}

impl Ids {
    fn above(taken: &BTreeSet<u32>, pieces: &[(usize, SavedFixture)], counter: Option<i64>) -> Self {
        let all = || taken.iter().copied().chain(pieces.iter().map(|(_, piece)| piece.item_instance_id));
        let item = all().filter(|&id| !creative::is_reserved_id(id)).max().unwrap_or(0).saturating_add(1);
        Self {
            item: item.max(counter.and_then(|next| u32::try_from(next).ok()).unwrap_or(0)),
            placed: creative::placed_id_above(all().filter(|&id| creative::is_placed_id(id)).max()),
        }
    }

    /// `None` when there is no number left.
    fn next(&mut self, old: u32) -> Option<u32> {
        let creative = creative::is_placed_id(old);
        let next = if creative { &mut self.placed } else { &mut self.item };
        let id = *next;
        *next = id.checked_add(1)?;
        (creative::is_placed_id(id) == creative && creative::is_reserved_id(id) == creative).then_some(id)
    }
}

fn write(out: &mut Vec<u8>, piece: &SavedFixture, owner: u64, lot: u64) {
    let at = &piece.transform;
    let minted = Housing::mint_fixture_guid(lot, piece.fixture_definition_id, piece.item_instance_id);
    let mut has = 0;
    let mut more: Vec<u8> = Vec::new();
    let mut add = |flag: u8, bytes: &[u8]| {
        has |= flag;
        more.extend(bytes);
    };
    if piece.fixture_guid != minted {
        add(GUID, &piece.fixture_guid.to_le_bytes());
    }
    if piece.placed_by != owner {
        add(PLACER, &piece.placed_by.to_le_bytes());
    }
    if at.scale != 1.0 {
        add(SCALE, &at.scale.to_le_bytes());
    }
    for (lane, value) in at.rotation.iter().enumerate().filter(|(_, value)| value.to_bits() != 0) {
        add(LANE << lane, &value.to_le_bytes());
    }
    // Only a lot from an old save that nobody has loaded since: `migrated_lot` reads it.
    if at.tilt != FixtureTransform::facing(at.rotation) {
        add(TILT, &at.tilt.map(f32::to_le_bytes).concat());
    }
    out.push(has);
    for number in [piece.fixture_definition_id as u32, piece.item_instance_id, at.tint_id as u32] {
        write_number(out, number);
    }
    out.extend(at.position.map(f32::to_le_bytes).concat());
    out.extend(more);
}

/// `None` unless the bytes are whole records.
fn records(mut bytes: &[u8], lot: &LotSnapshot) -> Option<Vec<SavedFixture>> {
    let bytes = &mut bytes;
    let mut pieces = Vec::new();
    while !bytes.is_empty() {
        let [has] = take(bytes)?;
        let fixture_definition_id = read_number(bytes)? as i32;
        let item_instance_id = read_number(bytes)?;
        let tint_id = read_number(bytes)? as i32;
        let position = [float(bytes)?, float(bytes)?, float(bytes)?];
        let fixture_guid = if has & GUID != 0 {
            u64::from_le_bytes(take(bytes)?)
        } else {
            Housing::mint_fixture_guid(lot.lot_guid, fixture_definition_id, item_instance_id)
        };
        let placed_by = if has & PLACER != 0 { u64::from_le_bytes(take(bytes)?) } else { lot.owner_guid };
        let scale = if has & SCALE != 0 { float(bytes)? } else { 1.0 };
        let mut rotation = [0.0; 4];
        for (lane, value) in rotation.iter_mut().enumerate() {
            if has & (LANE << lane) != 0 {
                *value = float(bytes)?;
            }
        }
        let tilt = if has & TILT != 0 {
            [float(bytes)?, float(bytes)?, float(bytes)?, float(bytes)?]
        } else {
            FixtureTransform::facing(rotation)
        };
        let piece = SavedFixture {
            fixture_guid,
            house_guid: lot.lot_guid,
            item_instance_id,
            fixture_definition_id,
            transform: FixtureTransform { position, rotation, tilt, scale, tint_id },
            placed_by,
        };
        // A damaged piece would make the whole character unreadable.
        piece.to_placement().ok()?;
        pieces.push(piece);
    }
    Some(pieces)
}

fn take<const N: usize>(bytes: &mut &[u8]) -> Option<[u8; N]> {
    let (head, rest) = bytes.split_first_chunk()?;
    *bytes = rest;
    Some(*head)
}

fn float(bytes: &mut &[u8]) -> Option<f32> {
    take(bytes).map(f32::from_le_bytes)
}

/// Seven bits a byte, the low ones first.
fn write_number(out: &mut Vec<u8>, mut number: u32) {
    while number > 127 {
        out.push(number as u8 | 128);
        number >>= 7;
    }
    out.push(number as u8);
}

fn read_number(bytes: &mut &[u8]) -> Option<u32> {
    let mut number = 0u64;
    for shift in (0..35).step_by(7) {
        let [byte] = take(bytes)?;
        number |= u64::from(byte & 127) << shift;
        if byte < 128 {
            return u32::try_from(number).ok();
        }
    }
    None
}

/// Reads what `account::base64` writes.
fn decode(text: &str) -> Option<Vec<u8>> {
    let text = text.as_bytes();
    if text.is_empty() || !text.len().is_multiple_of(4) {
        return None;
    }
    let body = &text[..text.len() - text.iter().rev().take(2).take_while(|&&byte| byte == b'=').count()];
    let mut out = Vec::with_capacity(body.len() / 4 * 3 + 2);
    for chunk in body.chunks(4) {
        let mut bits = 0u32;
        for &byte in chunk {
            let value = match byte {
                b'A'..=b'Z' => byte - b'A',
                b'a'..=b'z' => byte - b'a' + 26,
                b'0'..=b'9' => byte - b'0' + 52,
                b'+' => 62,
                b'/' => 63,
                _ => return None,
            };
            bits = bits << 6 | u32::from(value);
        }
        bits <<= 6 * (4 - chunk.len());
        out.extend(&bits.to_be_bytes()[1..chunk.len()]);
    }
    Some(out)
}
