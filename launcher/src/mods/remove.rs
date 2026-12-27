//! Take a mod out of the launcher's folder for good. For a world it is then as with a mod that is off.
use super::{Found, MANIFEST};
use crate::{Result, bring};
use std::{
    fs::{self, File, TryLockError},
    path::Path,
};

const NOT_OURS: &str = "This folder is not a mod of this launcher, or it is a link. Nothing was deleted. Press Open mods folder to look at it.";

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
    if world_runs(root) {
        return Err("Your world is still running. Close the game first, then remove the mod.".into());
    }
    if !removable(found, &mods) {
        return Err(NOT_OURS.into());
    }
    // `list` passes over names that begin with a dot, so half a mod is never seen.
    let aside = mods.join(format!(".{}.gone", found.title));
    let failed = |error| format!("The mod could not be removed, and is as it was. Is one of its files open? ({error})");
    if fs::symlink_metadata(&aside).is_ok() {
        fs::remove_dir_all(&aside).map_err(failed)?;
    }
    fs::rename(&found.folder, &aside).map_err(failed)?;
    fs::remove_dir_all(&aside).map_err(|error| format!("The mod is removed, but some of its files are still in {}. ({error})", aside.display()))
}

/// Whether a server has the own world, also one that another launcher window started: it holds this file.
fn world_runs(root: &Path) -> bool {
    let Ok(lock) = File::open(root.join("server/state.lock")) else { return false };
    let taken = matches!(lock.try_lock(), Err(TryLockError::WouldBlock));
    let _ = lock.unlock();
    taken
}
