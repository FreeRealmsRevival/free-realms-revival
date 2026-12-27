//! A newer build of the Wine that we downloaded takes the place of the older one. The older one and a copy of its
//! Windows folder, which the newer one changes, stay until the game has run with the newer one:
//!
//! - `wine/frr-build`: the build in there, "SHA256 NAME". Launchers before 0.8 did not write it.
//! - `wine.before/` and `prefix.before/`: what was there before the update.
//! - `wine-asked`: the build that the player was asked about, or that did not work, so nobody is asked twice.
use super::*;

const BUILD: &str = "frr-build";
const ASKED: &str = "wine-asked";

/// The builds that launchers before 0.8 downloaded. These never change, unlike the ones that are downloaded now.
const FIRST: [(&str, &str); 2] = [
    ("Mach9 0.8.1", "8919bf14223fe977c82be975122d651f3c5d4e9508d28d2f9ad1a7598b933a25"),
    ("Wine 11.0", if cfg!(target_os = "macos") { "b50dc50ec7f41d58b115a6b685d4d1315ba3c797bd3aa0f49213f2703cb82388" } else { "39574efa1132c3ca0d5c77dd2eddbe4a49cca0d6cc2c290ff4924493a1c40314" }),
];

/// What the player can be offered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Newer {
    pub kind: Kind,
    /// The name of the build that is here.
    pub now: String,
    pub build: &'static Build,
    /// The player was asked before, or it did not work here.
    pub asked: bool,
}

struct Places {
    wine: PathBuf,
    prefix: PathBuf,
    wine_before: PathBuf,
    prefix_before: PathBuf,
}

impl Places {
    fn of(data: &Path) -> Self {
        let [wine, prefix, wine_before, prefix_before] = ["wine", "prefix", "wine.before", "prefix.before"].map(|name| data.join(name));
        Self { wine, prefix, wine_before, prefix_before }
    }
}

/// The SHA-256 and the name of the build in the folder `wine`.
fn build_in(wine: &Path, kind: Kind) -> (String, String) {
    let text = fs::read_to_string(wine.join(BUILD)).unwrap_or_default();
    let (name, sha256) = FIRST[usize::from(kind == Kind::Normal)];
    text.trim().split_once(' ').map_or((sha256.into(), name.into()), |(sha256, name)| (sha256.into(), name.into()))
}

/// Before `wine`, new and whole, goes to its place.
pub(super) fn mark(wine: &Path, build: &Build) -> std::io::Result<()> {
    fs::write(wine.join(BUILD), format!("{} {}\n", build.sha256, build.name))
}

/// The newer build for the Wine in use, if that one is ours.
pub fn newer() -> Option<Newer> {
    let (base, choice) = (base().ok()?, choice());
    let kind = kind_in(&base, &choice).filter(|_| platform::USES_WINE)?;
    let data = data(&base, kind);
    let ours = choice.as_os_str().is_empty() || choice == private_wine(&data, kind);
    ours.then(|| newer_in(&data, kind, build(platform::NAME, kind)?)).flatten()
}

fn newer_in(data: &Path, kind: Kind, build: &'static Build) -> Option<Newer> {
    // A Windows folder that another Wine made is not opened with ours, so ours is not in use.
    if !private_wine(data, kind).is_file() || maker(data, kind).is_some_and(|maker| maker != PRIVATE) {
        return None;
    }
    let (sha256, now) = build_in(&data.join("wine"), kind);
    let asked = fs::read_to_string(data.join(ASKED)).is_ok_and(|asked| asked.trim() == build.sha256);
    (sha256 != build.sha256).then_some(Newer { kind, now, build, asked })
}

/// The player has seen the offer.
pub fn asked(newer: &Newer) {
    if let Ok(base) = base() {
        let _ = fs::write(data(&base, newer.kind).join(ASKED), newer.build.sha256);
    }
}

/// The name of the build that an update left here, while the player can go back to it.
pub fn before() -> Option<String> {
    let base = base().ok()?;
    let kind = kind_in(&base, &choice())?;
    let before = Places::of(&data(&base, kind)).wine_before;
    before.is_dir().then(|| build_in(&before, kind).1)
}

/// Finish what a stop in the middle of an update or of a way back left.
pub(super) fn recover(data: &Path) -> std::io::Result<()> {
    let at = Places::of(data);
    if !there(&at.prefix) && there(&at.prefix_before) {
        fs::rename(&at.prefix_before, &at.prefix)?;
    }
    if !there(&at.wine) && there(&at.wine_before) {
        fs::rename(&at.wine_before, &at.wine)?;
    }
    if !there(&at.wine_before) && there(&at.prefix_before) {
        fs::remove_dir_all(&at.prefix_before)?; // a copy that no update came after
    }
    Ok(())
}

