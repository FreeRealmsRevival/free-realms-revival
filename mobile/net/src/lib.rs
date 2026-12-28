//! The non-graphical half of the mobile client: [`Solo`] runs the gateway and the login server on
//! threads of the app, and [`Client`] plays on it or on somebody's realm. See `README.md`.
mod cheats;
mod client;
mod creator;
mod looks;
mod packets;
mod reason;
mod scores;
mod solo;
pub mod wire;

use std::collections::HashMap;

pub use cheats::take_back as take_back_cheats;
pub use client::{Character, CharacterRow, Client, NO_ANSWER, NOT_IN_YET, NOT_LET_IN, Realm, characters, check_name, create, delete, server_identity};
pub use creator::{Choice, Draft, Kind, Offer, Part, Verdict};
pub use looks::{StartingLook, new_character};
pub use osfr_tools::{
    identity::NativeCreation, login::client_key as login_key,
    startup_world::NpcAttachment as Attachment,
};
pub use packets::{Actor, ActorKind, Event, Zone, events, marked, text};
pub use reason::Reason;
pub use scores::{Score, high_scores};
#[cfg(any(feature = "staff", not(any(target_os = "ios", target_os = "android"))))]
pub use solo::staff_for_tests;
pub use solo::{MAX_CHARACTERS, OLD_SAVE, SILENT, Solo, SoloConfig, StartError, device_key, keep_login_key, kept_login_key};

/// What our server says and the original locale lacks. The PC's launcher writes the same rows into the
/// player's locale; here the file stays as it was downloaded, and they are added in memory.
const ADDITIONS: &str = include_str!("../../../prototype/osfr-tools/data/release/locale-additions.json");

/// The words of our own packs, by text id. A PC's launcher puts a pack into the player's game before a server that uses
/// it is visited; here nobody does, and quests, signs and fights of a pack would say nothing. The ids of two packs
/// never meet. Mods of other people stay without words.
const PACKS: [&str; 11] = [
    include_str!("../../../packs/plus-area-lost-property-room/text/en_us.json"),
    include_str!("../../../packs/plus-dungeon-remembers/text/en_us.json"),
    include_str!("../../../packs/plus-dungeon-soup/text/en_us.json"),
    include_str!("../../../packs/plus-dungeon-tears/text/en_us.json"),
    include_str!("../../../packs/plus-expansion-unfinished-tales/text/en_us.json"),
    include_str!("../../../packs/plus-foes-big-nap/text/en_us.json"),
    include_str!("../../../packs/plus-home-open-door/text/en_us.json"),
    include_str!("../../../packs/plus-mounts-garage/text/en_us.json"),
    include_str!("../../../packs/plus-outfits-oddjobs/text/en_us.json"),
    include_str!("../../../packs/plus-porters-wardrobe/text/en_us.json"),
    include_str!("../../../packs/plus-story-littlest-seed/text/en_us.json"),
];

/// Give text ids their words, for actor names and speech: `client` is the folder with the player's
/// own `locale/en_us_data.dat`. The solo server does this itself. Once per process; later calls
/// change nothing.
pub fn load_names(client: &std::path::Path) -> Result<(), String> {
    let file = client.join("locale").join("en_us_data.dat");
    let mut rows = osfr_tools::world_text::locale_rows(&file)
        .map_err(|error| format!("{}: {error}", file.display()))?;
    let additions: serde_json::Value =
        serde_json::from_str(ADDITIONS).map_err(|error| format!("the text in the app: {error}"))?;
    for row in additions["rows"].as_array().into_iter().flatten() {
        if let (Some(hash), Some(text)) = (row["hash"].as_u64(), row["text"].as_str())
            && let Ok(hash) = u32::try_from(hash)
        {
            // A row of the player's own locale always wins, as in the launcher.
            rows.entry(hash).or_insert_with(|| text.into());
        }
    }
    for pack in PACKS {
        let texts: HashMap<i32, String> =
            serde_json::from_str(pack).map_err(|error| format!("the packs' text in the app: {error}"))?;
        for (id, text) in texts {
            rows.entry(osfr_tools::world_text::locale_hash(id)).or_insert(text);
        }
    }
    osfr_tools::world_text::install_locale(rows);
    Ok(())
}

#[cfg(test)]
mod tests {
    use osfr_tools::world_text::locale_hash;

    #[test]
    fn our_own_text_joins_the_original_and_never_replaces_it() {
        let rows = serde_json::from_str::<serde_json::Value>(super::ADDITIONS).unwrap();
        let rows = rows["rows"].as_array().unwrap();
        let read_mail = osfr_tools::mail::chat::READ_MAIL_TEXT_ID as i32;
        // One of our ids that this locale has words for already.
        let ours = |id: &i32| rows.iter().any(|row| row["hash"] == locale_hash(*id));
        let taken = (6_200_001..6_201_000).find(ours).unwrap();

        let client = std::env::temp_dir().join(format!("fr-net-names-{}", std::process::id()));
        std::fs::create_dir_all(client.join("locale")).unwrap();
        let file = client.join("locale/en_us_data.dat");
        let original = format!(
            "\u{feff}{}\tucdt\tMail Sorting\r\n{}\tucdt\tThe original words\r\n",
            locale_hash(35_595),
            locale_hash(taken)
        );
        std::fs::write(&file, &original).unwrap();
        super::load_names(&client).unwrap();

        assert_eq!(super::text(read_mail).as_deref(), Some("Read mail"));
        assert_eq!(super::text(35_595).as_deref(), Some("Mail Sorting"));
        assert_eq!(super::text(7_510_002).as_deref(), Some("The Appetite"), "the words of a pack");
        assert_eq!(super::text(taken).as_deref(), Some("The original words"));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), original, "the download stays whole");
        std::fs::remove_dir_all(client).unwrap();
    }
}
