//! Whole copies of the world beside it: the ones made here before an update, and the one that a newer server makes
//! of an older version's world (`osfr_tools::older_world`). Both can be restored like any earlier world.
//!
//! ```text
//! auto-backup-<date>-<number>/   state/, keys/ and auto-backup.json, which says that it was made here
//! world-from-<version>-<date>/state/
//! ```
//! Only the first kind is ever deleted without the player, and only while its own mark names it: one that the
//! player has copied or renamed is the player's.
use super::*;
use std::time::SystemTime;

const AUTO: &str = "auto-backup-";
const OLDER: &str = "world-from-";
const MARK: &str = "auto-backup.json";
/// A copy has this ending until all of it is on the disk.
const PARTIAL: &str = ".partial";
/// (R) Besides the files themselves: folders, and what a disk needs to go on working.
const SPARE: u64 = 10 << 20;

#[derive(Serialize, Deserialize)]
struct Mark {
    folder: String,
    /// Each copy has a higher one than all before it. The clock cannot tell the newest: it may be set back, and two
    /// copies may fall in one tick.
    number: u64,
    /// In seconds.
    made: u64,
    /// The server that the world was played on.
    server: String,
}

/// A whole copy, for the list.
#[derive(Clone, Debug)]
pub struct Copied {
    pub backup: Backup,
    pub made: Option<u64>,
    /// The server that the world was played on, if it is known.
    pub server: Option<String>,
}

impl World {
    /// A copy of the world in `root` with all that is in `state/`, and of `keys`, each with its name in the copy. The
    /// newest `most` of these copies stay. `None`: there is no world. One that is the same as the last copy is not
    /// copied again. `free` says how much room a folder's disk has.
    pub fn keep_copy(root: &Path, server: &str, keys: &[(PathBuf, String)], most: usize, free: impl Fn(&Path) -> Option<u64>) -> Result<Option<PathBuf>> {
        if !["", ".ready", ".replaced"].iter().any(|end| root.join(format!("state{end}")).exists()) {
            return Ok(None); // and no locks are left in a new folder
        }
        let device = Device { name: String::new(), server: Version(0, 0, 0), login_key: [0; 32] };
        let world = Self { root: root.into(), device, check: None, content: root.join("content") };
        let _guard = world.guard()?;
        let mut files = Vec::new();
        everything(&world.state(), "state", 0, &mut files)?;
        if files.is_empty() {
            return Ok(None);
        }
        files.extend(keys.iter().filter(|(from, _)| from.is_file()).map(|(from, name)| (from.clone(), format!("keys/{name}"))));
        for (folder, name) in folders(root)? {
            if name.starts_with(AUTO) && name.ends_with(PARTIAL) {
                let _ = remove(&folder); // cut off, so it is no copy
            }
        }
        let ours = automatic(root)?;
        if let Some((_, last)) = ours.first()
            && same(&files, last)
        {
            return Ok(Some(last.clone()));
        }
        let mut needs = SPARE;
        for (from, _) in &files {
            needs += fs::metadata(from)?.len().next_multiple_of(4096);
        }
        if free(root).is_some_and(|free| free < needs) {
            return Err(Error::NoRoom(needs.div_ceil(1_000_000)));
        }
        let made = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |at| at.as_secs());
        let mut number = ours.first().map_or(1, |(last, _)| last.saturating_add(1));
        let mut name = format!("{AUTO}{}-{number}", date(made));
        while root.join(&name).exists() {
            number += 1; // the player's own copy of one
            name = format!("{AUTO}{}-{number}", date(made));
        }
        let (to, partial) = (root.join(&name), root.join(format!("{name}{PARTIAL}")));
        let written = (|| {
            private(&partial)?;
            let mark = Mark { folder: name, number, made, server: shown(server, 40) };
            write_new(&partial.join(MARK), &serde_json::to_vec(&mark).map_err(io::Error::other)?)?;
            files.iter().try_for_each(|(from, name)| copy(from, &partial.join(name)))?;
            sync_folders(&partial)?;
            rename(&partial, &to)
        })();
        if let Err(error) = written {
            let _ = remove(&partial);
            let full = matches!(error.kind(), io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded);
            return Err(if full { Error::NoRoom(needs.div_ceil(1_000_000)) } else { named(root, error).into() });
        }
        // The new one stays whatever the clock said before.
        for (_, old) in ours.iter().skip(most.saturating_sub(1)) {
            let _ = remove(old);
        }
        Ok(Some(to))
    }

    /// The whole copies of this world, the newest first: those made here by their number, as the clock may be set
    /// back. [`Self::restore`], [`Self::access_to`], [`Self::without_in`] and [`Self::forget`] take their names.
    pub fn copies(&self) -> Result<Vec<Copied>> {
        let _guard = self.guard()?;
        let (mut numbered, mut others) = (Vec::new(), Vec::new());
        for (folder, name) in folders(&self.root)? {
            let state = folder.join("state");
            if self.copied(&name).is_none() || remainder(&state) {
                continue;
            }
            let mark = mark(&folder);
            let number = mark.as_ref().map(|mark| mark.number);
            let older = || {
                let version = name.strip_prefix(OLDER)?.split("-20").next()?;
                Some(if version == "0.7-or-older" { "0.7 or older".into() } else { shown(version, 20) })
            };
            let modified = || fs::metadata(&folder).ok()?.modified().ok()?.duration_since(UNIX_EPOCH).ok().map(|at| at.as_secs());
            let copied = Copied {
                made: mark.as_ref().map(|mark| mark.made).or_else(modified),
                server: mark.map(|mark| mark.server).or_else(older),
                backup: self.listed(name, &state, size(&folder)?),
            };
            match number {
                Some(number) => numbered.push((number, copied)),
                None => others.push(copied),
            }
        }
        numbered.sort_by_key(|(number, _)| std::cmp::Reverse(*number));
        others.sort_by_key(|one| std::cmp::Reverse(one.made));
        Ok(by_age(numbered.into_iter().map(|(_, copied)| copied).collect(), others))
    }

    /// The folder of a whole copy: only a name that is really there.
    pub(super) fn copied(&self, name: &str) -> Option<PathBuf> {
        let known = [AUTO, OLDER].iter().any(|start| name.starts_with(start)) && !name.ends_with(PARTIAL);
        let (folder, _) = folders(&self.root).ok()?.into_iter().find(|(_, there)| known && there == name)?;
        folder.join("state").is_dir().then_some(folder)
    }
}

