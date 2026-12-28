//! Several game servers on one world (`osfr_tools::playing`): what a copy does before it touches a character's
//! files and after it is done with them. A server that is alone passes through here and nothing happens.
use super::*;
use osfr_tools::places::Report;
use osfr_tools::playing::{self, Entered};
use std::time::SystemTime;

pub(super) const ELSEWHERE: &str = "that character is in another copy of this world; try again when they have left";
/// (R) How often a copy looks who plays in the others and whether the clubs have changed, and tries again to write what
/// it could not write when a player left. Until that is done the player cannot go to another copy.
const EVERY: Duration = Duration::from_secs(5);
/// (R) A journal is written in milliseconds. An older half of one is from a server that was killed.
const WRITING: Duration = Duration::from_secs(60);

#[derive(Default)]
pub(super) struct Round {
    last: Option<Instant>,
    /// The clubs' file as it was read last.
    clubs: Option<SystemTime>,
}

/// This process is copy `number`: the shared lease of the folder, and from now on the locks of characters.
pub(super) fn join(options: &Options, number: u32) -> Result<Vec<fs::File>, Box<dyn std::error::Error>> {
    let leases = osfr_tools::save_lease::take_with_copies(&options.state)
        .map_err(|error| format!("gateway save lease: {error}"))?;
    playing::share(&options.state, number).map_err(|error| format!("gateway copy: {error}"))?;
    event(json!({"event":"copy_of_a_shared_world","copy":number}));
    Ok(leases)
}

/// Somebody comes in to play. Nothing of the character may have been read before.
pub(super) fn enter(options: &Options, world: &mut SharedWorld, account: u64, guid: u64) -> io::Result<Entered> {
    let entered = playing::enter(account, guid)?;
    if playing::shared() {
        forget(&mut world.social, &mut world.chat_settings, guid);
        if !world.trade_recovery.contains_key(&guid) {
            settle(options, guid)?;
        }
        // Not before: without this lock another copy could play the character while an old position still waits here.
        playing::give_up(guid);
    }
    Ok(entered)
}

/// To change the files of a character who is not in this copy.
pub(super) fn borrow(options: &Options, world: &SharedWorld, guid: u64) -> io::Result<Entered> {
    let entered = playing::borrow(guid)?;
    if playing::shared() {
        if world.trade_recovery.contains_key(&guid) {
            // This copy finishes it itself (`tick`), once neither of the two plays.
            return Err(io::Error::other("a trade is still being finished"));
        }
        settle(options, guid)?;
    }
    Ok(entered)
}

/// A copy that was killed may have left a claim or a trade half done, which a server that is alone finishes when it
/// starts. The others do not start again, so it is finished before anybody uses the character.
fn settle(options: &Options, guid: u64) -> io::Result<()> {
    if let Some(accounts) = &options.account_store {
        osfr_tools::gifts::claim::recover(accounts, |guid| character_state_path(&options.state, guid)).inspect_err(claim_unreadable)?;
    }
    let saves = character_state_path(&options.state, guid);
    let Some(directory) = saves.parent() else { return Ok(()) };
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        if !journal_sides(&path).is_some_and(|sides| sides.contains(&guid)) {
            continue;
        }
        let _sides = claim_journal(&path)?.ok_or_else(|| io::Error::other("a trade is still being finished"))?;
        finish_trade_journal(&path, &read_trade_journal(&path)?)?;
        event(json!({"event":"trade_journal_recovered","sides":2}));
    }
    Ok(())
}

/// It is one file for everybody: nobody gets into any world, and no world starts, until the host has done something. Told
/// once a minute at most, however many try to join.
pub(super) fn claim_unreadable(error: &io::Error) {
    static TOLD: Mutex<Option<Instant>> = Mutex::new(None);
    let mut told = TOLD.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if told.is_none_or(|at| at.elapsed() >= Duration::from_secs(60)) {
        *told = Some(Instant::now());
        event(json!({"event":"claim_journal_unreadable","reason":error.to_string()}));
    }
}

/// The two characters in the name of a trade's journal.
fn journal_sides(path: &Path) -> Option<[u64; 2]> {
    let name = path.file_name()?.to_str()?.strip_prefix("trade-")?.strip_suffix(TRADE_JOURNAL_EXTENSION)?;
    let mut parts = name.strip_suffix('.')?.rsplit('-').map(str::parse);
    let (second, first) = (parts.next()?.ok()?, parts.next()?.ok()?);
    Some([first, second])
}

/// The right to finish a trade. `None` when the copy that made it has the characters, or has just finished it.
pub(super) fn claim_journal(path: &Path) -> io::Result<Option<Vec<(u64, Entered)>>> {
    if !playing::shared() {
        return Ok(Some(Vec::new()));
    }
    let sides = journal_sides(path).ok_or_else(|| invalid_io("a trade journal with a strange name"))?;
    let claimed: io::Result<Vec<_>> = sides.into_iter().map(|guid| Ok((guid, playing::borrow(guid)?))).collect();
    match claimed {
        Ok(claimed) => Ok(path.exists().then_some(claimed)),
        Err(error) if error.kind() == io::ErrorKind::WouldBlock => Ok(None),
        Err(error) => Err(error),
    }
}

