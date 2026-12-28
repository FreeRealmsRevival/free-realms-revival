//! T870 creative decorate catalog: every row of `housing_fixtures.json` is placeable without
//! owning it, and a piece placed that way never becomes an item.
//!
//! The setting is `housing_settings.json` next to `houses.json` (`creative_catalog`). A content
//! directory without the file keeps the owned-item flow exactly, and so does the shipped
//! `data/content` (off since 2026-12-21). The real client's decorate tray is filled from the bag
//! (`Housing:PopulateItems` reads `InventoryItemsData_DS`), so it never shows this catalog.
//! Worse, the client asks for the item definition of every listed row it does not know (35/34):
//! 1,353 requests in one recorded visit, which held the 127/44 answer to "Click to Decorate"
//! back for two minutes. Turn it on only for a client that reads the 127/43 list itself.
//!
//! Ids (R, server-side only; the client treats both as opaque guids and dwords). Real inventory
//! ids are positive `i32`s counted up from a small number, so the upper half of that range is
//! reserved here, in two bands:
//! * a **selector** names one catalog row in the tray and in 127/1 and 127/2:
//!   `SELECTOR_BASE + item definition id`;
//! * a **placed id** is the `item_instance_id` a catalog placement saves, one per piece (a lot
//!   and a character's lots hold each only once), taken above every placed id in the lots.
//!
//! Whether a saved fixture is creative is therefore its `item_instance_id` alone: there is no
//! second flag to keep in sync, a pickup needs no setting, and a server that turns the setting
//! off later still never turns a creative piece into an item.

use super::ServiceError;
use serde::Deserialize;
use std::{collections::{BTreeMap, BTreeSet}, fs::File, io::Read, path::Path};

/// First reserved id. Bit 30 keeps every id a positive `i32`, the type of an inventory item id.
pub const SELECTOR_BASE: u32 = 1 << 30;
/// Selectors cover item definition ids `1..SELECTOR_SPAN` (the table's largest is under 80,000).
const SELECTOR_SPAN: u32 = 1 << 20;
/// First placed id: above the selector band.
const PLACED_BASE: u32 = SELECTOR_BASE + SELECTOR_SPAN;
/// One past the last reserved id (`i32::MAX + 1`).
const RESERVED_END: u32 = 1 << 31;
/// RECONSTRUCTED bound for the settings file.
const MAX_SETTINGS_BYTES: u64 = 4096;

/// The tray and selection id of the catalog row for an item. `None` when the id has no selector.
pub fn selector(item_definition_id: i32) -> Option<u32> {
    let id = u32::try_from(item_definition_id).ok()?;
    (1..SELECTOR_SPAN).contains(&id).then(|| SELECTOR_BASE + id)
}

/// The item a selector names; `None` for any other id.
pub fn selected_item(id: u32) -> Option<i32> {
    let item = id
        .checked_sub(SELECTOR_BASE)
        .filter(|&n| 0 < n && n < SELECTOR_SPAN)?;
    i32::try_from(item).ok()
}

/// True for the ids a catalog placement saves; a saved fixture with one is creative.
pub fn is_placed_id(id: u32) -> bool {
    (PLACED_BASE..RESERVED_END).contains(&id)
}

/// True for every id the catalog owns. An inventory row with one is not furniture the character
/// owns (`owned_instance`), so a catalog id can never alias a real item.
pub fn is_reserved_id(id: u32) -> bool {
    (SELECTOR_BASE..RESERVED_END).contains(&id)
}

/// The id for the next catalog placement: above every placed id the lots hold. `None` only when
/// the band is full.
pub fn next_placed_id(ids: impl Iterator<Item = u32>) -> Option<u32> {
    let next = placed_id_above(ids.filter(|&id| is_placed_id(id)).max());
    is_placed_id(next).then_some(next)
}

/// The number after the highest placed id; it is none itself when the band is full.
pub(super) fn placed_id_above(held: Option<u32>) -> u32 {
    held.map_or(PLACED_BASE, |id| id.saturating_add(1))
}

/// A launch pad or trampoline: how far from its middle it still throws, and how high, in metres.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LaunchPad {
    pub radius: f32,
    pub height: f32,
}

/// (R) Where a lot's scene ends for a player: some farm scenes lack ground that the client can't get.
/// Who goes west of `min_x` or south of `max_z` stands at `to` again.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edge {
    pub min_x: f32,
    pub max_z: f32,
    pub to: [f32; 3],
}

impl Edge {
    pub fn holds(&self, [x, _, z]: [f32; 3]) -> bool {
        x >= self.min_x && z <= self.max_z
    }
}

/// The open form of a door.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Door {
    pub open_model: i32,
    /// Half the width of its opening at scale 1 (the open model's `.cdt`).
    pub half_width: f32,
}

