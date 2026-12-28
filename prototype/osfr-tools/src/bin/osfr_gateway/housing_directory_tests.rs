use super::super::tests::test_support::{self, Scratch, Table};
use super::*;
use osfr_tools::housing::{SavedFixture, Surface, SurfaceFinish};
use osfr_tools::housing_service::{FixtureConfig, HousingContent, HousingService};

const HOST: Viewer = Viewer { character: 1, account: 101, visiting: Some(41) };
const GUEST: Viewer = Viewer { character: 2, account: 102, visiting: Some(41) };

fn source(guid: u64) -> Option<Owner> {
    (guid == HOST.character).then(|| Owner {
        account: HOST.account,
        name: "Alice Oak".into(),
        friend: false,
        open: BTreeMap::from([(41, 1), (42, 2)]),
        pictures: BTreeMap::from([(42, "yacht_lot".into())]),
    })
}

fn publish(house: u64) -> Request<'static> {
    Request::Publish {
        house,
        owner: HOST.character,
        name: if house == 41 { "Seaside" } else { "Hideaway" },
        description: "Tree house",
        keywords: "forest",
    }
}

fn vote(voter: u64, stars: u8) -> Request<'static> {
    Request::Vote { house: 41, voter, stars }
}

fn probe() -> Request<'static> {
    Request::Info { correlation: 123, owner: HOST.character, house: Some(41) }
}

fn candidate(replies: &[Vec<u8>]) -> CandidateRatingInfo {
    let mut reply = CandidateInfoReply::decode(replies.last().unwrap()).unwrap();
    assert_eq!(reply.candidates.len(), 1);
    reply.candidates.pop().unwrap()
}

#[test]
fn account_vote_is_durable_and_cannot_be_replaced_by_retry_or_another_character() {
    let scratch = Scratch::new("house-vote");
    let state = scratch.state();
    let mut directory = load(&state).unwrap();
    let (published, _) = handle(&mut directory, HOST, publish(41), source).unwrap();
    assert!(!candidate(&published).can_vote);
    let (available, _) = handle(&mut directory, GUEST, probe(), source).unwrap();
    assert!(candidate(&available).can_vote);
    for (actor, voter) in [
        (HOST, HOST.character),
        (Viewer { account: HOST.account, ..GUEST }, GUEST.character),
        (GUEST, 88),
        (Viewer { visiting: Some(42), ..GUEST }, GUEST.character),
    ] {
        let (reply, changed) = handle(&mut directory, actor, vote(voter, 1), source).unwrap();
        assert!(!changed);
        assert_eq!(reply, [vec![174, 0, 18]]);
    }
    let (accepted, changed) = handle(&mut directory, GUEST, vote(2, 5), source).unwrap();
    assert!(changed);
    assert!(!candidate(&accepted).can_vote);
    persist(&state, &directory).unwrap();
    let mut restored = load(&state).unwrap();
    let alt = Viewer { character: 3, ..GUEST };
    for actor in [GUEST, alt] {
        let (reply, changed) = handle(&mut restored, actor, vote(actor.character, 1), source).unwrap();
        assert!(!changed);
        assert_eq!(reply, [vec![174, 0, 18]]);
    }
    let other = Viewer { character: 4, account: 104, ..GUEST };
    handle(&mut restored, other, vote(4, 2), source).unwrap();
    let (replay, changed) = handle(&mut restored, HOST, publish(41), source).unwrap();
    assert!(!changed);
    let after = candidate(&replay);
    assert_eq!((after.votes, after.rating), (2, 3.5));
    persist(&state, &restored).unwrap();
    let (loaded, _) = handle(&mut load(&state).unwrap(), alt, probe(), source).unwrap();
    let rated = candidate(&loaded);
    assert_eq!((rated.votes, rated.rating, rated.can_vote), (2, 3.5, false));
}

