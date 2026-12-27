//! One complete copy of a world that an older server wrote, made before this one changes anything. Going back a version
//! is safe with that copy only: numbers of characters given out since would otherwise lead to somebody else's save, and
//! an older server cannot read everything that a newer one writes.
use crate::character_store::replace_bytes;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

/// Goes up when servers begin to write what the ones before cannot read, not with every release. 1: 0.8.0.
const FORMAT: u32 = 1;
/// In the world. Each device has its own: `savesync` leaves it where it is.
const MARKER: &str = "world-format.json";
const ACCOUNTS: &str = "identity.accounts.json";
/// A copy has this ending until all of it is on the disk.
const PARTIAL: &str = ".partial";

#[derive(Serialize, Deserialize)]
struct Marker {
    format: u32,
    /// The release that wrote it.
    server: String,
    /// The account file as an older server left it, until its next change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    accounts_sha256: Option<[u8; 32]>,
}

/// What [`keep`] found.
#[derive(Debug, PartialEq, Eq)]
pub enum Kept {
    /// This version or a later one wrote the world, or it is new.
    Nothing,
    /// The copy is in this folder, made now or by a start that was cut off.
    In(PathBuf),
}

/// `world`: a folder named `state`, which nobody else may change meanwhile. The copy is a folder in `into` whose name
/// begins with `name`; `settings` makes that folder and puts in it what belongs to the server beside the world. An error
/// is for the host to read, and the server must not go on with this world.
pub fn keep(world: &Path, into: &Path, name: &str, settings: impl FnOnce(&Path) -> Result<(), String>) -> Result<Kept, String> {
    let failed = |error: io::Error| format!("The world in {} cannot be looked at: {error}", world.display());
    let marker = match fs::read(world.join(MARKER)) {
        Ok(bytes) => serde_json::from_slice::<Marker>(&bytes).ok(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(failed(error)),
    };
    let indented = indented_accounts(world).map_err(failed)?;
    if marker.as_ref().is_some_and(|marker| marker.format >= FORMAT && (indented.is_none() || indented == marker.accounts_sha256)) {
        return Ok(Kept::Nothing);
    }
    if !world.is_dir() {
        return Ok(Kept::Nothing);
    }
    let files = files(world).map_err(failed)?;
    let played = files.iter().any(|(path, _)| path.starts_with("characters") && path.extension().is_some_and(|end| end == "json"));
    let kept = if played || indented.is_some() {
        let before = marker.filter(|_| indented.is_none()).map_or_else(|| "0.7-or-older".into(), |marker| plain(&marker.server));
        copy(world, &files, into, &format!("{name}{before}-"), settings).map(Kept::In)?
    } else {
        Kept::Nothing
    };
    let server = option_env!("OSFR_RELEASE_VERSION").unwrap_or(env!("CARGO_PKG_VERSION")).to_owned();
    let marker = Marker { format: FORMAT, server, accounts_sha256: indented };
    let bytes = serde_json::to_vec(&marker).map_err(|error| error.to_string())?;
    replace_bytes(&world.join(MARKER), &bytes).map_err(failed)?;
    Ok(kept)
}

fn plain(version: &str) -> String {
    version.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '.').take(20).collect()
}

