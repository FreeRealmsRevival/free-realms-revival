//! Saves of where a player stands, written behind the server's loop.
//!
//! Everybody waits while the loop waits for a disk, and most saves only hold a new position. Those
//! go to one writer thread here. Everything that matters (items, coins, quests, a change of zone,
//! leaving) is still written before the player is told of it.
//!
//! One rule keeps a file from going back in time: whoever reads or writes a character's file
//! through `game_store` first calls [`drop_waiting`] or [`write_waiting`], so no older position can
//! land on top of a newer save, and nobody reads a file that has a position still to come. A
//! position that waits is replaced by the next one of the same player, so a slow disk makes
//! positions rarer, never longer to catch up with.
use super::{Snapshot, save_now};
use std::collections::{HashMap, HashSet, VecDeque};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

static STATE: Mutex<Option<State>> = Mutex::new(None);
static CHANGED: Condvar = Condvar::new();
/// Any failure waits to be told; read for every player on every tick.
static FAILED: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
struct State {
    order: VecDeque<PathBuf>,
    waiting: HashMap<PathBuf, Snapshot>,
    writing: HashSet<PathBuf>,
    failed: HashMap<PathBuf, io::Error>,
    tally: Tally,
    slowest: Duration,
}

/// The writer's work since it was last asked about.
#[derive(Clone, Copy, Default)]
pub struct Tally {
    pub written: u64,
    pub total: Duration,
    pub longest: Duration,
    /// Players whose newest position is not written yet.
    pub waiting: usize,
}

fn lock() -> MutexGuard<'static, Option<State>> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Write `snapshot` soon. It must differ from the last save of this file in nothing that a player
/// may not lose in a crash. The caller asks [`take_failure`] later.
pub fn save_later(path: &Path, snapshot: Snapshot) -> io::Result<()> {
    let mut guard = lock();
    if guard.is_none() {
        std::thread::Builder::new().name("position saves".into()).spawn(write_all)?;
    }
    let state = guard.get_or_insert_default();
    if state.waiting.insert(path.to_owned(), snapshot).is_none() {
        state.order.push_back(path.to_owned());
    }
    drop(guard);
    CHANGED.notify_all();
    Ok(())
}

/// The error of a position save that failed since this was last asked, for the session to end on.
pub fn take_failure(path: &Path) -> Option<io::Error> {
    if !FAILED.load(Ordering::Acquire) {
        return None;
    }
    let mut guard = lock();
    let failed = &mut guard.as_mut()?.failed;
    let error = failed.remove(path);
    FAILED.store(!failed.is_empty(), Ordering::Release);
    error
}

pub fn take_tally() -> Tally {
    lock().as_mut().map_or_else(Tally::default, |state| Tally {
        waiting: state.waiting.len(),
        ..std::mem::take(&mut state.tally)
    })
}

/// The longest save since this was last asked, for the log of slow disks.
pub fn take_slowest() -> Duration {
    lock().as_mut().map_or(Duration::ZERO, |state| std::mem::take(&mut state.slowest))
}

/// Before a newer, complete save: drop the position that waits, once no thread writes the file.
/// A position that failed earlier is made good by that save.
pub(super) fn drop_waiting(path: &Path) {
    let mut guard = when_free(lock(), path);
    if let Some(state) = guard.as_mut() {
        state.take(path);
        state.failed.remove(path);
        FAILED.store(!state.failed.is_empty(), Ordering::Release);
    }
}

/// Before a read, or before anything that relies on the file staying as it is: write the position
/// that waits, on this thread.
pub(crate) fn write_waiting(path: &Path) -> io::Result<()> {
    let mut guard = when_free(lock(), path);
    let Some((state, snapshot)) = guard.as_mut().and_then(|state| state.take(path).map(|snapshot| (state, snapshot)))
    else {
        return Ok(());
    };
    state.writing.insert(path.to_owned());
    drop(guard);
    write(path, &snapshot)
}