#[test]
fn private_lots_are_absent_even_for_direct_links_and_unpublishing_resets_votes() {
    let scratch = Scratch::new("house-unpublish");
    let state = scratch.state();
    let mut directory = Directory::new();
    let locked = |guid| source(guid).map(|mut owner| {
        owner.open.remove(&41);
        owner
    });
    assert!(!handle(&mut directory, HOST, publish(41), locked).unwrap().1);
    assert!(!handle(&mut directory, GUEST, publish(41), source).unwrap().1);
    handle(&mut directory, HOST, publish(41), source).unwrap();
    let remove = || Request::Remove { house: 41 };
    assert!(!handle(&mut directory, GUEST, remove(), source).unwrap().1);
    for resolve in [locked as fn(u64) -> Option<Owner>, |_| None, |guid| {
        source(guid).map(|mut owner| { owner.account += 1; owner })
    }] {
        for request in [
            probe(), Request::Browse(Browse::Popular), Request::Browse(Browse::New),
            Request::Search { query: "seaside", correlation: 12 },
            Request::Featured { correlation: 13 }, vote(2, 4),
        ] {
            let (reply, changed) = handle(&mut directory, GUEST, request, resolve).unwrap();
            assert!(!changed);
            assert!(reply.iter().all(|bytes| !bytes.windows(7).any(|s| s == b"Seaside")));
        }
    }
    handle(&mut directory, GUEST, vote(2, 5), source).unwrap();
    persist(&state, &directory).unwrap();
    assert_eq!(owner(&state, 41), Some(HOST.character));
    let (removed, changed) = handle(&mut directory, HOST, remove(), locked).unwrap();
    assert!(changed);
    assert!(!candidate(&removed).has_rating);
    persist(&state, &directory).unwrap();
    assert_eq!(owner(&state, 41), None);
    let mut restored = load(&state).unwrap();
    let (stale, _) = handle(&mut restored, GUEST, probe(), source).unwrap();
    assert!(CandidateInfoReply::decode(&stale[0]).unwrap().candidates.is_empty());
    handle(&mut restored, HOST, publish(41), source).unwrap();
    let (fresh, _) = handle(&mut restored, GUEST, probe(), source).unwrap();
    let row = candidate(&fresh);
    assert_eq!((row.votes, row.rating, row.can_vote), (0, 0.0, true));
}

#[test]
fn published_permission_is_bound_to_the_current_lot_and_fails_closed_on_corruption() {
    let scratch = Scratch::new("house-directory-access");
    let state = scratch.state();
    let mut directory = Directory::new();
    handle(&mut directory, HOST, publish(41), source).unwrap();
    persist(&state, &directory).unwrap();
    let mut lot = LotSnapshot {
        owner_guid: HOST.character,
        property_id: 1,
        lot_guid: 41,
        zone_id: 1,
        name_id: 1,
        max_fixtures: 1,
        max_landmarks: 0,
        count: 0,
        build_areas: Vec::new(),
        fixtures: Vec::new(),
        surfaces: Default::default(),
        farm: None,
        permissions: Vec::new(),
        locked: false,
        options: Default::default(),
    };
    let permitted = publications(&state);
    assert!(permitted(&lot, HOST.account));
    assert!(!permitted(&lot, GUEST.account));
    lot.locked = true;
    assert!(!permitted(&lot, HOST.account));
    lot.locked = false;
    lot.property_id = 2;
    assert!(!permitted(&lot, HOST.account));
    lot.property_id = 1;
    lot.owner_guid = GUEST.character;
    assert!(!permitted(&lot, HOST.account));
    lot.owner_guid = HOST.character;
    fs::write(path(&state), b"{").unwrap();
    assert!(!publications(&state)(&lot, HOST.account));
    assert_eq!(owner(&state, 41), None);
    assert_eq!(fs::read(path(&state)).unwrap(), b"{");
}

