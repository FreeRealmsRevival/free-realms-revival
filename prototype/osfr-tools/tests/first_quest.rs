//! A new character's first two quests through the server's own path: the release content, a live
//! gateway load, login, and the packets the client sends. Each test reads what it would be sent.
#[path = "common/content_copy.rs"]
#[allow(dead_code)]
mod content_copy;
#[path = "common/gateway_packets.rs"]
#[allow(dead_code)]
mod gateway_packets;

use gateway_packets::{body, interact, login_with_version, select, wrap};
use osfr_tools::{chat, gateway::Gateway, startup_world::parse_add_npc};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::OnceLock,
};

const GUID: u64 = 0x0f15_0001;
const BRAWLER: i32 = 43;
const HEROS_JOURNAL: u32 = 910_001;
const LAST_BEST_HOPE: u32 = 910_002;
/// "Defend Darkthorne from the Gloam".
const DEFEND: u32 = 4_419_610;

/// The release content, built once per test binary.
fn release() -> &'static Path {
    static CONTENT: OnceLock<PathBuf> = OnceLock::new();
    CONTENT.get_or_init(|| {
        let from = Path::new(env!("CARGO_MANIFEST_DIR"));
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("first-quest-release");
        let _ = fs::remove_dir_all(&root);
        content_copy::copy_tree(&from.join("data/content"), &root);
        content_copy::copy_tree(&from.join("data/release"), &root);
        root
    })
}

type Packets = Vec<Vec<u8>>;

/// A new character between Darkthorne and the book.
struct Player {
    gateway: Gateway,
    now: u64,
    darkthorne: u64,
    book: u64,
}

impl Player {
    fn new() -> Self {
        let content = release();
        let mut state = Gateway::content_state(content).unwrap();
        state.guid = GUID;
        state.zone_id = 0;
        state.position = [-1899.0, -39.7, 415.0];
        let gateway = Gateway::load_live(None, state, content, None).unwrap();
        let mut player = Self { gateway, now: 0, darkthorne: 0, book: 0 };
        let manifest: Value =
            serde_json::from_slice(&fs::read(content.join("startup/manifest.json")).unwrap()).unwrap();
        let version = manifest["client_version"].as_str().unwrap();
        player.gateway.handle_at(&login_with_version(GUID, version), 0).unwrap();
        let world = player.loaded();
        let named = |name: &str| {
            let drawn = world.iter().filter(|p| p.starts_with(&[35, 0, 2, 0]));
            let mut npcs = drawn.filter_map(|p| parse_add_npc(p).ok());
            npcs.find(|npc| npc.npc_name == name).unwrap_or_else(|| panic!("no {name}")).actor_id
        };
        (player.darkthorne, player.book) = (named("Darkthorne"), named("Hero's Journal"));
        player
    }

    fn send(&mut self, inner: &[u8]) -> Packets {
        self.now += 1_000;
        let outcome = self.gateway.handle_at(&wrap(inner), self.now).unwrap();
        outcome.replies.iter().map(|reply| body(reply).to_vec()).collect()
    }

    /// The client's two messages once a scene has loaded.
    fn loaded(&mut self) -> Packets {
        let mut packets = self.send(&[13, 0]);
        packets.extend(self.send(&[10, 0]));
        packets
    }

    fn talk(&mut self, guid: u64) -> Packets {
        self.send(&interact(guid));
        self.send(&select(guid, 1))
    }

    /// Takes the first quest and uses the book. Returns the answer to the book.
    fn read_the_book(&mut self) -> Packets {
        self.talk(self.darkthorne);
        let mut job = vec![26, 0, 13, 0];
        job.extend(BRAWLER.to_le_bytes());
        self.send(&job);
        self.talk(self.book)
    }
}

/// The last 47/14 of a batch: the quest and the actor it leads to.
fn pin(packets: &Packets) -> Option<(u32, u64)> {
    let pin = packets.iter().rev().find(|p| p.starts_with(&[47, 0, 14]))?;
    (pin[3] == 1).then(|| {
        let quest = u32::from_le_bytes(pin[4..8].try_into().unwrap());
        (quest, u64::from_le_bytes(pin[16..24].try_into().unwrap()))
    })
}

#[test]
fn the_way_back_to_the_giver_has_a_pin() {
    let mut player = Player::new();
    let used = player.read_the_book();
    assert_eq!(pin(&used), Some((HEROS_JOURNAL, player.darkthorne)));
}

#[test]
fn the_cave_names_its_goal_and_leaving_it_shows_the_way_back_in() {
    let mut player = Player::new();
    player.read_the_book();
    player.talk(player.darkthorne);
    player.talk(player.darkthorne);
    assert_ne!(player.gateway.state().zone_id, 0, "the cave");
    let cave = player.loaded();
    let goal = cave.iter().find(|p| p.starts_with(&[47, 0, 1])).expect("a row in the Goals box");
    assert_eq!(goal[11..15], DEFEND.to_le_bytes());

    let mut left = player.send(&chat::local_request("realm exit"));
    left.extend(player.loaded());
    assert_eq!(player.gateway.state().zone_id, 0);
    assert_eq!(pin(&left), Some((LAST_BEST_HOPE, player.darkthorne)));
    let guid = player.darkthorne.to_le_bytes();
    let marked = |p: &Vec<u8>| p.starts_with(&[35, 0, 10, 0]) && p.windows(8).any(|w| w == guid);
    assert!(left.iter().any(marked), "a mark over Darkthorne");
}