/// `new` becomes the Wine in `data`. Another build that was there stays beside it, with a copy of the Windows folder.
pub(super) fn put(data: &Path, kind: Kind, new: &Path) -> std::io::Result<()> {
    recover(data)?;
    let at = Places::of(data);
    if !there(&at.wine) {
        return fs::rename(new, &at.wine);
    }
    // The same build again, or one after another that never ran the game: the one that did is kept already.
    if build_in(&at.wine, kind).0 == build_in(new, kind).0 || there(&at.wine_before) {
        fs::remove_dir_all(&at.wine)?;
        return fs::rename(new, &at.wine);
    }
    if there(&at.prefix) {
        rest(data, kind)?;
        if let Err(error) = copy(&at.prefix, &at.prefix_before) {
            let _ = fs::remove_dir_all(&at.prefix_before);
            return Err(error);
        }
    }
    fs::rename(&at.wine, &at.wine_before)?;
    if let Err(error) = fs::rename(new, &at.wine) {
        recover(data)?;
        return Err(error);
    }
    not_ready(data);
    Ok(())
}

/// Wine saves the registry as it ends, and nothing may move while a program runs in the Windows folder.
fn rest(data: &Path, kind: Kind) -> std::io::Result<()> {
    let Some(wine) = Wine::new(private_wine(data, kind), data, kind) else { return Ok(()) };
    wine.finish();
    match used(&wine.prefix(), 0) {
        Some(running) if !running.is_empty() => Err(std::io::Error::other("the game still runs. Close it, then try again")),
        _ => Ok(()),
    }
}

/// (R) For the unpacked Wine, and a copy of the Windows folder on a disk that cannot share what is the same.
const ROOM: u64 = 3_000_000_000;

/// Before the download of an update.
pub(super) fn room(data: &Path) -> Result<()> {
    match platform::free_space(data) {
        Some(free) if free < ROOM && there(&data.join("wine")) => Err(format!("The update needs about {} GB of free space on this disk. Nothing was changed.", ROOM / 1_000_000_000)),
        _ => Ok(()),
    }
}

/// The next start looks whether Wine works, and lets it bring the Windows folder up to date.
fn not_ready(data: &Path) {
    let _ = fs::remove_file(data.join("wine-ok"));
}

/// The Wine and the Windows folder from before the update again. `false`: there are none.
pub(super) fn back(data: &Path, kind: Kind) -> std::io::Result<bool> {
    recover(data)?;
    let at = Places::of(data);
    if !there(&at.wine_before) {
        return Ok(false);
    }
    rest(data, kind)?;
    // The folder first: a stop between the two leaves the older folder with the newer Wine, which may open it.
    if there(&at.prefix_before) {
        if there(&at.prefix) {
            fs::remove_dir_all(&at.prefix)?;
        }
        fs::rename(&at.prefix_before, &at.prefix)?;
    }
    let tried = build_in(&at.wine, kind).0;
    fs::remove_dir_all(&at.wine)?;
    fs::rename(&at.wine_before, &at.wine)?;
    not_ready(data);
    let _ = fs::write(data.join(ASKED), tried);
    Ok(true)
}

/// The player wants the Wine from before the update again.
pub fn go_back() -> Result<()> {
    let base = base()?;
    let _lock = Lock::take(&base)?;
    let kind = kind_in(&base, &choice()).unwrap_or(Kind::Normal);
    match back(&data(&base, kind), kind) {
        Ok(true) => Ok(()),
        Ok(false) => Err("The older one is not here any more.".into()),
        Err(error) => Err(format!("Could not go back: {error}")),
    }
}

/// The game has run with the Wine that is here: the older one goes.
pub fn proven() {
    let Ok(base) = base() else { return };
    let Some(kind) = kind_in(&base, &choice()) else { return };
    if let Ok(_lock) = Lock::take(&base)
        && let Err(error) = forget_before(&data(&base, kind))
    {
        log::warn!("wine: the older one could not be taken away: {error}");
    }
}

fn forget_before(data: &Path) -> std::io::Result<()> {
    let at = Places::of(data);
    for folder in [at.prefix_before, at.wine_before] {
        if there(&folder) {
            fs::remove_dir_all(folder)?;
        }
    }
    Ok(())
}

