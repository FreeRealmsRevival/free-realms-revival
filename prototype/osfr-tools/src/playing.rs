//! One lock for each character, for game servers that share one world ("copies").
//!
//! A game server that is alone holds the whole folder of saves (`save_lease::take`) and needs nothing
//! here: then every call answers yes, and nothing is made on the disk. With copies (`--copy`), nobody
//! reads a character to change it, or writes it, without its lock. The system holds the locks for an
//! open file, so a server that dies gives them up at once and none can be left behind.
//!
//! The files lie in `state.playing/`, beside the folder of saves and never in it: a new file in there
//! would look like progress of the world. They are empty and stay where they are, since a lock on a
//! file that somebody deletes holds nobody off.
//!
//! Order, after the locks in `save_lease.rs`: account, character, then the gift lock ([`gift_lock`]).
//! Everybody asks for the first two and goes without if they are taken; only the last is waited for without a limit.
use crate::save_moves::{beside, open_lock};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, OnceLock, PoisonError},
    time::{Duration, Instant},
};

/// (R) More than any one computer needs.
pub const MOST_COPIES: u32 = 16;
const FOLDER: &str = "playing";
/// (R) Who comes in waits so long for both locks together: another copy may just be changing the friends list. Who
/// wants to change a character from outside does not wait, since everybody in this copy would wait too.
const MOMENT: Duration = Duration::from_millis(150);
/// (R) For a file that copies write whole. Longer, since a row that is not written is lost; only a server that hangs
/// holds one so long.
const FILE_MOMENT: Duration = Duration::from_millis(200);
/// (R) Who waits longer than this for the gift lock says so in a file ([`waits`]).
const LONG_WAIT: Duration = Duration::from_secs(1);

static LOCKS: OnceLock<Locks> = OnceLock::new();

/// The character, or its account, is in another copy or is being changed there.
#[derive(Debug)]
pub struct Elsewhere;

impl std::fmt::Display for Elsewhere {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("the character is in another copy of this world")
    }
}

impl std::error::Error for Elsewhere {}

struct Locks {
    folder: PathBuf,
    /// Each with how often this server uses it: a player who comes in while somebody changes his friends list.
    held: Mutex<BTreeMap<String, (File, usize)>>,
    /// Characters whose files are in the memory for one step of the server, and are saved in it.
    lent: Mutex<Vec<(u64, Entered)>>,
    /// Characters who left, but whose last save or trade is not written yet.
    kept: Mutex<BTreeMap<u64, Entered>>,
    gifts: File,
    number: u32,
    /// Two servers cannot be the same copy.
    _number: File,
}