fn when_free<'a>(mut guard: MutexGuard<'a, Option<State>>, path: &Path) -> MutexGuard<'a, Option<State>> {
    while guard.as_ref().is_some_and(|state| state.writing.contains(path)) {
        guard = CHANGED.wait(guard).unwrap_or_else(PoisonError::into_inner);
    }
    guard
}

/// Write a file that is marked in `writing`, and take the mark away whatever happens.
fn write(path: &Path, snapshot: &Snapshot) -> io::Result<()> {
    let saved = save_unwinding(path, snapshot);
    if let Some(state) = lock().as_mut() {
        state.writing.remove(path);
    }
    CHANGED.notify_all();
    saved
}

fn save_unwinding(path: &Path, snapshot: &Snapshot) -> io::Result<()> {
    std::panic::catch_unwind(|| save_now(path, snapshot))
        .unwrap_or_else(|_| Err(io::Error::other("the save failed inside")))
}

fn write_all() {
    loop {
        let mut guard = lock();
        let (path, snapshot) = loop {
            let next = guard.as_mut().and_then(|state| {
                // A file another thread writes at this moment has nothing waiting: it took it.
                let path = state.order.front().cloned()?;
                let snapshot = state.take(&path)?;
                state.writing.insert(path.clone());
                Some((path, snapshot))
            });
            if let Some(next) = next {
                break next;
            }
            guard = CHANGED.wait(guard).unwrap_or_else(PoisonError::into_inner);
        };
        drop(guard);
        let began = Instant::now();
        let saved = save_unwinding(&path, &snapshot);
        let took = began.elapsed();
        let mut guard = lock();
        let Some(state) = guard.as_mut() else { continue };
        state.tally.written += 1;
        state.tally.total += took;
        state.tally.longest = state.tally.longest.max(took);
        state.slowest = state.slowest.max(took);
        // Told before the file is free: a newer save that waits for it makes this failure good.
        state.writing.remove(&path);
        if let Err(error) = saved {
            state.failed.insert(path, error);
            FAILED.store(true, Ordering::Release);
        }
        drop(guard);
        CHANGED.notify_all();
    }
}

impl State {
    /// Every file in `order` is in `waiting` and the other way round.
    fn take(&mut self, path: &Path) -> Option<Snapshot> {
        let snapshot = self.waiting.remove(path)?;
        self.order.retain(|other| other != path);
        Some(snapshot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character_store::CharacterState;
    use crate::game_store::{read_snapshot, save};

    fn at(x: f32) -> Snapshot {
        Snapshot {
            character: CharacterState { guid: 7, zone_id: 1, position: [x, 0.0, 0.0], rotation: [0.0; 3] },
            gameplay: None,
            pets: None,
        }
    }

    /// Whatever the writer is doing at that moment.
    #[test]
    fn a_waiting_position_is_read_back_and_never_lands_on_a_newer_save() {
        let dir = std::env::temp_dir().join(format!("osfr-position-saves-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (path, other) = (dir.join("7.json"), dir.join("8.json"));
        let x = |path: &Path| read_snapshot(path).unwrap().character.position[0];
        save(&path, &at(0.0)).unwrap();
        for round in 1..40 {
            let round = round as f32;
            save_later(&other, at(round)).unwrap();
            save_later(&path, at(round)).unwrap();
            assert_eq!(x(&path), round, "a reader gets the position that waited");
            save_later(&path, at(round + 0.25)).unwrap();
            save(&path, &at(round + 0.5)).unwrap();
            assert_eq!(x(&other), round, "the writer or this read has written it");
            assert_eq!(x(&path), round + 0.5, "the older position came after the newer save");
        }
        std::fs::remove_dir_all(&dir).unwrap();

        // The folder is gone, so this one fails; the session asks until it knows.
        save_later(&path, at(1.0)).unwrap();
        let began = Instant::now();
        let error = loop {
            if let Some(error) = take_failure(&path) {
                break error;
            }
            assert!(began.elapsed() < Duration::from_secs(20), "the failure was not told");
            std::thread::sleep(Duration::from_millis(1));
        };
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
        assert!(take_failure(&path).is_none(), "told once");
    }
}