/// With its links as links. Mac disks, and some of Linux, then share what is the same, so it takes little room.
fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    if there(to) {
        fs::remove_dir_all(to)?;
    }
    let options: &[&str] = if cfg!(target_os = "macos") { &["-Rpc"] } else { &["-a", "--reflink=auto"] };
    let done = Command::new("cp").args(options).arg(from).arg(to).stdin(Stdio::null()).output()?;
    match done.status.success() {
        true => Ok(()),
        false => Err(std::io::Error::other(format!("the Windows folder could not be copied: {}", String::from_utf8_lossy(&done.stderr).trim()))),
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    const NEXT: Build = Build { name: "Wine 12.0", url: "", sha256: "12", megabytes: 1 };

    /// A folder with the first build and a used Windows folder, and `wine.new` beside it.
    fn folder(name: &str) -> PathBuf {
        let data = std::env::temp_dir().join(format!("osfr-wine-update-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&data);
        build(&data, "wine", "old");
        fs::create_dir_all(data.join("prefix/dosdevices")).unwrap();
        fs::write(data.join("prefix/system.reg"), "old").unwrap();
        fs::write(data.join("prefix").join(MAKER), PRIVATE).unwrap();
        std::os::unix::fs::symlink("../drive_c", data.join("prefix/dosdevices/c:")).unwrap();
        fs::write(data.join("wine-ok"), "worked").unwrap();
        next(&data);
        data
    }
    fn build(data: &Path, name: &str, text: &str) {
        let program = private_wine(data, Kind::Normal);
        let program = data.join(name).join(program.strip_prefix(data.join("wine")).unwrap());
        fs::create_dir_all(program.parent().unwrap()).unwrap();
        fs::write(program, text).unwrap();
    }
    fn next(data: &Path) {
        build(data, "wine.new", "new");
        mark(&data.join("wine.new"), &NEXT).unwrap();
    }
    /// The Wine, the Windows folder, and whether anything from before is kept.
    fn state(data: &Path) -> (String, String, [bool; 2]) {
        let read = |path: PathBuf| fs::read_to_string(path).unwrap_or_default();
        let kept = ["wine.before", "prefix.before"].map(|name| data.join(name).exists());
        (read(private_wine(data, Kind::Normal)), read(data.join("prefix/system.reg")), kept)
    }

    #[test]
    fn a_newer_build_is_offered_and_the_older_one_stays_until_the_game_has_run() {
        let data = folder("newer");
        let offer = newer_in(&data, Kind::Normal, &NEXT).unwrap();
        assert_eq!((offer.now.as_str(), offer.asked), ("Wine 11.0", false), "a copy without a note is the first build");
        fs::write(data.join(ASKED), NEXT.sha256).unwrap();
        assert!(newer_in(&data, Kind::Normal, &NEXT).unwrap().asked);

        put(&data, Kind::Normal, &data.join("wine.new")).unwrap();
        assert_eq!(state(&data), ("new".into(), "old".into(), [true; 2]));
        assert!(!data.join("wine-ok").exists(), "looked at anew");
        assert_eq!(fs::read_link(data.join("prefix.before/dosdevices/c:")).unwrap(), Path::new("../drive_c"));
        assert_eq!(newer_in(&data, Kind::Normal, &NEXT), None);

        // The newer one changes the folder and then does not work.
        fs::write(data.join("prefix/system.reg"), "changed").unwrap();
        assert!(back(&data, Kind::Normal).unwrap());
        assert_eq!(state(&data), ("old".into(), "old".into(), [false; 2]));
        assert!(newer_in(&data, Kind::Normal, &NEXT).unwrap().asked && !back(&data, Kind::Normal).unwrap());

        // Again, and now the game runs.
        next(&data);
        put(&data, Kind::Normal, &data.join("wine.new")).unwrap();
        next(&data);
        put(&data, Kind::Normal, &data.join("wine.new")).unwrap();
        assert_eq!(state(&data).2, [true; 2], "a second download keeps the one that worked");
        forget_before(&data).unwrap();
        assert_eq!(state(&data), ("new".into(), "old".into(), [false; 2]));

        // The folder of another Wine, or no Wine of ours: nothing to offer.
        build(&data, "wine", "old");
        fs::write(data.join("prefix").join(MAKER), "/opt/wine/bin/wine").unwrap();
        fs::remove_file(data.join("wine").join(BUILD)).unwrap();
        assert_eq!(newer_in(&data, Kind::Normal, &NEXT), None);
        fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn a_stop_at_any_step_leaves_a_wine_with_a_folder_it_may_open() {
        // After the copy; then with the older Wine moved away; then in the middle of the way back.
        let data = folder("stops");
        let to = |from: &str, to: &str| fs::rename(data.join(from), data.join(to)).unwrap();
        copy(&data.join("prefix"), &data.join("prefix.before")).unwrap();
        recover(&data).unwrap();
        assert_eq!(state(&data), ("old".into(), "old".into(), [false; 2]));
        copy(&data.join("prefix"), &data.join("prefix.before")).unwrap();
        to("wine", "wine.before");
        recover(&data).unwrap();
        assert_eq!(state(&data), ("old".into(), "old".into(), [false; 2]));
        put(&data, Kind::Normal, &data.join("wine.new")).unwrap();
        fs::remove_dir_all(data.join("prefix")).unwrap();
        recover(&data).unwrap();
        assert_eq!(state(&data), ("new".into(), "old".into(), [true, false]));
        assert!(back(&data, Kind::Normal).unwrap());
        assert_eq!(state(&data), ("old".into(), "old".into(), [false; 2]));
        fs::remove_dir_all(data).unwrap();
    }
}