/// False when somebody else still has it at the end.
fn lock_until(file: &File, until: Instant) -> io::Result<bool> {
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(true),
            Err(fs::TryLockError::WouldBlock) if Instant::now() < until => std::thread::sleep(Duration::from_millis(5)),
            Err(fs::TryLockError::WouldBlock) => return Ok(false),
            Err(fs::TryLockError::Error(error)) => return Err(error),
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Locks {
    fn open(state: &Path, number: u32) -> io::Result<Self> {
        let folder = state.parent().filter(|folder| folder.file_name().is_some());
        let folder = beside(folder.ok_or_else(|| io::Error::other("the saves need a folder of their own"))?, FOLDER);
        fs::create_dir_all(&folder)?;
        let own = Self::file(&folder, &format!("copy-{number}"))?;
        own.try_lock().map_err(|_| io::Error::new(io::ErrorKind::WouldBlock, format!("copy {number} runs already")))?;
        Ok(Self { gifts: Self::file(&folder, "gifts")?, held: Mutex::default(), lent: Mutex::default(), kept: Mutex::default(), number, _number: own, folder })
    }

    fn file(folder: &Path, name: &str) -> io::Result<File> {
        open_lock(&folder.join(name))?.ok_or_else(|| io::Error::new(io::ErrorKind::PermissionDenied, format!("the lock {name} cannot be made")))
    }

    fn claim(&self, name: &str, until: Instant) -> io::Result<()> {
        let mut held = lock(&self.held);
        if let Some((_, uses)) = held.get_mut(name) {
            *uses += 1;
            return Ok(());
        }
        let file = Self::file(&self.folder, name)?;
        if !lock_until(&file, until)? {
            return Err(io::Error::new(io::ErrorKind::WouldBlock, Elsewhere));
        }
        held.insert(name.to_owned(), (file, 1));
        Ok(())
    }

    fn enter(&'static self, names: &[String], wait: Duration) -> io::Result<Entered> {
        let mut entered = Entered { locks: Some(self), names: Vec::new() };
        let until = Instant::now() + wait;
        for name in names {
            self.claim(name, until)?;
            entered.names.push(name.clone());
        }
        Ok(entered)
    }
}

/// Holds its locks until it is dropped.
#[must_use]
#[derive(Default)]
pub struct Entered {
    locks: Option<&'static Locks>,
    names: Vec<String>,
}

impl Drop for Entered {
    fn drop(&mut self) {
        if let Some(locks) = self.locks {
            let mut held = lock(&locks.held);
            for name in &self.names {
                if held.get_mut(name).is_some_and(|(_, uses)| { *uses -= 1; *uses == 0 }) {
                    held.remove(name);
                }
            }
        }
    }
}

/// From now on this process is copy `number` of the world with this configured save. The caller holds
/// `save_lease::take_with_copies`.
pub fn share(state: &Path, number: u32) -> io::Result<()> {
    let locks = Locks::open(state, number)?;
    let _ = fs::remove_file(waiting(&locks.folder, number)); // Of one that was killed while it waited.
    LOCKS.set(locks).map_err(|_| io::Error::other("this server is a copy already"))?;
    sent_out(); // Asked of the one before.
    Ok(())
}

/// Whether other game servers may be using this world.
pub fn shared() -> bool {
    LOCKS.get().is_some()
}

/// The first copy, and a server that is alone, keep what the world has once and nobody else may write: clubs, and the
/// goals and events of the realm.
pub fn is_first() -> bool {
    number() <= 1
}

/// For the files a host builds the world with: people, marks, coins and texts. The first copy alone changes them; the
/// others read them again.
pub fn may_build() -> io::Result<()> {
    if is_first() {
        return Ok(());
    }
    Err(io::Error::new(io::ErrorKind::PermissionDenied, "only world 1 can change this"))
}

/// Which copy this is; 1 for a server that is alone.
pub fn number() -> u32 {
    LOCKS.get().map_or(1, |locks| locks.number)
}

/// A file that copies read, change and write whole: hold this meanwhile. Every holder has it for milliseconds; after
/// [`FILE_MOMENT`] this is an error, so that a server that hangs does not stop the others. The caller lets only one
/// thread of this process ask for `name` at a time.
pub fn alone(name: &str) -> io::Result<Option<File>> {
    let Some(locks) = LOCKS.get() else { return Ok(None) };
    let file = Locks::file(&locks.folder, name)?;
    if !lock_until(&file, Instant::now() + FILE_MOMENT)? {
        return Err(io::Error::new(io::ErrorKind::WouldBlock, format!("another world has not let go of the {name}")));
    }
    Ok(Some(file))
}

/// A ticket is good for the copy that the login server chose: each remembers only the tickets it has seen itself.
pub fn ticket_key(key: Vec<u8>, copy: u32) -> Vec<u8> {
    use sha2::{Digest, Sha256};
    if copy <= 1 {
        return key;
    }
    Sha256::new().chain_update(b"copy").chain_update(copy.to_le_bytes()).chain_update(key).finalize().to_vec()
}

/// Asks another copy to end the sessions of an account: a file that it takes away when it has done so.
pub fn send_out(copy: u32, account: u64) -> io::Result<()> {
    LOCKS.get().map_or(Ok(()), |locks| File::create(locks.folder.join(format!("out-{copy}-{account}"))).map(drop))
}

/// The accounts that others have asked this copy to send out since the last call.
pub fn sent_out() -> Vec<u64> {
    let Some(locks) = LOCKS.get() else { return Vec::new() };
    let mine = format!("out-{}-", locks.number);
    let files = fs::read_dir(&locks.folder).into_iter().flatten().flatten();
    let asked = files.filter_map(|file| Some((file.file_name().to_str()?.strip_prefix(&mine)?.parse().ok()?, file.path())));
    asked.filter(|(_, path)| fs::remove_file(path).is_ok()).map(|(account, _)| account).collect()
}

/// Characters who left, but can only come back to this copy ([`keep`]).
pub fn kept() -> std::collections::BTreeSet<u64> {
    LOCKS.get().map_or_else(Default::default, |locks| lock(&locks.kept).keys().copied().collect())
}

/// For somebody who comes in to play: nobody of this account is in any other copy meanwhile. What this copy kept of
/// the character stays kept: the caller calls [`give_up`] once it really has it.
pub fn enter(account: u64, character: u64) -> io::Result<Entered> {
    let Some(locks) = LOCKS.get() else { return Ok(Entered::default()) };
    locks.enter(&[format!("account-{account}"), character.to_string()], MOMENT)
}

/// To change a character who is not in. [`Elsewhere`] when another copy has it.
pub fn borrow(character: u64) -> io::Result<Entered> {
    LOCKS.get().map_or_else(|| Ok(Entered::default()), |locks| locks.enter(&[character.to_string()], Duration::ZERO))
}

/// [`borrow`] until the server calls [`lent`], which it does before its next step.
pub fn lend(character: u64) -> io::Result<()> {
    let entered = borrow(character)?;
    if let Some(locks) = LOCKS.get() {
        lock(&locks.lent).push((character, entered));
    }
    Ok(())
}

/// What was lent since the last call. The caller forgets what it has in memory of each, then drops the lock.
pub fn lent() -> Vec<(u64, Entered)> {
    LOCKS.get().map_or_else(Vec::new, |locks| std::mem::take(&mut *lock(&locks.lent)))
}

/// The character has left, but something of it is still to be written: no other copy may have it before
/// [`give_up`], or before it comes back here.
pub fn keep(character: u64, entered: Entered) {
    if let Some(locks) = LOCKS.get() {
        let before = lock(&locks.kept).insert(character, entered);
        drop(before);
    }
}

pub fn give_up(character: u64) {
    if let Some(locks) = LOCKS.get() {
        let kept = lock(&locks.kept).remove(&character);
        drop(kept);
    }
}

/// Between the copies, what a lock inside the process does for gifts, mail and claims.
pub(crate) struct GiftLock(Option<&'static File>);

impl Drop for GiftLock {
    fn drop(&mut self) {
        if let Some(file) = self.0 {
            // It cannot fail for a lock that is held; the end of the process frees it in any case.
            let _ = file.unlock();
        }
    }
}

fn waiting(folder: &Path, copy: u32) -> PathBuf {
    folder.join(format!("waits-{copy}"))
}

/// Whether this copy has been waiting for the gift lock, so that another one hangs and not this one. For the program
/// that looks after the copies; `saves` is their folder of saves.
pub fn waits(saves: &Path, copy: u32) -> bool {
    waiting(&beside(saves, FOLDER), copy).exists()
}

/// Waits: every holder has it for milliseconds, and a gift cannot be half given. A server that hangs with it stops the
/// others until `freerealms-server` ends it. The caller holds the lock inside the process.
pub(crate) fn gift_lock() -> GiftLock {
    let Some(locks) = LOCKS.get() else { return GiftLock(None) };
    if !matches!(lock_until(&locks.gifts, Instant::now() + LONG_WAIT), Ok(true)) {
        let note = waiting(&locks.folder, locks.number);
        let _ = File::create(&note);
        // An interrupted wait starts again. Nobody goes on without the lock.
        while locks.gifts.lock().is_err() {
            std::thread::sleep(Duration::from_millis(5));
        }
        let _ = fs::remove_file(note);
    }
    GiftLock(Some(&locks.gifts))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two servers on one world, as two `Locks`: the system tells open files apart, not processes.
    #[test]
    fn a_character_and_its_account_are_in_one_copy_at_a_time() {
        let root = std::env::temp_dir().join(format!("osfr-playing-{}", std::process::id()));
        let state = root.join("state/character.json");
        let open = |number| Locks::open(&state, number);
        let one: &'static Locks = Box::leak(Box::new(open(1).unwrap()));
        let two: &'static Locks = Box::leak(Box::new(open(2).unwrap()));
        assert!(open(2).is_err(), "two servers with one number");
        let names = |account: u64, character: u64| [format!("account-{account}"), character.to_string()];
        let playing = one.enter(&names(7, 70), Duration::ZERO).unwrap();
        let refused = two.enter(&names(7, 71), Duration::ZERO).err().unwrap();
        assert!(refused.get_ref().is_some_and(|inner| inner.is::<Elsewhere>()), "another character of the account");
        assert!(two.enter(&["70".into()], Duration::ZERO).is_err(), "nobody changes it from outside");
        assert!(two.enter(&["71".into()], Duration::ZERO).is_ok(), "a refused login leaves no lock behind");
        // The server that has it may change it on the side, and keeps it afterwards.
        drop(one.enter(&["70".into()], Duration::ZERO).unwrap());
        assert!(two.enter(&["70".into()], Duration::ZERO).is_err());
        drop(playing);
        assert!(two.enter(&names(7, 70), Duration::ZERO).is_ok());
        assert!(!root.join("state").exists(), "nothing in the folder of saves");
        fs::remove_dir_all(root).unwrap();
    }
}