/// One list of two, the newest first, in which each keeps its own order.
pub fn by_age(one: Vec<Copied>, other: Vec<Copied>) -> Vec<Copied> {
    let (mut one, mut other) = (one.into_iter().peekable(), other.into_iter().peekable());
    std::iter::from_fn(|| match (one.peek(), other.peek()) {
        (Some(a), Some(b)) if a.made < b.made => other.next(),
        (Some(_), _) => one.next(),
        _ => other.next(),
    })
    .collect()
}

/// The key files of the newest copy made here that has any: each with its name.
pub fn kept_keys(root: &Path) -> Vec<(PathBuf, String)> {
    let all = automatic(root).unwrap_or_default().into_iter().map(|(_, folder)| {
        let mut files = Vec::new();
        let _ = everything(&folder.join("keys"), "", 0, &mut files);
        files.into_iter().map(|(from, name)| (from, name.trim_start_matches('/').to_owned())).collect::<Vec<_>>()
    });
    all.into_iter().find(|files| !files.is_empty()).unwrap_or_default()
}

/// The folders in `root` itself, without links.
fn folders(root: &Path) -> io::Result<Vec<(PathBuf, String)>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() && let Ok(name) = entry.file_name().into_string() {
            found.push((entry.path(), name));
        }
    }
    Ok(found)
}

fn mark(folder: &Path) -> Option<Mark> {
    let mark: Mark = serde_json::from_slice(&fs::read(folder.join(MARK)).ok()?).ok()?;
    (folder.file_name()? == mark.folder.as_str() && mark.folder.starts_with(AUTO)).then_some(mark)
}

