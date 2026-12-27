//! The phone plays with the server content of the release that `client.plan` names, and that is an older one than the
//! code until the next release is out. A field that the code wants and that content lacks must not stop the world.
//!
//! `FREEREALMS_NET_FIXTURE` is the folder of `solo.rs`, with that release's content. Without the variable it skips.
use freerealms_net::*;
use sha2::{Digest, Sha256};
use std::{fs, path::PathBuf};

#[test]
fn this_code_starts_with_the_content_that_the_phone_downloads() {
    let Some(fixture) = std::env::var_os("FREEREALMS_NET_FIXTURE").map(PathBuf::from) else {
        eprintln!("skipped: FREEREALMS_NET_FIXTURE is not set");
        return;
    };
    let plan = include_str!("../../fetch/client.plan");
    let release = plan.lines().find_map(|line| line.strip_prefix("release ")?.split(' ').next()).unwrap();
    let mut files = 0;
    for line in plan.lines().filter_map(|line| line.strip_prefix("server ")) {
        let [_, sha256, path] = line.splitn(3, ' ').collect::<Vec<_>>()[..] else { panic!("{line}") };
        if path.starts_with("content/") {
            let data = fs::read(fixture.join(path)).unwrap_or_default();
            let same = format!("{:x}", Sha256::digest(&data)) == sha256;
            assert!(same, "{path} in the fixture is not that of {release}, which the phone downloads");
            files += 1;
        }
    }
    assert!(files > 100, "{files}");

    let root = std::env::temp_dir().join(format!("freerealms-released-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let config = SoloConfig {
        content: fixture.join("content"),
        terrain: Some(fixture.join("terrain")),
        client: fixture.join("client"),
        state: root.join("state"),
        device: root.join("device"),
    };
    let solo = Solo::start(&config).unwrap();
    let new = new_character(&config.client, StartingLook::HumanFemale, "Willow", "Tester").unwrap();
    let client = Client::connect(solo.realm(), Character::New(new)).unwrap();
    assert!(client.connected());
    drop((client, solo));
    fs::remove_dir_all(&root).unwrap();
}
