//! The right to cheat, against the real server: given and taken while it runs, and never part of a world that
//! leaves the phone. `FREEREALMS_NET_FIXTURE` as in `mobile/net/tests/solo.rs`; without it this skips.
#[path = "../../../savesync/tests/common/mod.rs"]
mod common;
use common::*;
use fr_app::{
    backup::{arrive, before_start},
    transfer::{Answer, Phase, Transfer, has_world, start},
};
use freerealms_net::{Character, Client, Event, Solo, SoloConfig, StartingLook, new_character};
use osfr_tools::account_store::AccountRole::{self, Admin, Player};
use savesync::{World, nearby::Offer};
use std::{
    fs,
    net::{IpAddr, Ipv4Addr},
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
    thread,
    time::{Duration, Instant},
};

const ACCOUNTS: &str = "state/identity.accounts.json";

fn role(root: &Path) -> AccountRole {
    accounts(root).account_role(1).unwrap()
}

/// What the server answers to a command.
fn ask(client: &Client, command: &str) -> String {
    while client.next_event(Duration::ZERO).is_some() {}
    client.chat(&format!("realm {command}"));
    let until = Instant::now() + Duration::from_secs(10);
    while Instant::now() < until {
        // `sc` also announces what comes in, before its answer.
        if let Some(Event::System(line)) = client.next_event(Duration::from_millis(50))
            && !line.starts_with("You received ")
        {
            return line;
        }
    }
    panic!("no answer to {command}");
}

fn enter(solo: &Solo) -> Client {
    let client = Client::connect(solo.realm(), Character::First).unwrap();
    let until = Instant::now() + Duration::from_secs(20);
    while !matches!(client.next_event(Duration::from_millis(50)), Some(Event::SelfMoved { .. })) {
        assert!(Instant::now() < until, "nobody is in the world");
    }
    client
}

/// Say yes to what this asks, and wait for its end.
fn agree(transfer: &Transfer) {
    let until = Instant::now() + Duration::from_secs(60);
    loop {
        match transfer.status().phase {
            Phase::Ask => transfer.answer(Answer::Yes),
            Phase::Done => return,
            phase => assert!(phase != Phase::Failed && Instant::now() < until, "{:?}", transfer.status()),
        }
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn the_right_to_cheat_is_lent_and_stays_on_the_phone() {
    let Some(fixture) = std::env::var_os("FREEREALMS_NET_FIXTURE").map(PathBuf::from) else {
        return eprintln!("skipped: FREEREALMS_NET_FIXTURE is not set");
    };
    // SAFETY: the only test of this program, before it starts threads of its own.
    unsafe { std::env::set_var("SAVESYNC_CONTENT", fixture.join("content")) };
    let scratch = Scratch::new();
    let root = scratch.join("phone");
    let config = SoloConfig {
        content: fixture.join("content"),
        terrain: Some(fixture.join("terrain")),
        client: fixture.join("client"),
        state: root.join("state"),
        device: root.join("device"),
    };
    let solo = start(&config, |_| {}).unwrap();
    let new = new_character(&config.client, StartingLook::HumanFemale, "Willow", "Fern").unwrap();
    drop(Client::connect(solo.realm(), Character::New(new)).unwrap());
    let client = enter(&solo);
    let before = fs::read(root.join(ACCOUNTS)).unwrap();
    assert!(ask(&client, "coins 1000").starts_with("Can't do that"));

    // It holds at once, for everything the menu has, also for the one thing that only an admin may do.
    solo.let_cheat(true).unwrap();
    assert_eq!((role(&root), ask(&client, "coins 1000")), (Admin, "Gave 1000 coins.".into()));
    assert_eq!(ask(&client, "sc 1000"), "Gave 1000 Station Cash.");
    assert!(ask(&client, "event season snow_days on").contains("Active now: "));
    let copy = scratch.join("copy");
    solo.save_copy(&copy.join("state")).unwrap();
    assert_eq!((role(&copy), role(&root)), (Player, Admin), "a copy for the backup has no right in it");
    // The app is killed now, and this is what it leaves, for two ways to go on.
    let [sent, sealed] = ["sent", "sealed"].map(|app| {
        let killed = scratch.join(app).join("solo");
        solo.save_copy(&killed.join("state")).unwrap();
        for file in [ACCOUNTS, "cheats-lent.json"] {
            fs::copy(root.join(file), killed.join(file)).unwrap();
        }
        // It was writing the accounts just then.
        fs::write(killed.join(ACCOUNTS).with_extension("json.lock"), "").unwrap();
        assert_eq!(role(&killed), Admin);
        SoloConfig { state: killed.join("state"), device: killed.join("device"), ..config.clone() }
    });
    let home = |config: &SoloConfig| config.state.parent().unwrap().to_owned();

    solo.let_cheat(false).unwrap();
    assert!(ask(&client, "coins 1000").starts_with("Can't do that"), "it is gone at once");
    assert_eq!(fs::read(root.join(ACCOUNTS)).unwrap(), before);
    solo.let_cheat(true).unwrap();
    drop(client);
    solo.stop().unwrap();
    assert_eq!(fs::read(root.join(ACCOUNTS)).unwrap(), before, "a world that stands still has none");
    assert!(!root.join("cheats-lent.json").exists());
    let save: serde_json::Value = serde_json::from_slice(&fs::read(root.join("state/characters/1.json")).unwrap()).unwrap();
    assert_eq!(save["gameplay"]["cheats_used"], true, "the character stays marked");

    // Straight after the kill into the phone's backup, and from that on to another phone.
    arrive(&home(&sealed), "one", "iPhone").unwrap();
    before_start(&sealed).unwrap();
    assert_eq!(role(&home(&sealed)), Player);
    let other = scratch.join("other").join("solo");
    fs::create_dir_all(other.with_file_name("backup")).unwrap();
    fs::copy(home(&sealed).with_file_name("backup").join("world.frworld"), other.with_file_name("backup").join("world.frworld")).unwrap();
    arrive(&other, "two", "iPhone").unwrap();
    agree(&Transfer::from_backup(SoloConfig { state: other.join("state"), device: other.join("device"), ..config.clone() }, "iPhone".into()));
    assert_eq!(role(&other), Player);

    // Or straight to a PC.
    let pc_root = scratch.join("pc");
    let mut release = device("PC", 1);
    release.server = env!("FREEREALMS_SERVER_RELEASE").parse().unwrap();
    let pc = World::open(&pc_root, release, None).unwrap();
    let offer = Offer::open(&[IpAddr::V4(Ipv4Addr::LOCALHOST)], Duration::from_secs(60)).unwrap();
    let transfer = Transfer::with_pc(sent.clone(), "iPhone".into(), offer.code().to_lowercase());
    thread::scope(|threads| {
        threads.spawn(|| offer.serve(&pc, &AtomicBool::new(false), &mut |_| {}, &mut |_| true));
        agree(&transfer);
    });
    assert_eq!((role(&pc_root), role(&home(&sent))), (Player, Player));
    assert!(!pc_root.join("cheats-lent.json").exists());

    // Somebody whom the PC made an admin is not made a player by this phone's switch.
    let mut store = accounts(&root);
    store.set_account_role_offline(1, Admin).unwrap();
    store.save(&root.join(ACCOUNTS)).unwrap();
    let solo = start(&config, |_| {}).unwrap();
    solo.let_cheat(true).unwrap();
    solo.let_cheat(false).unwrap();
    assert_eq!(role(&root), Admin);
    solo.stop().unwrap();
    assert!(has_world(&config) && role(&root) == Admin);
}
