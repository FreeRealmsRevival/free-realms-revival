use super::*;
use super::super::{modding::tests::{launcher, press}, redesign::update_popup_tests::{caption, frame}};
use std::{fs, path::PathBuf};

/// A launcher's folder with these mods.
fn root(name: &str, mods: &[&str]) -> PathBuf {
    let root = std::env::temp_dir().join(format!("osfr-remove-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    for id in mods {
        let folder = root.join("mods").join(id);
        fs::create_dir_all(folder.join("server")).unwrap();
        fs::write(folder.join("server/quests.json"), "{}").unwrap();
        let id = id.trim_end_matches(".off");
        fs::write(folder.join("mod.json"), format!(r#"{{"format":1,"id":"{id}","name":"Mod {id}","version":"1.0"}}"#)).unwrap();
    }
    root
}

fn found(root: &Path, title: &str) -> Found {
    mods::list(&root.join("mods")).into_iter().find(|found| found.title == title).unwrap()
}

fn names(root: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(root.join("mods")).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

#[test]
fn a_mod_goes_whether_on_or_off_and_the_world_and_its_neighbours_stay() {
    let root = root("one", &["hat", "hat-two.off", "sky"]);
    fs::create_dir_all(root.join("server/state")).unwrap();
    fs::write(root.join("server/state/characters.json"), "kept").unwrap();
    mods::remove(&found(&root, "hat"), &root).unwrap();
    assert_eq!(names(&root), ["hat-two.off", "sky"]);
    mods::remove(&found(&root, "hat-two"), &root).unwrap();
    assert_eq!(names(&root), ["sky"]);
    assert_eq!(fs::read_to_string(root.join("server/state/characters.json")).unwrap(), "kept");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_broken_mod_goes_too_but_a_folder_that_is_no_mod_stays() {
    let root = root("broken", &["bad"]);
    fs::write(root.join("mods/bad/mod.json"), "{").unwrap();
    fs::create_dir_all(root.join("mods/holiday")).unwrap();
    fs::write(root.join("mods/holiday/beach.png"), "mine").unwrap();
    assert!(!mods::removable(&found(&root, "holiday"), &root.join("mods")));
    assert!(mods::remove(&found(&root, "holiday"), &root).unwrap_err().contains("Nothing was deleted"));
    mods::remove(&found(&root, "bad"), &root).unwrap();
    assert_eq!(names(&root), ["holiday"]);
    // A row that is out of date, or made up, takes nothing from another place.
    let mut other = found(&root, "holiday");
    other.folder = root.join("server");
    fs::create_dir_all(&other.folder).unwrap();
    fs::write(other.folder.join("mod.json"), "{}").unwrap();
    assert!(mods::remove(&other, &root).is_err() && other.folder.is_dir());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_mod_that_changed_while_the_question_was_open_stays() {
    let root = root("changed", &["hat", "sky"]);
    let asked = found(&root, "hat");
    let folder = root.join("mods/hat");
    let text = fs::read_to_string(folder.join("mod.json")).unwrap();
    fs::write(folder.join("mod.json"), text.replace("1.0", "2.0")).unwrap();
    assert!(mods::remove(&asked, &root).unwrap_err().contains("moved or changed"));
    fs::write(folder.join("mod.json"), text).unwrap();
    // Switched off in another window.
    fs::rename(&folder, root.join("mods/hat.off")).unwrap();
    assert!(mods::remove(&asked, &root).unwrap_err().contains("moved or changed"));
    assert_eq!(names(&root), ["hat.off", "sky"]);
    // What an earlier removal left goes with the next one; other hidden folders stay.
    for name in [".old.removed-by-launcher", ".removed-by-launcher", ".mine.gone"] {
        fs::create_dir_all(root.join("mods").join(name).join("client")).unwrap();
    }
    mods::remove(&found(&root, "sky"), &root).unwrap();
    assert_eq!(names(&root), [".mine.gone", ".removed-by-launcher", "hat.off"]);
    fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn nothing_is_deleted_through_a_link() {
    use std::os::unix::fs::symlink;
    let (root, away) = (root("link", &["hat"]), root("away", &["sky"]));
    symlink(away.join("mods/sky"), root.join("mods/hat/server/more")).unwrap();
    let hat = found(&root, "hat");
    // The folder becomes a link after the page was drawn.
    let swapped = Found { folder: root.join("mods/sky"), title: "sky".into(), ..hat.clone() };
    symlink(away.join("mods/sky"), root.join("mods/sky")).unwrap();
    assert!(mods::remove(&swapped, &root).unwrap_err().contains("Nothing was deleted"));
    // A link inside goes with its mod, and what it leads to stays.
    mods::remove(&hat, &root).unwrap();
    assert_eq!(names(&root), ["sky"]);
    // The whole folder of mods is a link.
    fs::remove_dir_all(root.join("mods")).unwrap();
    symlink(away.join("mods"), root.join("mods")).unwrap();
    assert!(mods::remove(&found(&root, "sky"), &root).is_err());
    assert!(away.join("mods/sky/server/quests.json").is_file());
    fs::remove_dir_all(root).unwrap();
    fs::remove_dir_all(away).unwrap();
}

#[test]
fn not_while_a_server_of_any_launcher_window_has_the_world() {
    let root = root("runs", &["hat"]);
    fs::create_dir_all(root.join("server")).unwrap();
    let file = root.join("server/state.lock");
    let server = fs::File::create(&file).unwrap();
    server.lock().unwrap();
    for _ in 0..2 {
        assert!(mods::remove(&found(&root, "hat"), &root).unwrap_err().contains("Close the game first"));
    }
    assert_eq!(names(&root), ["hat"]);
    let other = fs::File::open(&file).unwrap();
    assert!(matches!(other.try_lock(), Err(fs::TryLockError::WouldBlock)), "asking left the server its lock");
    // Closed, not unlocked: in Wine `File::unlock` lets go too, but always answers with error 33.
    drop((server, other));
    let starting = osfr_launcher::bring::starting(&root, false).unwrap();
    assert!(mods::remove(&found(&root, "hat"), &root).is_err(), "another window starts the world");
    drop(starting);
    mods::remove(&found(&root, "hat"), &root).unwrap();
    // Asking left the lock free for the next server.
    fs::File::open(&file).unwrap().try_lock().unwrap();
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_mod_stays_when_nobody_can_tell_whether_the_world_runs() {
    let root = root("unsure", &["hat"]);
    let file = root.join("server/state.lock");
    fs::create_dir_all(root.join("server")).unwrap();
    // A file that is there and does not open.
    #[cfg(unix)]
    std::os::unix::fs::symlink(&file, &file).unwrap();
    #[cfg(windows)]
    fs::create_dir(&file).unwrap();
    assert!(mods::remove(&found(&root, "hat"), &root).unwrap_err().contains("can't tell"));
    assert_eq!(names(&root), ["hat"]);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn the_page_asks_first_and_a_removed_pack_can_be_got_again() {
    let ctx = egui::Context::default();
    let ours = mods::ours().into_iter().find(|pack| pack.world).unwrap();
    let root = root("page", &[&ours.id]);
    let mut app = launcher(&ctx, &root.join("client"));
    app.launcher_dir = Some(root.clone());
    app.modding.page = true;
    app.open_mods();
    press(&ctx, &mut app, REMOVE);
    let asked = app.modding.removing.clone().unwrap();
    assert!(app.packs.has(&asked) && words(&asked, true)[1].contains("stay in your save") && words(&asked, true)[2].contains("again"));
    press(&ctx, &mut app, KEEP);
    assert!(app.modding.removing.is_none() && names(&root) == [ours.id.as_str()]);
    press(&ctx, &mut app, REMOVE);
    press(&ctx, &mut app, YES);
    assert!(app.modding.removing.is_none() && names(&root).is_empty(), "{}", app.message);
    assert!(app.message.contains("was removed"));
    assert!(caption(&frame(&ctx, &mut app, vec![]), REMOVE).is_none());
    assert!(ours.installed(&mods::list(&root.join("mods"))).is_none(), "the page offers Get again");
    fs::remove_dir_all(root).unwrap();
}