/// A piece that falls and knocks over what stands in front of it. At scale 1, from middle to middle (R).
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Domino {
    pub reach: f32,
    /// To either side.
    pub width: f32,
    pub delay_ms: u64,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    schema_version: u32,
    creative_catalog: bool,
    /// Pictures: models that lie on their back and are hung upright on a wall (`upright`).
    #[serde(default)]
    upright_models: BTreeSet<i32>,
    /// Model -> how many `amb_oneshot_NN` animations it has. Read from the client's `.adr` files;
    /// only those whose `.gr2` a player's client can get.
    #[serde(default)]
    click_animations: BTreeMap<i32, u8>,
    /// Model -> the `amb_loop_NN` animations a click goes through; the last one is the piece at rest.
    #[serde(default)]
    click_loops: BTreeMap<i32, Vec<i32>>,
    /// By the model of the shut door.
    #[serde(default)]
    doors: BTreeMap<i32, Door>,
    /// Item -> the composite effect it goes off with. By item, as other blocks share the model.
    #[serde(default)]
    finales: BTreeMap<i32, i32>,
    /// Item -> how it knocks over the next one.
    #[serde(default)]
    dominos: BTreeMap<i32, Domino>,
    /// Model -> pad. The radius is the model's, a little inside its edge; the heights are ours (R).
    #[serde(default)]
    launch_pads: BTreeMap<i32, LaunchPad>,
    /// Lot (property id) -> its edge.
    #[serde(default)]
    edges: BTreeMap<i32, Edge>,
    piece_limit: Option<usize>,
    #[serde(default)]
    house_piece_limit: Option<usize>,
    #[serde(default)]
    save_reserve: Option<usize>,
    #[serde(default)]
    join_furniture: Option<bool>,
}

/// `creative_catalog` from `directory/housing_settings.json`; off without that file. A file that
/// is present but unusable is refused rather than read as off, so a typo cannot silently change
/// what a server offers.
pub fn catalog_setting(directory: &Path) -> Result<bool, ServiceError> {
    Ok(settings(directory)?.creative_catalog)
}

/// `join_furniture` from the same file; on without it. Off sends every piece of a house that a
/// player enters in messages of its own ([`super::joined`]).
pub fn join_furniture(directory: &Path) -> Result<bool, ServiceError> {
    Ok(settings(directory)?.join_furniture.unwrap_or(true))
}

/// `upright_models` from the same file; empty without it.
pub fn upright_models(directory: &Path) -> Result<BTreeSet<i32>, ServiceError> {
    Ok(settings(directory)?.upright_models)
}

/// `click_animations` from the same file; empty without it. A model with none has no row, and the
/// client knows ten (`AnimationTypes.xml`, 2001 to 2010).
pub fn click_animations(directory: &Path) -> Result<BTreeMap<i32, u8>, ServiceError> {
    let counts = settings(directory)?.click_animations;
    if counts.values().any(|count| !(1..=10).contains(count)) {
        return Err(ServiceError::HousingContentInvalid("invalid click animation count"));
    }
    Ok(counts)
}

/// `click_loops` from the same file; empty without it. The client's loops are 2100, 2110 and so on
/// to 2190 (`AnimationTypes.xml`).
pub fn click_loops(directory: &Path) -> Result<BTreeMap<i32, Vec<i32>>, ServiceError> {
    let loops = settings(directory)?.click_loops;
    let known = |id: &i32| (2100..=2190).contains(id) && id % 10 == 0;
    let sound = |ids: &Vec<i32>| {
        ids.len() >= 2 && ids.iter().all(known) && ids.iter().collect::<BTreeSet<_>>().len() == ids.len()
    };
    if !loops.values().all(sound) {
        return Err(ServiceError::HousingContentInvalid("invalid click loops"));
    }
    Ok(loops)
}

/// `doors` from the same file; empty without it.
pub fn doors(directory: &Path) -> Result<BTreeMap<i32, Door>, ServiceError> {
    let doors = settings(directory)?.doors;
    let sound = |(shut, door): (&i32, &Door)| {
        *shut > 0
            && door.open_model > 0
            && !doors.contains_key(&door.open_model)
            && (0.1..=20.0).contains(&door.half_width)
    };
    if !doors.iter().all(sound) {
        return Err(ServiceError::HousingContentInvalid("invalid doors"));
    }
    Ok(doors)
}

/// `finales` from the same file; empty without it.
pub fn finales(directory: &Path) -> Result<BTreeMap<i32, i32>, ServiceError> {
    let finales = settings(directory)?.finales;
    if finales.iter().any(|(item, effect)| *item <= 0 || *effect <= 0) {
        return Err(ServiceError::HousingContentInvalid("invalid finales"));
    }
    Ok(finales)
}

