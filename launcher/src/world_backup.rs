//! A copy of the player's own world and its keys before every update, in `server/auto-backup-<date>` (`savesync`
//! makes, lists and restores it). Where a newer server cannot be undone, it keeps a copy of its own at its first
//! start: `server/world-from-<version>-<date>`, which nothing here changes.
use crate::{auth, bring, local, platform};
use savesync::World;
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
use zeroize::Zeroizing;

/// (R) A played world is under 1 MB, so these take no room worth speaking of.
const KEPT: usize = 5;
const PROFILE: &str = "local-realm";
/// In the profile of the own world: this computer's login, and what friends and the list know this server by.
const PROFILE_FILES: [&str; 4] = ["profile.json", KEY, SERVER_ID, "realm/listing.key"];
const KEY: &str = "key.ed25519";
const SERVER_ID: &str = "realm/server.id";

/// Before an update. The error says in the player's words why there is no copy, and then nothing may be updated.
pub fn before_update(root: &Path) -> Result<(), String> {
    // Each copy has them again, so the last good ones never go with an old copy.
    if bring::has_world(root)
        && let Ok(profile) = auth::ensure_profile_directory(PROFILE)
    {
        bring_lost_keys(root, &profile);
    }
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

/// Each key file that is lost comes back from the newest copy that has the right one; none that is here is touched.
/// Without them nobody could log in to the world that is here, and friends would not know this server again. Copies of
/// an earlier login may be here too. A wrong key is worse than none, as it would keep the right one away.
pub fn bring_lost_keys(root: &Path, profile: &Path) {
    let known = known_keys(root);
    let has_key = |copy: &Path| {
        let key = filled(&copy.join(KEY)).and_then(|seed| auth::public_half(&seed));
        key.is_some_and(|key| known.is_empty() || known.contains(&key))
    };
    let copies = savesync::kept_keys(&root.join("server")).into_iter().map(|keys| keys.join("profile"));
    let copies: Vec<(PathBuf, Vec<u8>)> = copies.filter_map(|copy| server_of(&copy).ok()?.map(|server| (copy, server))).collect();
    let Ok(here) = server_of(profile) else {
        return log::warn!("the login here is for another server than the one here, so no key file comes back");
    };
    let key_here = filled(&profile.join(KEY)).is_some();
    let Some(server) = here.or_else(|| copies.iter().find(|(copy, _)| key_here || has_key(copy)).map(|(_, server)| server.clone())) else { return };
    for name in PROFILE_FILES {
        let to = profile.join(name);
        if filled(&to).is_some() {
            continue;
        }
        let mut with = copies.iter().filter(|(copy, _)| filled(&copy.join(name)).is_some()).peekable();
        if with.peek().is_none() {
            continue;
        }
        match with.find(|(copy, its)| *its == server && (name != KEY || has_key(copy))) {
            Some((copy, _)) => match bring_back(&copy.join(name), &to) {
                Ok(()) => log::info!("{name} came back from {}", copy.display()),
                Err(error) => log::warn!("{name} could not come back: {error}"),
            },
            None => log::warn!("{name} is lost, and only copies of another login have one"),
        }
    }
    // The login names it too. With a new one the server would refuse that login at every start.
    let id = profile.join(SERVER_ID);
    if filled(&id).is_none()
        && let Ok(Some(server)) = server_of(profile)
    {
        match write_back(&server, &id) {
            Ok(()) => log::info!("{SERVER_ID} was written again from the login"),
            Err(error) => log::warn!("{SERVER_ID} could not be written again: {error}"),
        }
    }
}

/// What is in the file. `None`: it is lost, or empty.
fn filled(file: &Path) -> Option<Zeroizing<Vec<u8>>> {
    fs::read(file).ok().filter(|bytes| !bytes.is_empty()).map(Zeroizing::new)
}

/// The server that the login in this folder is for, which is the one whose id is beside it. An error if it is not.
fn server_of(profile: &Path) -> Result<Option<Vec<u8>>, ()> {
    let login = filled(&profile.join("profile.json")).and_then(|bytes| serde_json::from_slice::<auth::Profile>(&bytes).ok());
    let login = login.map(|login| login.server_identity.to_vec());
    let id = filled(&profile.join(SERVER_ID)).map(|id| id.to_vec());
    if login.is_some() && id.is_some() && login != id { Err(()) } else { Ok(login.or(id)) }
}

/// The keys that may log in to the world that is here. None, if it cannot say.
fn known_keys(root: &Path) -> Vec<[u8; 32]> {
    let store = fs::read(local::LocalSettings::packaged(root).account_store()).ok();
    let store: serde_json::Value = store.and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
    let lists = store["store"]["public_keys"].as_object().into_iter().flat_map(|all| all.values());
    lists.filter_map(|keys| keys.as_array()).flatten().filter_map(|key| serde_json::from_value(key.clone()).ok()).collect()
}

fn bring_back(from: &Path, to: &Path) -> io::Result<()> {
    write_back(&Zeroizing::new(fs::read(from)?), to)
}

/// Whole or not at all, and never over a file with something in it.
fn write_back(bytes: &[u8], to: &Path) -> io::Result<()> {
    if fs::symlink_metadata(to).is_ok_and(|file| file.is_file() && file.len() == 0) {
        fs::remove_file(to)?;
    }
    // A login with the folder's permissions, as a plain copy has on Windows, is refused at every start.
    if to.ends_with("profile.json") || to.ends_with(KEY) {
        return auth::write_private(to, bytes).map_err(io::Error::other);
    }
    to.parent().map_or(Ok(()), fs::create_dir_all)?;
    let new = platform::beside_new(to)?;
    let mut file = fs::File::create_new(&new)?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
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