#[test]
fn popular_and_featured_track_votes_new_tracks_publication_and_search_checks_all_fields() {
    let mut directory = Directory::new();
    for id in [41, 42] {
        let viewer = Viewer { visiting: Some(id), ..HOST };
        handle(&mut directory, viewer, publish(id), source).unwrap();
    }
    let first = |directory: &mut Directory, mode| {
        let (reply, _) = handle(directory, GUEST, Request::Browse(mode), source).unwrap();
        // Header, guid, Housing string, count, first key and string length.
        reply[0][34..36].to_vec()
    };
    handle(&mut directory, GUEST, vote(2, 3), source).unwrap();
    assert_eq!(first(&mut directory, Browse::Popular), b"41");
    assert_eq!(first(&mut directory, Browse::New), b"42");
    let guest = Viewer { visiting: Some(42), ..GUEST };
    let better = Request::Vote { house: 42, voter: 2, stars: 5 };
    handle(&mut directory, guest, better, source).unwrap();
    assert_eq!(first(&mut directory, Browse::Popular), b"42");
    let featured = Request::Featured { correlation: 8 };
    let (reply, _) = handle(&mut directory, guest, featured, source).unwrap();
    assert_eq!(&reply[0][26..28], b"42");
    assert!(reply[0].windows(9).any(|text| text == b"yacht_lot"), "the row names its picture");
    for (query, expected) in [("ALICE", 2), ("tree", 2), ("FoReSt", 2), ("ideaw", 1), ("absent", 0)] {
        let request = Request::Search { correlation: 17, query };
        let (reply, _) = handle(&mut directory, guest, request, source).unwrap();
        assert_eq!(&reply[0][22..26], &i32::to_le_bytes(expected));
    }
    let friends = || Request::Browse(Browse::Friends);
    let (empty, _) = handle(&mut directory, guest, friends(), source).unwrap();
    assert_eq!(&empty[0][22..26], &0i32.to_le_bytes());
    let (both, _) = handle(&mut directory, guest, friends(), |who| {
        source(who).map(|mut owner| { owner.friend = true; owner })
    }).unwrap();
    assert_eq!(&both[0][22..26], &2i32.to_le_bytes());
}

#[path = "../../../tests/common/round70_content.rs"]
#[allow(dead_code)]
mod round70_content;

