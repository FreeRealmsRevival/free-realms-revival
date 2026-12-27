//! A party of ten: every member holds the whole list after each join, leave, change of leader,
//! lost connection and return. The client adds nobody after the fifth by itself, so the list the
//! server sends is all it has.
#[path = "common/group_invite_wire.rs"]
mod group_invite_wire;

use osfr_tools::social_lists::{
    CharacterIdentity, CharacterLookup, MAX_PARTY, SocialLists, SocialMessage, SocialName,
    SocialService,
};
use std::collections::BTreeMap;

struct Realm {
    social: SocialService,
    names: Names,
    /// What each player's own group window shows: the last list it was sent, if it is in a party.
    windows: BTreeMap<u64, Vec<u64>>,
}

struct Names(Vec<CharacterIdentity>);

impl CharacterLookup for Names {
    fn find_by_name(&self, name: &SocialName) -> Option<CharacterIdentity> {
        self.0.iter().find(|person| person.name == *name).cloned()
    }
}

fn guid(player: usize) -> u64 {
    100 + player as u64
}

impl Realm {
    fn new(players: usize) -> Self {
        let mut social = SocialService::new(MAX_PARTY).unwrap();
        let mut names = Names(Vec::new());
        for player in 1..=players {
            let person = CharacterIdentity {
                account_id: player as u64,
                character_guid: guid(player),
                name: SocialName::new(&format!("Hero{player}"), "Fixture").unwrap(),
            };
            social.register(SocialLists::new(person.clone()).unwrap()).unwrap();
            social.login(guid(player)).unwrap();
            names.0.push(person);
        }
        Self { social, names, windows: BTreeMap::new() }
    }

    /// Do to each window what the client does: a 40/8 replaces the list, a 40/3 or 40/6 about
    /// the player closes it.
    fn deliver(&mut self, messages: Vec<SocialMessage>) {
        for SocialMessage { recipient_guid: to, bytes } in messages {
            let named = |at: usize| u64::from_le_bytes(bytes[at..at + 8].try_into().unwrap());
            match bytes[..4] {
                [40, 0, 8, 0] => drop(self.windows.insert(to, list(&bytes))),
                [40, 0, 3, 0] if named(4) == to => drop(self.windows.remove(&to)),
                _ => {}
            }
        }
    }

    fn joins(&mut self, leader: usize, player: usize) {
        let name = self.names.0[player - 1].name.clone();
        let sent = self.social.invite_to_group(guid(leader), &name, &self.names, 1_000).unwrap();
        let id = group_invite_wire::invitation_id(&sent, guid(player));
        self.deliver(sent);
        let sent = self.social.respond_group_invite(guid(player), id, true, 1_100).unwrap();
        self.deliver(sent);
    }

    fn drops(&mut self, player: usize) {
        self.windows.remove(&guid(player)); // Its client is gone.
        let sent = self.social.disconnect(guid(player)).unwrap();
        self.deliver(sent);
    }

    fn returns(&mut self, player: usize) {
        let sent = self.social.login(guid(player)).unwrap();
        self.deliver(sent);
    }

    /// Exactly these players see a party, all of them the same whole list, its leader first.
    fn everyone_sees(&self, players: &[usize]) {
        let want: Vec<u64> = players.iter().copied().map(guid).collect();
        let mut seeing: Vec<u64> = self.windows.keys().copied().collect();
        let mut wanted = want.clone();
        seeing.sort();
        wanted.sort();
        assert_eq!(seeing, wanted);
        for (player, window) in &self.windows {
            assert_eq!(*window, want, "the window of {player}");
        }
        let group = self.social.group_of(want[0]).unwrap();
        assert_eq!(self.social.group_leader(group), Some(want[0]));
    }
}

/// The members of a 40/8 in their order; every byte of the packet is accounted for.
fn list(bytes: &[u8]) -> Vec<u64> {
    let count = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
    let (mut at, mut members) = (8, Vec::new());
    for _ in 0..count {
        members.push(u64::from_le_bytes(bytes[at..at + 8].try_into().unwrap()));
        at += 8 + 12; // guid, three i32
        for _ in 0..2 {
            at += 4 + u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        }
        at += 28 + 2 + 4; // seven dwords, two flags, one dword
    }
    assert_eq!(at, bytes.len());
    members
}