/// Servers up to 0.7.3 indent the account file. So this also tells when one of them has been on the world since.
fn indented_accounts(world: &Path) -> io::Result<Option<[u8; 32]>> {
    match fs::read(world.join(ACCOUNTS)) {
        Ok(bytes) if bytes.starts_with(b"{\n") => Ok(Some(Sha256::digest(&bytes).into())),
        Ok(_) => Ok(None),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// The files of a world with their sizes, sorted; the locks are nobody's data, and Windows does not let them be read.
fn files(world: &Path) -> io::Result<Vec<(PathBuf, u64)>> {
    fn look(world: &Path, folder: &Path, depth: usize, found: &mut Vec<(PathBuf, u64)>) -> io::Result<()> {
        if depth > 8 {
            return Err(io::Error::other("folders inside folders without an end"));
        }
        for entry in fs::read_dir(world.join(folder))? {
            let path = folder.join(entry?.file_name());
            // Follows a link: what it leads to is part of the world.
            let about = fs::metadata(world.join(&path))
                .map_err(|error| io::Error::new(error.kind(), format!("{}: {error}", path.display())))?;
            if about.is_dir() {
                look(world, &path, depth + 1, found)?;
            } else if about.is_file() && !path.extension().is_some_and(|end| end == "lock" || end == "tmp") && path != Path::new(MARKER) {
                found.push((path, about.len()));
            }
        }
        Ok(())
    }
    let mut found = Vec::new();
    look(world, Path::new(""), 0, &mut found)?;
    found.sort();
    Ok(found)
}

fn copy(
    world: &Path,
    files: &[(PathBuf, u64)],
    into: &Path,
    name: &str,
    settings: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<PathBuf, String> {
    let mut same = None;
    for entry in fs::read_dir(into).into_iter().flatten().flatten() {
        let (folder, called) = (entry.path(), entry.file_name().to_string_lossy().into_owned());
        if called.starts_with(name) && called.ends_with(PARTIAL) {
            let _ = fs::remove_dir_all(folder); // cut off, so not complete
        } else if !called.ends_with(PARTIAL) && is_same(world, files, &folder.join("state")) {
            if called.starts_with(name) {
                return Ok(folder); // made, and then the start was cut off, or the host went back to it
            }
            same = Some(folder.join("state"));
        }
    }
    // Never over one that is there.
    let named = |n: usize| if n == 1 { format!("{name}{}", date()) } else { format!("{name}{}-{n}", date()) };
    let to = (1..).map(|n| into.join(named(n))).find(|to| !to.exists()).unwrap_or_default();
    let partial = PathBuf::from(format!("{}{PARTIAL}", to.display()));
    let done = settings(&partial).and_then(|()| {
        copy_files(world, files, same.as_deref(), &partial.join("state")).and_then(|()| fs::rename(&partial, &to)).map_err(|error| {
            // Some file systems tell a full disk only in the end.
            if matches!(error.kind(), io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded) {
                let bytes: u64 = files.iter().map(|(_, size)| size.next_multiple_of(4096)).sum();
                no_room(into, bytes)
            } else {
                format!("Your world was last used by an older version. The copy that must be kept of it cannot be made in {}: {error}. Nothing was changed.", into.display())
            }
        })
    });
    if let Err(error) = done {
        let _ = fs::remove_dir_all(&partial);
        return Err(error);
    }
    sync_folder(into);
    Ok(to)
}

/// Begins with [`NO_ROOM`], by which the launcher knows it.
fn no_room(into: &Path, bytes: u64) -> String {
    let megabytes = bytes / 1_000_000 + 10;
    format!("{NO_ROOM} Your world was last used by an older version, so a copy of it has to be saved first. That needs {megabytes} MB of free space on the disk with this folder: {}. Nothing was changed. Free up some space, then start again.", into.display())
}
pub const NO_ROOM: &str = "There isn't enough room for a copy of your world.";

/// `same`: a backup with the very same files. It is never changed, so the copy can share them and takes no room.
fn copy_files(world: &Path, files: &[(PathBuf, u64)], same: Option<&Path>, to: &Path) -> io::Result<()> {
    private_folder(to)?;
    let mut folders = std::collections::BTreeSet::from([to.to_owned()]);
    for (path, _) in files {
        let target = to.join(path);
        if let Some(folder) = target.parent() {
            fs::create_dir_all(folder)?;
            folders.insert(folder.to_owned());
        }
        if same.is_some_and(|same| fs::hard_link(same.join(path), &target).is_ok()) {
            continue;
        }
        io::copy(&mut File::open(world.join(path))?, &mut File::create(&target)?)?;
        File::options().write(true).open(&target)?.sync_all()?;
    }
    folders.iter().rev().for_each(|folder| sync_folder(folder));
    to.parent().into_iter().for_each(sync_folder);
    Ok(())
}

fn private_folder(folder: &Path) -> io::Result<()> {
    let mut make = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut make, 0o700);
    make.recursive(true).create(folder)
}

/// So that names are on the disk too. Windows has no such call and needs none.
fn sync_folder(folder: &Path) {
    if cfg!(unix) {
        let _ = File::open(folder).and_then(|folder| folder.sync_all());
    }
}

fn is_same(world: &Path, wanted: &[(PathBuf, u64)], other: &Path) -> bool {
    let read = |path: PathBuf| -> io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        File::open(path)?.read_to_end(&mut bytes)?;
        Ok(bytes)
    };
    other.is_dir()
        && files(other).is_ok_and(|there| there == wanted)
        && wanted.iter().all(|(path, _)| matches!((read(world.join(path)), read(other.join(path))), (Ok(a), Ok(b)) if a == b))
}

/// `2026-12-27-061500`, UTC.
fn date() -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs());
    let (year, month, day) = crate::event_calendar::civil((now / 86_400) as i64);
    let second = now % 86_400;
    format!("{year:04}-{month:02}-{day:02}-{:02}{:02}{:02}", second / 3600, second / 60 % 60, second % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_older_world_is_copied_whole_once_and_before_anything_changes() {
        let root = std::env::temp_dir().join(format!("osfr-older-world-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let (world, into) = (root.join("state"), root.join("backups"));
        let write = |path: &str, text: &str| {
            fs::create_dir_all(world.join(path).parent().unwrap()).unwrap();
            fs::write(world.join(path), text).unwrap();
        };
        let settings = |to: &Path| fs::create_dir_all(to).and_then(|()| fs::write(to.join("server.conf"), "a")).map_err(|e| e.to_string());
        let start = || keep(&world, &into, "from-", settings);
        let copies = || fs::read_dir(&into).map_or(0, |all| all.count());
        // A new world needs none, and begins with the marker.
        write(ACCOUNTS, "{}");
        assert_eq!(start(), Ok(Kept::Nothing));
        write("characters/1.json", "played with this version");
        assert_eq!((start(), copies()), (Ok(Kept::Nothing), 0));
        // An older one: whole, with the settings, and no second time although the world goes on.
        fs::remove_file(world.join(MARKER)).unwrap();
        write(ACCOUNTS, "{\n  \"older\": 1}");
        write("characters/1.json.trade-journal", "half");
        write("characters/.osfr-gateway.lock", "");
        fs::create_dir_all(into.join("from-0.7-or-older-2026-01-01-000000.partial/state")).unwrap();
        let Ok(Kept::In(copy)) = start() else { panic!("no copy") };
        assert_eq!(fs::read_to_string(copy.join("state/characters/1.json.trade-journal")).unwrap(), "half");
        assert!(copy.join("server.conf").exists() && is_same(&world, &files(&world).unwrap(), &copy.join("state")));
        assert_eq!(copies(), 1, "the one that was cut off is gone");
        write("characters/1.json", "goes on");
        assert_eq!((start(), copies()), (Ok(Kept::Nothing), 1));
        // Cut off between the copy and the marker, the next start finds the copy.
        write("characters/1.json", "played with this version");
        fs::remove_file(world.join(MARKER)).unwrap();
        assert_eq!((start(), copies()), (Ok(Kept::In(copy.clone())), 1));
        // The older version was on it again, with the marker still there.
        write(ACCOUNTS, "{\n  \"older\": 2}");
        fs::create_dir_all(into.join("nightly")).unwrap();
        copy_files(&world, &files(&world).unwrap(), None, &into.join("nightly/state")).unwrap();
        let Ok(Kept::In(second)) = start() else { panic!("no second copy") };
        assert!(second != copy && copies() == 3);
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let links = fs::metadata(second.join("state/characters/1.json")).unwrap().nlink();
            assert_eq!(links, 2, "a backup with the same files is shared, not doubled");
        }
        // No copy, no marker: the server must not start.
        write(ACCOUNTS, "{\n  \"older\": 3}");
        let refused = keep(&world, &into, "from-", |_| Err("no".into()));
        assert_eq!((refused, copies()), (Err("no".into()), 3));
        assert!(matches!(start(), Ok(Kept::In(_))), "asked again at the next start");
        fs::remove_dir_all(root).unwrap();
    }
}
