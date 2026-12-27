//! What a player is told when the server ends their visit: the host closes the world, a kick, a ban.
//! The client has its own box for it, which also takes the player out of the world (its dispatcher
//! 009471a0, case 81, then 00904560 and the popup 009025a0). Without it the world stands still.
use super::*;
use osfr_tools::account_store::AccountStore;
use osfr_tools::moderation::unix_now;

/// How long a farewell is resent after the session has ended (R): one lost datagram must not leave the
/// client in a frozen world. A client that was behind has to acknowledge the earlier packets first.
const PARTING_MS: u64 = 1_000;

/// How long a kick waits for a client that is still loading (R). Its box needs the world (00904560 returns
/// when byte +0x8e is 0), so a farewell sent before that would leave the player at the loading screen.
const LOADING: Duration = Duration::from_secs(30);

impl Session {
    /// Whether a kick or a ban can end this visit now.
    pub(super) fn may_part(&mut self) -> bool {
        let since = *self.kick_waits.get_or_insert_with(Instant::now);
        self.gateway.is_world_loaded() || since.elapsed() > LOADING
    }

    #[cfg(test)]
    pub(crate) fn waited_for_loading(&mut self) {
        self.kick_waits = Instant::now().checked_sub(LOADING * 2);
    }
}

/// PacketClientKickedFromServer (81), reader 008e4d10: one string, a locale key or the words themselves.
/// The box says "You have been kicked from the server for the following reason:" (locale 1732668761) before them.
fn kicked_from_server(text: &str) -> Vec<u8> {
    let mut packet = vec![81, 0];
    packet.extend((text.len() as u32).to_le_bytes());
    packet.extend(text.as_bytes());
    packet
}

fn closed(saved: bool) -> &'static str {
    if saved {
        "The host closed this world. Your progress is saved."
    } else {
        "The host closed this world. Your last few actions couldn't be saved."
    }
}

/// `banned_until` only while a ban is in force. The launcher counts the time in the same steps.
fn removed(banned_until: Option<u64>, now: u64) -> String {
    let Some(until) = banned_until else {
        return "The host removed you.".into();
    };
    let minutes = until.saturating_sub(now).div_ceil(60).max(1);
    let (count, unit) = match minutes {
        0..120 => (minutes, "minute"),
        120..2880 => (minutes.div_ceil(60), "hour"),
        2880..5_256_000 => (minutes.div_ceil(1440), "day"),
        _ => return "The host banned you permanently.".into(), // (R) ten years
    };
    format!("The host banned you for {count} {unit}{}.", if count == 1 { "" } else { "s" })
}

impl Server {
    /// End a visit because the server stops, and tell the player whether the character is on disk.
    pub(super) fn end_closed(&mut self, key: SessionKey, session: Session) {
        let guid = session.character_guid;
        let ours = self.world.active_sessions.get(&guid).is_none_or(|owner| *owner == session.id);
        let session = self.end_session(key, session, "server_shutdown");
        let saved = ours && session.fault.is_none() && !self.world.trade_recovery.contains_key(&guid);
        self.part(session, closed(saved), u64::MAX); // Its second starts in `finish_parting`, after everybody's save.
    }

    /// End a visit because of a kick or a ban. The account store already holds the ban.
    pub(super) fn end_removed(&mut self, key: SessionKey, session: Session) {
        let now = unix_now();
        let until = self.options.account_store.as_deref()
            .and_then(|path| AccountStore::load(path).ok())
            .map(|store| store.sanctions(session.account_guid))
            .filter(|sanctions| sanctions.banned(now))
            .and_then(|sanctions| sanctions.banned_until);
        let session = self.end_session(key, session, "moderation");
        let resent = self.start.elapsed().as_millis() as u64 + PARTING_MS;
        self.part(session, &removed(until, now), resent);
    }

    fn part(&mut self, mut session: Session, text: &str, until: u64) {
        if session.selected_character
            && session.queue_shared_message(&wrap_application(&kicked_from_server(text))).is_ok()
        {
            self.parting.push((until, session));
            self.flush_parting();
        }
    }

    pub(super) fn flush_parting(&mut self) {
        let now_ms = self.start.elapsed().as_millis() as u64;
        let socket = &self.socket;
        self.parting.retain_mut(|(until, session)| {
            now_ms < *until && !session.sender.is_idle() && session.flush(socket, now_ms).is_ok()
        });
    }

    /// Takes the acknowledgements of a client that is being told goodbye; nothing else it sends counts any more.
    pub(super) fn parting_answers(&mut self, peer: SocketAddr, wire: &[u8]) -> bool {
        let Some((_, session)) = self.parting.iter_mut().find(|(_, session)| session.peer == peer) else {
            return false;
        };
        for packet in decode_controls(&session.codec, wire).unwrap_or_default() {
            if matches!(packet.opcode, CUMULATIVE_ACK | SELECTIVE_ACK) {
                let _ = session.sender.acknowledge(&packet); // An old or a damaged one changes nothing.
            }
        }
        true
    }

    /// The server stops after this: finish the farewells first.
    pub(super) fn finish_parting(&mut self) {
        let mut buffer = [0; 65_535];
        let resent = self.start.elapsed().as_millis() as u64 + PARTING_MS;
        self.parting.iter_mut().for_each(|(until, _)| *until = resent);
        while !self.parting.is_empty() {
            std::thread::sleep(Duration::from_millis(20));
            for _ in 0..tick_stats::INPUT_BATCH {
                let Ok(Some((length, peer))) = tick_stats::recv_datagram(&self.socket, &mut buffer, false) else { break };
                self.parting_answers(peer, &buffer[..length]);
            }
            self.flush_parting();
        }
    }
}

#[test]
fn the_words_fit_what_happened() {
    assert_eq!(kicked_from_server("ab"), [81, 0, 2, 0, 0, 0, b'a', b'b']);
    assert!(closed(true).ends_with("Your progress is saved."));
    assert!(!closed(false).contains("is saved"));
    let ban = |seconds: u64| removed(Some(1_000 + seconds), 1_000);
    assert_eq!(removed(None, 1_000), "The host removed you.");
    assert_eq!(ban(20), "The host banned you for 1 minute.");
    assert_eq!(ban(3_600), "The host banned you for 60 minutes.");
    assert_eq!(ban(86_400), "The host banned you for 24 hours.");
    assert_eq!(removed(Some(u64::MAX), 1_000), "The host banned you permanently.");
}
