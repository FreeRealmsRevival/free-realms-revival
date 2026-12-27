//! The Adventurer has no starter kit in `profiles.json`: it wears the creation clothes
//! `apply_identity` gives it once. A save whose Adventurer lost them could never switch back,
//! since the client's `ProcessProfileSwap` (`00bfb620`) needs Chest and Legs on every job (native
//! run 2026-11-07: the HUD job arrow stuck on "needs a chest item and a legs item").
use osfr_tools::gameplay::Gameplay;
use std::path::PathBuf;

fn release() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data/release")
}

#[path = "common/adventurer.rs"]
mod adventurer;
#[path = "common/content_copy.rs"]
mod content_copy;

fn select(game: &mut Gameplay, job: i32) -> Vec<Vec<u8>> {
    let mut request = vec![26, 0, 13, 0];
    request.extend(job.to_le_bytes());
    game.handle(&request, 1, [0.0; 3], 0).unwrap().replies
}

fn says(replies: &[Vec<u8>], text: &str) -> bool {
    replies.iter().any(|reply| String::from_utf8_lossy(reply).contains(text))
}

#[test]
fn a_bare_adventurer_is_dressed_in_its_creation_clothes_on_the_way_back() {
    let identity = adventurer::identity(&release());
    let mut game = Gameplay::load(&release(), None).unwrap();
    assert!(game.apply_identity(&identity).unwrap());
    assert_eq!(game.active_profile(), Some(1));
    select(&mut game, 43);
    assert_eq!(game.active_profile(), Some(43), "the first switch away");

    // An older save: the Adventurer's outfit is empty.
    let mut state = game.state();
    for row in state.inventory.equipment.iter_mut().filter(|row| row.profile_id == 1) {
        row.item_id = 0;
    }
    let mut game = Gameplay::load(&release(), Some(state)).unwrap();
    assert!(!game.apply_identity(&identity).unwrap(), "the identity is already applied");

    let replies = select(&mut game, 1);
    assert!(
        !says(&replies, "needs a chest item and a legs item"),
        "the switch back was refused"
    );
    assert_eq!(game.active_profile(), Some(1), "back in the Adventurer");
    let state = game.state();
    for slot in [3, 4] {
        let row = state
            .inventory
            .equipment
            .iter()
            .find(|row| row.profile_id == 1 && row.slot == slot && row.item_id != 0)
            .unwrap_or_else(|| panic!("the Adventurer wears nothing in slot {slot}"));
        let item = state.inventory.items.iter().find(|item| item.id == row.item_id).unwrap();
        assert_eq!(item.definition_id, [199, 76504][slot as usize - 3]);
    }
    // The owned creation clothes are worn again, not granted twice.
    assert_eq!(
        state.inventory.items.iter().filter(|item| item.definition_id == 199).count(),
        1
    );
}

/// A Brawler with a bought weapon in the hand and no shirt: the starter clothes fill the empty
/// slots only, at login and at a job switch, and no piece is granted a second time.
#[test]
fn a_missing_shirt_never_costs_the_worn_weapon() {
    const BRAWLER: i32 = 43;
    let content = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("a_missing_shirt");
    let _ = std::fs::remove_dir_all(&content);
    content_copy::copy_release(&content);
    let identity = adventurer::identity(&content);
    let profiles: serde_json::Value =
        serde_json::from_slice(&std::fs::read(content.join("profiles.json")).unwrap()).unwrap();
    let kit: Vec<i64> = profiles["starter_items"]["43"].as_array().unwrap().iter().filter_map(|id| id.as_i64()).collect();
    let mut game = Gameplay::load(&content, None).unwrap();
    game.apply_identity(&identity).unwrap();
    select(&mut game, BRAWLER);
    let dressed = game.state();
    let worn = |game: &Gameplay, slot: i32| {
        let state = game.state().inventory;
        let row = state.equipment.iter().find(|row| row.profile_id == BRAWLER && row.slot == slot);
        row.map_or(0, |row| row.item_id)
    };
    let (shirt, hat, starter) = (worn(&game, 3), worn(&game, 1), worn(&game, 7));
    assert!(shirt != 0 && hat != 0 && starter != 0, "the first grant is the whole kit");

    for login in [true, false] {
        let mut state = dressed.clone();
        // Another weapon of the same class, as from a shop; the starter one lies in the bag.
        let mut bought = state.inventory.items.iter().find(|item| item.id == starter).unwrap().clone();
        bought.id = 900_000;
        bought.definition_id = 75_039;
        state.inventory.items.push(bought);
        state.inventory.next_instance_id = Some(900_001);
        for row in state.inventory.equipment.iter_mut().filter(|row| row.profile_id == BRAWLER) {
            match row.slot {
                7 => row.item_id = 900_000,
                1 | 3 => row.item_id = 0,
                _ => {}
            }
        }
        if !login {
            state.profiles.as_mut().unwrap().active = 1;
        }
        let mut game = Gameplay::load(&content, Some(state)).unwrap();
        game.apply_identity(&identity).unwrap();
        if !login {
            assert_eq!(worn(&game, 3), 0, "another job is active, so the login changes nothing");
            select(&mut game, BRAWLER);
        }
        assert_eq!(game.active_profile(), Some(BRAWLER));
        assert_eq!(worn(&game, 7), 900_000, "the bought weapon stays in the hand (login {login})");
        assert_eq!((worn(&game, 3), worn(&game, 1)), (shirt, hat), "the empty slots are filled");
        let items = game.state().inventory.items;
        for piece in &kit {
            let copies = items.iter().filter(|item| i64::from(item.definition_id) == *piece).count();
            assert!(copies <= 1, "starter piece {piece} was granted {copies} times");
        }
    }
}
