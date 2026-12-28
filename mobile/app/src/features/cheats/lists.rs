//! What the menu for cheats offers: the kinds and the names are those of the launcher's Cheats page
//! (`launcher/src/cheats.rs`), the lists come from the server's own content on this device.
use super::super::bag::thousands;
use crate::icons::Icon;
use osfr_tools::{
    character_admin::{ItemFilter, item_label},
    inventory::Inventory,
};
use serde_json::Value;
use std::{fmt::Write, path::Path};

/// A kind of item, by the item table's type or category.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sort {
    All,
    Type(i32),
    Category(i32),
}

use Sort::{All, Category, Type};

pub const KINDS: [(&str, Sort); 29] = [
    ("Everything", All),
    ("Pets", Type(2)),
    ("Pet clothes", Type(3)),
    ("Mounts", Type(19)),
    ("Karts", Type(11)),
    ("House lots", Type(16)),
    ("Furniture", Category(53)),
    ("Decorations", Category(54)),
    ("Wall hangings", Category(52)),
    ("Outdoor", Category(57)),
    ("Exterior", Category(56)),
    ("Building blocks", Category(147)),
    ("More building blocks", Category(4)),
    ("Hats", Category(101)),
    ("Shirts and dresses", Category(103)),
    ("Pants", Category(104)),
    ("Shoes", Category(105)),
    ("Gloves", Category(102)),
    ("Jewelry", Category(108)),
    ("Shoulders and backs", Category(106)),
    ("Costumes", Category(201)),
    ("Hair, eyes and face", Type(12)),
    ("Weapons", Category(207)),
    ("Tools", Category(107)),
    ("Food", Category(10)),
    ("Potions", Category(9)),
    ("Recipes", Type(5)),
    ("Trading cards", Type(7)),
    ("Titles", Type(13)),
];

/// The server names a battle after the enemy that starts it; these are the names players know.
fn battle_name(id: u64) -> Option<&'static str> {
    Some(match id {
        96 => "Troll Summoner Madness",
        12301 => "Bixies Gone Wild",
        12302 => "Band of Robgoblins",
        12303 => "Stone Heart's Hideaway",
        12310 => "Petty Yetis",
        12311 => "Pixie Hunters",
        12340 => "The Bandit Thugamug",
        12350 => "Sheep Watch",
        12360 => "Bandit Hideout",
        12370 => "Bixie Hive",
        12400 => "King of the Ring",
        _ => return None,
    })
}

/// A name and what is typed for it.
pub type Choice = (String, String);

#[derive(Default)]
pub struct Lists {
    pub places: Vec<Choice>,
    pub battles: Vec<Choice>,
    /// Their command waits for `on`, `off` or `calendar`.
    pub events: Vec<Choice>,
}

impl Lists {
    pub fn load(content: &Path) -> Self {
        let rows = |file: &str, list: &str| {
            let text = std::fs::read(content.join(file)).unwrap_or_default();
            let mut all: Value = serde_json::from_slice(&text).unwrap_or_default();
            match all[list].take() {
                Value::Array(rows) => rows,
                _ => {
                    log::error!("{file} has no {list}");
                    Vec::new()
                }
            }
        };
        Self::of(rows("travel.json", "points"), rows("field_battles.json", "battles"), rows("event_calendar.json", "events"))
    }

    pub fn of(points: Vec<Value>, battles: Vec<Value>, events: Vec<Value>) -> Self {
        let place = |row: &Value| {
            let at = row["spawn"].as_array().filter(|at| at.len() == 3)?;
            let [x, y, z] = [0, 1, 2].map(|i| at[i].as_f64().map(|n| n as f32));
            Some((row["name"].as_str()?.to_owned(), format!("goto {} {} {}", x?, y?, z?)))
        };
        let battle = |row: &Value| {
            let id = row["id"].as_u64()?;
            Some((battle_name(id).or(row["spawner"]["name"].as_str())?.to_owned(), format!("battle {id}")))
        };
        let event = |row: &Value| Some((row["name"].as_str()?.to_owned(), format!("event season {}", row["key"].as_str()?)));
        let mut places: Vec<Choice> = points.iter().filter_map(place).collect();
        places.sort_by(|a, b| a.0.cmp(&b.0));
        for group in places.chunk_by_mut(|a, b| a.0 == b.0).filter(|group| group.len() > 1) {
            for (i, place) in group.iter_mut().enumerate() {
                let _ = write!(place.0, " ({})", i + 1);
            }
        }
        let mut battles: Vec<Choice> = battles.iter().filter_map(battle).collect();
        battles.extend([("Pirate ships".into(), "pirates 1".into()), ("Kart garage".into(), "garage".into())]);
        battles.sort_by(|a, b| a.0.cmp(&b.0));
        Self { places, battles, events: events.iter().filter_map(event).collect() }
    }
}

