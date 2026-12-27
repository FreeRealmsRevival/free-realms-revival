//! Two mods that both use one number for a new quest or person. The loaders would only say that the
//! number is there twice; here the message names both, for a host or player who wrote neither.
use super::{Applied, bad, json_files};
use serde_json::Value;
use std::{collections::BTreeMap, fs, io, path::Path};

/// The folders of the world whose rows need a number of their own across all of their files.
const FOLDERS: [(&str, &str, &str); 2] = [("quests", "id", "quest"), ("npcs", "npc_id", "person")];

/// Look at the world in `out`, which `applied` were just laid over.
pub(super) fn check(out: &Path, applied: &[Applied]) -> io::Result<()> {
    for (folder, key, what) in FOLDERS {
        let of_it = |file: &str| file.strip_prefix(folder).is_some_and(|rest| rest.starts_with('/'));
        if !applied.iter().flat_map(|one| &one.files).any(|file| of_it(file)) {
            continue;
        }
        let mut seen: BTreeMap<u64, String> = BTreeMap::new();
        for name in json_files(&out.join(folder))? {
            let file = format!("{folder}/{}", name.display()).replace('\\', "/");
            let content: Value = serde_json::from_slice(&fs::read(out.join(&file))?)?;
            for number in content["records"].as_array().into_iter().flatten().filter_map(|row| row[key].as_u64()) {
                // Twice in one file is the loader's to say.
                if let Some(other) = seen.insert(number, file.clone()).filter(|other| *other != file) {
                    let (one, two) = (whose(applied, &other), whose(applied, &file));
                    return Err(bad(format!(
                        "the {what} number {number} is there twice: {one} and {two} both use it. A new {what} needs a number of its own, so change it in one of them"
                    )));
                }
            }
        }
    }
    Ok(())
}

/// The mod that brought `file`, or the game.
fn whose(applied: &[Applied], file: &str) -> String {
    match applied.iter().rev().find(|one| one.files.iter().any(|own| own == file)) {
        Some(one) => format!("{} ({file})", one.manifest.name),
        None => format!("the game itself ({file})"),
    }
}