/// The copies that were made here and not touched by the player since, the newest first.
fn automatic(root: &Path) -> io::Result<Vec<(u64, PathBuf)>> {
    let mut all: Vec<_> = folders(root)?.into_iter().filter_map(|(folder, _)| Some((mark(&folder)?.number, folder))).collect();
    all.sort_by(|a, b| b.cmp(a));
    Ok(all)
}

/// Every file with its name in the copy, but the locks and what was never finished. What a link leads to is part of it.
fn everything(folder: &Path, name: &str, depth: usize, found: &mut Vec<(PathBuf, String)>) -> io::Result<()> {
    if depth > 8 {
        return Err(io::Error::other(format!("{} has too many folders inside one another", folder.display())));
    }
    let entries = match fs::read_dir(folder) {
        Err(error) if depth == 0 && error.kind() == io::ErrorKind::NotFound => return Ok(()),
        entries => entries.map_err(|error| named(folder, error))?,
    };
    for entry in entries {
        let path = entry?.path();
        let called = path.file_name().unwrap_or_default().to_string_lossy();
        if called.ends_with(".lock") || called.ends_with(".tmp") {
            continue;
        }
        let name = format!("{name}/{called}");
        if fs::metadata(&path).map_err(|error| named(&path, error))?.is_dir() {
            everything(&path, &name, depth + 1, found)?;
        } else {
            found.push((path, name));
        }
    }
    Ok(())
}

fn same(files: &[(PathBuf, String)], copy: &Path) -> bool {
    let mut there = Vec::new();
    let count = everything(copy, "", 0, &mut there).map(|()| there.len());
    // One more there: the mark.
    count.is_ok_and(|count| count == files.len() + 1)
        && files.iter().all(|(from, name)| matches!((fs::read(from), fs::read(copy.join(name))), (Ok(a), Ok(b)) if a == b))
}

fn copy(from: &Path, to: &Path) -> io::Result<()> {
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder)?;
    }
    let (mut source, mut file) = (File::open(from).map_err(|error| named(from, error))?, File::create_new(to)?);
    io::copy(&mut source, &mut file)?;
    // It says when the world was played.
    if let Ok(modified) = source.metadata().and_then(|about| about.modified()) {
        let _ = file.set_modified(modified);
    }
    file.sync_all()
}

/// It holds keys.
fn private(folder: &Path) -> io::Result<()> {
    let mut make = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut make, 0o700);
    make.create(folder)
}