/// One item of the server's table.
#[derive(Clone, Debug, PartialEq)]
pub struct Thing {
    pub id: i32,
    pub name: String,
    /// The name in small letters, to look for.
    small: String,
    pub icon: Icon,
    kind: i32,
    category: i32,
}

/// All of them by name, those without one last. Slow: some 58,000 rows.
pub fn things(content: &Path) -> std::io::Result<Vec<Thing>> {
    let table = Inventory::load(content, None)?;
    let any = ItemFilter::default();
    let thing = |id| {
        let what = any.details(&table, id)?;
        let name = clean_name(&item_label(&table, id).0, id);
        let small = name.to_lowercase();
        Some(Thing { id, small, name, icon: Icon::item(what.icon, 0, what.icon_tint), kind: what.item_type, category: what.category })
    };
    let mut all: Vec<Thing> = table.definition_ids().filter_map(thing).collect();
    let nameless = |thing: &Thing| thing.name == format!("Item {}", thing.id);
    all.sort_by_cached_key(|thing| (nameless(thing), thing.small.clone(), thing.id));
    Ok(all)
}

/// Those of this kind whose name has these words, or the one with this number: their places in `all`.
pub fn find(all: &[Thing], kind: Sort, words: &str) -> Vec<usize> {
    let words = words.trim().to_lowercase();
    let id = words.parse::<i32>().ok();
    let fits = |thing: &Thing| {
        let kind = match kind {
            All => true,
            Type(kind) => thing.kind == kind,
            Category(category) => thing.category == category,
        };
        kind && (id == Some(thing.id) || thing.small.contains(&words))
    };
    all.iter().enumerate().filter(|(_, thing)| fits(thing)).map(|(at, _)| at).collect()
}

/// The game's names carry grammar notes, as in `{n}Hightops{pl="Hightops"}`.
fn clean_name(raw: &str, id: i32) -> String {
    let mut depth = 0_u32;
    let mut name = String::new();
    for c in raw.chars().filter(|c| !c.is_control()) {
        match c {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            _ if depth == 0 => name.push(c),
            _ => {}
        }
    }
    let name = name.trim();
    if name.is_empty() || name.starts_with('#') { format!("Item {id}") } else { name.to_owned() }
}

/// The names in `Marks: home (zone 0, -12, 34); shop (zone 0, 1, 2).`
pub fn spots(line: &str) -> Vec<String> {
    let list = line.strip_prefix("Marks: ").into_iter().flat_map(|list| list.split("; "));
    list.filter_map(|spot| Some(spot.rsplit_once(" (zone ")?.0.to_owned())).collect()
}

/// A spot's name as the server keeps it: small letters, and nothing that its list is parted with.
pub fn spot_name(typed: &str, known: &[String]) -> String {
    let plain: String = typed.chars().map(|c| if c.is_alphanumeric() || c == '\'' || c == '-' { c } else { ' ' }).collect();
    let name = plain.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    if !name.is_empty() {
        return name;
    }
    (1..).map(|n| format!("spot {n}")).find(|name| !known.contains(name)).unwrap_or_default()
}

