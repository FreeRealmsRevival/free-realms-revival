//! The right to cheat, lent to the player of a solo world while it runs on this device.
//!
//! The server lets an admin account use its staff commands and asks the account store at every message, so the
//! right is given and taken while the world runs. It is only lent: what everybody was before stands in a note
//! beside `state`, and all of it is put back before the world stops, is copied or is moved. So the
//! device's switch makes nobody an admin on a server that hosts this world later, for others too.
use osfr_tools::account_store::{AccountRole, AccountStore, AccountStoreLock};
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
};

/// Beside `state`, so that it is no part of the save.
const NOTE: &str = "cheats-lent.json";
const ACCOUNTS: &str = "identity.accounts.json";

type Roles = BTreeMap<u64, AccountRole>;

fn note(state: &Path) -> PathBuf {
    state.with_file_name(NOTE)
}

/// What everybody was before. Of a note that cannot be read nobody is anything but a player.
fn before(state: &Path) -> io::Result<Option<Roles>> {
    match fs::read(note(state)) {
        Ok(text) => Ok(Some(serde_json::from_slice(&text).unwrap_or_default())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// Only for the holder of a running solo server. An account that is an admin by itself, as on the PC the world
/// came from, stays one: that is the world's own and nothing of it is lent.
pub(crate) fn lend(state: &Path, account: u64) -> io::Result<()> {
    let accounts = state.join(ACCOUNTS);
    let _lock = AccountStoreLock::acquire(&accounts)?;
    let mut store = AccountStore::load(&accounts)?;
    if store.account_role(account) == Some(AccountRole::Admin) {
        return Ok(());
    }
    // One that is there already is from before, and has the last word.
    if before(state)?.is_none() {
        let roles: Roles = store.account_ids().filter_map(|id| Some((id, store.account_role(id)?))).collect();
        crate::solo::write_private(&note(state), &serde_json::to_vec(&roles)?).map_err(io::Error::other)?;
    }
    store.set_account_role_offline(account, AccountRole::Admin)?;
    store.save(&accounts)
}

pub(crate) fn lent(state: &Path) -> bool {
    note(state).exists()
}

/// Everybody is again what they were. Nothing happens if nothing was lent. The world is this device's: it runs here,
/// or nothing uses it.
pub(crate) fn take_back(state: &Path) -> io::Result<()> {
    take_back_with(state, AccountStoreLock::acquire)
}

/// The same, with the caller's way to the lock of the accounts.
pub(crate) fn take_back_with(state: &Path, lock: impl FnOnce(&Path) -> io::Result<AccountStoreLock>) -> io::Result<()> {
    let Some(roles) = before(state)? else { return Ok(()) };
    let accounts = state.join(ACCOUNTS);
    if accounts.is_file() {
        let _lock = lock(&accounts)?;
        match put_back(&accounts, &roles) {
            // Nobody can play or move that, so there is no right in it.
            Err(error) if error.kind() == io::ErrorKind::InvalidData => log::warn!("the roles stay: {error}"),
            done => done?,
        }
    }
    fs::remove_file(note(state))
}

/// The same in a copy of the world, which goes on with the right meanwhile.
pub(crate) fn clean_copy(state: &Path, copy: &Path) -> io::Result<()> {
    before(state)?.map_or(Ok(()), |roles| put_back(&copy.join(ACCOUNTS), &roles))
}

/// Whoever is new since then is a player.
fn put_back(accounts: &Path, roles: &Roles) -> io::Result<()> {
    let mut store = AccountStore::load(accounts)?;
    let ids: Vec<u64> = store.account_ids().collect();
    let mut changed = false;
    for id in ids {
        let role = roles.get(&id).copied().unwrap_or(AccountRole::Player);
        if store.account_role(id) != Some(role) {
            store.set_account_role_offline(id, role)?;
            changed = true;
        }
    }
    if changed { store.save(accounts) } else { Ok(()) }
}
