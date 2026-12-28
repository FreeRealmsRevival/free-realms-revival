//! Furniture, pets, pet clothes and pet toys whose model files or main texture are in no pack the
//! players have (`unseen_furniture.json`, with the reason for each). They would be placed or worn
//! but never seen, so nothing gives a new one. What players already own stays in the save, the bag and the tray.

use serde::Deserialize;
use std::{collections::BTreeSet, io, path::Path, sync::OnceLock};

pub const FILE: &str = "unseen_furniture.json";
/// RECONSTRUCTED bound for the file.
const MAX_BYTES: u64 = 256 * 1024;

#[derive(Deserialize)]
struct Table {
    schema_version: u32,
    items: Vec<Row>,
}

#[derive(Deserialize)]
struct Row {
    item_id: i32,
    reason: String,
}

/// The item ids of `directory`'s list; empty without the file.
pub fn load(directory: &Path) -> io::Result<BTreeSet<i32>> {
    let path = directory.join(FILE);
    if !path.is_file() {
        return Ok(BTreeSet::new());
    }
    if std::fs::metadata(&path)?.len() > MAX_BYTES {
        return Err(invalid("larger than 256 KiB"));
    }
    parse(&std::fs::read(&path)?)
}

/// The list this server was built with, for what depends on the client's files alone.
pub fn bundled() -> &'static BTreeSet<i32> {
    static IDS: OnceLock<BTreeSet<i32>> = OnceLock::new();
    IDS.get_or_init(|| parse(include_bytes!("../data/content/unseen_furniture.json")).unwrap_or_default())
}

fn invalid(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("{FILE}: {why}"))
}

fn parse(bytes: &[u8]) -> io::Result<BTreeSet<i32>> {
    let table: Table = serde_json::from_slice(bytes).map_err(|error| invalid(&error.to_string()))?;
    let count = table.items.len();
    let usable = table.items.iter().all(|row| row.item_id > 0 && !row.reason.is_empty());
    let ids: BTreeSet<i32> = table.items.into_iter().map(|row| row.item_id).collect();
    if table.schema_version != 1 || !usable || ids.len() != count {
        return Err(invalid("needs schema 1 and one row per item, each with its reason"));
    }
    Ok(ids)
}