/// Whether the server did it, and what it said in words for this menu. `name` is what the command was about, and
/// `job` gives the name of a job.
pub fn answer(line: &str, name: &str, job: impl Fn(i32) -> Option<String>) -> (bool, String) {
    let rest = |start: &str| line.strip_prefix(start);
    let gave = rest("Gave ").and_then(|rest| rest.split_once(' ')).and_then(|(count, what)| Some((count.parse().ok()?, what)));
    let said = if let Some((count, what)) = gave {
        // `Gave 3 x item 512.`, `Gave 1000 coins.`
        let what = if what.starts_with("x item ") { format!("x {name}.") } else { what.into() };
        format!("Gave {} {what}", thousands(count))
    } else if let Some((id, level)) = rest("Job ").and_then(|rest| rest.split_once(" is now level ")) {
        let job = id.parse().ok().and_then(job).unwrap_or_else(|| "Your job".into());
        format!("{job} is now level {level}")
    } else if rest("Marked ").is_some() {
        format!("Saved \"{name}\".")
    } else if rest("Developer teleport: ").is_some() {
        format!("You're at {name}.")
    } else if let Some((event, _)) = line.split_once(". Active now: ") {
        // `snow_days (Snow Days): on, running by hand until ...`
        let state = event.split_once("): ").map_or(event, |(_, state)| state);
        match state.split_once(", ") {
            Some(("on", _)) => format!("{name} is on now."),
            Some(("off", _)) => format!("{name} is off now."),
            Some(("calendar", now)) => {
                format!("{name} follows the calendar and is {} now.", if now.starts_with("not ") { "off" } else { "on" })
            }
            _ => format!("{name}: {state}."),
        }
    } else if ["Health and energy", "God mode o"].iter().any(|start| rest(start).is_some()) {
        line.into()
    } else if rest("Developer teleport is refused").is_some() {
        let why = if line.contains("knocked out") { "while you're knocked out." } else { "during a fight. Win or leave it first." };
        return (false, format!("You can't travel {why}"));
    } else if line.starts_with("No encounter") {
        return (false, "You're not in a fight.".into());
    } else if let Some((_, why)) = rest("Can't start battle ").and_then(|rest| rest.split_once(": ")) {
        let level = why.strip_prefix("combat level ").and_then(|why| why.strip_suffix(" required"));
        return (false, level.map_or_else(|| format!("Can't start {name}: {why}"), |level| format!("{name} needs a fighting job of level {level}.")));
    } else if rest("Mark ").is_some_and(|rest| rest.contains(" is in zone ")) {
        return (false, "You saved that spot in another place. Go there first.".into());
    } else {
        return (false, line.into());
    };
    (true, said)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{cheats, worlds};
    use serde_json::json;

    #[test]
    fn what_is_typed_and_what_is_said() {
        let row = |value: Value| value.as_array().unwrap().clone();
        let lists = Lists::of(
            row(json!([{"name": "Table", "spawn": [1.5, 2, -3]}, {"name": "Sanctuary", "spawn": [0, 0, 0]}, {"name": "Table", "spawn": [4, 5, 6]}, {"name": "Nowhere"}])),
            row(json!([{"id": 96, "spawner": {"name": "Troll"}}, {"id": 7, "spawner": {"name": "New Boss"}}])),
            row(json!([{"key": "snow_days", "name": "Snow Days"}])),
        );
        let pair = |name: &str, command: &str| (name.to_owned(), command.to_owned());
        assert_eq!(lists.places, [pair("Sanctuary", "goto 0 0 0"), pair("Table (1)", "goto 1.5 2 -3"), pair("Table (2)", "goto 4 5 6")]);
        assert!(lists.battles.contains(&pair("Troll Summoner Madness", "battle 96")) && lists.battles.contains(&pair("New Boss", "battle 7")));
        assert_eq!(lists.events, [pair("Snow Days", "event season snow_days")]);

        assert_eq!([clean_name("{n}Hightops{pl=\"Hightops\"}", 4), clean_name("#4", 4)], ["Hightops", "Item 4"]);
        assert_eq!(spots("Marks: home (zone 0, -12, 34); my shop (zone 2, 1, 2)."), ["home", "my shop"]);
        assert!(spots("No marks yet. Type realm mark <name> to save the spot you're standing on.").is_empty());
        assert_eq!(spot_name(" My; shop (zone 0) ", &[]), "my shop zone 0");
        assert_eq!(spot_name(" ", &["spot 1".into()]), "spot 2");

        let said = |line: &str| answer(line, "Sun Hat", |id| (id == 3).then(|| "Chef".into()));
        for (line, words) in [
            ("Gave 1000 coins.", "Gave 1,000 coins."),
            ("Gave 100000 Station Cash.", "Gave 100,000 Station Cash."),
            ("Gave 3 x item 512.", "Gave 3 x Sun Hat."),
            ("Job 3 is now level 5.", "Chef is now level 5."),
            ("Developer teleport: x 1.0, y 2.00, z 3.0.", "You're at Sun Hat."),
            ("snow_days (Snow Days): on, running by hand until 2027-01-01, then by its dates. Active now: snow_days.", "Sun Hat is on now."),
            ("snow_days (Snow Days): calendar, not running, next starts 2027-10-01 00:00. Active now: none.", "Sun Hat follows the calendar and is off now."),
        ] {
            assert_eq!(said(line), (true, words.into()));
        }
        for (line, words) in [
            ("Can't do that: your account role doesn't allow this command.", "Can't do that: your account role doesn't allow this command."),
            ("No encounter is active.", "You're not in a fight."),
            ("Can't start battle 12360: combat level 9 required", "Sun Hat needs a fighting job of level 9."),
        ] {
            assert_eq!(said(line), (false, words.into()));
        }
    }

    #[test]
    fn nothing_turns_cheats_on_in_somebody_elses_world() {
        let login = "192.0.2.1:20042".parse().unwrap();
        let realm = freerealms_net::Realm { login, broker: login, server_id: [1; 32], handle: "guest".into(), key: [2; 32], login_key: [3; 16] };
        worlds::arrived(Some(&worlds::Trip { realm, who: None, name: String::new() }));
        cheats::turn(true);
        assert_eq!((cheats::take_wanted(), cheats::standing()), (None, None));
        worlds::arrived(None);
    }
}
