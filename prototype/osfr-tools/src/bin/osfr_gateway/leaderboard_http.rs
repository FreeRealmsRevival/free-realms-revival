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

/// The whole request, once it is there.
pub(super) fn request(inbox: &[u8]) -> Option<&[u8]> {
    inbox.windows(4).position(|end| end == b"\r\n\r\n").map(|at| &inbox[..at])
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
    pub(super) fn serve_leaderboards(&mut self, card: &mut card_listener::CardListener) {
        let local = self.options.account_store.is_none();
        for session in self.sessions.values_mut() {
            let results = session.gateway.gameplay_mut().map(Gameplay::take_minigame_results).unwrap_or_default();
            if results.is_empty() || !session.plays(session.character_guid, local) {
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
        card.answer_questions(|ip, request, boards| {
            let asking: Vec<u64> = (sessions.values())
                .filter(|session| same_address(session.peer.ip(), ip) && session.plays(session.character_guid, local))
                .map(|session| session.character_guid)
                .collect();
            if asking.is_empty() {
                return response("403 Forbidden", "");
            }
            match Question::parse(request) {
                Some(question) => response("200 OK", &boards.page(&question, &asking)),
                None => response("404 Not Found", ""),
            }
        });
    }
}

fn same_address(a: IpAddr, b: IpAddr) -> bool {
    a.to_canonical() == b.to_canonical()
}
