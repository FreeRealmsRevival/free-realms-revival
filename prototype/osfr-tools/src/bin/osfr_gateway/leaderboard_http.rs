//! High Scores over the card game's port: every host has that port open already, and the client's
//! question is plain HTTP, whose first four bytes can't be the length of a card frame. The
//! launcher writes `http://<realm>:<card port>/leaderboard?` into the client's
//! `GameLeaderBoardUrl`. The boards are `osfr_tools::leaderboards`; `card_listener.rs` holds the
//! connections.
//!
//! The question names nobody (its `guids` is a number built into the client), so the players who
//! play from the asking address stand for it. An address nobody plays from gets no names.
use super::*;
use osfr_tools::leaderboards::Question;
use std::net::IpAddr;

/// What a card connection that asks for a page starts with.
pub(super) const ASKS: &[u8] = b"GET ";
/// (R) The client's own question is about 200 bytes with its headers.
pub(super) const MAX_REQUEST: usize = 4 << 10;
/// (R) The client sends its question in one go.
pub(super) const DEADLINE_MS: u64 = 5_000;
/// (R) Open questions of one address; more of them would take room from the card windows there.
/// This computer itself is not held to that, as elsewhere.
pub(super) const PER_ADDRESS: usize = 2;
/// (R) How soon a new name, a ban or a deletion reaches the boards. Reading the accounts is the
/// one thing that costs time here, so no question ever causes it.
const REFRESH_MS: u64 = 60_000;

/// The whole request, once it is there.
pub(super) fn request(inbox: &[u8]) -> Option<&[u8]> {
    inbox.windows(4).position(|end| end == b"\r\n\r\n").map(|at| &inbox[..at])
}

/// What the boards know of the accounts, from the last look at them.
#[derive(Default)]
pub(super) struct People {
    index: Option<Arc<friends_routing::OfflineIndex>>,
    looked_ms: Option<u64>,
}

fn response(status: &str, body: &str) -> Vec<u8> {
    format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/xml; charset=utf-8\r\nCache-Control: no-store\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .into_bytes()
}

impl Server {
    /// The runs finished since the last step, and the questions that came in.
    pub(super) fn serve_leaderboards(&mut self, card: &mut card_listener::CardListener, now_ms: u64) {
        let open = self.options.rules.leaderboards;
        let people = &mut card.people;
        if people.looked_ms.is_none_or(|at| now_ms.saturating_sub(at) >= REFRESH_MS) {
            people.looked_ms = Some(now_ms);
            // Accounts that can't be read now leave the last look as it was.
            if let Some(index) = self.world.friend_store.as_mut().and_then(|store| store.index()) {
                if let Err(error) = card.boards.forget(|guid| !index.identities.contains_key(&guid)) {
                    event(json!({"event":"leaderboard_not_saved","reason":error.to_string()}));
                }
                people.index = Some(index);
            }
        }
        let local = self.options.account_store.is_none();
        for session in self.sessions.values_mut() {
            let results = session.gateway.gameplay_mut().map(Gameplay::take_minigame_results).unwrap_or_default();
            if !open || results.is_empty() || !session.plays(session.character_guid, local) {
                continue;
            }
            let Some(identity) = self.world.identities.get(&session.character_guid) else { continue };
            for (game, result) in results {
                let name = identity.name.display();
                if let Err(error) =
                    card.boards.record(game, session.character_guid, &name, result.score, result.elapsed_seconds)
                {
                    event(json!({"event":"leaderboard_not_saved","game":game,"reason":error.to_string()}));
                }
            }
        }
        let sessions = &self.sessions;
        let people = card.people.index.clone();
        let (accounts, now) = (self.world.friend_store.is_some(), osfr_tools::moderation::unix_now());
        card.answer_questions(|ip, request, boards| {
            if !open || (accounts && people.is_none()) {
                return response("403 Forbidden", "closed");
            }
            let asking: Vec<u64> = (sessions.values())
                .filter(|session| same_address(session.peer.ip(), ip) && session.plays(session.character_guid, local))
                .map(|session| session.character_guid)
                .collect();
            if asking.is_empty() {
                return response("403 Forbidden", "");
            }
            match Question::parse(request) {
                Some(question) => response("200 OK", &boards.page(&question, &asking, |guid, stored| match &people {
                    Some(people) => people.name_on_a_board(guid, stored, now),
                    None => Some(stored.to_owned()),
                })),
                None => response("404 Not Found", ""),
            }
        });
    }
}

fn same_address(a: IpAddr, b: IpAddr) -> bool {
    a.to_canonical() == b.to_canonical()
}