#[test]
fn ten_members_always_hold_the_whole_list() {
    let mut realm = Realm::new(11);
    for player in 2..=10 {
        realm.joins(1, player);
        realm.everyone_sees(&(1..=player).collect::<Vec<_>>());
    }
    // An eleventh is refused (40/2 result 7) and nobody's list changes.
    let name = realm.names.0[10].name.clone();
    let sent = realm.social.invite_to_group(guid(1), &name, &realm.names, 1_000).unwrap();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].bytes, [40, 0, 2, 0, 7, 0, 0, 0]);
    realm.everyone_sees(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);

    // Member 7 drops out and comes back, at the end of the list.
    realm.drops(7);
    realm.everyone_sees(&[1, 2, 3, 4, 5, 6, 8, 9, 10]);
    realm.returns(7);
    realm.everyone_sees(&[1, 2, 3, 4, 5, 6, 8, 9, 10, 7]);

    // The leader leaves for good: the next in line leads, and a new login brings no one back.
    let sent = realm.social.leave_group(guid(1)).unwrap();
    realm.deliver(sent);
    realm.everyone_sees(&[2, 3, 4, 5, 6, 8, 9, 10, 7]);
    realm.drops(1);
    realm.returns(1);
    realm.everyone_sees(&[2, 3, 4, 5, 6, 8, 9, 10, 7]);

    // The new leader loses the connection and returns as a member.
    realm.drops(2);
    realm.returns(2);
    realm.everyone_sees(&[3, 4, 5, 6, 8, 9, 10, 7, 2]);
}

#[test]
fn a_whole_party_that_lost_the_server_meets_again() {
    let mut realm = Realm::new(5);
    for player in 2..=5 {
        realm.joins(1, player);
    }
    for player in 1..=5 {
        realm.drops(player);
    }
    assert!(realm.windows.is_empty());
    realm.returns(4);
    assert!(realm.windows.is_empty(), "nobody is there to form a party with");
    realm.returns(2);
    realm.everyone_sees(&[4, 2]);
    for player in [1, 5, 3] {
        realm.returns(player);
    }
    realm.everyone_sees(&[4, 2, 1, 5, 3]);
}

#[test]
fn a_pair_meets_again_but_not_after_the_wait_a_new_party_or_a_full_one() {
    let mut realm = Realm::new(11);
    realm.joins(1, 2);
    realm.drops(2);
    assert!(realm.windows.is_empty(), "one player is no party");
    realm.returns(2);
    realm.everyone_sees(&[1, 2]);

    // The one who waited found another party: the lost one stays alone.
    realm.drops(2);
    realm.joins(3, 1);
    realm.returns(2);
    realm.everyone_sees(&[3, 1]);

    // The place was given away while member 1 was gone.
    for player in 4..=11 {
        realm.joins(3, player);
    }
    realm.drops(1);
    realm.joins(3, 2);
    realm.returns(1);
    realm.everyone_sees(&[3, 4, 5, 6, 7, 8, 9, 10, 11, 2]);

    // The wait is over.
    realm.social.set_group_return(0);
    realm.drops(2);
    realm.returns(2);
    realm.everyone_sees(&[3, 4, 5, 6, 7, 8, 9, 10, 11]);
}

/// An open invitation holds its place against a returning member too.
#[test]
fn a_return_never_takes_an_invited_players_place() {
    let mut realm = Realm::new(11);
    for player in 2..=10 {
        realm.joins(1, player);
    }
    realm.drops(10);
    let name = realm.names.0[10].name.clone();
    let sent = realm.social.invite_to_group(guid(1), &name, &realm.names, 1_000).unwrap();
    let id = group_invite_wire::invitation_id(&sent, guid(11));
    realm.returns(10);
    let sent = realm.social.respond_group_invite(guid(11), id, true, 1_100).unwrap();
    realm.deliver(sent);
    realm.everyone_sees(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 11]);
}
