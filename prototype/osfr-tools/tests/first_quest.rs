//! A new character's first two quests through the server's own path: the release content, a live
//! gateway load, login, and the packets the client sends. Each test reads what it would be sent.
#[path = "common/content_copy.rs"]
#[allow(dead_code)]
mod content_copy;
#[path = "common/gateway_packets.rs"]
#[allow(dead_code)]
mod gateway_packets;

#[path = "common/smelting_movie.rs"]
#[allow(dead_code)]
mod smelting_movie;

use gateway_packets::{body, interact, login_with_version, select, wrap};
use osfr_tools::{
    character_store::CharacterState, chat, gameplay::GameplayState, gateway::Gateway,
    inventory::InventoryItem,
    opening::OpeningEngine,
    startup_world::{parse_add_npc, NpcSpawn},
};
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
/// The Farnums' names. The world's own rows draw them, by these ids and without a literal name.
const PAPPY: i32 = 19_091;
const MAE: i32 = 46_913;
const CLEETUS: i32 = 5_101_863;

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
    npcs: Vec<NpcSpawn>,
}

impl Player {
    fn new() -> Self {
        let mut state = Gateway::content_state(release()).unwrap();
        state.guid = GUID;
        state.zone_id = 0;
        state.position = [-1899.0, -39.7, 415.0];
        Self::load(state, None)
    }

    fn load(state: CharacterState, saved: Option<GameplayState>) -> Self {
        let content = release();
        let gateway = Gateway::load_live(None, state, content, saved).unwrap();
        let mut player = Self { gateway, now: 0, darkthorne: 0, book: 0, npcs: Vec::new() };
        let manifest: Value =
            serde_json::from_slice(&fs::read(content.join("startup/manifest.json")).unwrap()).unwrap();
        let version = manifest["client_version"].as_str().unwrap();
        player.gateway.handle_at(&login_with_version(GUID, version), 0).unwrap();
        let world = player.loaded();
        let drawn = world.iter().filter(|p| p.starts_with(&[35, 0, 2, 0]));
        player.npcs = drawn.filter_map(|p| parse_add_npc(p).ok()).collect();
        let named = |name: &str| player.npcs.iter().find(|npc| npc.npc_name == name).map(|npc| npc.actor_id);
        (player.darkthorne, player.book) =
            (named("Darkthorne").expect("Darkthorne"), named("Hero's Journal").expect("the book"));
        player
    }

    /// A player at `position` who has just finished every quest before `quest`.
    fn before(quest: u32, position: [f32; 3]) -> Self {
        let content: Value =
            serde_json::from_slice(&fs::read(release().join("opening.json")).unwrap()).unwrap();
        let mut save = Player::new().gateway.snapshot();
        let stages = &mut save.gameplay.as_mut().unwrap().opening.as_mut().unwrap().stages;
        for row in content["stages"].as_array().unwrap().iter().take_while(|row| row["id"] != quest) {
            let stage = stages.get_mut(&(row["id"].as_u64().unwrap() as u32)).unwrap();
            (stage.accepted, stage.completed, stage.rewarded) = (true, true, true);
            let goals = row["objectives"].as_array().unwrap();
            stage.counts = goals.iter().map(|goal| goal["required"].as_u64().unwrap() as u32).collect();
        }
        save.character.position = position;
        Self::load(save.character, save.gameplay)
    }

    fn counts(&self, quest: u32) -> Vec<u32> {
        self.gateway.snapshot().gameplay.unwrap().opening.unwrap().stages[&quest].counts.clone()
    }