pub(super) fn being_written(path: &Path) -> bool {
    let age = || fs::metadata(path).and_then(|found| found.modified()).ok()?.elapsed().ok();
    playing::shared() && age().is_some_and(|age| age < WRITING)
}

/// The end of [`enter`], after the last save. What could not be written keeps the character here.
pub(super) fn left(world: &mut SharedWorld, options: &Options, session: &mut Session) {
    let Some((guid, entered)) = session.playing.take().filter(|_| playing::shared()) else { return };
    let path = character_state_path(&options.state, guid);
    if world.pending_placements.contains_key(&path) || world.trade_recovery.contains_key(&guid) {
        return playing::keep(guid, entered);
    }
    if world.unsaved.contains(&path) {
        // Reading writes a position that still waits, so that none comes after the next copy's saves.
        let _ = osfr_tools::game_store::read_snapshot(&path);
    }
    forget(&mut world.social, &mut world.chat_settings, guid);
}

/// What this copy has read of a character's own files and would keep after they left. Another copy changes them.
fn forget(social: &mut SocialService, chat: &mut social_chat::ChatSettingsBook, guid: u64) {
    social.forget(guid);
    chat.forget(guid);
}

/// Another copy may have the character from now on.
pub(super) fn give_up(social: &mut SocialService, chat: &mut social_chat::ChatSettingsBook, guid: u64) {
    if playing::shared() {
        forget(social, chat, guid);
        playing::give_up(guid);
    }
}

/// Before each step: give back what the last one borrowed, and try again what could not be written.
pub(super) fn tick(server: &mut Server) {
    if !playing::shared() {
        return;
    }
    for (guid, entered) in playing::lent() {
        server.world.social.forget(guid);
        drop(entered);
    }
    if server.copy.last.is_some_and(|last| last.elapsed() < EVERY) {
        return;
    }
    server.copy.last = Some(Instant::now());
    look_around(server);
    let world = &mut server.world;
    if !world.pending_placements.is_empty() {
        world.pending_placements.retain(|path, pose| {
            let waits = retry_placement(path, pose).is_err();
            if !waits && !world.trade_recovery.contains_key(&pose.guid) {
                give_up(&mut world.social, &mut world.chat_settings, pose.guid);
            }
            waits
        });
    }
    for journal in world.trade_recovery.values().cloned().collect::<BTreeSet<_>>() {
        // It says no while one of the two still plays, or the disk is still broken.
        let _ = finish_waiting_trade(world, &journal);
    }
}

/// Friends in the other copies are shown as online, and the clubs are those that the first copy has saved.
fn look_around(server: &mut Server) {
    let world = &mut server.world;
    let mut news = Vec::new();
    if world.guilds.read_again(&mut server.copy.clubs) {
        news.extend(world.sync_guild_tags());
    }
    if let Some(accounts) = &server.options.account_store {
        let now = osfr_tools::moderation::unix_now();
        let others = Report::others(accounts, playing::number(), now);
        let characters = others.into_iter().flat_map(|(_, report)| report.characters).collect();
        let told = world.social.set_elsewhere(characters).unwrap_or_default();
        news.extend(told.into_iter().filter_map(|message| world.social_delivery(message)));
    }
    for delivery in news {
        let session = world.session_keys.get(&delivery.recipient).and_then(|key| server.sessions.get_mut(key));
        if let Some(session) = session
            && let Err(error) = session.queue(&delivery.bytes)
        {
            session.fail(save_failure::keepable(error));
        }
    }
}

/// After `friends_routing` has looked for the character's list and could not borrow it.
pub(super) fn is_elsewhere(world: &SharedWorld, target: &SocialIdentity) -> bool {
    world.social.profile(target.character_guid).is_none()
}

/// Only a friend is told that somebody plays, and where.
pub(super) fn elsewhere(world: &SharedWorld, session: &Session, target: &SocialIdentity) -> Vec<Delivery> {
    let name = target.name.display();
    let friend = world.social.profile(session.character_guid).is_some_and(|mine| mine.friends.contains_key(&target.character_guid));
    let there = others(world).into_iter().find(|(_, report)| report.characters.contains(&target.character_guid)).filter(|_| friend);
    let line = match there {
        Some((copy, _)) => format!("{name} is in world {copy} of this server right now. Try again later, or when you are in the same one."),
        None => format!("That did not reach {name}. Try again later."),
    };
    vec![Delivery { recipient: session.id, bytes: wrap_application(&osfr_tools::chat::system(&line)) }]
}

/// Staff send somebody out who plays in another copy. False when the account is in none.
pub(super) fn send_out(world: &SharedWorld, account: u64) -> bool {
    let Some(Ok(accounts)) = world.friend_store.as_ref().map(|store| AccountStore::load_shared(store.accounts())) else { return false };
    let plays = |guid: &u64| accounts.character(*guid).is_some_and(|record| record.owner_account_id == account);
    // Not `here`: staff take no place, but can be sent out like everybody.
    let there = others(world).into_iter().find(|(_, report)| report.characters.iter().any(plays));
    there.is_some_and(|(copy, _)| playing::send_out(copy, account).is_ok())
}

fn others(world: &SharedWorld) -> Vec<(u32, Report)> {
    let store = world.friend_store.as_ref().filter(|_| playing::shared());
    store.map(|store| Report::others(store.accounts(), playing::number(), osfr_tools::moderation::unix_now())).unwrap_or_default()
}
