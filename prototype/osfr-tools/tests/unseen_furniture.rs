//! Furniture that nobody can see (`data/content/unseen_furniture.json`) is in no shop and in no
//! prize, and a player who owns a piece keeps it.
use osfr_tools::{
    coin_shop::{self, CoinShop, StoreCatalogue},
    inventory::Inventory,
    station_cash::Wallet,
    unseen_furniture,
};
use serde_json::Value;
use std::{collections::BTreeSet, fs, path::{Path, PathBuf}};

fn data() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")
}

fn read(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn json_files(directory: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            json_files(&path, found);
        } else if path.extension().is_some_and(|kind| kind == "json") {
            found.push(path);
        }
    }
}

/// True for a key whose numbers are items: its own name or its parent's says so, and it isn't a
/// text, picture, effect or model of the item.
fn names_items(parent: &str, key: &str) -> bool {
    const ITEMS: [&str; 12] = [
        "item", "reward", "prize", "wheel", "output", "pack_contents", "loot", "gift", "kit",
        "ingredient", "definition", "drop",
    ];
    const OTHERS: [&str; 8] = ["name", "string", "text", "description", "icon", "effect", "model", "previous_offer"];
    ITEMS.iter().any(|word| key.contains(word) || parent.contains(word))
        && !OTHERS.iter().any(|word| key.contains(word))
}

/// Every place under `value` that gives an item of `unseen`, as `parent/key: id`.
fn sources(value: &Value, parent: &str, key: &str, unseen: &BTreeSet<i32>, found: &mut Vec<String>) {
    let listed = |id: i64| i32::try_from(id).is_ok_and(|id| unseen.contains(&id));
    match value {
        Value::Number(number) => {
            if names_items(parent, key) && number.as_i64().is_some_and(listed) {
                found.push(format!("{parent}/{key}: {number}"));
            }
        }
        Value::Array(values) => {
            values.iter().for_each(|value| sources(value, parent, key, unseen, found));
        }
        Value::Object(fields) => {
            for (name, value) in fields {
                if names_items(parent, key) && name.parse().is_ok_and(listed) {
                    found.push(format!("{parent}/{key}: {name}"));
                }
                sources(value, key, name, unseen, found);
            }
        }
        _ => {}
    }
}

#[test]
fn furniture_nobody_can_see_is_neither_sold_nor_won() {
    let content = data().join("content");
    let unseen = unseen_furniture::load(&content).unwrap();
    assert_eq!(unseen.len(), 56);

    // The search finds a prize, a pack and a plain list, and leaves an effect or a name alone.
    let example = serde_json::json!({
        "wheel": [{"item_id": 16_014}],
        "pack_contents": {"16015": 1},
        "rewards": [16_016],
        "pose": {"effect": {"id": 16_017}},
        "items": [{"name_id": 16_018}],
    });
    let mut found = Vec::new();
    sources(&example, "", "", &unseen, &mut found);
    assert_eq!(found.len(), 3, "{found:?}");

    // Quests, recipes, wheels, chests, gifts, prizes, achievements, vendors, starter kits: all the
    // content except the tables that only describe items.
    let mut files = Vec::new();
    json_files(&data(), &mut files);
    let described = [
        "housing_fixtures.json", "item-table.json", "item-table-supplement.json", unseen_furniture::FILE,
    ];
    files.retain(|path| !described.iter().any(|name| path.ends_with(name)));
    assert!(files.len() > 100, "the shipped content");
    for path in files {
        let mut value = read(&path);
        if path.ends_with("stores.json") {
            // Its rows stay, for the price the piece had. The shop below must not offer them.
            value.as_object_mut().unwrap().remove("items").unwrap();
        }
        let mut found = Vec::new();
        sources(&value, "", "", &unseen, &mut found);
        assert!(found.is_empty(), "{}: {found:?}", path.display());
    }

    let release = data().join("release");
    let inventory = Inventory::load(&release, None).unwrap();
    let catalogue = StoreCatalogue::load(&content.join("stores.json")).unwrap();
    let mut shop =
        CoinShop::new(&release, inventory, catalogue, usize::MAX, None, Wallet::default()).unwrap();
    shop.follow_events(|_| Some(1));
    let fixtures = read(&content.join("housing_fixtures.json"));
    let placeable: BTreeSet<i64> = (fixtures["rows"].as_array().unwrap().iter())
        .map(|row| row["item_definition_id"].as_i64().unwrap())
        .collect();
    for &id in &unseen {
        assert!(shop.sc_catalogue().listing(id as u32).is_none(), "{id} is in the Marketplace");
        shop.open_merchant(vec![id], false);
        let result = shop.buy(1, id, 1).unwrap().result_code;
        assert!(
            matches!(result, coin_shop::RESULT_INVALID_ITEM | coin_shop::RESULT_SERVICE_UNAVAILABLE),
            "{id} sells for coins: {result}"
        );
        // An owner's piece is still an item, and still one that can be placed.
        assert!(shop.inventory().has_definition(id) && placeable.contains(&i64::from(id)), "{id}");
    }
    // A neighbour on the shelf that can be seen is still for sale.
    assert!(shop.sc_catalogue().listing(16_828).is_some());
}