/// `dominos` from the same file; empty without it.
pub fn dominos(directory: &Path) -> Result<BTreeMap<i32, Domino>, ServiceError> {
    let dominos = settings(directory)?.dominos;
    let sound = |domino: &Domino| {
        (0.1..=20.0).contains(&domino.reach)
            && (0.1..=20.0).contains(&domino.width)
            && (50..=10_000).contains(&domino.delay_ms)
    };
    if !dominos.values().all(sound) {
        return Err(ServiceError::HousingContentInvalid("invalid domino"));
    }
    Ok(dominos)
}

/// `launch_pads` from the same file; empty without it.
pub fn launch_pads(directory: &Path) -> Result<BTreeMap<i32, LaunchPad>, ServiceError> {
    let pads = settings(directory)?.launch_pads;
    let sound = |pad: &LaunchPad| (0.1..=10.0).contains(&pad.radius) && (0.1..=80.0).contains(&pad.height);
    if !pads.values().all(sound) {
        return Err(ServiceError::HousingContentInvalid("invalid launch pad"));
    }
    Ok(pads)
}

/// `edges` from the same file; empty without it.
pub fn edges(directory: &Path) -> Result<BTreeMap<i32, Edge>, ServiceError> {
    let edges = settings(directory)?.edges;
    let sound = |edge: &Edge| {
        edge.to.iter().chain([&edge.min_x, &edge.max_z]).all(|value| value.abs() <= 1_000_000.0)
            && edge.holds(edge.to)
    };
    if !edges.values().all(sound) {
        return Err(ServiceError::HousingContentInvalid("invalid lot edge"));
    }
    Ok(edges)
}

/// (R) When another piece is refused. What stands already is never touched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// `house_piece_limit`: the pieces in one house. The client draws 2,000 at 33 frames a second and
    /// 3,000 at 25 (measured).
    pub house: usize,
    /// `piece_limit`: the pieces in all houses of one character together.
    pub all: usize,
    /// `save_reserve`: the bytes that the character's save keeps free with every piece packed
    /// (`stored`), for everything else the player still earns.
    pub reserve: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self { house: 2_000, all: 9_999, reserve: crate::game_store::SAVE_RESERVE }
    }
}

impl Limits {
    /// (R) The most `house_piece_limit` may ask for, so that a slip in the file stays harmless. Far above
    /// what the client draws well.
    const MOST_IN_HOUSE: usize = 7_000;

    /// From the same file; the defaults without it. A number above what the server can hold means
    /// that much.
    pub fn load(directory: &Path) -> Result<Self, ServiceError> {
        let (set, usual) = (settings(directory)?, Self::default());
        Ok(Self {
            house: set.house_piece_limit.unwrap_or(usual.house).min(Self::MOST_IN_HOUSE),
            all: set.piece_limit.unwrap_or(usual.all).min(super::MAX_STATE_FIXTURES),
            reserve: set.save_reserve.unwrap_or(usual.reserve),
        })
    }
}

/// The rotation that hangs a picture straight on the wall it was dropped on, or `None` when it
/// does not face sideways. The client turns a piece to the wall itself but leaves a different spin
/// in the wall each time, so the same picture came out upright, sideways or upside down. A picture
/// lies on its back in its model: it faces +Y and its top points to -Z. Client lanes are yaw,
/// pitch and roll, applied roll first (the order of `obstacles::placed`).
pub fn upright(rotation: [f32; 4]) -> Option<[f32; 4]> {
    /// (R) A face this far off level, as the sine of the angle, still counts as a wall.
    const WALL: f32 = 0.3;
    let [yaw, pitch, roll, last] = rotation;
    let [x, y, z] = crate::obstacles::placed([0.0; 3], [yaw, pitch, roll], 1.0, [0.0, 1.0, 0.0]);
    if y.abs() >= WALL {
        return None;
    }
    Some([x.atan2(z), std::f32::consts::FRAC_PI_2, 0.0, last])
}

fn settings(directory: &Path) -> Result<Settings, ServiceError> {
    const INVALID: ServiceError = ServiceError::HousingContentInvalid("invalid housing settings");
    let path = directory.join("housing_settings.json");
    if !path.is_file() {
        return Ok(Settings::default());
    }
    let mut bytes = Vec::new();
    File::open(&path)
        .and_then(|file| file.take(MAX_SETTINGS_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|_| INVALID)?;
    match serde_json::from_slice::<Settings>(&bytes) {
        Ok(settings)
            if bytes.len() as u64 <= MAX_SETTINGS_BYTES && settings.schema_version == 1 =>
        {
            Ok(settings)
        }
        _ => Err(INVALID),
    }
}