/// `2026-12-27-061500`, UTC, as the server names its copies.
fn date(at: u64) -> String {
    let (days, second) = ((at / 86_400) as i64 + 719_468, at % 86_400);
    let (era, of_era) = (days / 146_097, days % 146_097);
    let year = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let day = of_year - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    let year = year + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}-{:02}{:02}{:02}", second / 3600, second / 60 % 60, second % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("savesync-copies-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("state/characters")).unwrap();
        fs::write(root.join("state/characters/1.json"), "1").unwrap();
        root
    }

    fn names(root: &Path) -> Vec<String> {
        let mut all: Vec<_> = folders(root).unwrap().into_iter().map(|(_, name)| name).filter(|name| name != "state").collect();
        all.sort();
        all
    }

    #[test]
    fn dates_are_written_as_the_server_writes_them() {
        assert_eq!([0, 951_782_400, 1_798_352_100].map(date), ["1970-01-01-000000", "2000-02-29-000000", "2026-12-27-061500"]);
    }

    #[test]
    fn a_copy_is_whole_and_only_our_own_old_ones_go() {
        let root = scratch("whole");
        let key = root.join("login.key");
        fs::write(&key, "secret").unwrap();
        let keys = [(key, "login/key".to_owned()), (root.join("missing"), "login/none".to_owned())];
        let keep = || World::keep_copy(&root, "0.7.3", &keys, 3, |_| None).unwrap().unwrap();
        let play = |text: &str| fs::write(root.join("state/characters/1.json"), text).unwrap();
        // Nobody's but the server's and the player's.
        for theirs in ["world-from-0.7-or-older-2026-01-01-000000", "auto-backup-mine", "auto-backup-2026-01-01-000000"] {
            fs::create_dir_all(root.join(theirs).join("state")).unwrap();
        }
        fs::create_dir_all(root.join("auto-backup-2026-01-01-000001.partial/state")).unwrap();
        fs::write(root.join("state/characters/1.json.trade-journal"), "half").unwrap();
        fs::write(root.join("state/characters/.osfr-gateway.lock"), "").unwrap();
        let first = keep();
        let read = |name: &str| fs::read_to_string(first.join(name)).ok();
        assert_eq!(read("state/characters/1.json").as_deref(), Some("1"));
        assert_eq!(read("state/characters/1.json.trade-journal").as_deref(), Some("half"));
        assert_eq!((read("keys/login/key").as_deref(), read("keys/login/none")), (Some("secret"), None));
        assert!(!first.join("state/characters/.osfr-gateway.lock").exists());
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&fs::metadata(&first).unwrap().permissions()) & 0o777, 0o700);
        assert_eq!(kept_keys(&root), [(first.join("keys/login/key"), "login/key".to_owned())]);
        assert_eq!((keep(), names(&root).len()), (first.clone(), 4), "the same world is not copied twice, and the cut off one is gone");
        // The player's copy of a copy has the mark of the other one.
        fs::create_dir_all(root.join("auto-backup-copy/state")).unwrap();
        fs::copy(first.join(MARK), root.join("auto-backup-copy").join(MARK)).unwrap();
        let mut made = Vec::new();
        for n in 2..6 {
            play(&n.to_string());
            made.push(keep());
        }
        assert!(!first.exists() && !made[0].exists() && made[1..].iter().all(|one| one.exists()));
        assert_eq!(names(&root).len(), 3 + 4, "{:?}", names(&root));
        fs::remove_dir_all(root).unwrap();
    }

    /// The copies before were made with the clock years ahead, and the new ones all in one second.
    #[test]
    fn the_newest_copies_stay_whatever_the_clock_says() {
        let root = scratch("clock");
        let keep = |text: &str| {
            fs::write(root.join("state/characters/1.json"), text).unwrap();
            World::keep_copy(&root, "", &[], 3, |_| None).unwrap().unwrap()
        };
        let ahead = ["a", "b", "c"].map(|text| {
            let copy = keep(text);
            let mut mark = mark(&copy).unwrap();
            mark.made += 100_000_000;
            fs::write(copy.join(MARK), serde_json::to_vec(&mark).unwrap()).unwrap();
            copy
        });
        let next = keep("d");
        let device = Device { name: String::new(), server: Version(0, 0, 0), login_key: [0; 32] };
        let world = World { root: root.clone(), device, check: None, content: root.join("content") };
        let listed: Vec<_> = world.copies().unwrap().into_iter().map(|one| root.join(one.backup.name)).collect();
        assert_eq!(listed, [next.clone(), ahead[2].clone(), ahead[1].clone()]);
        let [e, f, g] = ["e", "f", "g"].map(keep);
        let new = [next, e, f, g];
        assert_eq!(ahead.iter().chain(&new).map(|copy| copy.exists()).collect::<Vec<_>>(), [false, false, false, false, true, true, true]);
        assert_eq!(automatic(&root).unwrap().first().unwrap().1, new[3]);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn without_room_or_a_world_nothing_is_made() {
        let root = scratch("room");
        assert!(matches!(World::keep_copy(&root, "", &[], 3, |_| Some(5 << 20)), Err(Error::NoRoom(11))));
        assert!(names(&root).is_empty());
        fs::remove_dir_all(root.join("state")).unwrap();
        fs::remove_file(root.join("state.lock")).unwrap();
        assert!(World::keep_copy(&root, "", &[], 3, |_| None).unwrap().is_none());
        assert!(!root.join("state.lock").exists() && names(&root).is_empty());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_world_that_is_played_is_not_copied() {
        let root = scratch("played");
        let lock = File::create(root.join("state.lock")).unwrap();
        lock.try_lock().unwrap();
        assert!(matches!(World::keep_copy(&root, "", &[], 3, |_| None), Err(Error::Running)));
        assert!(names(&root).is_empty());
        drop(lock);
        fs::remove_dir_all(root).unwrap();
    }
}
