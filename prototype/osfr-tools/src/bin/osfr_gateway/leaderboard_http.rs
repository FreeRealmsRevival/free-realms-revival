//! High Scores over the card game's port: every host has that port open already, and the client's
//! question is plain HTTP, whose first four bytes can't be the length of a card frame. The
//! launcher writes `http://<realm>:<card port>/leaderboard?` into the client's
//! `GameLeaderBoardUrl`. The boards are `osfr_tools::leaderboards`; `card_listener.rs` holds the
//! connections.
//!
//! The question names nobody (its `guids` is a number built into the client), so the players who
//! play from the asking address stand for it. An address nobody plays from gets no names.
use super::*;
use osfr_tools::leaderboards::{Leaderboards, Question};
use osfr_tools::quest_engine::MinigameResult;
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
/// (R) Pages made in one server step, so that many questions at once can't hold up the game. The
/// others wait for the next step, the oldest first.
pub(super) const PER_STEP: usize = 4;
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
        if card.people.looked_ms.is_none_or(|at| now_ms.saturating_sub(at) >= REFRESH_MS) {
            self.look_at_the_accounts(card, now_ms);
        }
        let mut news = false;
        let local = self.options.account_store.is_none();
        for session in self.sessions.values_mut() {
            let results = session.gateway.gameplay_mut().map(Gameplay::take_minigame_results).unwrap_or_default();
            if results.is_empty() || !session.plays(session.character_guid, local) {
                continue;
            }
            let Some(identity) = self.world.identities.get(&session.character_guid) else { continue };
            keep(&mut card.boards, open, session.character_guid, &identity.name.display(), results);
            news |= open;
        }
        if news {
            // A new row learns at once whose it is.
            self.look_at_the_accounts(card, now_ms);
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

impl Server {
    fn look_at_the_accounts(&mut self, card: &mut card_listener::CardListener, now_ms: u64) {
        card.people.looked_ms = Some(now_ms);
        // Accounts that can't be read now leave the last look as it was.
        let Some(index) = self.world.friend_store.as_mut().and_then(|store| store.index()) else { return };
        let settled = if osfr_tools::playing::is_first() {
            card.boards.settle(osfr_tools::moderation::unix_now(), |guid| index.owner(guid))
        } else {
            card.boards.follow()
        };
        if let Err(error) = settled {
            event(json!({"event":"leaderboard_not_saved","reason":error.to_string()}));
        }
        card.people.index = Some(index);
    }
}

/// What a player finished goes on the boards, unless the host closed them.
fn keep(boards: &mut Leaderboards, open: bool, guid: u64, name: &str, results: Vec<(u32, MinigameResult)>) {
    for (game, result) in results.into_iter().filter(|_| open) {
        if let Err(error) = boards.record(game, guid, name, result.score, result.elapsed_seconds) {
            event(json!({"event":"leaderboard_not_saved","game":game,"reason":error.to_string()}));
        }
    }
}

fn same_address(a: IpAddr, b: IpAddr) -> bool {
    a.to_canonical() == b.to_canonical()
}

#[cfg(test)]
#[path = "../../../tests/common/gateway_reference.rs"]
mod gateway_reference;
#[cfg(test)]
#[path = "../../../tests/common/style_card_fixture.rs"]
#[allow(dead_code)]
mod style_card_fixture;

#[cfg(test)]
mod tests {
    use super::super::tests::test_support::{self, Scratch};
    use super::*;
    use std::io::{Read, Write};

    /// A host who switches the boards off closes the page and keeps no new run; with them on, an
    /// address nobody plays from still gets no names.
    #[test]
    fn a_closed_board_answers_closed_and_keeps_nothing() {
        if !test_support::bin_test_target("leaderboard") {
            return;
        }
        let scratch = Scratch::new("leaderboard-closed");
        let reference = gateway_reference::Reference::new("1.910.1.530630", None);
        let mut options = test_support::options(scratch.state());
        options.reference.clone_from(&reference.directory);
        options.content = None;
        let identity = scratch.path().join("identity.json");
        osfr_tools::identity::save(&identity, &style_card_fixture::boy()).unwrap();
        options.identity = Some(identity);
        let mut server = Server::new(options).unwrap();
        let mut card = card_listener::CardListener::new(None, String::new(), 0);
        for (open, body, kept) in [(false, "closed", false), (true, "", true)] {
            server.options.rules.leaderboards = open;
            let run = MinigameResult {
                won: true, elapsed_seconds: Some(60), score: Some(400), placement: None, knocked_out: false,
            };
            keep(&mut card.boards, open, 7, "Ann", vec![(91, run)]);
            let question = Question::parse(b"GET /leaderboard?leaderboardId=91").unwrap();
            let page = card.boards.page(&question, &[], |_, name| Some(name.to_owned()));
            assert_eq!(page.contains("Ann"), kept);

            let (mut client, line) = card_line::line();
            card.join(line, 1);
            client.write_all(b"GET /leaderboard?leaderboardId=91 HTTP/1.1\r\n\r\n").unwrap();
            card.poll(2, |_, _| Err("unknown"));
            server.serve_leaderboards(&mut card, 2);
            let mut reply = String::new();
            client.read_to_string(&mut reply).unwrap();
            assert!(reply.starts_with("HTTP/1.1 403 "), "{reply}");
            assert_eq!(reply.split_once("\r\n\r\n").unwrap().1, body);
        }
    }
}
