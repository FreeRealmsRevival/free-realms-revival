use super::*;
use crate::assets::crc32;

fn dress(client: &Path, folders: &[PathBuf], server: basics::Things) -> Result<Dressed> {
    super::dress(client, &Turn::take(client)?, folders, server)
}

fn undress(client: &Path) -> Result<()> {
    super::undress(client, &Turn::take(client)?)
}

struct Scratch(PathBuf);
impl Scratch {
    fn new(name: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join(".test-data")
            .join(format!("mods-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("client/custom")).unwrap();
        fs::create_dir_all(root.join("mods")).unwrap();
        let names = ["Sun_Flare.dds", "bell.mp3", "ui.gfx", "banner.dds", "sign.png"];
        let rows: String = names.iter().map(|name| format!("{name}.z,1,2\r\n")).collect();
        fs::write(root.join("client").join(LIST), rows).unwrap();
        Self(root)
    }
    fn client(&self) -> PathBuf {
        self.0.join("client")
    }
    fn mods(&self) -> PathBuf {
        self.0.join("mods")
    }
    fn make(&self, id: &str, files: &[(&str, &[u8])]) -> PathBuf {
        let folder = self.mods().join(id);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join(MANIFEST), manifest(id)).unwrap();
        for (name, bytes) in files {
            let path = folder.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        }
        folder
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn manifest(id: &str) -> Vec<u8> {
    let id = id.trim_end_matches(".off");
    format!(r#"{{"format":1,"id":"{id}","name":"Mod {id}","version":"1.0"}}"#).into_bytes()
}

fn format_2(id: &str) -> Vec<u8> {
    String::from_utf8(manifest(id)).unwrap().replace("\"format\":1", "\"format\":2").into_bytes()
}

fn format_3(id: &str) -> Vec<u8> {
    String::from_utf8(manifest(id)).unwrap().replace("\"format\":1", "\"format\":3").into_bytes()
}

fn format_4(id: &str) -> Vec<u8> {
    String::from_utf8(manifest(id)).unwrap().replace("\"format\":1", "\"format\":4").into_bytes()
}

fn png(side: u32) -> Vec<u8> {
    let mut out = Vec::new();
    image::RgbaImage::from_pixel(side, side, image::Rgba([10, 20, 30, 255]))
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .unwrap();
    out
}

fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut out, mut index) = (Vec::new(), Vec::new());
    for (name, bytes) in files {
        let packed = miniz_oxide::deflate::compress_to_vec(bytes, 6);
        let mut head = vec![20, 0, 0, 0, 8, 0, 0, 0, 0, 0];
        head.extend(crc32(bytes).to_le_bytes());
        head.extend((packed.len() as u32).to_le_bytes());
        head.extend((bytes.len() as u32).to_le_bytes());
        head.extend((name.len() as u16).to_le_bytes());
        head.extend([0, 0]);
        let from = (out.len() as u32).to_le_bytes();
        index.extend([&b"PK\x01\x02\x14\0"[..], &head, &[0; 10], &from, name.as_bytes()].concat());
        out.extend([&b"PK\x03\x04"[..], &head, name.as_bytes(), &packed].concat());
    }
    let (at, count) = ((out.len() as u32).to_le_bytes(), (files.len() as u16).to_le_bytes());
    let size = (index.len() as u32).to_le_bytes();
    out.extend(&index);
    out.extend([&b"PK\x05\x06\0\0\0\0"[..], &count, &count, &size, &at, &[0, 0]].concat());
    out
}

#[test]
fn a_png_becomes_a_whole_dds_with_its_smaller_copies() {
    let made = to_dds(picture(&png(8), Kind::Png).unwrap());
    assert_eq!(dds(&made), Some((8, 8)));
    assert_eq!(made.len(), 128 + 4 * (64 + 16 + 4 + 1));
    assert_eq!(made[128..132], [30, 20, 10, 255], "blue first");
    assert_eq!(dds(&made[..made.len() - 1]), None, "a cut file is refused");
    let mut huge = made.clone();
    huge[16..20].copy_from_slice(&1_000_000_u32.to_le_bytes());
    assert_eq!(dds(&huge), None);
    let mut cube = made;
    cube[112..116].copy_from_slice(&0x200_u32.to_le_bytes());
    assert_eq!(dds(&cube), None);
}

#[test]
fn mods_dress_the_client_and_leave_no_trace() {
    let scratch = Scratch::new("dress");
    let first = scratch.make("aaa", &[("client/sky/sun_flare.png", &png(4)), ("client/bell.mp3", b"ID3xx")]);
    let second = scratch.make(
        "bbb",
        &[("client/SUN_FLARE.png", &png(2)), ("client/sign.png", &png(2)), ("client/no-such.png", &png(2))],
    );
    let done = dress(&scratch.client(), &[first.clone(), second], Default::default()).unwrap();
    assert_eq!(done.files, 3);
    assert_eq!(done.notes.len(), 2, "{:?}", done.notes);
    let put = |name: &str| fs::read(scratch.client().join(DRESSED).join(name));
    assert_eq!(dds(&put("Sun_Flare.dds").unwrap()), Some((2, 2)), "the later mod, in the game's spelling");
    assert!(put("sign.png").unwrap().starts_with(b"\x89PNG"), "a real .png stays one");
    assert!(put("bell.mp3").is_ok());
    // One mod fewer, then none: nothing stays behind.
    dress(&scratch.client(), &[first], Default::default()).unwrap();
    assert!(put("sign.png").is_err());
    assert_eq!(dress(&scratch.client(), &[], Default::default()).unwrap(), Dressed::default());
    assert!(!scratch.client().join(DRESSED).exists());
}

#[test]
fn only_pictures_and_sounds_get_in() {
    let scratch = Scratch::new("kinds");
    for (name, bytes) in [("client/ui.gfx", &b"CFX"[..]), ("client/run.exe", b"MZ"), ("client/script.lua", b"x")] {
        let folder = scratch.make("bad", &[(name, bytes)]);
        let done = dress(&scratch.client(), std::slice::from_ref(&folder), Default::default()).unwrap();
        assert_eq!((done.files, done.notes.len()), (0, 1), "{name}");
        fs::remove_dir_all(folder).unwrap();
    }
    // A name that lies, and a file of our own that a mod may not hide.
    fs::write(scratch.client().join("custom/banner.dds"), "ours").unwrap();
    let folder = scratch.make("liar", &[("client/sun_flare.dds", b"MZ"), ("client/banner.png", &png(2))]);
    let done = dress(&scratch.client(), &[folder], Default::default()).unwrap();
    assert_eq!((done.files, done.notes.len()), (0, 2), "{:?}", done.notes);
}

#[test]
fn the_list_shows_what_is_on_and_what_is_wrong() {
    let scratch = Scratch::new("list");
    scratch.make("looks", &[("client/bell.mp3", b"ID3xx")]);
    scratch.make("world", &[("server/stores.json", b"{}")]);
    scratch.make("resting.off", &[("server/stores.json", b"{}")]);
    fs::create_dir_all(scratch.mods().join("empty")).unwrap();
    let found = list(&scratch.mods());
    let shown: Vec<_> =
        found.iter().map(|f| (f.title.as_str(), f.on, f.looks, f.world, f.problem.is_some())).collect();
    assert_eq!(
        shown,
        [
            ("empty", true, 0, false, true),
            ("looks", true, 1, false, false),
            ("resting", false, 0, true, false),
            ("world", true, 0, true, false)
        ]
    );
    assert_eq!(world_folders(&scratch.mods(), 1), [scratch.mods().join("world")]);
    turn(&found[2], true).unwrap();
    assert_eq!(world_folders(&scratch.mods(), 1).len(), 2);
    assert_eq!(look_folders(&scratch.mods()), [scratch.mods().join("looks")]);
}

#[test]
fn a_zip_adds_one_mod_and_nothing_outside_it() {
    let scratch = Scratch::new("zip");
    let file = scratch.0.join("x.zip");
    let add = |files: &[(&str, &[u8])]| {
        fs::write(&file, zip(files)).unwrap();
        add_zip(&file, &scratch.mods())
    };
    let good = manifest("nice");
    let folder =
        [("nice-main/mod.json", &good[..]), ("nice-main/client/bell.mp3", b"ID3xx"), ("nice-main/README.md", b"hi"),
            ("nice-main/source/bell.py", b"hi")];
    assert_eq!(add(&folder).unwrap().id, "nice");
    assert!(scratch.mods().join("nice/client/bell.mp3").is_file());
    assert!(!scratch.mods().join("nice/source").exists(), "scripts stay in the zip");
    assert!(add(&[("mod.json", &good)]).unwrap_err().contains("already have"));
    let other = manifest("other");
    for bad in [
        "client/../../evil.mp3",
        "../evil.mp3",
        "client/run.exe",
        "C:/evil.mp3",
        "/evil.mp3",
        "client/con.mp3",
        "start.bat",
        "client\\..\\..\\evil.mp3",
    ] {
        assert!(add(&[("mod.json", &other), (bad, b"ID3xx")]).is_err(), "{bad}");
    }
    assert!(add(&[("client/bell.mp3", b"ID3xx")]).unwrap_err().contains("no mod.json"));
    assert_eq!(fs::read_dir(scratch.mods()).unwrap().count(), 1, "nothing half added");
    // As the Finder packs a folder that was open in it.
    let mac = manifest("mac");
    add(&[("mac/.DS_Store", b"x"), ("mac/mod.json", &mac), ("mac/client/.DS_Store", b"x"), ("mac/client/._bell.mp3", b"x"), ("mac/client/bell.mp3", b"ID3xx"), ("__MACOSX/mac/._mod.json", b"x")]).unwrap();
    assert!(!scratch.mods().join("mac/.DS_Store").exists() && !scratch.mods().join("mac/client/.DS_Store").exists());
    assert!(!scratch.mods().join("mac/client/._bell.mp3").exists());
    // As it packs a mod.json and a client folder that were selected themselves.
    let bare = manifest("mac-bare");
    add(&[("mod.json", &bare), ("__MACOSX/._mod.json", b"x"), ("client/bell.mp3", b"ID3xx"), ("__MACOSX/client/._bell.mp3", b"x")]).unwrap();
    assert!(scratch.mods().join("mac-bare/client/bell.mp3").is_file() && !scratch.mods().join("mac-bare/__MACOSX").exists());
    assert!(!scratch.0.join("evil.mp3").exists());
}

#[test]
fn a_model_goes_with_the_part_it_needs() {
    let scratch = Scratch::new("parts");
    let names = ["a.adr", "b.dme", "c.dds", "whole.adr"].map(str::to_owned);
    let mut put: BTreeMap<String, String> = names.iter().map(|name| (name.clone(), "Mod".to_owned())).collect();
    let needs = [("a.adr", vec!["game.dds", "b.dme"]), ("b.dme", vec!["c.dds", "gone.dds"]), ("whole.adr", vec!["c.dds"])]
        .map(|(name, more)| (name.to_owned(), more.into_iter().map(str::to_owned).collect()));
    let known = HashMap::from([("game.dds".to_owned(), "game.dds".to_owned())]);
    let mut notes = Vec::new();
    drop_unfinished(&scratch.0, &known, needs.into(), &mut put, &mut notes);
    assert!(put.keys().eq(["c.dds", "whole.adr"]));
    assert!(notes.len() == 2 && notes[0].contains("gone.dds is missing") && notes[1].contains("b.dme is missing"), "{notes:?}");
}

#[test]
fn a_model_that_older_launchers_refuse_needs_format_3() {
    let scratch = Scratch::new("sounds");
    let sound = fr_models::actor::Sound {
        name: "hum".into(),
        files: vec!["snail_hum.ogg".into()],
        lasting: true,
        always: true,
        volume: 0.5,
        reach: 20.0,
        starts: Vec::new(),
    };
    let actor = fr_models::actor::Actor { mesh: "snail.dme".into(), materials: "snail.dma".into(), sounds: vec![sound], ..Default::default() };
    // Two materials, of which the first has two groups of triangles.
    use fr_models::mesh::{Draw, Material, Mesh, Part, Use, Vertex};
    let corner = |x, y| Vertex { position: [x, y, 0.0], normal: [0.0, 0.0, 1.0], uv: [x, y], color: [128; 4], weights: [1.0, 0.0, 0.0], bones: [0; 4] };
    let draw = Draw { vertices: vec![corner(0.0, 0.0), corner(1.0, 0.0), corner(0.0, 1.0)], indices: vec![0, 1, 2], ..Default::default() };
    let material = |name| Material::new(name, "SimpleRigid", vec![(Use::Diffuse, "snail_a.dds".into())]).unwrap();
    let mesh = Mesh { materials: vec![material("shell"), material("skin")], parts: vec![Part { draws: vec![draw.clone(); 2] }, Part { draws: vec![draw] }], bones: Vec::new() };
    for (id, name, bytes) in [("snail", "client/snail_a.adr", actor.write().unwrap()), ("snail-2", "client/snail_2_a.dme", mesh.write().unwrap())] {
        let from = scratch.0.join("snail.zip");
        fs::write(&from, zip(&[(MANIFEST, &format_2(id)), (name, &bytes)])).unwrap();
        assert!(add_zip(&from, &scratch.mods()).unwrap_err().contains("needs \"format\": 3"));
        fs::write(&from, zip(&[(MANIFEST, &format_3(id)), (name, &bytes)])).unwrap();
        add_zip(&from, &scratch.mods()).unwrap();
    }
}

#[test]
fn a_name_of_megabytes_is_not_shown_whole() {
    let scratch = Scratch::new("long");
    let record = |kind: u8, value: &[u8]| [&[kind, 0xff][..], &(value.len() as u32).to_be_bytes(), value].concat();
    let name = [&[b'a'; 4 << 20][..], b"\0"].concat();
    let actor = record(2, &[record(1, &name), record(2, b"a.dma\0")].concat());
    let folder = scratch.make("long", &[("client/long_a.adr", &actor)]);
    fs::write(folder.join(MANIFEST), format_2("long")).unwrap();
    let notes = dress(&scratch.client(), std::slice::from_ref(&folder), Default::default()).unwrap().notes;
    assert!(notes.len() == 1 && notes[0].chars().count() <= MAX_NOTE, "{} bytes", notes[0].len());
    let words = format!(r#"{{"{}":"x"}}"#, "\u{436}".repeat(400_000));
    scratch.make("long", &[("text/en_us.json", words.as_bytes())]);
    fs::write(folder.join(MANIFEST), format_2("long")).unwrap();
    assert!(list(&scratch.mods())[0].problem.as_ref().unwrap().chars().count() <= MAX_NOTE);
    let from = scratch.0.join("long.zip");
    fs::write(&from, zip(&[(MANIFEST, &format_2("long-2")), ("text/en_us.json", words.as_bytes())])).unwrap();
    assert!(add_zip(&from, &scratch.mods()).unwrap_err().chars().count() == MAX_NOTE);
}

#[test]
fn damaged_zips_are_refused_without_a_panic() {
    let good = zip(&[("mod.json", &manifest("nice")), ("client/bell.mp3", &[7; 3_000])]);
    assert_eq!(unzip(&good).unwrap().len(), 2);
    let mut random = 0x9E37_79B9_7F4A_7C15_u64;
    for round in 0..20_000 {
        random ^= random << 13;
        random ^= random >> 7;
        random ^= random << 17;
        let mut bad = good.clone();
        let at = random as usize % bad.len();
        if round % 3 == 0 {
            bad.truncate(at);
        } else {
            bad[at] ^= (random >> 40) as u8 | 1;
        }
        let _ = unzip(&bad);
        let _ = dds(&bad);
    }
}

#[test]
fn a_server_offer_is_cleaned_and_checked() {
    let hash = "AB".repeat(32);
    let row = |id: &str, url: &str, size: u64| {
        format!(
            r#"{{"id":"{id}","name":"Sky\u001b","version":"1","sha256":"{hash}","size":{size},"url":"{url}"}}"#
        )
    };
    let offer = [
        row("sky", "https://example.com/a.zip", 9),
        row("sky", "https://example.com/b.zip", 9),
        row("plain-http", "http://example.com/a.zip", 9),
        row("big", "https://example.com/a.zip", 1 << 40),
        row("../up", "https://example.com/a.zip", 9),
    ];
    let packs = parse_offer(format!("[{}]", offer.join(",")).as_bytes()).unwrap();
    assert_eq!(packs.len(), 1);
    assert_eq!((packs[0].name.as_str(), packs[0].url.as_str()), ("Sky", "https://example.com/a.zip"));
    assert!(parse_offer(b"").unwrap().is_empty());
    assert!(parse_offer(b"nonsense").is_err());
}

#[test]
fn a_pack_with_anything_else_in_it_is_not_unpacked() {
    let scratch = Scratch::new("pack");
    let to = scratch.0.join("to");
    fs::create_dir_all(&to).unwrap();
    let files =
        |name: &str, bytes: &[u8]| vec![(MANIFEST.to_owned(), manifest("sky")), (name.to_owned(), bytes.to_vec())];
    unpack(&files("client/sky/bell.mp3", b"ID3xx"), &to).unwrap();
    for bad in ["server/stores.json", "client/ui.gfx", "client/../x.mp3", "x.mp3"] {
        assert!(unpack(&files(bad, b"ID3xx"), &to).is_err(), "{bad}");
    }
    assert!(unpack(&files("client/bell.mp3", b"MZ"), &to).is_err());
}

/// Everything in the repository that a finished pack is made of goes through the zip check a player's
/// copy goes through. The voices themselves are not in the repository, only their list.
#[test]
fn every_finished_pack_of_ours_can_be_added_and_offered() {
    fn walk(folder: &Path, start: &str, out: &mut Vec<(String, Vec<u8>)>) {
        for entry in fs::read_dir(folder).unwrap().map(|entry| entry.unwrap()) {
            let name = format!("{start}{}", entry.file_name().to_string_lossy());
            if entry.path().is_dir() {
                walk(&entry.path(), &format!("{name}/"), out);
            } else {
                out.push((name, fs::read(entry.path()).unwrap()));
            }
        }
    }
    let packs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../packs");
    let scratch = Scratch::new("finished");
    let mut added = 0;
    for id in fs::read_to_string(packs.join("finished.txt")).unwrap().lines().filter(|line| !line.is_empty() && !line.starts_with('#')) {
        let mut files = Vec::new();
        walk(&packs.join(id), "", &mut files);
        let borrowed: Vec<(&str, &[u8])> = files.iter().map(|(name, bytes)| (name.as_str(), bytes.as_slice())).collect();
        let manifest = add(&zip(&borrowed), &scratch.mods(), None).unwrap_or_else(|error| panic!("{id}: {error}"));
        assert_eq!(manifest.id, id);
        // What a host offers its players is the same pack without its world.
        let looks: Vec<_> = files.iter().filter(|(name, _)| ["client/", "tables/", "text/"].iter().any(|at| name.starts_with(at)) || name == MANIFEST).cloned().collect();
        let to = scratch.0.join("offered").join(id);
        fs::create_dir_all(&to).unwrap();
        unpack(&looks, &to).unwrap_or_else(|error| panic!("{id}, offered: {error}"));
        for folder in [scratch.mods().join(id), to] {
            assert_eq!(folder.join("tables/voices.json").is_file(), files.iter().any(|(name, _)| name == "tables/voices.json"), "{id}");
        }
        added += 1;
    }
    assert!(added > 0);
    let good = zip(&[(MANIFEST, &format_4("pip")), ("tables/voices.json", br#"{"voices": [{"text": 7300102, "file": "pip_7300102.mp3", "ms": 900}]}"#)]);
    add(&good, &scratch.mods(), None).unwrap();
    let bad = zip(&[(MANIFEST, &manifest("sky")), ("tables/voices.json", br#"{"voices": [{"text": 1}]}"#)]);
    assert!(add(&bad, &scratch.mods(), None).unwrap_err().contains("tables/voices.json"));
}

#[test]
fn the_games_pictures_come_out_as_png_and_go_back_in() {
    let ours = to_dds(picture(&png(8), Kind::Png).unwrap());
    let back = pictures::to_picture(&ours).unwrap();
    assert_eq!((back.dimensions(), back.get_pixel(7, 7).0), ((8, 8), [10, 20, 30, 255]));
    // A DXT5 block: pure red, half see-through; and the DXT1 kind of block with a hole in it.
    let block = |kind: &[u8; 4], body: &[u8]| {
        let mut out = ours[..128].to_vec();
        for (at, value) in [(12, 4_u32), (16, 4), (28, 1), (80, 4)] {
            out[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        out[84..88].copy_from_slice(kind);
        out.extend(body);
        out
    };
    let red = pictures::to_picture(&block(b"DXT5", &[128, 0, 0, 0, 0, 0, 0, 0, 0, 0xf8, 0, 0, 0, 0, 0, 0])).unwrap();
    assert_eq!(red.get_pixel(3, 3).0, [255, 0, 0, 128]);
    let hole = pictures::to_picture(&block(b"DXT1", &[0, 0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff])).unwrap();
    assert_eq!(hole.get_pixel(0, 0).0, [0; 4]);
    // Out of a pack, by a part of the name.
    let scratch = Scratch::new("take-out");
    let mut pack = [&0_u32.to_be_bytes()[..], &1_u32.to_be_bytes(), &11_u32.to_be_bytes(), b"Sg_Leaf.dds"].concat();
    for value in [200, ours.len() as u32, 0] {
        pack.extend(value.to_be_bytes());
    }
    pack.resize(200, 0);
    let mut shiny = ours.clone();
    shiny[128..].iter_mut().skip(3).step_by(4).for_each(|alpha| *alpha = 40);
    pack.extend(&shiny);
    fs::write(scratch.client().join("Assets_000.pack"), pack).unwrap();
    let to = scratch.0.join("out");
    assert_eq!(take_out(&scratch.client(), "leaf SG", &to).unwrap(), 1);
    assert!(to.join("sg_leaf.png").is_file());
    assert_eq!(take_out(&scratch.client(), "nothing", &to).unwrap(), 0);
    assert!(take_out(&scratch.client(), "a", &to).is_err());
    // A picture without a see-through part gets the game's shine; one that has its own keeps it.
    let originals = pictures::Originals::default();
    let mut plain = picture(&png(4), Kind::Png).unwrap();
    originals.lend_shine(&scratch.client(), "sg_LEAF.dds", &mut plain);
    assert_eq!(plain.get_pixel(2, 2).0, [10, 20, 30, 40]);
    plain.put_pixel(0, 0, image::Rgba([1, 2, 3, 4]));
    originals.lend_shine(&scratch.client(), "Sg_Leaf.dds", &mut plain);
    assert_eq!(plain.get_pixel(0, 0).0, [1, 2, 3, 4]);
}

/// What a start does to a real client: `OSFR_CLIENT=<game folder> OSFR_MODS=<folder of mods> cargo test
/// -- --ignored dress_a_real_client`; an empty folder of mods takes everything out again.
#[test]
#[ignore = "needs a real game folder"]
fn dress_a_real_client() {
    let var = |name| PathBuf::from(std::env::var(name).unwrap());
    println!("{:?}", dress(&var("OSFR_CLIENT"), &look_folders(&var("OSFR_MODS")), Default::default()));
}

/// `OSFR_CLIENT=<game folder> OSFR_SEARCH=sg_grass OSFR_OUT=<folder> cargo test -- --ignored real_pictures`
#[test]
#[ignore = "needs a real game folder"]
fn real_pictures_come_out_of_the_packs() {
    let var = |name| std::env::var(name).unwrap();
    println!("{:?}", take_out(Path::new(&var("OSFR_CLIENT")), &var("OSFR_SEARCH"), Path::new(&var("OSFR_OUT"))));
}

/// A client with a small text list, and a mod with these lines of new text.
fn with_text(name: &str) -> (Scratch, impl Fn(&Scratch, &str, &str) -> PathBuf) {
    let scratch = Scratch::new(name);
    let locale = scratch.client().join("locale");
    fs::create_dir_all(&locale).unwrap();
    fs::write(locale.join("en_us_data.dat"), "\u{feff}10\tugdt\tten\r\n").unwrap();
    fs::write(locale.join("en_us_data.dir"), "## Count:\t1\r\n## MD5Checksum:\tX\r\n10\t3\t11\td\r\n").unwrap();
    (scratch, |scratch, id, text| {
        let folder = scratch.make(id, &[("text/en_us.json", text.as_bytes())]);
        fs::write(folder.join(MANIFEST), format_2(id)).unwrap();
        folder
    })
}

#[test]
fn new_text_goes_in_and_the_games_own_list_comes_back() {
    let (scratch, make) = with_text("text");
    let client = scratch.client();
    let read = || ["dat", "dir"].map(|end| fs::read(client.join(format!("locale/en_us_data.{end}"))).unwrap());
    let own = read();
    let first = make(&scratch, "aaa", r#"{"7000001": "Lantern Hat", "7000002": "A hat."}"#);
    let second = make(&scratch, "bbb", r#"{"7000001": "Other Hat", "7000002": "A hat.", "7000003": "Boots"}"#);
    let bad = make(&scratch, "ccc", r#"{"7000004": "%s"}"#);
    let done = dress(&client, &[first.clone(), second, bad], Default::default()).unwrap();
    assert_eq!((done.text, done.notes.len()), (3, 2), "{:?}", done.notes);
    let hash = basics::locale_hash(7_000_001);
    assert_eq!(crate::client_text::row(&client, hash).unwrap().unwrap(), b"\tLantern Hat");
    // The same again, then without: the game's own bytes.
    let once = read();
    dress(&client, std::slice::from_ref(&first), Default::default()).unwrap();
    assert!(read() != once && read() != own);
    undress(&client).unwrap();
    // A server's text, for a player who has none of its mods; its words go before the player's own.
    let theirs = basics::Things { text: [(7_000_001, "Their Hat".to_owned())].into(), ..Default::default() };
    let done = dress(&client, &[first.clone()], theirs.clone()).unwrap();
    assert_eq!((done.text, done.notes.len()), (2, 1), "{:?}", done.notes);
    assert_eq!(dress(&client, &[], theirs).unwrap().text, 1);
    assert_eq!(crate::client_text::row(&client, hash).unwrap().unwrap(), b"\tTheir Hat");
    dress(&client, &[], Default::default()).unwrap();
    assert!(read() == own && !client.join("osfr-mods-originals").exists());
    // The admin's labels go into the game's own text and take nothing of a mod along.
    dress(&client, std::slice::from_ref(&first), Default::default()).unwrap();
    crate::gm_tools::add_wheel_labels(&client).unwrap();
    let labels = read();
    assert!(crate::client_text::row(&client, hash).unwrap().is_none());
    // Half of it repaired by somebody else, or lost: the two halves fit only together.
    let aside = client.join("osfr-mods-set-aside");
    for half in [Some("repaired"), None] {
        dress(&client, std::slice::from_ref(&first), Default::default()).unwrap();
        let dat = client.join("locale/en_us_data.dat");
        half.map_or_else(|| fs::remove_file(&dat), |half| fs::write(&dat, half)).unwrap();
        undress(&client).unwrap();
        assert!(read() == labels);
    }
    assert_eq!(fs::read(aside.join("en_us_data.dat.changed")).unwrap(), b"repaired");
    // Both repaired: they stay, and so do the copies of what was there before.
    fs::remove_dir_all(&aside).unwrap();
    dress(&client, std::slice::from_ref(&first), Default::default()).unwrap();
    for (end, bytes) in ["dat", "dir"].iter().zip(&own) {
        fs::write(client.join(format!("locale/en_us_data.{end}")), bytes).unwrap();
    }
    undress(&client).unwrap();
    assert!(read() == own && fs::read(aside.join("en_us_data.dat.original")).unwrap() == labels[0]);
    // A copy that a power cut emptied never goes into the game.
    dress(&client, std::slice::from_ref(&first), Default::default()).unwrap();
    let ours = read();
    fs::write(client.join("osfr-mods-originals/en_us_data.dir.original"), "").unwrap();
    assert!(undress(&client).unwrap_err().contains("damaged"));
    assert!(read() == ours && undress(&client).is_ok());
    for (end, bytes) in ["dat", "dir"].iter().zip(&own) {
        fs::write(client.join(format!("locale/en_us_data.{end}")), bytes).unwrap();
    }
    // The second of two files cannot be written: the first is as it was.
    let (dat, nowhere) = (client.join("locale/en_us_data.dat"), client.join("nowhere/x.dir"));
    assert!(crate::client_text::swap(&[(dat, b"new"), (nowhere, b"new")]).is_err());
    assert!(read() == own);
    // A start that ended while it kept the files aside, and a list of changes made by a stranger.
    for ledger in ["", "nonsense", r#"[{"file":"../../x","ours":""}]"#] {
        fs::create_dir(client.join("osfr-mods-originals")).unwrap();
        fs::write(client.join("osfr-mods-originals/changed.json"), ledger).unwrap();
        undress(&client).unwrap();
    }
    assert!(read() == own && !client.join("osfr-mods-originals").exists());
}

#[test]
fn two_launchers_change_the_game_one_after_the_other() {
    let (scratch, make) = with_text("turn");
    let client = scratch.client();
    let read = || ["dat", "dir"].map(|end| fs::read(client.join(format!("locale/en_us_data.{end}"))).unwrap());
    let own = read();
    let hat = make(&scratch, "hat", r#"{"7000001": "Lantern Hat"}"#);
    let left = client.join("locale/en_us_data.dat.1-0.text-tmp");
    fs::write(&left, "of a launcher that was cut off").unwrap();
    let turn = Turn::take(&client).unwrap();
    assert!(!left.exists());
    super::dress(&client, &turn, std::slice::from_ref(&hat), Default::default()).unwrap();
    let error = Turn::within(&client, std::time::Duration::ZERO).err().unwrap();
    assert!(error.contains("Another launcher window"), "{error}");
    drop(turn);
    std::thread::scope(|scope| {
        for _ in 0..3 {
            scope.spawn(|| {
                for _ in 0..8 {
                    assert_eq!(dress(&client, std::slice::from_ref(&hat), Default::default()).unwrap().text, 1);
                }
            });
        }
    });
    undress(&client).unwrap();
    assert!(read() == own);
}

#[test]
fn a_zip_may_bring_new_text_and_nothing_hidden_in_it() {
    let scratch = Scratch::new("zip-text");
    let file = scratch.0.join("x.zip");
    let add = |name: &str, text: &str| {
        fs::write(&file, zip(&[("mod.json", &format_2("words")), (name, text.as_bytes())])).unwrap();
        add_zip(&file, &scratch.mods())
    };
    for (name, text) in [
        ("text/en_us.json", r#"{"1": "Hello"}"#),
        ("text/en_us.json", r#"{"7000001": "<img src='x'>"}"#),
        ("text/en_us.json", "MZ"),
        ("text/run.json", "{}"),
        ("text/x/en_us.json", "{}"),
    ] {
        assert!(add(name, text).is_err(), "{name} {text}");
    }
    add("text/en_us.json", r#"{"7000001": "Hello"}"#).unwrap();
    assert_eq!(list(&scratch.mods())[0].text, 1);
}

/// New models, icons and clothes in a small client: with their files, without them, and gone again.
#[test]
fn new_things_go_in_and_whoever_lacks_the_files_sees_the_games_own() {
    let scratch = Scratch::new("things");
    let client = scratch.client();
    let tables = [
        ("Models.txt", "#ID^MODEL_FILE_NAME^RACE_ID^SCALE^\r\n5^cat.adr^0^0.000000^\r\n"),
        ("Images/Images.txt", "#ID^FILE_NAME^CONTENT_ID^\r\n70^cat_32.dds^0^\r\n"),
        ("Images/ImageSets.txt", "#ID^DESCRIPTION^\r\n7^cat^\r\n"),
        ("Images/ImageSetMappings.txt", "#IMAGE_SET_ID^IMAGE_TYPE^IMAGE_ID^\r\n7^5^70^\r\n"),
    ];
    fs::create_dir_all(client.join("Resources/Images")).unwrap();
    for (name, text) in tables {
        fs::write(client.join("Resources").join(name), text).unwrap();
    }
    let read = |name: &str| fs::read_to_string(client.join("Resources").join(name)).unwrap();
    // One pack of the game with the list of a shirt's pictures: one row, for its colours.
    let row = [&b"\x03\x04\xcd\xc7\x5f\x30\x04\x06plain\0\x05\x08own.dds\0\x07\x01\x01"[..]].concat();
    let list = [&[1, row.len() as u8][..], &row].concat();
    let shirt = [&[5, list.len() as u8][..], &list].concat();
    let mut pack = Vec::new();
    for part in [&0_u32.to_be_bytes()[..], &1_u32.to_be_bytes(), &9_u32.to_be_bytes(), b"Shirt.adr", &33_u32.to_be_bytes()] {
        pack.extend(part);
    }
    pack.extend((shirt.len() as u32).to_be_bytes());
    pack.extend([0; 4]);
    pack.extend(&shirt);
    fs::write(client.join("Assets_000.pack"), pack).unwrap();

    let models = br#"{"models": [{"id": 3500001, "file": "new_cat.adr", "like": 5}, {"id": 3500005, "file": "new_dog.adr", "like": 99}]}"#;
    let images = br#"{"images": [{"id": 3500002, "files": {"32": "new_s.png", "128": "new_l.png"}, "like": 7}]}"#;
    let clothing = br#"{"looks": [{"models": ["shirt.adr"], "texture_alias": "new-shirt", "picture": "new_shirt.png", "tint_mask": null, "hides": "03"}]}"#;
    let folder = scratch.make(
        "new",
        &[
            ("tables/models.json", models),
            ("tables/images.json", images),
            ("client/clothing.json", clothing),
            ("client/icons/new_s.png", &png(32)),
            ("client/icons/new_l.png", &png(128)),
            ("client/new_shirt.png", &png(8)),
            ("client/other.png", &png(8)),
            ("client/new_cat.adr", b"not a model"),
        ],
    );
    fs::write(folder.join(MANIFEST), format_2("new")).unwrap();
    let done = dress(&client, std::slice::from_ref(&folder), Default::default()).unwrap();
    assert_eq!((done.files, done.notes.len()), (3, 3), "a bad name, a bad model, nothing to be like: {:?}", done.notes);
    assert!(done.packs.is_empty() && in_client().is_empty(), "a pack that is not whole is not named");
    assert!(read("Models.txt").ends_with("\r\n3500001^cat.adr^0^0.000000^\r\n"), "the model it is like");
    assert!(read("Images/Images.txt").ends_with("^cat_32.dds^0^\r\n100000008^new_s.dds^0^\r\n100000010^new_l.dds^0^\r\n"));
    assert!(read("Images/ImageSetMappings.txt").ends_with("\r\n3500002^5^100000008^\r\n3500002^6^100000010^\r\n3500002^7^100000010^\r\n"));
    let made = fs::read(client.join(DRESSED).join("shirt.adr")).unwrap();
    let has = |made: &[u8], word: &[u8]| made.windows(word.len()).any(|part| part == word);
    assert!(has(&made, b"new_shirt.dds\0") && has(&made, b"new-shirt\0"));
    // Whole now, and named at the login.
    fs::remove_file(folder.join("client/other.png")).unwrap();
    fs::remove_file(folder.join("client/new_cat.adr")).unwrap();
    let done = dress(&client, std::slice::from_ref(&folder), Default::default()).unwrap();
    assert_eq!(done.packs, [basics::pack_mark("new", "1.0")]);
    // Whole in its folder is not enough: a model without its parts, another mod's file over one of
    // its own, or a look that the game refuses, and it is not named.
    let other = scratch.make("over", &[("client/bell.mp3", b"ID3aa")]);
    fs::write(folder.join("client/bell.mp3"), b"ID3xx").unwrap();
    assert_eq!(dress(&client, &[other.clone(), folder.clone()], Default::default()).unwrap().packs.len(), 1);
    assert_eq!(dress(&client, &[folder.clone(), other], Default::default()).unwrap().packs, [basics::pack_mark("over", "1.0")]);
    fs::remove_file(folder.join("client/bell.mp3")).unwrap();
    let gone = String::from_utf8(clothing.to_vec()).unwrap().replace("shirt.adr", "no_such.adr");
    fs::write(folder.join("client/clothing.json"), gone).unwrap();
    assert!(dress(&client, std::slice::from_ref(&folder), Default::default()).unwrap().packs.is_empty());
    fs::write(folder.join("client/clothing.json"), clothing).unwrap();
    // The names of a mod whose id goes on where another's ends are its own.
    let long = scratch.make("new-shirt", &[("client/new_shirt_a.png", &png(8))]);
    fs::write(long.join(MANIFEST), format_2("new-shirt")).unwrap();
    fs::write(folder.join("client/new_shirt_a.png"), png(4)).unwrap();
    let done = dress(&client, &[long, folder.clone()], Default::default()).unwrap();
    assert_eq!(done.packs, [basics::pack_mark("new-shirt", "1.0")], "{:?}", done.notes);
    assert_eq!(dds(&fs::read(client.join(DRESSED).join("new_shirt_a.dds")).unwrap()), Some((8, 8)));
    fs::remove_file(folder.join("client/new_shirt_a.png")).unwrap();

    // A player who has none of the files, on a server that has the mod.
    let things = Manifest::parse(&format_2("new")).unwrap().things(&folder).unwrap();
    let done = dress(&client, &[], things).unwrap();
    assert_eq!(done.notes.len(), 1, "{:?}", done.notes);
    assert!(read("Images/Images.txt") == tables[1].1);
    assert!(read("Images/ImageSetMappings.txt").ends_with("\r\n7^5^70^\r\n3500002^5^70^\r\n"));
    let made = fs::read(client.join(DRESSED).join("shirt.adr")).unwrap();
    assert!(has(&made, b"new-shirt\0\x05\x08own.dds\0") && !has(&made, b"new_shirt.dds"));

    // Clothes with a model of their own. This one lacks its mesh: its own player sees the game's too, and
    // the pack is not named. A name of the game is never taken, whatever a server says.
    let model = fr_models::actor::Actor { mesh: "cape_a.dme".into(), materials: "cape_a.dma".into(), ..Default::default() };
    let rows = br#"{"models": [{"file": "cape_<race>_<gender>.adr", "like": "Shirt.adr", "textures": ["red-cape", "plain"]}]}"#;
    let cape = scratch.make("cape", &[("client/clothing.json", rows), ("client/cape_human_m.adr", &model.write().unwrap())]);
    fs::write(cape.join(MANIFEST), format_2("cape")).unwrap();
    assert!(dress(&client, std::slice::from_ref(&cape), Default::default()).unwrap().notes[0].contains("needs \"format\": 3"));
    fs::write(cape.join(MANIFEST), format_3("cape")).unwrap();
    let mut things = Manifest::parse(&format_3("cape")).unwrap().things(&cape).unwrap();
    let theirs = basics::Wear { file: "shirt.adr".into(), like: "shirt.adr".into(), textures: vec!["bad".into()] };
    things.wear.push(theirs);
    for folders in [&[][..], std::slice::from_ref(&cape)] {
        let done = dress(&client, folders, things.clone()).unwrap();
        assert!(done.packs.is_empty() && done.notes.len() == folders.len(), "{:?}", done.notes);
        for name in ["cape_human_m.adr", "cape_human_f.adr", "cape_fairy_m.adr", "cape_fairy_f.adr"] {
            let made = fs::read(client.join(DRESSED).join(name)).unwrap();
            assert!(has(&made, b"red-cape\0\x05\x08own.dds\0"), "the game's clothes under the new name");
        }
        assert!(!client.join(DRESSED).join("shirt.adr").exists());
    }

    // Two mods add to one list of the game, in any order, and either goes alone. No mod takes a name of the game.
    let more = |alias: &str| {
        let looks = format!(
            r#"{{"looks": [{{"models": ["shirt.adr"], "texture_alias": "{alias}", "picture": "more_a.png", "tint_mask": null, "hides": ""}}]}}"#
        );
        fs::write(scratch.mods().join("more/client/clothing.json"), looks).unwrap();
    };
    let second = scratch.make("more", &[("client/more_a.png", &png(8))]);
    fs::write(second.join(MANIFEST), format_2("more")).unwrap();
    let shown = |mods: &[PathBuf]| {
        let done = dress(&client, mods, Default::default()).unwrap();
        let made = fs::read(client.join(DRESSED).join("shirt.adr")).unwrap_or_default();
        (has(&made, b"new-shirt\0"), has(&made, b"more-shirt\0"), done.notes.len())
    };
    more("more-shirt");
    assert_eq!(shown(&[folder.clone(), second.clone()]), (true, true, 1));
    assert_eq!(shown(&[second.clone(), folder.clone()]), (true, true, 1));
    assert_eq!(shown(&[folder.clone()]), (true, false, 1));
    assert_eq!(shown(&[second.clone()]), (false, true, 0));
    more("PLAIN");
    assert_eq!(shown(&[second]), (false, false, 1), "a look of the game stays as it is");
    dress(&client, &[], Default::default()).unwrap();
    assert!(tables.iter().all(|(name, text)| read(name) == *text) && !client.join(DRESSED).exists());
    // A server that names looks without end does not hold up the start.
    let look = |alias: String, model: &str, times| basics::Look { models: vec![model.to_owned(); times], texture_alias: alias, ..basics::parse_clothing(clothing).unwrap().0.remove(0) };
    let mut looks = vec![look("early".into(), "shirt.adr", 1)];
    looks.extend((0..MAX_WORN / 16).map(|i| look(format!("many-{i}"), "no_such.adr", 16)));
    looks.push(look("late".into(), "shirt.adr", 1));
    dress(&client, &[], basics::Things { looks, ..Default::default() }).unwrap();
    let made = fs::read(client.join(DRESSED).join("shirt.adr")).unwrap();
    assert!(has(&made, b"early\0") && !has(&made, b"late\0"));
    // Nor does one that names new clothes without end fill the disk, alone or with a pack that says more.
    let wear = |start: &str, count: usize| {
        let new = |i| basics::Wear { file: format!("{start}{i}_<race>_<gender>.adr"), like: "shirt.adr".into(), textures: Vec::new() };
        basics::Things { wear: (0..count).map(new).collect(), ..Default::default() }
    };
    let done = dress(&client, &[], wear("q", basics::MAX_WORLD_WEAR)).unwrap();
    assert_eq!((fs::read_dir(client.join(DRESSED)).unwrap().count(), done.notes.len()), (MAX_MADE, 1), "{:?}", done.notes);
    let mut notes = Vec::new();
    let both = [("a", wear("a", basics::MAX_WORLD_WEAR - 1)), ("b", wear("b", 3))].map(|(title, things)| (title.to_owned(), things));
    assert_eq!((tables::join(both.into(), &mut notes).wear.len(), notes.len()), (basics::MAX_WORLD_WEAR, 1));
}

/// A stand-in release: every file whole, or from where an earlier try stopped.
fn release(files: Vec<(String, Vec<u8>)>) -> String {
    use std::io::{BufRead, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/v1", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut lines = std::io::BufReader::new(&stream).lines();
            let path = lines.next().unwrap().unwrap().split(' ').nth(1).unwrap().to_owned();
            let head: Vec<String> = lines.map_while(|line| line.ok().filter(|line| !line.is_empty())).collect();
            let from = head.iter().find_map(|line| line.to_ascii_lowercase().strip_prefix("range: bytes=")?.trim_end_matches('-').parse().ok()).unwrap_or(0);
            let body = files.iter().find(|(name, _)| path == format!("/v1/{name}")).map_or(&[][..], |(_, body)| &body[from..]);
            let status = if body.is_empty() { "404 Not Found" } else if from > 0 { "206 Partial Content" } else { "200 OK" };
            let range = format!("Content-Range: bytes {from}-{}/{}\r\n", from + body.len().max(1) - 1, from + body.len());
            let head = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\n{range}Connection: close\r\n\r\n", body.len());
            let _ = (&stream).write_all(head.as_bytes()).and_then(|()| (&stream).write_all(body));
        }
    });
    base
}

#[test]
fn our_own_pack_comes_from_the_release_and_a_wrong_one_leaves_nothing() {
    use std::sync::atomic::Ordering;
    let scratch = Scratch::new("ours");
    let made = |version: &str, sound: &[u8]| {
        let about = String::from_utf8(manifest("sky")).unwrap().replace("1.0", version);
        zip(&[("mod.json", about.as_bytes()), ("client/bell.mp3", sound)])
    };
    let row = |version: &str, asset: &str, zip: &[u8]| {
        let row = serde_json::json!([{"id": "sky", "name": "Sky", "version": version, "author": "us", "description": "x", "world": false,
            "size": zip.len(), "sha256": patch::sha256(zip).unwrap(), "asset": asset}]);
        ours::read(&serde_json::to_vec(&row).unwrap()).unwrap().remove(0)
    };
    let (old, new) = (made("1.0.0", b"ID3 old"), made("1.1.0", b"ID3 new"));
    let mut bad = new.clone();
    *bad.last_mut().unwrap() ^= 1;
    let base = release(vec![("pack-sky-11111111.zip".into(), old.clone()), ("pack-sky-22222222.zip".into(), new.clone()), ("pack-sky-33333333.zip".into(), bad)]);
    let get = |pack: &Ours, cancel: &AtomicBool, heard: &mut dyn FnMut(u64)| pack.get(&base, &scratch.0, cancel, heard);
    let bell = |folder: &str| fs::read(scratch.mods().join(folder).join("client/bell.mp3")).ok();
    let left = || fs::read_dir(&scratch.0).unwrap().flatten().any(|entry| entry.file_name() == "pack-downloads");
    let hidden = || fs::read_dir(scratch.mods()).unwrap().flatten().count();
    let go = AtomicBool::new(false);

    let wrong = row("1.1.0", "pack-sky-33333333.zip", &new);
    assert_eq!(get(&wrong, &go, &mut |_| ()), Err(Trouble::NotOurs));
    assert!(hidden() == 0 && !left(), "nothing stays behind");

    // Stopped, and then on from there: the part is kept.
    let first = row("1.0.0", "pack-sky-11111111.zip", &old);
    let stop = AtomicBool::new(false);
    fs::create_dir_all(scratch.0.join("pack-downloads")).unwrap();
    fs::write(scratch.0.join("pack-downloads/pack-sky-11111111.zip.osfr-part"), &old[..20]).unwrap();
    assert_eq!(get(&first, &stop, &mut |_| stop.store(true, Ordering::Relaxed)), Err(Trouble::Stopped));
    assert!(left() && hidden() == 0);
    get(&first, &go, &mut |_| ()).unwrap();
    assert!(bell("sky").unwrap() == b"ID3 old" && !left() && list(&scratch.mods())[0].on);

    // A newer one keeps the switch as it is. A failed one leaves the old pack.
    turn(&list(&scratch.mods())[0], false).unwrap();
    let newer = row("1.1.0", "pack-sky-22222222.zip", &new);
    let found = list(&scratch.mods());
    assert!(newer.updates(newer.installed(&found).unwrap()) && !first.updates(&found[0]));
    assert_eq!(get(&wrong, &go, &mut |_| ()), Err(Trouble::NotOurs));
    assert_eq!(bell("sky.off").unwrap(), b"ID3 old");
    get(&newer, &go, &mut |_| ()).unwrap();
    assert!(bell("sky.off").unwrap() == b"ID3 new" && bell("sky").is_none() && hidden() == 1 && !left());
    assert!(!first.updates(&list(&scratch.mods())[0]), "never back");
    let about = scratch.mods().join("sky.off").join(MANIFEST);
    fs::write(&about, fs::read_to_string(&about).unwrap().replace("\"format\":1", &format!("\"format\":{}", FORMAT + 1))).unwrap();
    assert!(!newer.updates(&list(&scratch.mods())[0]), "nor over one for a newer launcher");
}

#[test]
fn a_friend_is_told_which_of_our_packs_a_server_uses() {
    let model = |file: &str| basics::Model { id: 7_000_001, file: file.into(), like: 1, scale: None };
    let things = basics::Things {
        models: vec![model("plus_home_open_door_clock.adr"), model("somebody_elses_hat.adr")],
        ..Default::default()
    };
    let ours = ours();
    let ids = |found: &[Found]| missing(&ours, &things, found).iter().map(|lost| lost.pack.id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(&[]), ["plus-home-open-door"]);
    let scratch = std::env::temp_dir().join(format!("friend-packs-{}", std::process::id()));
    let folder = scratch.join("plus-home-open-door");
    fs::create_dir_all(&folder).unwrap();
    let made = ours.iter().find(|pack| pack.id == "plus-home-open-door").unwrap();
    let about = serde_json::json!({"format": 2, "id": made.id, "name": made.name, "version": made.version});
    fs::write(folder.join(MANIFEST), about.to_string()).unwrap();
    assert!(ids(&list(&scratch)).is_empty(), "has it");
    turn(&list(&scratch)[0], false).unwrap();
    assert_eq!(ids(&list(&scratch)), ["plus-home-open-door"], "switched off");
    // A pack the server links itself is not asked about when the same file is on already.
    turn(&list(&scratch)[0], true).unwrap();
    let pack = |version: &str, sha256: &str| {
        let row = serde_json::json!({"id": "plus-home-open-door", "name": "Open Door Days", "version": version, "size": 5,
            "url": "https://example.com/a.zip", "sha256": sha256});
        serde_json::from_value::<Pack>(row).unwrap()
    };
    let changed = "a".repeat(64);
    let others = [pack(&made.version, &changed), pack("99", &made.sha256)];
    let mut packs = others.to_vec();
    packs.push(pack(&made.version, &made.sha256));
    let offer = Offer { packs, ..Offer::default() };
    assert_eq!(offer.without_own(&scratch).packs, others, "a changed pack is asked about again");
    fs::remove_dir_all(&scratch).unwrap();
}

#[test]
fn a_friend_is_told_why_nobody_speaks() {
    let line = |file: &str| basics::Voice { text: 7_300_102, file: file.into(), ms: 900, speaker: None };
    let voices = vec![line("plus_story_littlest_seed_voice_7300102.mp3"), line("somebody_elses_voice.mp3")];
    let mut things = basics::Things { voices, ..Default::default() };
    let ours = ours();
    let lost = missing(&ours, &things, &[]);
    assert_eq!(lost.iter().map(|lost| lost.pack.id.as_str()).collect::<Vec<_>>(), ["plus-story-littlest-seed"]);
    assert!(lost[0].words().contains("won't hear") && !lost[0].words().contains("own things"));
    things.models.push(basics::Model { id: 7_300_001, file: "plus_story_littlest_seed_pea.adr".into(), like: 1, scale: None });
    let words = missing(&ours, &things, &[])[0].words();
    assert!(words.contains("won't hear") && words.contains("own things"));
}

/// A mod with two spoken lines, of which one has its sound.
#[test]
fn spoken_lines_go_into_the_lists_of_sounds_and_effects() {
    let scratch = Scratch::new("voices");
    let client = scratch.client();
    let sounds = client.join("custom/ActorSoundEmitterDefinitions.xml");
    let effects = client.join("Resources/ActorCompositeEffectDefinitions.xml");
    fs::create_dir_all(client.join("Resources")).unwrap();
    let own = "<Definitions>\n    <EffectDefinition name=\"Fire\" id=\"2\" loadType=\"0\">\n    </EffectDefinition>\n</Definitions>\r\n";
    let reset = || [&sounds, &effects].map(|file| fs::write(file, own).unwrap());
    reset();
    let read = |file: &Path| fs::read_to_string(file).unwrap();
    let words = br#"{"7300102": "Hello", "7300103": "Bye"}"#;
    let list = |mod_id: &str| {
        let row = |text: u32| format!(r#"{{"text": {text}, "file": "{mod_id}_{text}.mp3", "ms": 900}}"#);
        format!(r#"{{"voices": [{}, {}]}}"#, row(7300102), row(7300103))
    };
    let make = |id: &str| {
        let sound = format!("client/{id}_7300102.mp3");
        let folder = scratch.make(id, &[("text/en_us.json", words), ("tables/voices.json", list(id).as_bytes()), (&sound, b"\xff\xfb\x90xx")]);
        fs::write(folder.join(MANIFEST), String::from_utf8(manifest(id)).unwrap().replace("\"format\":1", "\"format\":4")).unwrap();
        folder
    };
    let (pip, pop) = (make("pip"), make("pop"));
    let row = &crate::mods::list(&scratch.mods())[0];
    assert_eq!((row.voices, row.things), (2, 2), "the Mods page counts them by themselves");
    let first = std::slice::from_ref(&pip);
    // Without the text file of a client the words cannot go in, so the lists are looked at by themselves.
    let voices = |folder: &Path| basics::Things { text: Default::default(), ..tables::things(folder, "pip_").unwrap() };
    let have: BTreeSet<String> = ["pip_7300102.mp3".to_owned()].into();
    let mut notes = Vec::new();
    let add = |things: &basics::Things, notes: &mut Vec<String>| {
        let turn = Turn::take(&client).unwrap();
        tables::undress(&client, &turn).unwrap();
        tables::add(&client, &turn, things, &have, notes).unwrap();
    };
    add(&voices(&pip), &mut notes);
    assert_eq!(notes, [] as [&str; 0]);
    let made = read(&sounds);
    assert!(made.contains("id=\"7300102\"") && made.contains("fileName=\"pip_7300102.mp3\"") && made.ends_with("</EffectDefinition>\r\n</Definitions>\r\n"));
    assert!(!made.contains("7300103"), "a line without its sound is silent");
    assert!(read(&effects).contains("effectType=\"SOUND\" effectId=\"7300102\""));
    // A launcher from before 0.8.0 leaves our rows there and throws the game's own lists away.
    let ours = (made.clone(), read(&effects));
    fs::write(&sounds, made.replace("pip_7300102", "old_7300102")).unwrap();
    fs::remove_dir_all(client.join("osfr-mods-originals")).unwrap();
    add(&voices(&pip), &mut notes);
    assert_eq!((read(&sounds), read(&effects)), ours);
    assert_eq!(notes, [] as [&str; 0]);
    reset();
    fs::remove_dir_all(client.join("osfr-mods-originals")).unwrap();
    add(&voices(&pip), &mut notes);
    undress(&client).unwrap();
    assert_eq!((read(&sounds), read(&effects)), (own.to_owned(), own.to_owned()));
    // A number of the game, a list that is damaged and one that is not there: silent, and said.
    fs::write(&effects, own.replace("\"2\"", "\"7300102\"")).unwrap();
    add(&voices(&pip), &mut notes);
    assert!(notes[0].contains("the game already uses some of their numbers. Left out: 1."), "{notes:?}");
    fs::write(&effects, "<Definitions>").unwrap();
    add(&voices(&pip), &mut notes);
    fs::remove_file(&effects).unwrap();
    add(&voices(&pip), &mut notes);
    assert!(notes.len() == 3 && notes[1..].iter().all(|note| note.contains("you won't hear them")), "{notes:?}");
    assert_eq!(read(&sounds), own);
    reset();
    // Two voices for one text: the second mod is left out, and both are named.
    let both = [pip.clone(), pop];
    let said = dress(&client, &both, Default::default()).unwrap().notes.join(" ");
    assert!(said.contains("Mod pop wasn't loaded: Mod pip has another voice for the text number 7300102"), "{said}");
    // The server has the same row as the pack.
    let mut server = tables::things(&pip, "pip_").unwrap();
    assert!(!dress(&client, first, server.clone()).unwrap().notes.join(" ").contains("wasn't loaded: "));
    // Or that of a newer version: its row counts, and the pack's files go in all the same.
    server.voices[0].ms += 100;
    let done = dress(&client, first, server).unwrap();
    assert!(done.files == 1 && !done.notes.join(" ").contains("wasn't loaded: "), "{:?}", done.notes);
    // What a mod may not say.
    let problem = || list_of(&scratch).problem.unwrap_or_default();
    fs::remove_dir_all(&both[1]).unwrap();
    assert_eq!(problem(), "");
    let table = pip.join("tables/voices.json");
    let good = list("pip");
    for (from, to, wanted) in [
        ("7300103,", "7300102,", "twice"),
        ("7300103,", "7300104,", "not in the mod's own"),
        ("pip_7300103.mp3", "pip_7300102.mp3", "used twice"),
        ("pip_7300103.mp3", "../pip_7300103.mp3", ".mp3 name"),
        ("pip_7300103.mp3", "pip_7300103.wav", ".mp3 name"),
        ("pip_7300103.mp3", "pop_7300103.mp3", "must start with pip_"),
        ("900", "90001", "\"ms\""),
        ("900", "0", "\"ms\""),
        ("\"ms\"", "\"loud\": 1, \"ms\"", "unknown field"),
    ] {
        fs::write(&table, good.replace(from, to)).unwrap();
        assert!(problem().contains(wanted), "{to}: {}", problem());
    }
    fs::write(&table, &good).unwrap();
    fs::write(pip.join("client/pip_7300102.mp3"), vec![0xff; basics::MAX_VOICE_FILE as usize + 1]).unwrap();
    assert!(problem().contains("at most 2 MB"), "{}", problem());
    fs::write(pip.join(MANIFEST), format_3("pip")).unwrap();
    assert!(problem().contains("needs \"format\": 4"), "{}", problem());
}

fn list_of(scratch: &Scratch) -> Found {
    list(&scratch.mods()).remove(0)
}