/// The host and a stranger on the same gateway. The standalone tests above cover cold reads
/// without private fixtures; this one uses the real grant, scene transfer, and guest access.
#[test]
fn housing_directory_gateway_visits_get_the_vote_panel_and_old_links_stop_working() {
    if !test_support::bin_test_target("housing_directory")
        || !round70_content::reference().join("manifest.json").is_file()
        || !round70_content::source().is_dir()
    {
        return;
    }
    let scratch = Scratch::new("housing-directory-gateway");
    let content = test_support::repo_and_runtime_content(&scratch, &round70_content::source());
    let players: Vec<_> = (1..=2).map(|guid| {
        let mut character = Gateway::reference_state(&round70_content::reference()).unwrap();
        character.guid = guid;
        character.zone_id = 0;
        let mut gameplay = Gameplay::load(&content, None).unwrap();
        gameplay.initialize_world(&character, 0).unwrap();
        (character, gameplay.state())
    }).collect();
    let mut table = Table::new(scratch, &content, &round70_content::reference(), &players).unwrap();
    for (guid, first) in [(1, "Alice"), (2, "Bob")] {
        let identity = SocialIdentity {
            account_id: 10_000 + guid,
            character_guid: guid,
            name: SocialName::new(first, "Tester").unwrap(),
        };
        let world = &mut table.server.world;
        world.identities.insert(guid, identity.clone());
        world.social.register(SocialLists::new(identity).unwrap()).unwrap();
        world.social.login(guid).unwrap();
    }
    table.exchange_complete(0, &[127, 0, 23, 0], 1000);
    let game = table.server.sessions[&table.keys[0]].gateway.gameplay().unwrap();
    let house = game.own_house_lots().into_iter().find(|lot| lot.name_id == 296).unwrap().lot_guid;
    let mut enter = vec![127, 0, 19, 0];
    enter.extend(house.to_le_bytes());
    enter.extend([0; 5]);
    let visit = |table: &mut Table, index, now| {
        let packets = table.exchange_complete(index, &enter, now);
        assert!(packets.iter().any(|p| p.starts_with(&[31, 0])));
        table.exchange_complete(index, &[13, 0], now + 10);
        table.exchange_complete(index, &[10, 0], now + 20)
    };
    visit(&mut table, 0, 1100);
    let text = |value: &str| {
        let mut bytes = (value.len() as u32).to_le_bytes().to_vec();
        bytes.extend(value.as_bytes());
        bytes
    };
    let request = |sub| {
        let mut bytes = vec![174, 0, sub];
        bytes.extend(text("Housing"));
        bytes.extend(text(&house.to_string()));
        bytes
    };
    let mut publish = request(6);
    publish.extend(text("Impostor"));
    publish.extend(text("Tree House"));
    publish.extend(1u64.to_le_bytes());
    publish.extend([0; 12]);
    table.send(0, &[127, 0, 11, 0], 1150);
    let locked = table.send(0, &publish, 1160);
    let told = locked.iter().filter_map(|p| osfr_tools::chat::system_text(p)).any(|t| t.contains("wasn't published"));
    assert!(told && !locked.iter().any(|p| p.starts_with(&[174, 0, 17])));
    table.send(0, &[127, 0, 11, 0], 1170);
    let replies = table.send(0, &publish, 1200);
    assert_eq!(candidate(&replies).owner_name, "Alice Tester");
    // The window opens with the popular and the featured list. The client puts both into one bundle
    // with the telemetry (family 194) of the same frame.
    let system = text("Housing");
    let popular = [&[174, 0, 3], &system[..], &1i32.to_le_bytes(), &0i32.to_le_bytes()].concat();
    let featured = [&[174, 0, 20], &system[..], &2u64.to_le_bytes()].concat();
    let opening = [&[194, 0, 2, 1, 0, 0, 0, 0x58, 0, 0, 0][..], &popular, &featured]
        .map(wrap_application);
    table.dispatch(1, &osfr_tools::soe::group(&opening), 1250);
    let lists = table.collect_replies(1, 1250, true);
    for sub in [5, 22] {
        let page = lists.iter().find(|p| p.starts_with(&[174, 0, sub])).expect("a list for the window");
        assert!(page.windows(10).any(|bytes| bytes == b"Tree House"));
    }
    let loaded = visit(&mut table, 1, 1300);
    let packet = loaded.iter().find(|p| p.starts_with(&[127, 0, 45, 0])).unwrap();
    let row = osfr_tools::housing_native::ZoneData::decode(&packet[2..]).unwrap().instance;
    assert_eq!(row.house_name, "Tree House");
    assert!(row.can_vote);
    let mut vote = request(8);
    vote.extend(text(""));
    vote.extend(text("2"));
    vote.extend(4f32.to_le_bytes());
    let accepted = candidate(&table.send(1, &vote, 1400));
    assert_eq!((accepted.rating, accepted.votes, accepted.can_vote), (4.0, 1, false));
    assert!(!candidate(&table.send(0, &request(7), 1500)).has_rating);
    let refused = table.exchange_complete(1, &enter, 1600);
    assert!(refused.iter().any(|p| p.starts_with(&[127, 0, 46, 0])));
}

