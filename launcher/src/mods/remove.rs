//! Take a mod out of the launcher's folder for good. For a world it is then as with a mod that is off.
use super::{Found, MANIFEST, MAX_MANIFEST, Manifest, bounded_read};
use crate::{Result, bring};
use std::{
    fs::{self, File, TryLockError},
    io::ErrorKind,
    path::Path,
};

const NOT_OURS: &str = "This folder isn't one of the launcher's mods, or it's a link. Nothing was deleted. Press Open mods folder to take a look.";
const CHANGED: &str = "This mod was moved or changed, so nothing was deleted. Try again.";

/// The end of a folder's name while it is being deleted: one that no player picks by chance.
const GOING: &str = ".removed-by-launcher";

/// Whether [`remove`] would take it: a real folder with a real `mod.json`, straight inside `mods`.
pub fn removable(found: &Found, mods: &Path) -> bool {
    let real = |path: &Path, folder: bool| fs::symlink_metadata(path).is_ok_and(|about| if folder { about.is_dir() } else { about.is_file() });
    found.folder.parent() == Some(mods) && real(mods, true) && real(&found.folder, true) && real(&found.folder.join(MANIFEST), false)
}

/// Delete the mod `found` from `mods` in the launcher's folder `root`: all of it, or nothing. A link
/// inside goes, and what it leads to stays.
pub fn remove(found: &Found, root: &Path) -> Result<()> {
    let mods = root.join("mods");
    let _making = bring::starting(root, false)?;
    world_rests(root)?;
    if fs::symlink_metadata(&found.folder).is_err() {
        return Err(CHANGED.into());
    }
    if !removable(found, &mods) {
        return Err(NOT_OURS.into());
    }
    // The question named this mod: another one that lies there by now stays.
    let now = bounded_read(&found.folder.join(MANIFEST), MAX_MANIFEST).and_then(|bytes| Manifest::parse(&bytes)).ok();
    if now != found.manifest {
        return Err(CHANGED.into());
    }
    clear_leftovers(&mods);
    // `list` passes over names that begin with a dot, so half a mod is never seen.
    let aside = mods.join(format!(".{}{GOING}", found.title));
    let failed = |error| format!("Couldn't remove the mod, so nothing was changed. If one of its files is open, close it and try again. ({error})");
    if fs::symlink_metadata(&aside).is_ok() {
        fs::remove_dir_all(&aside).map_err(failed)?;
    }
    fs::rename(&found.folder, &aside).map_err(failed)?;
    fs::remove_dir_all(&aside).map_err(|error| format!("The mod was removed, but some of its files are still in {}. ({error})", aside.display()))
}

/// What an earlier removal could not delete: real folders named `.NAME.removed-by-launcher`, straight inside `mods`.
fn clear_leftovers(mods: &Path) {
    for entry in fs::read_dir(mods).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let ours = name.to_str().and_then(|name| name.strip_prefix('.')?.strip_suffix(GOING)).is_some_and(|title| !title.is_empty() && !title.starts_with('.'));
        if ours && entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// No server has the own world, also none that another launcher window started: it holds this file. When that
/// cannot be told, the mod stays.
fn world_rests(root: &Path) -> Result<()> {
    let unsure = |error| format!("The launcher can't tell if your world is still running. Nothing was deleted. Close the game and the other launcher windows, then try again. ({error})");
    let lock = match File::open(root.join("server/state.lock")) {
        Ok(lock) => lock,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()), // no server ran here yet
        Err(error) => return Err(unsure(error)),
    };
    match lock.try_lock() {
        Ok(()) => {
            let _ = lock.unlock();
            Ok(())
        }
        Err(TryLockError::WouldBlock) => Err("Your world is still running. Close the game first, then remove the mod.".into()),
        Err(TryLockError::Error(error)) => Err(unsure(error)),
    }
}
