//! A copy of the player's own world and its keys before every update, in `server/auto-backup-<date>` (`savesync`
//! makes, lists and restores it). Where a newer server cannot be undone, it keeps a copy of its own at its first
//! start: `server/world-from-<version>-<date>`, which nothing here changes.
use crate::{auth, local, platform};
use savesync::World;
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

/// (R) A played world is under 1 MB, so these take no room worth speaking of.
const KEPT: usize = 5;
const PROFILE: &str = "local-realm";
/// In the profile of the own world: this computer's login, and what friends and the list know this server by.
const PROFILE_FILES: [&str; 4] = ["profile.json", "key.ed25519", "realm/server.id", "realm/listing.key"];

/// Before an update. The error says in the player's words why there is no copy, and then nothing may be updated.
pub fn before_update(root: &Path) -> Result<(), String> {
    keep(root, auth::profile_directory(PROFILE).ok().as_deref())
}

fn keep(root: &Path, profile: Option<&Path>) -> Result<(), String> {
    let server = root.join("server");
    let own = fs::read_dir(server.join("keys")).into_iter().flatten().flatten();
    let own = own.map(|file| (file.path(), format!("server/{}", file.file_name().to_string_lossy())));
    let login = profile.into_iter().flat_map(|folder| PROFILE_FILES.map(|name| (folder.join(name), format!("profile/{name}"))));
    let keys: Vec<(PathBuf, String)> = own.chain(login).collect();
    match World::keep_copy(&server, &local::server_release(root), &keys, KEPT, platform::free_space) {
        Ok(Some(copy)) => log::info!("the own world is kept in {}", copy.display()),
        Ok(None) => (),
        // It has `freerealms-server backup`, and is started by that program.
        Err(savesync::Error::HostedServer) => log::warn!("the server here is a hosted one, so its world is not copied"),
        Err(error) => return Err(format!("A backup of your world could not be made first. {error}")),
    }
    Ok(())
}

/// The key files that are lost come back from the newest copy; none that is here is touched. Without them nobody
/// could log in to the world that is here, and friends would not know this server again.
pub fn bring_lost_keys(root: &Path, profile: &Path) {
    for (from, name) in savesync::kept_keys(&root.join("server")) {
        let Some(name) = name.strip_prefix("profile/").filter(|name| PROFILE_FILES.contains(name)) else { continue };
        let to = profile.join(name);
        if fs::metadata(&to).is_ok_and(|file| file.len() > 0) {
            continue;
        }
        match bring_back(&from, &to) {
            Ok(()) => log::info!("{name} came back from the last copy of the world"),
            Err(error) => log::warn!("{name} could not come back: {error}"),
        }
    }
}

/// Whole or not at all, and never over a file with something in it.
fn bring_back(from: &Path, to: &Path) -> io::Result<()> {
    let bytes = zeroize::Zeroizing::new(fs::read(from)?);
    if bytes.is_empty() {
        return Err(io::Error::other("the copy is empty too"));
    }
    if fs::symlink_metadata(to).is_ok_and(|file| file.is_file() && file.len() == 0) {
        fs::remove_file(to)?;
    }
    // A login with the folder's permissions, as a plain copy has on Windows, is refused at every start.
    if to.ends_with("profile.json") || to.ends_with("key.ed25519") {
        return auth::write_private(to, &bytes).map_err(io::Error::other);
    }
    to.parent().map_or(Ok(()), fs::create_dir_all)?;
    let new = platform::beside_new(to)?;
    let mut file = fs::File::create_new(&new)?;
    let written = file.write_all(&bytes).and_then(|()| file.sync_all());
    drop(file); // Windows renames no open file
    written.and_then(|()| platform::rename_new(&new, to)).inspect_err(|_| {
        let _ = fs::remove_file(&new);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_world_and_its_keys_are_kept_and_only_lost_keys_come_back() {
        let root = std::env::temp_dir().join(format!("osfr-world-backup-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let write = |path: PathBuf, text: &str| {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        let profile = root.join("profile");
        keep(&root, Some(&profile)).unwrap(); // nothing here yet
        write(root.join("server/state/characters/1.json"), "hero");
        write(root.join("server/keys/client-login-key.bin"), "game");
        PROFILE_FILES.iter().for_each(|name| write(profile.join(name), name));
        keep(&root, Some(&profile)).unwrap();
        let copies = fs::read_dir(root.join("server")).unwrap().flatten().filter(|one| one.file_name().to_string_lossy().starts_with("auto-backup-"));
        let [copy] = &copies.map(|one| one.path()).collect::<Vec<_>>()[..] else { panic!("one copy") };
        assert_eq!(fs::read_to_string(copy.join("state/characters/1.json")).unwrap(), "hero");
        assert_eq!(fs::read_to_string(copy.join("keys/server/client-login-key.bin")).unwrap(), "game");
        write(profile.join("key.ed25519"), "another");
        fs::remove_dir_all(profile.join("realm")).unwrap();
        bring_lost_keys(&root, &profile);
        assert_eq!(fs::read_to_string(profile.join("key.ed25519")).unwrap(), "another");
        assert_eq!(fs::read_to_string(profile.join("realm/server.id")).unwrap(), "realm/server.id");
        // While a game has the world there is no copy, and so no update.
        write(root.join("server/state/characters/1.json"), "older hero");
        let lock = fs::File::create(root.join("server/state.lock")).unwrap();
        lock.try_lock().unwrap();
        assert_eq!(keep(&root, None).unwrap_err(), "A backup of your world could not be made first. This world is being played. Close the game first.");
        drop(lock);
        fs::remove_dir_all(root).unwrap();
    }
}