/// Leaving a full house that is still loading, through the gateway's own path: the zone change does
/// not wait for the furniture, and a wallpaper gets its object and colour before both are taken away.
#[test]
fn housing_leave_overtakes_the_furniture_that_still_waits() {
    if !test_support::bin_test_target("housing_leave") || !round70_content::source().is_dir() {
        return;
    }
    const PIECES: u32 = 600;
    let scratch = Scratch::new("housing-leave");
    let content = test_support::repo_and_runtime_content(&scratch, &round70_content::source());
    let mut character = Gateway::reference_state(&round70_content::reference()).unwrap();
    (character.guid, character.zone_id) = (1, 0);
    let mut gameplay = Gameplay::load(&content, None).unwrap();
    gameplay.initialize_world(&character, 0).unwrap();
    let mut state = gameplay.state();
    let houses = HousingContent::load(&content.join("houses.json")).unwrap();
    let mut service = HousingService::with_content(FixtureConfig::capture_defaults(), houses).unwrap();
    let house = service.grant_starter_lot(1).unwrap();
    let mut housing = service.state();
    let lot = &mut housing.lots[0];
    let definition = service.config().rows[0].fixture_definition_id;
    lot.fixtures = (1..=PIECES)
        .map(|id| SavedFixture {
            fixture_guid: u64::from(id) << 8,
            house_guid: house,
            item_instance_id: 1_000_000 + id, // not in the bag
            fixture_definition_id: definition,
            transform: Default::default(),
            placed_by: 1,
        })
        .collect();
    lot.count = PIECES;
    lot.surfaces.insert(Surface::Wall, SurfaceFinish { definition_id: 76795, tint_id: 243 });
    state.housing = Some(housing);
    let Some(mut table) = Table::new(scratch, &content, &round70_content::reference(), &[(character, state)]) else {
        return;
    };
    let enter = [&[127, 0, 19, 0][..], &house.to_le_bytes(), &[0; 5]].concat();
    assert!(table.exchange_complete(0, &enter, 1000).iter().any(|p| p.starts_with(&[31, 0])));
    table.exchange_complete(0, &[13, 0], 1010);
    table.dispatch(0, &wrap_application(&[10, 0]), 1020);

    // One window arrives, then the player leaves.
    let mut line = None;
    let (mut loaded, _) = window(&mut table, &mut line);
    table.dispatch(0, &wrap_application(&[127, 0, 10, 0]), 1020);
    let mut packets = 0;
    while !loaded.iter().any(|p| p.starts_with(&[31, 0])) {
        let (more, count) = window(&mut table, &mut line);
        assert!(count > 0, "no zone change");
        loaded.extend(more);
        packets += count;
    }
    assert!(packets <= 64, "{packets} packets up to the zone change");
    let count = |head: [u8; 4]| loaded.iter().filter(|p| p.starts_with(&head)).count();
    assert!(count([127, 0, 40, 0]) < PIECES as usize / 2);
    let surfaces = loaded.iter().filter(|p| p.starts_with(&[35, 0, 2, 0]) && p.get(11) == Some(&0x7e)).count();
    assert!(surfaces > 0);
    assert_eq!([46, 48, 3].map(|sub| count([35, 0, sub, 0])), [surfaces; 3]);
}

/// The next packets of the first player, as their game reads them, and how many they were.
fn window(table: &mut Table, line: &mut Option<ReliableReceiver>) -> (Vec<Vec<u8>>, usize) {
    let session = table.server.sessions.get_mut(&table.keys[0]).unwrap();
    let (mut messages, mut count) = (Vec::new(), 0);
    for wire in session.sender.poll(1020).unwrap() {
        let packet = session.codec.decode(&wire).unwrap();
        let sequence = [packet.payload[0], packet.payload[1]];
        let line = line.get_or_insert_with(|| {
            ReliableReceiver::new(u16::from_be_bytes(sequence), 512, MAX_MESSAGE, MAX_MESSAGE * 2).unwrap()
        });
        for message in line.receive(&packet).unwrap().messages {
            if !message.starts_with(&[0, 25]) {
                messages.push(message[7..].to_vec());
                continue;
            }
            let mut rest = &message[2..];
            while !rest.is_empty() {
                let (size, head) = osfr_tools::soe::variable_length(rest).unwrap();
                messages.push(rest[head + 7..head + size].to_vec());
                rest = &rest[head + size..];
            }
        }
        let ack = osfr_tools::soe::Packet { opcode: CUMULATIVE_ACK, payload: sequence.to_vec() };
        session.sender.acknowledge(&ack).unwrap();
        count += 1;
    }
    (messages, count)
}