    fn farnum(&self, name: i32) -> u64 {
        self.npcs.iter().find(|npc| npc.name_string_id == name).expect("a Farnum").actor_id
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

    /// 49/2, the answer to an offer.
    fn answer(&mut self, quest: u32, yes: bool) -> Packets {
        let mut reply = vec![49, 0, 2, 0, 0, 0];
        reply.extend(quest.to_le_bytes());
        reply.push(u8::from(yes));
        self.send(&reply)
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

/// The quest a batch offers with 49/1.
fn offer(packets: &Packets) -> Option<u32> {
    let offer = packets.iter().find(|p| p.starts_with(&[49, 0, 1, 0]))?;
    Some(u32::from_le_bytes(offer[6..10].try_into().unwrap()))
}

#[test]
fn the_second_quest_is_offered_at_the_hand_in_and_can_be_declined() {
    let mut player = Player::new();
    player.read_the_book();
    let handed_in = player.talk(player.darkthorne);
    let done = handed_in.iter().position(|p| p.starts_with(&[49, 0, 4, 0])).expect("the first quest is done");
    let next = handed_in.iter().position(|p| p.starts_with(&[49, 0, 1, 0])).expect("the next offer");
    assert!(done < next);
    assert_eq!(offer(&handed_in), Some(LAST_BEST_HOPE));

    let declined = player.answer(LAST_BEST_HOPE, false);
    assert!(!declined.iter().any(|p| p.starts_with(&[49, 0, 3, 0])), "declined, yet added");
    assert_eq!(player.gateway.state().zone_id, 0, "declined, yet in the cave");
    assert_eq!(offer(&player.talk(player.darkthorne)), Some(LAST_BEST_HOPE), "she asks again");
    let accepted = player.answer(LAST_BEST_HOPE, true);
    assert!(accepted.iter().any(|p| p.starts_with(&[49, 0, 3, 0])));
}

/// Pappy's words and the reward come before the quest is paid.
#[test]
fn an_opening_quest_ends_with_its_end_screen() {
    const PAPPY_THANKS: u32 = 4_419_565;
    let mut player = Player::new();
    player.read_the_book();
    let coins = |player: &Player| player.gateway.snapshot().gameplay.unwrap().inventory.coins;
    player.talk(player.darkthorne);
    // The cave is won and she sent the player on: straight to that save, and next to Pappy.
    let mut save = player.gateway.snapshot();
    let stages = &mut save.gameplay.as_mut().unwrap().opening.as_mut().unwrap().stages;
    let hope = stages.get_mut(&LAST_BEST_HOPE).unwrap();
    (hope.accepted, hope.counts) = (true, vec![1, 0]);
    save.character.position = [-2182.0, -31.5, 328.0];
    let mut player = Player::load(save.character, save.gameplay);
    let before = coins(&player);
    let pappy = player.farnum(PAPPY);
    let screen = player.talk(pappy);
    let end = screen.iter().find(|p| p.starts_with(&[49, 0, 13, 0])).expect("the end screen");
    assert_eq!(end[18..22], PAPPY_THANKS.to_le_bytes());
    assert_eq!(coins(&player), before);
    let mut close = vec![49, 0, 14, 0, 0, 0];
    close.extend(LAST_BEST_HOPE.to_le_bytes());
    let paid = player.send(&close);
    assert!(coins(&player) > before);
    assert_eq!(offer(&paid), Some(910_003), "he goes on with his own quest");
    let after = coins(&player);
    player.send(&close);
    assert_eq!(coins(&player), after, "a second close pays nothing");
}

/// A yes that comes too late: the client keeps its bars down until 26/29.
#[test]
fn a_refused_yes_gives_the_bars_back() {
    let mut player = Player::new();
    player.read_the_book();
    player.talk(player.darkthorne);
    let mut save = player.gateway.snapshot();
    save.character.position = [-2182.0, -31.5, 328.0];
    let mut away = Player::load(save.character, save.gameplay);
    let refused = away.answer(LAST_BEST_HOPE, true);
    assert!(!refused.iter().any(|p| p.starts_with(&[49, 0, 3, 0])), "too far away, yet added");
    assert!(refused.iter().any(|p| p.starts_with(&[26, 0, 29, 0])));
}

/// The cave refuses a player who is down, so the quest that leads into it stays untaken.
#[test]
fn a_yes_while_knocked_out_takes_no_quest_and_gives_the_bars_back() {
    let mut player = Player::new();
    player.read_the_book();
    assert_eq!(offer(&player.talk(player.darkthorne)), Some(LAST_BEST_HOPE));
    let full = player.gateway.snapshot().gameplay.unwrap().encounter.unwrap().player_health;
    player.gateway.receive_field_damage(full, player.now, true).unwrap();
    let refused = player.answer(LAST_BEST_HOPE, true);
    assert!(refused.iter().any(|p| p.starts_with(&[26, 0, 29, 0])));
    assert!(!refused.iter().any(|p| p.starts_with(&[49, 0, 3, 0])), "knocked out, yet added");
    let opening = player.gateway.snapshot().gameplay.unwrap().opening.unwrap();
    assert!(!opening.stages[&LAST_BEST_HOPE].accepted);
    assert_eq!(player.gateway.state().zone_id, 0);
}

/// Play in the Games window makes the quest's bars anywhere. They used the quest's only ore up and
/// did not count. Bars made before the quest is taken still do not.
#[test]
fn the_quests_bars_count_wherever_they_are_smelted() {
    const FORGING_FOR_REINFORCEMENTS: u32 = 910_015;
    const MINER: i32 = 14;
    /// The Copper Bar's row in the Games window.
    const COPPER_BAR: u32 = 516;
    let ore = |save: &mut GameplayState| {
        let mut id = save.inventory.items.iter().map(|item| item.id).max().unwrap_or(0);
        for (definition_id, count) in [(2739, 5), (879, 3)] {
            id += 1;
            save.inventory.items.push(InventoryItem {
                definition_id,
                tint: 0,
                id,
                count,
                consumed_count: 0,
                stored_count: 0,
                last_cast_time: 0,
                rental: None,
                ability_count: 0,
                activate_enabled: true,
            });
        }
        save.inventory.next_instance_id = Some(i64::from(id) + 1);
        save.profiles.as_mut().unwrap().unlocked.extend([MINER, 16]);
    };
    let smelt = |player: &mut Player| {
        let mut play = vec![167, 0, 1, 2];
        play.extend(COPPER_BAR.to_le_bytes());
        play.extend(0_u32.to_le_bytes());
        player.send(&play);
        smelting_movie::play(&mut player.gateway, player.now);
    };
    let farm = [-2078.4, -55.6, 200.8];
    let away = [-2182.0, -31.5, 328.0];

    let mut save = Player::before(FORGING_FOR_REINFORCEMENTS, away).gateway.snapshot();
    ore(save.gameplay.as_mut().unwrap());
    let mut early = Player::load(save.character, save.gameplay);
    smelt(&mut early);
    assert_eq!(early.counts(FORGING_FOR_REINFORCEMENTS), [0; 4], "not taken yet");

    let mut save = early.gateway.snapshot();
    save.character.position = farm;
    let mut taker = Player::load(save.character, save.gameplay);
    taker.talk(taker.farnum(CLEETUS));
    taker.answer(FORGING_FOR_REINFORCEMENTS, true);
    let mut save = taker.gateway.snapshot();
    // Another job: Play switches into the Miner, which is the goal before the bars.
    save.gameplay.as_mut().unwrap().profiles.as_mut().unwrap().active = BRAWLER;
    let opening = save.gameplay.as_mut().unwrap().opening.as_mut().unwrap();
    opening.stages.get_mut(&FORGING_FOR_REINFORCEMENTS).unwrap().counts = vec![0; 4];
    save.character.position = away;
    let mut far = Player::load(save.character, save.gameplay);
    smelt(&mut far);
    assert_eq!(far.counts(FORGING_FOR_REINFORCEMENTS), [1, 5, 0, 0]);
}

/// The quest gives its supplies and the hammer once. Whoever lost them asks the giver again.
#[test]
fn the_giver_replaces_what_the_open_goal_needs() {
    const HAMMER: i32 = 30_280;
    let count = |player: &Player, id: i32| -> u32 {
        let items = player.gateway.snapshot().gameplay.unwrap().inventory.items;
        items.iter().filter(|item| item.definition_id == id).map(|item| item.count).sum()
    };
    for (quest, giver, position, counts, lost, need) in [
        (910_004, MAE, [-2112.8, -56.5, 208.5], vec![1, 1, 1, 4, 4, 0], 2_862, 4),
        (910_007, CLEETUS, [-2078.4, -55.6, 200.8], vec![1, 0, 0], HAMMER, 1),
    ] {
        let mut taker = Player::before(quest, position);
        taker.talk(taker.farnum(giver));
        taker.answer(quest, true);
        let mut save = taker.gateway.snapshot();
        let game = save.gameplay.as_mut().unwrap();
        game.inventory.items.retain(|item| item.definition_id != lost);
        let stage = game.opening.as_mut().unwrap().stages.get_mut(&quest).unwrap();
        assert!(stage.accepted);
        stage.counts = counts;
        let mut player = Player::load(save.character, save.gameplay);
        assert_eq!(count(&player, lost), 0);
        for _ in 0..2 {
            player.talk(player.farnum(giver));
            assert_eq!(count(&player, lost), need, "quest {quest}");
        }
    }
}

/// The one before sends the player on, in the original's words. Whoever goes to the giver without
/// a yes is asked there, with the quest's description.
#[test]
fn the_farnums_send_the_player_to_each_other() {
    const AT_PAPPY: [f32; 3] = [-2182.0, -31.5, 328.0];
    const AT_MAE: [f32; 3] = [-2112.8, -56.5, 208.5];
    const AT_CLEETUS: [f32; 3] = [-2078.4, -55.6, 200.8];
    let content: Value =
        serde_json::from_slice(&fs::read(release().join("opening.json")).unwrap()).unwrap();
    let rows = content["stages"].as_array().unwrap();
    let text = |window: &Packets| {
        let packet = window.iter().find(|p| p.starts_with(&[49, 0, 1, 0])).expect("an offer");
        u64::from(u32::from_le_bytes(packet[10..14].try_into().unwrap()))
    };
    for (quest, (sender, from), (giver, to)) in [
        (910_004, (PAPPY, AT_PAPPY), (MAE, AT_MAE)),
        (910_005, (MAE, AT_MAE), (CLEETUS, AT_CLEETUS)),
        (910_008, (CLEETUS, AT_CLEETUS), (PAPPY, AT_PAPPY)),
    ] {
        let row = rows.iter().find(|row| row["id"] == quest).unwrap();
        let mut early = Player::before(quest, to);
        let giver_guid = early.farnum(giver);

        let state = early.gateway.snapshot().gameplay.unwrap().opening;
        let engine = OpeningEngine::load(release(), state).unwrap();
        let at = engine.stages().iter().position(|stage| stage.id == quest).unwrap();
        let [before, stage] = [&engine.stages()[at - 1], &engine.stages()[at]];
        assert!(engine.marker(before.turnin_guid).is_some(), "quest {quest}: a mark over the sender");
        assert!(engine.marker(stage.giver_guid).is_none(), "quest {quest}: none over the giver");

        let mut player = Player::before(quest, from);
        let window = player.talk(player.farnum(sender));
        assert_eq!(offer(&window), Some(quest));
        assert_eq!(text(&window), row["title_id"].as_u64().unwrap() - 1);
        let accepted = player.answer(quest, true);
        assert!(accepted.iter().any(|p| p.starts_with(&[49, 0, 3, 0])), "quest {quest} is taken");
        assert_eq!(player.counts(quest)[0], 0, "the walk is still to do");
        assert_eq!(pin(&accepted), Some((quest, giver_guid)));

        let mut save = player.gateway.snapshot();
        save.character.position = to;
        let mut there = Player::load(save.character, save.gameplay);
        there.talk(giver_guid);
        assert_eq!(there.counts(quest)[0], 1, "quest {quest}: the giver was reached");

        let window = early.talk(giver_guid);
        assert_eq!(offer(&window), Some(quest));
        assert_eq!(text(&window), row["description_id"].as_u64().unwrap());
    }
}

#[test]
fn the_cave_names_its_goal_and_leaving_it_shows_the_way_back_in() {
    let mut player = Player::new();
    player.read_the_book();
    player.talk(player.darkthorne);
    player.answer(LAST_BEST_HOPE, true);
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
